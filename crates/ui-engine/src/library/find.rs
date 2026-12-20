//! Searching the active root (P2, step 4): its songs, and a few of its artists and albums, for what
//! is typed; sent as a `search` patch. From `src/lib/search.ts`, over `domain/search.rs`.
//!
//! Each root's songs and groups are folded once and kept while its tracks are the same (the index
//! is dropped when a patch says they changed, or a module records a change).

use super::{Library, Patch, Root};
use crate::domain::filters::{parse_query, passes, rank_energy};
use crate::domain::format::format_duration;
use crate::domain::formats::{codec_family, codec_label};
use crate::domain::search::{Indexed, Searchable, query_words, rank_indexed, search_index};
use crate::domain::suggest::{SearchSuggestion, searched_part, suggestions};
use crate::domain::types::Track;
use crate::domain::views::{album_key_in, album_keys, artist_key};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// As many songs as are sent: past them, the count says how many more.
pub const SEARCH_LIMIT: usize = 200;

/// As many artists, and as many albums, as are shown above the songs.
pub const GROUP_LIMIT: usize = 4;

/// A song found, as the queue draws a track.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SearchResult {
    /// The track.
    pub id: String,
    /// Its title (its file's name without one).
    pub title: String,
    /// Its artist.
    pub artist: String,
    /// Its album.
    pub album: String,
    /// How long it lasts, written.
    pub duration: String,
    /// Its codec's family (its colour).
    pub codec: String,
    /// Its cover.
    pub cover: Option<String>,
}

/// What a group found is.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum GroupKind {
    /// An artist.
    Artist,
    /// An album.
    Album,
}

/// An artist or an album found: its name, what goes under it, a song of it (to go to it), a cover.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SearchGroup {
    /// Its key: the artist's or the album's.
    pub key: String,
    /// An artist or an album.
    pub kind: GroupKind,
    /// Its name.
    pub title: String,
    /// An album's artist.
    pub sub: String,
    /// A song of it.
    pub track_id: String,
    /// The first cover of its songs.
    pub cover: Option<String>,
    /// How many songs it has.
    pub count: u32,
}

/// What the query finds in the active root.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct SearchView {
    /// What was searched.
    pub query: String,
    /// A few artists.
    pub artists: Vec<SearchGroup>,
    /// A few albums.
    pub albums: Vec<SearchGroup>,
    /// The first songs, best first.
    pub results: Vec<SearchResult>,
    /// How many songs answer.
    pub total: u32,
    /// What the filter being written can be (`key:` → the library's keys), or the filters a word
    /// begins (domain/suggest.rs).
    #[serde(default)]
    pub suggestions: Vec<SearchSuggestion>,
    /// It can be kept as a smart list (2d): it has a filter, and no list keeps it yet.
    #[serde(default)]
    pub can_save: bool,
}

/// A thing searched, folded once (what it is, by its place beside it).
type Folded = Indexed<'static, ()>;

fn folded<T>(indexed: Indexed<'_, T>) -> Folded {
    Indexed {
        song: &(),
        title: indexed.title,
        all: indexed.all,
        glued: indexed.glued,
    }
}

/// A root's songs and groups, folded.
pub(super) struct Index {
    songs: Vec<Folded>,
    artists: Vec<(SearchGroup, Folded)>,
    albums: Vec<(SearchGroup, Folded)>,
}

fn searched(track: &Track) -> Searchable {
    let tags = &track.metadata;
    Searchable {
        title: if tags.title.is_empty() {
            track.name.clone()
        } else {
            tags.title.clone()
        },
        artist: Some(tags.artist.clone()),
        album: Some(tags.album.clone()),
        album_artist: Some(tags.album_artist.clone()),
        name: Some(track.name.clone()),
    }
}

fn index_of(root: &Root) -> Index {
    let songs: Vec<Searchable> = root.tracks.iter().map(searched).collect();
    let mut artists: Vec<SearchGroup> = Vec::new();
    let mut albums: Vec<SearchGroup> = Vec::new();
    let mut artist_at: HashMap<String, usize> = HashMap::new();
    let mut album_at: HashMap<String, usize> = HashMap::new();
    let cover = |track: &Track| track.metadata.cover_data_url.clone();
    let album_keys = album_keys(&root.tracks);
    for track in &root.tracks {
        let artist = track.metadata.artist.trim();
        if !artist.is_empty() {
            let key = artist_key(track);
            let at = *artist_at.entry(key.clone()).or_insert_with(|| {
                artists.push(SearchGroup {
                    key,
                    kind: GroupKind::Artist,
                    title: artist.into(),
                    sub: String::new(),
                    track_id: track.id.clone(),
                    cover: None,
                    count: 0,
                });
                artists.len() - 1
            });
            let group = &mut artists[at];
            group.count += 1;
            if group.cover.is_none() {
                group.cover = cover(track);
            }
        }
        let album = track.metadata.album.trim();
        if !album.is_empty() {
            let key = album_key_in(&album_keys, track);
            let by = match track.metadata.album_artist.trim() {
                "" => artist,
                by => by,
            };
            let at = *album_at.entry(key.clone()).or_insert_with(|| {
                albums.push(SearchGroup {
                    key,
                    kind: GroupKind::Album,
                    title: album.into(),
                    sub: by.into(),
                    track_id: track.id.clone(),
                    cover: None,
                    count: 0,
                });
                albums.len() - 1
            });
            let group = &mut albums[at];
            group.count += 1;
            if group.cover.is_none() {
                group.cover = cover(track);
            }
        }
    }
    let fold = |groups: Vec<SearchGroup>| -> Vec<(SearchGroup, Folded)> {
        let searchable: Vec<Searchable> = groups
            .iter()
            .map(|group| Searchable {
                title: group.title.clone(),
                artist: Some(group.sub.clone()),
                ..Searchable::default()
            })
            .collect();
        let index: Vec<Folded> = search_index(&searchable).into_iter().map(folded).collect();
        groups.into_iter().zip(index).collect()
    };
    Index {
        songs: search_index(&songs).into_iter().map(folded).collect(),
        artists: fold(artists),
        albums: fold(albums),
    }
}

/// The places of those that answer `words` and that `keep` keeps, best first (then in their
/// order), at most `limit`, and how many answer. No words: every one kept answers, in its order.
fn ranked<'a>(
    items: impl Iterator<Item = &'a Folded>,
    words: &[String],
    keep: impl Fn(usize) -> bool,
    limit: usize,
) -> (Vec<usize>, usize) {
    let mut found: Vec<(u8, usize)> = items
        .enumerate()
        .filter(|(at, _)| keep(*at))
        .map(|(at, item)| (if words.is_empty() { 1 } else { rank_indexed(item, words) }, at))
        .filter(|(rank, _)| *rank > 0)
        .collect();
    found.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let total = found.len();
    (found.into_iter().take(limit).map(|(_, at)| at).collect(), total)
}

fn result_of(track: &Track) -> SearchResult {
    SearchResult {
        id: track.id.clone(),
        title: if track.metadata.title.is_empty() {
            track.name.clone()
        } else {
            track.metadata.title.clone()
        },
        artist: track.metadata.artist.clone(),
        album: track.metadata.album.clone(),
        duration: format_duration(track.audio.as_ref().map(|audio| audio.duration_ms)),
        codec: codec_family(&codec_label(&track.relative_path, track.audio.as_ref())).into(),
        cover: track.metadata.cover_data_url.clone(),
    }
}

impl Library {
    /// What the query finds in the active root, its index made (or kept) first.
    fn search_view(&mut self) -> SearchView {
        let query = self.query.clone();
        // `bpm:`, `key:`, `genre:`, `style:`, `energy:`, `year:`, `decade:` (domain/filters.rs): the songs that are so; the rest,
        // words. One being written at the end is not searched yet, but suggested.
        let parsed = parse_query(searched_part(&query));
        let words = query_words(&parsed.words);
        let Some(id) = self.active.clone() else {
            return SearchView {
                query,
                ..SearchView::default()
            };
        };
        let suggested = self
            .root(&id)
            .map(|root| suggestions(&query, &root.tracks))
            .unwrap_or_default();
        if (words.is_empty() && parsed.filters.is_empty()) || self.root(&id).is_none() {
            return SearchView {
                query,
                suggestions: suggested,
                ..SearchView::default()
            };
        }
        if !self.indexes.contains_key(&id) {
            let index = self.root(&id).map(index_of);
            self.indexes.extend(index.map(|index| (id.clone(), index)));
        }
        let (Some(root), Some(index)) = (self.root(&id), self.indexes.get(&id)) else {
            return SearchView::default();
        };
        // `energy:` in thirds of this root's songs.
        let filters = &rank_energy(parsed.filters.clone(), &root.tracks);
        let keep = |at: usize| filters.is_empty() || passes(&root.tracks[at], filters);
        let (songs, total) = ranked(index.songs.iter(), &words, keep, SEARCH_LIMIT);
        // Artists and albums for words alone: a filter is the songs'.
        let groups = |groups: &[(SearchGroup, Folded)]| -> Vec<SearchGroup> {
            if !filters.is_empty() {
                return Vec::new();
            }
            ranked(groups.iter().map(|(_, folded)| folded), &words, |_| true, GROUP_LIMIT)
                .0
                .into_iter()
                .map(|at| groups[at].0.clone())
                .collect()
        };
        SearchView {
            artists: groups(&index.artists),
            albums: groups(&index.albums),
            results: songs.into_iter().map(|at| result_of(&root.tracks[at])).collect(),
            total: total as u32,
            can_save: self.can_save_smart(&query),
            query,
            suggestions: suggested,
        }
    }

    /// The search's patch, when what it finds changed.
    pub(super) fn search_patch(&mut self) -> Option<Patch> {
        let view = self.search_view();
        if self.search_sent.as_ref() == Some(&view) {
            return None;
        }
        self.search_sent = Some(view.clone());
        Some(Patch::Search(view))
    }
}
