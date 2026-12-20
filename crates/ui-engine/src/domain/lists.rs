//! A root's lists as the Lists view and Details show them: "All songs", the automatic lists, the
//! liked songs, then the playlists by name. From `src/helpers/lists.ts`.
//!
//! The automatic lists (RECORD/2026-12-15.song-classification.WIP.md, 1e) are made from the songs'
//! classification, never written: by tempo (slowest first), by key (the Camelot wheel's order, then
//! tempo), the five tempo bands, and the songs not classified yet. None while no song of the root
//! is classified; an empty one is not listed.

use super::filters::{bpm_of, camelot_of_track};
use super::playlists::is_liked_path;
use super::suggest::BANDS;
use super::types::{Playlist, Track};
use crate::text::Collator;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// The key of "All songs".
pub const ALL_SONGS_KEY: &str = "@all-songs";

/// The automatic lists' keys begin so.
pub const AUTO_KEY: &str = "@auto:";

/// The smart lists' keys begin so, their names after.
pub const SMART_KEY: &str = "@smart:";

/// A smart list (RECORD/2026-12-15.song-classification.WIP.md, 2d): a search kept by name, its
/// songs the ones it finds in the root shown, worked out when shown. Kept with the preferences.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SmartList {
    /// Its name.
    pub name: String,
    /// The search, as typed (`bpm:120-128 style:house`).
    pub query: String,
}

/// A smart list's key.
pub fn smart_key(name: &str) -> String {
    format!("{SMART_KEY}{name}")
}

/// A smart list's songs in `tracks`, in their order: the ones its filters let through (the energy's
/// thirds those of `tracks`) that have every word of it.
pub fn smart_songs<'t>(tracks: &'t [Track], query: &str) -> Vec<&'t Track> {
    let parsed = super::filters::parse_query(query);
    let filters = super::filters::rank_energy(parsed.filters, tracks);
    let words = super::search::query_words(&parsed.words);
    tracks
        .iter()
        .filter(|track| super::filters::passes(track, &filters))
        .filter(|track| words.is_empty() || super::search::search_rank(*track, &words) > 0)
        .collect()
}

/// The card of a smart list.
pub fn smart_card(list: &SmartList, tracks: &[&Track]) -> ListCard {
    let found: Vec<Option<&Track>> = tracks.iter().map(|track| Some(*track)).collect();
    card(
        smart_key(&list.name),
        list.name.clone(),
        ListKind::Smart,
        &found,
        &[],
        None,
    )
}

/// The automatic lists' names, in the interface's language.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AutoLabels {
    /// "By tempo".
    pub by_tempo: String,
    /// "By key".
    pub by_key: String,
    /// "Not classified yet".
    pub unclassified: String,
}

/// An automatic list: its key, its name, its songs in its order.
pub struct AutoList<'a> {
    /// `@auto:…`.
    pub key: String,
    /// Its name.
    pub name: String,
    /// Its songs.
    pub tracks: Vec<&'a Track>,
}

/// A root's automatic lists, those with songs; none while none of its songs is classified.
pub fn auto_lists<'a>(tracks: &'a [Track], labels: &AutoLabels) -> Vec<AutoList<'a>> {
    if !tracks.iter().any(|track| track.classification.is_some()) {
        return Vec::new();
    }
    let path = |track: &Track| track.relative_path.clone();
    let mut timed: Vec<(&Track, f64)> = tracks
        .iter()
        .filter_map(|track| bpm_of(track).map(|bpm| (track, bpm)))
        .collect();
    timed.sort_by(|a, b| a.1.total_cmp(&b.1).then_with(|| path(a.0).cmp(&path(b.0))));
    let mut keyed: Vec<(&Track, u32, String, f64)> = tracks
        .iter()
        .filter_map(|track| {
            let camelot = camelot_of_track(track)?;
            let (number, letter) = camelot.split_at(camelot.len() - 1);
            Some((
                track,
                number.parse().ok()?,
                letter.to_string(),
                bpm_of(track).unwrap_or(0.0),
            ))
        })
        .collect();
    keyed.sort_by(|a, b| {
        (a.1, &a.2)
            .cmp(&(b.1, &b.2))
            .then_with(|| a.3.total_cmp(&b.3))
            .then_with(|| path(a.0).cmp(&path(b.0)))
    });
    let mut lists = vec![
        AutoList {
            key: format!("{AUTO_KEY}tempo"),
            name: labels.by_tempo.clone(),
            tracks: timed.iter().map(|(track, _)| *track).collect(),
        },
        AutoList {
            key: format!("{AUTO_KEY}key"),
            name: labels.by_key.clone(),
            tracks: keyed.iter().map(|(track, ..)| *track).collect(),
        },
    ];
    // Each band from its lower end, to its upper end left out: a song in one band alone.
    for (text, label, from, to) in BANDS {
        lists.push(AutoList {
            key: format!("{AUTO_KEY}bpm:{text}"),
            name: format!("{label} BPM"),
            tracks: timed
                .iter()
                .filter(|(_, bpm)| *bpm >= from && *bpm < to)
                .map(|(track, _)| *track)
                .collect(),
        });
    }
    lists.push(AutoList {
        key: format!("{AUTO_KEY}unclassified"),
        name: labels.unclassified.clone(),
        tracks: tracks.iter().filter(|track| track.classification.is_none()).collect(),
    });
    lists.retain(|list| !list.tracks.is_empty());
    lists
}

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
    /// A smart list: a search kept (2d).
    Smart,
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
    /// The automatic lists' names.
    #[serde(skip)]
    pub auto: AutoLabels,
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

/// The card of a list made for the moment ("More like this", 2b): as an automatic list's.
pub fn moment_card(key: &str, name: &str, tracks: &[&Track]) -> ListCard {
    let found: Vec<Option<&Track>> = tracks.iter().map(|track| Some(*track)).collect();
    card(key.into(), name.into(), ListKind::All, &found, &[], None)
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
    let autos = auto_lists(tracks, &labels.auto);
    let known = chosen.is_none_or(|chosen| {
        chosen == ALL_SONGS_KEY
            || autos.iter().any(|list| list.key == chosen)
            || playlists.iter().any(|playlist| playlist_key(&playlist.path) == chosen)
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
    // The automatic lists, as "All songs" is: theirs, never written.
    for list in &autos {
        if want(&list.key) {
            let found: Vec<Option<&Track>> = list.tracks.iter().map(|track| Some(*track)).collect();
            cards.push(card(
                list.key.clone(),
                list.name.clone(),
                ListKind::All,
                &found,
                &[],
                None,
            ));
        }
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
