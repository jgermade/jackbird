//! Duplicates in a root: exact copies, the same audio (`audioChecksum`, whatever their names, tags
//! or covers), and probable ones, the same artist and title (folded as the iPod's check folds them)
//! with audio that differs. Of exact copies one is kept, the one best placed and tagged; of
//! probable ones none is chosen, the best in quality is only pointed out. From
//! `src/helpers/duplicates.ts`.

use super::ipod::{folded, song_key};
use super::types::Track;
use crate::text::Collator;
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

/// A group of copies: their tracks' ids, and the title and artist to name it by.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DuplicateGroup {
    /// `audio:<checksum>` or `song:<key>`.
    pub key: String,
    /// Its first track's title (or file name).
    pub title: String,
    /// Its first track's artist.
    pub artist: String,
    /// Its tracks, in path order.
    pub track_ids: Vec<String>,
}

/// A root's duplicates.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
pub struct Duplicates {
    /// The same audio.
    pub exact: Vec<DuplicateGroup>,
    /// The same artist and title, the audio not the same.
    pub probable: Vec<DuplicateGroup>,
}

fn folder_of(path: &str) -> &str {
    &path[..path.rfind('/').map_or(0, |slash| slash + 1)]
}

fn is_lossless(path: &str) -> bool {
    let lower = path.to_lowercase();
    [".flac", ".wav", ".aif", ".aiff", ".alac", ".ape", ".wv"]
        .iter()
        .any(|extension| lower.ends_with(extension))
}

/// How full a track's tags are: title, artist, album, track, year, each that is there.
pub fn tags_filled(track: &Track) -> usize {
    let tags = &track.metadata;
    [&tags.title, &tags.artist, &tags.album, &tags.track_number, &tags.year]
        .iter()
        .filter(|value| !value.trim().is_empty())
        .count()
}

/// Which of an exact group to keep: the copy in its album's folder (where most tracks share its
/// album tag, so no album is left short), then the one with the fullest tags, then one with a
/// cover, then the shortest path (then the first by path, so it is always the same one).
pub fn kept_of<'a>(group: &[&'a Track], all: &[Track], collator: &dyn Collator) -> &'a Track {
    let album_mates = |track: &Track| -> usize {
        let folder = folder_of(&track.relative_path);
        let album = folded(&track.metadata.album);
        if album.is_empty() {
            return 0;
        }
        all.iter()
            .filter(|other| folder_of(&other.relative_path) == folder && folded(&other.metadata.album) == album)
            .count()
    };
    let mut sorted = group.to_vec();
    sorted.sort_by(|a, b| {
        album_mates(b)
            .cmp(&album_mates(a))
            .then_with(|| tags_filled(b).cmp(&tags_filled(a)))
            .then_with(|| {
                b.metadata
                    .cover_data_url
                    .is_some()
                    .cmp(&a.metadata.cover_data_url.is_some())
            })
            .then_with(|| {
                a.relative_path
                    .encode_utf16()
                    .count()
                    .cmp(&b.relative_path.encode_utf16().count())
            })
            .then_with(|| collator.compare(&a.relative_path, &b.relative_path, "en"))
    });
    sorted[0]
}

/// The best in quality of a probable group: lossless before lossy, then the highest bit rate (the
/// largest where it is not known).
pub fn best_of<'a>(group: &[&'a Track], collator: &dyn Collator) -> &'a Track {
    let bitrate = |track: &Track| track.audio.as_ref().map_or(0.0, |audio| audio.bitrate);
    let mut sorted = group.to_vec();
    sorted.sort_by(|a, b| {
        is_lossless(&b.relative_path)
            .cmp(&is_lossless(&a.relative_path))
            .then_with(|| bitrate(b).partial_cmp(&bitrate(a)).unwrap_or(Ordering::Equal))
            .then_with(|| b.size.partial_cmp(&a.size).unwrap_or(Ordering::Equal))
            .then_with(|| collator.compare(&a.relative_path, &b.relative_path, "en"))
    });
    sorted[0]
}

fn named(key: String, tracks: &[&Track]) -> DuplicateGroup {
    let first = tracks[0];
    DuplicateGroup {
        key,
        title: if first.metadata.title.is_empty() {
            first.name.clone()
        } else {
            first.metadata.title.clone()
        },
        artist: first.metadata.artist.clone(),
        track_ids: tracks.iter().map(|track| track.id.clone()).collect(),
    }
}

/// Tracks grouped by a key, the groups in the order their keys first came.
#[derive(Default)]
struct Grouped<'a> {
    keys: Vec<String>,
    groups: HashMap<String, Vec<&'a Track>>,
}

impl<'a> Grouped<'a> {
    fn add(&mut self, key: String, track: &'a Track) {
        if !self.groups.contains_key(&key) {
            self.keys.push(key.clone());
        }
        self.groups.entry(key).or_default().push(track);
    }

    fn iter(&self) -> impl Iterator<Item = (&String, &Vec<&'a Track>)> {
        self.keys.iter().map(|key| (key, &self.groups[key]))
    }
}

/// A root's duplicates, each group's tracks in path order, the groups by title.
pub fn find_duplicates(tracks: &[Track], collator: &dyn Collator) -> Duplicates {
    let mut by_path: Vec<&Track> = tracks.iter().collect();
    by_path.sort_by(|a, b| collator.compare(&a.relative_path, &b.relative_path, "en"));
    let mut by_audio = Grouped::default();
    let mut by_song = Grouped::default();
    for track in by_path {
        if let Some(checksum) = track.audio_checksum.as_deref().filter(|checksum| !checksum.is_empty()) {
            by_audio.add(checksum.into(), track);
        }
        // A song with no title is never a probable copy: there is nothing to tell it by.
        if !folded(&track.metadata.title).is_empty() {
            by_song.add(song_key(&track.metadata.title, &track.metadata.artist), track);
        }
    }
    let order = |a: &DuplicateGroup, b: &DuplicateGroup| {
        collator
            .compare(&a.title, &b.title, "en")
            .then_with(|| collator.compare(&a.artist, &b.artist, "en"))
    };
    let mut exact: Vec<DuplicateGroup> = by_audio
        .iter()
        .filter(|(_, group)| group.len() > 1)
        .map(|(key, group)| named(format!("audio:{key}"), group))
        .collect();
    // Probable: more than one audio among them (or one unknown beside another); exact copies alone
    // are not.
    let mut probable: Vec<DuplicateGroup> = by_song
        .iter()
        .filter(|(_, group)| {
            let audios: HashSet<String> = group
                .iter()
                .map(|track| match track.audio_checksum.as_deref() {
                    Some(checksum) if !checksum.is_empty() => checksum.to_string(),
                    _ => format!("?{}", track.id),
                })
                .collect();
            group.len() > 1 && audios.len() > 1
        })
        .map(|(key, group)| named(format!("song:{key}"), group))
        .collect();
    exact.sort_by(order);
    probable.sort_by(order);
    Duplicates { exact, probable }
}

/// The extra copies of exact groups: all but the one kept in each.
pub fn extra_copies(groups: &[DuplicateGroup], tracks: &[Track], collator: &dyn Collator) -> Vec<String> {
    let by_id: HashMap<&str, &Track> = tracks.iter().map(|track| (track.id.as_str(), track)).collect();
    groups
        .iter()
        .flat_map(|group| {
            let members: Vec<&Track> = group
                .track_ids
                .iter()
                .filter_map(|id| by_id.get(id.as_str()).copied())
                .collect();
            let kept = if members.is_empty() {
                None
            } else {
                Some(kept_of(&members, tracks, collator).id.clone())
            };
            group
                .track_ids
                .iter()
                .filter(move |id| Some(*id) != kept.as_ref())
                .cloned()
                .collect::<Vec<_>>()
        })
        .collect()
}
