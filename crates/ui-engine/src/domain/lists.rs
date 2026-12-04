//! A root's lists as the Lists view and Details show them: "All songs", the liked songs, then the
//! playlists by name. From `src/helpers/lists.ts`.

use super::playlists::is_liked_path;
use super::types::{Playlist, Track};
use crate::text::Collator;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// The key of "All songs".
pub const ALL_SONGS_KEY: &str = "@all-songs";

/// A playlist's key, in the library's rows and in Details.
pub fn playlist_key(path: &str) -> String {
    format!("@playlist:{path}")
}

fn title_of(track: &Track) -> &str {
    if track.metadata.title.is_empty() {
        &track.name
    } else {
        &track.metadata.title
    }
}

/// A song as a list sorts it: its title (else its file's name) and its path.
pub trait Titled {
    /// Its title, else its file's name.
    fn title(&self) -> &str;
    /// Its path in the root.
    fn path(&self) -> &str;
}

impl Titled for Track {
    fn title(&self) -> &str {
        title_of(self)
    }

    fn path(&self) -> &str {
        &self.relative_path
    }
}

/// Every song, by title (then by path, for two of one title).
pub fn songs_by_title<T: Titled + Clone>(tracks: &[T], locale: &str, collator: &dyn Collator) -> Vec<T> {
    let mut sorted = tracks.to_vec();
    sorted.sort_by(|left, right| {
        collator
            .compare(left.title(), right.title(), locale)
            .then_with(|| collator.compare(left.path(), right.path(), "en"))
    });
    sorted
}

/// The playlists in the order they are listed: the liked songs first, the others by name.
pub fn sorted_playlists(playlists: &[Playlist], locale: &str, collator: &dyn Collator) -> Vec<Playlist> {
    let mut sorted = playlists.to_vec();
    sorted.sort_by(|left, right| {
        is_liked_path(&right.path)
            .cmp(&is_liked_path(&left.path))
            .then_with(|| collator.compare(&left.name, &right.name, locale))
    });
    sorted
}

/// One song of a list's card: found in the root, or an entry whose file is not there.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ListEntry {
    /// Unique in its card.
    pub key: String,
    /// Its place in the list.
    pub index: u32,
    /// The song's id.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub track_id: Option<String>,
    /// Its title.
    pub title: String,
    /// Who and which album.
    pub sub: String,
    /// Its own cover.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cover: Option<String>,
    /// Not in the root.
    pub missing: bool,
}

/// What a list is.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum ListKind {
    /// "All songs".
    All,
    /// The liked songs.
    Liked,
    /// A playlist.
    Playlist,
}

/// A list as Details shows it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ListCard {
    /// Its key.
    pub key: String,
    /// Its name.
    pub name: String,
    /// What it is.
    pub kind: ListKind,
    /// A playlist's file.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// Its songs.
    pub entries: Vec<ListEntry>,
    /// Its songs found, in its order.
    pub track_ids: Vec<String>,
    /// How long its songs found last.
    pub duration_ms: f64,
}

/// The texts and the language the cards are made in.
#[derive(Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ListLabels {
    /// "All songs".
    pub all_songs: String,
    /// The liked songs.
    pub liked: String,
    /// The language.
    pub locale: String,
}

fn by_whom(track: &Track) -> String {
    [track.metadata.artist.trim(), track.metadata.album.trim()]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" - ")
}

fn card(
    key: String,
    name: String,
    kind: ListKind,
    found: &[Option<&Track>],
    titles: &[String],
    path: Option<String>,
) -> ListCard {
    let entries = found
        .iter()
        .enumerate()
        .map(|(index, track)| match track {
            Some(track) => ListEntry {
                key: track.id.clone(),
                index: index as u32,
                track_id: Some(track.id.clone()),
                title: title_of(track).into(),
                sub: by_whom(track),
                cover: track.metadata.cover_data_url.clone().filter(|cover| !cover.is_empty()),
                missing: false,
            },
            None => ListEntry {
                key: format!("#{index}"),
                index: index as u32,
                track_id: None,
                title: titles.get(index).cloned().unwrap_or_default(),
                sub: String::new(),
                cover: None,
                missing: true,
            },
        })
        .collect();
    let songs: Vec<&Track> = found.iter().flatten().copied().collect();
    ListCard {
        key,
        name,
        kind,
        path: path.filter(|path| !path.is_empty()),
        entries,
        track_ids: songs.iter().map(|track| track.id.clone()).collect(),
        duration_ms: songs
            .iter()
            .map(|track| track.audio.as_ref().map_or(0.0, |audio| audio.duration_ms))
            .sum(),
    }
}

/// The cards of a root's lists, in the order they are listed; only the one of key `chosen` when
/// it is one of them.
pub fn list_cards(
    tracks: &[Track],
    playlists: &[Playlist],
    labels: &ListLabels,
    chosen: Option<&str>,
    collator: &dyn Collator,
) -> Vec<ListCard> {
    let known = chosen.is_none_or(|chosen| {
        chosen == ALL_SONGS_KEY || playlists.iter().any(|playlist| playlist_key(&playlist.path) == chosen)
    });
    let want = |key: &str| !known || chosen.is_none_or(|chosen| chosen == key);
    let mut cards = Vec::new();
    if want(ALL_SONGS_KEY) {
        let all = songs_by_title(tracks, &labels.locale, collator);
        let found: Vec<Option<&Track>> = all.iter().map(Some).collect();
        cards.push(card(
            ALL_SONGS_KEY.into(),
            labels.all_songs.clone(),
            ListKind::All,
            &found,
            &[],
            None,
        ));
    }
    // A later track of one path wins, as a `Map` built in order keeps the last.
    let by_path: HashMap<&str, &Track> = tracks
        .iter()
        .map(|track| (track.relative_path.as_str(), track))
        .collect();
    for playlist in sorted_playlists(playlists, &labels.locale, collator) {
        let key = playlist_key(&playlist.path);
        if !want(&key) {
            continue;
        }
        let liked = is_liked_path(&playlist.path);
        let found: Vec<Option<&Track>> = playlist
            .entries
            .iter()
            .map(|entry| entry.path.as_deref().and_then(|path| by_path.get(path).copied()))
            .collect();
        let titles: Vec<String> = playlist
            .entries
            .iter()
            .map(|entry| match entry.title.as_deref().filter(|title| !title.is_empty()) {
                Some(title) => title.into(),
                None => entry
                    .raw
                    .rsplit(['\\', '/'])
                    .next()
                    .filter(|name| !name.is_empty())
                    .unwrap_or(&entry.raw)
                    .into(),
            })
            .collect();
        let (name, kind) = if liked {
            (labels.liked.clone(), ListKind::Liked)
        } else {
            (playlist.name.clone(), ListKind::Playlist)
        };
        cards.push(card(key, name, kind, &found, &titles, Some(playlist.path.clone())));
    }
    cards
}
