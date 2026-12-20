//! The library's views other than Files, as the same flat rows the tree draws: groups (artists,
//! albums, lists) that open into their tracks. From `src/helpers/views.ts`.

use super::albums::year_order;
use super::formats::codec_label;
use super::lists::{ALL_SONGS_KEY, AutoLabels, auto_lists, playlist_key, songs_by_title, sorted_playlists};
use super::metadata::is_compilation;
use super::playlists::is_liked_path;
use super::tracks::{by_difference, order_detail_playlist};
use super::types::{LibraryView, Playlist, Track, TreeRow, TreeRowKind};
use crate::text::Collator;
use serde::{Deserialize, Serialize};
use std::borrow::Borrow;
use std::collections::{HashMap, HashSet};

/// The words and the order a view needs.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ViewLabels {
    /// An artist not known.
    pub unknown_artist: String,
    /// An album not known.
    pub unknown_album: String,
    /// A compilation's artist.
    pub various_artists: String,
    /// A playlist's entry not found.
    pub missing: String,
    /// The liked songs' list's name.
    pub liked: String,
    /// "All songs".
    pub all_songs: String,
    /// The language.
    pub locale: String,
    /// The automatic lists' "By tempo" (domain/lists.rs).
    pub by_tempo: String,
    /// "By key".
    pub by_key: String,
    /// "Not classified yet".
    pub unclassified: String,
}

impl ViewLabels {
    /// The automatic lists' names.
    pub fn auto(&self) -> AutoLabels {
        AutoLabels {
            by_tempo: self.by_tempo.clone(),
            by_key: self.by_key.clone(),
            unclassified: self.unclassified.clone(),
        }
    }
}

/// The groups open: these keys, or every one.
#[derive(Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(untagged)]
pub enum Expanded {
    /// These keys.
    Keys(Vec<String>),
    /// `"all"`.
    Every(String),
}

impl Expanded {
    fn has(&self, key: &str) -> bool {
        match self {
            Expanded::Keys(keys) => keys.iter().any(|one| one == key),
            Expanded::Every(word) => word == "all",
        }
    }
}

/// A group of a view: its tracks are the root's, referred to, never copied (a view of 20,000
/// tracks is laid out again while they are read).
#[derive(Clone)]
struct Group<'a> {
    key: String,
    label: String,
    meta: String,
    tracks: Vec<&'a Track>,
    known: bool,
}

fn is_disc_folder(folder: &str) -> bool {
    let lower = folder.to_lowercase();
    let Some(rest) = lower.strip_prefix("disc").or_else(|| lower.strip_prefix("cd")) else {
        return false;
    };
    let rest = rest.strip_prefix([' ', '_', '-']).unwrap_or(rest);
    !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit())
}

fn is_ipod_song(path: &str) -> bool {
    let lower = path.to_lowercase();
    let Some(rest) = lower.strip_prefix("ipod_control/music/f") else {
        return false;
    };
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    digits > 0 && rest[digits..].starts_with('/')
}

/// The folder an album is in: a track's folder, its parent when that is a "Disc N" or "CD N" one;
/// none for an iPod's song.
pub fn album_folder(track: &Track) -> String {
    if is_ipod_song(&track.relative_path) {
        return String::new();
    }
    let mut folders: Vec<&str> = track.relative_path.split('/').collect();
    folders.pop();
    if folders.last().is_some_and(|last| is_disc_folder(last)) {
        folders.pop();
    }
    folders.join("/")
}

/// The key of a track's artist's group.
pub fn artist_key(track: &Track) -> String {
    format!("@artist:{}", track.metadata.artist.trim().to_lowercase())
}

/// An artist's name as their picture is kept by: without case or spaces round it.
pub fn artist_name(name: &str) -> String {
    name.trim().to_lowercase()
}

/// The artist an artist's group key names; none for another key.
pub fn artist_of_key(key: &str) -> Option<&str> {
    key.strip_prefix("@artist:")
}

/// An artist's name with a leading "The" moved to its end after a comma, as written ("The Beatles"
/// → "Beatles, The"); any other name, "The" alone or "Theatre of Tragedy", as it is.
pub fn article_last(name: &str) -> String {
    match name.get(..4) {
        Some(the) if the.eq_ignore_ascii_case("the ") && !name[4..].trim().is_empty() => {
            format!("{}, {}", name[4..].trim(), &name[..3])
        }
        _ => name.into(),
    }
}

/// The key of a track's album's group: its album tag, without case, in its album's folder.
pub fn album_key(track: &Track) -> String {
    format!(
        "@album:{}::{}",
        album_folder(track),
        track.metadata.album.trim().to_lowercase()
    )
}

/// Each album folder's key (`album_key`) to its album's: the first folder's of those whose album
/// has the same title by the same artist (`album_artist_of`, the artist where there is no album
/// artist), so one album's songs kept in more than one folder (a guest's song under the guest's
/// name) are one album. An album untitled, or by no one known, stays its folder's.
pub fn album_keys<T: Borrow<Track>>(tracks: &[T]) -> HashMap<String, String> {
    let mut order: Vec<String> = Vec::new();
    let mut by_folder: HashMap<String, Vec<&Track>> = HashMap::new();
    for track in tracks {
        let track = track.borrow();
        let key = album_key(track);
        match by_folder.get_mut(&key) {
            Some(members) => members.push(track),
            None => {
                order.push(key.clone());
                by_folder.insert(key, vec![track]);
            }
        }
    }
    let mut first: HashMap<(String, String), String> = HashMap::new();
    order
        .into_iter()
        .map(|key| {
            let members = &by_folder[&key];
            let title = members[0].metadata.album.trim().to_lowercase();
            // A compilation's word only to tell it from an artist's name: no one reads it.
            let by = album_artist_of(members, "\u{0}compilation").to_lowercase();
            let album = if title.is_empty() || by.is_empty() {
                key.clone()
            } else {
                first.entry((by, title)).or_insert_with(|| key.clone()).clone()
            };
            (key, album)
        })
        .collect()
}

/// A track's album's key, by `album_keys` of its root's tracks.
pub fn album_key_in(keys: &HashMap<String, String>, track: &Track) -> String {
    let key = album_key(track);
    keys.get(&key).cloned().unwrap_or(key)
}

fn grouped<'a>(
    tracks: &[&'a Track],
    key_of: &dyn Fn(&Track) -> String,
    label_of: &dyn Fn(&Track) -> String,
    meta_of: &dyn Fn(&[&'a Track]) -> String,
    locale: &str,
    collator: &dyn Collator,
) -> Vec<Group<'a>> {
    let mut order: Vec<String> = Vec::new();
    let mut groups: HashMap<String, Vec<&'a Track>> = HashMap::new();
    for &track in tracks {
        let key = key_of(track);
        match groups.get_mut(&key) {
            Some(members) => members.push(track),
            None => {
                order.push(key.clone());
                groups.insert(key, vec![track]);
            }
        }
    }
    let mut out: Vec<Group> = order
        .into_iter()
        .map(|key| {
            let members = groups.remove(&key).unwrap_or_default();
            let label = label_of(members[0]);
            Group {
                known: !label.is_empty(),
                meta: meta_of(&members),
                tracks: order_detail_playlist(&members, collator),
                key,
                label,
            }
        })
        .collect();
    out.sort_by(|left, right| {
        right
            .known
            .cmp(&left.known)
            .then_with(|| collator.compare(&left.label, &right.label, locale))
    });
    out
}

/// An artist's group's name: with "The" last when `articles_last`.
fn artist_label(name: &str, articles_last: bool) -> String {
    if articles_last {
        article_last(name.trim())
    } else {
        name.trim().into()
    }
}

fn artist_count<T: Borrow<Track>>(tracks: &[T]) -> usize {
    tracks
        .iter()
        .map(|track| track.borrow().metadata.artist.trim().to_lowercase())
        .collect::<HashSet<_>>()
        .len()
}

fn is_compilation_album<T: Borrow<Track>>(tracks: &[T]) -> bool {
    tracks.iter().any(|track| is_compilation(&track.borrow().metadata))
        || (artist_count(tracks) > 1
            && !tracks
                .iter()
                .any(|track| !track.borrow().metadata.album_artist.trim().is_empty()))
}

/// Who an album is by: its album artist; "Various artists" for a compilation without one; else
/// its tracks' artist. Empty when unknown.
pub fn album_artist_of<T: Borrow<Track>>(tracks: &[T], various_artists: &str) -> String {
    if let Some(tagged) = tracks
        .iter()
        .map(|track| track.borrow().metadata.album_artist.trim())
        .find(|artist| !artist.is_empty())
    {
        return tagged.into();
    }
    if is_compilation_album(tracks) {
        various_artists.into()
    } else {
        tracks
            .first()
            .map(|track| track.borrow().metadata.artist.trim().to_string())
            .unwrap_or_default()
    }
}

fn albums_of<'a>(
    tracks: &[&'a Track],
    keys: &HashMap<String, String>,
    labels: &ViewLabels,
    collator: &dyn Collator,
) -> Vec<Group<'a>> {
    let meta = |members: &[&'a Track]| {
        let by = album_artist_of(members, &labels.various_artists);
        if by.is_empty() {
            labels.unknown_artist.clone()
        } else {
            by
        }
    };
    grouped(
        tracks,
        &|track| album_key_in(keys, track),
        &|track| track.metadata.album.trim().into(),
        &meta,
        &labels.locale,
        collator,
    )
    .into_iter()
    .map(|group| Group {
        label: if group.label.is_empty() {
            labels.unknown_album.clone()
        } else {
            group.label.clone()
        },
        ..group
    })
    .collect()
}

fn album_artists_of<'a>(
    tracks: &[&'a Track],
    keys: &HashMap<String, String>,
    labels: &ViewLabels,
    articles_last: bool,
    collator: &dyn Collator,
) -> Vec<Group<'a>> {
    let mut by_album: HashMap<String, Vec<&Track>> = HashMap::new();
    for &track in tracks {
        by_album.entry(album_key_in(keys, track)).or_default().push(track);
    }
    let artist_of_album: HashMap<String, String> = by_album
        .iter()
        .map(|(key, members)| (key.clone(), album_artist_of(members, &labels.various_artists)))
        .collect();
    let artist_of = |track: &Track| {
        artist_of_album
            .get(&album_key_in(keys, track))
            .cloned()
            .unwrap_or_default()
    };
    grouped(
        tracks,
        &|track| format!("@artist:{}", artist_of(track).to_lowercase()),
        &|track| artist_label(&artist_of(track), articles_last),
        &|_| String::new(),
        &labels.locale,
        collator,
    )
    .into_iter()
    .map(|group| Group {
        label: if group.label.is_empty() {
            labels.unknown_artist.clone()
        } else {
            group.label.clone()
        },
        ..group
    })
    .collect()
}

/// The cover an album's tracks show: the first one's that has one.
pub fn cover_of_tracks<T: Borrow<Track>>(tracks: &[T]) -> Option<String> {
    tracks
        .iter()
        .filter_map(|track| track.borrow().metadata.cover_data_url.as_ref())
        .find(|cover| !cover.is_empty())
        .cloned()
}

/// An album's year: its first track's that has one, as four digits when the tag is a date.
pub fn year_of_tracks<T: Borrow<Track>>(tracks: &[T]) -> String {
    let year = tracks
        .iter()
        .map(|track| track.borrow().metadata.year.trim())
        .find(|year| !year.is_empty())
        .unwrap_or_default();
    if year.len() >= 4 && year.as_bytes()[..4].iter().all(u8::is_ascii_digit) {
        year[..4].into()
    } else {
        year.into()
    }
}

fn some(text: String) -> Option<String> {
    (!text.is_empty()).then_some(text)
}

fn by_whom(track: &Track) -> String {
    [track.metadata.artist.trim(), track.metadata.album.trim()]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" - ")
}

fn title_of(track: &Track) -> String {
    if track.metadata.title.is_empty() {
        track.name.clone()
    } else {
        track.metadata.title.clone()
    }
}

/// A list made for the moment, in Playlists' view as an automatic list is drawn ("More like this",
/// RECORD/2026-12-15.song-classification.WIP.md, 2b): its group, and its songs when it is open in
/// `expanded`, each row keyed by the list too.
pub fn list_rows(key: &str, label: &str, tracks: &[&Track], expanded: &Expanded) -> Vec<TreeRow> {
    let view = LibraryView::Playlists;
    let open = expanded.has(key);
    let mut rows = vec![TreeRow {
        key: key.into(),
        kind: Some(TreeRowKind::Album),
        album: key.into(),
        label: label.into(),
        meta: Some(tracks.len().to_string()),
        expanded: Some(open),
        parent_key: None,
        depth: 0,
        track_ids: Some(tracks.iter().map(|track| track.id.clone()).collect()),
        in_view: Some(view),
        all_songs: Some(true),
        ..TreeRow::default()
    }];
    if !open {
        return rows;
    }
    for track in tracks {
        let sub = by_whom(track);
        rows.push(TreeRow {
            key: format!("{key}#{}", track.id),
            kind: Some(TreeRowKind::Track),
            album: String::new(),
            label: title_of(track),
            track_id: Some(track.id.clone()),
            track_number: Some(track.metadata.track_number.clone()),
            artist: Some(track.metadata.artist.clone()),
            relative_path: Some(track.relative_path.clone()),
            format: Some(codec_label(&track.relative_path, track.audio.as_ref())),
            pending: track.pending.filter(|pending| *pending),
            meta: Some(sub.clone()),
            parent_key: Some(key.into()),
            depth: 1,
            in_view: Some(view),
            framed: Some(true),
            cover: track.metadata.cover_data_url.clone().filter(|cover| !cover.is_empty()),
            sub: some(sub),
            ..TreeRow::default()
        });
    }
    rows
}

/// The rows of `view` (not Files) for a root's `tracks`: a group's tracks only when its key is in
/// `expanded` (or `"all"`); an artist's group named with "The" last when `articles_last`.
#[allow(clippy::too_many_arguments)]
pub fn build_view_rows(
    view: LibraryView,
    tracks: &[Track],
    expanded: &Expanded,
    labels: &ViewLabels,
    playlists: &[Playlist],
    artist_pictures: &HashMap<String, String>,
    articles_last: bool,
    collator: &dyn Collator,
) -> Vec<TreeRow> {
    let mut rows: Vec<TreeRow> = Vec::new();
    let refs: Vec<&Track> = tracks.iter().collect();
    let album_extras = |group: &Group, by: bool| TreeRow {
        framed: Some(true),
        cover: cover_of_tracks(&group.tracks),
        sub: some(if by {
            group.meta.clone()
        } else {
            year_of_tracks(&group.tracks)
        }),
        ..TreeRow::default()
    };
    let artist_extras = |group: &Group| TreeRow {
        framed: Some(true),
        round: Some(true),
        cover: artist_of_key(&group.key)
            .and_then(|name| artist_pictures.get(name).cloned())
            .or_else(|| cover_of_tracks(&group.tracks)),
        ..TreeRow::default()
    };
    let group_row =
        |rows: &mut Vec<TreeRow>, group: &Group, parent_key: Option<&str>, depth: u32, extras: TreeRow| -> bool {
            let open = expanded.has(&group.key);
            rows.push(TreeRow {
                key: group.key.clone(),
                kind: Some(TreeRowKind::Album),
                album: group.key.clone(),
                label: group.label.clone(),
                meta: Some(group.meta.clone()),
                expanded: Some(open),
                parent_key: parent_key.map(String::from),
                depth,
                track_ids: Some(group.tracks.iter().map(|track| track.id.clone()).collect()),
                in_view: Some(view),
                ..extras
            });
            open
        };
    let track_row =
        |rows: &mut Vec<TreeRow>, track: &Track, parent_key: &str, depth: u32, meta: String, extras: TreeRow| {
            rows.push(TreeRow {
                key: format!("track:{}", track.id),
                kind: Some(TreeRowKind::Track),
                album: String::new(),
                label: title_of(track),
                track_id: Some(track.id.clone()),
                track_number: Some(track.metadata.track_number.clone()),
                artist: Some(track.metadata.artist.clone()),
                relative_path: Some(track.relative_path.clone()),
                format: Some(codec_label(&track.relative_path, track.audio.as_ref())),
                pending: track.pending.filter(|pending| *pending),
                meta: Some(meta),
                parent_key: Some(parent_key.into()),
                depth,
                in_view: Some(view),
                ..extras
            });
        };
    match view {
        LibraryView::AlbumsByArtist => {
            let keys = album_keys(&refs);
            for found in album_artists_of(&refs, &keys, labels, articles_last, collator) {
                let mut albums = albums_of(&found.tracks, &keys, labels, collator);
                albums.sort_by(|left, right| {
                    by_difference(
                        year_order(Some(&year_of_tracks(&left.tracks))),
                        year_order(Some(&year_of_tracks(&right.tracks))),
                    )
                    .then_with(|| right.known.cmp(&left.known))
                    .then_with(|| collator.compare(&left.label, &right.label, &labels.locale))
                });
                let artist = Group {
                    tracks: albums.iter().flat_map(|album| album.tracks.iter().copied()).collect(),
                    ..found
                };
                if !group_row(&mut rows, &artist, None, 0, artist_extras(&artist)) {
                    continue;
                }
                for album in &albums {
                    let sub = Group {
                        key: format!("@aba:{}::{}", &artist.key[8..], &album.key[7..]),
                        meta: String::new(),
                        ..album.clone()
                    };
                    if group_row(&mut rows, &sub, Some(&artist.key), 1, album_extras(&sub, false)) {
                        for track in &album.tracks {
                            track_row(
                                &mut rows,
                                track,
                                &sub.key,
                                2,
                                track.metadata.artist.clone(),
                                TreeRow::default(),
                            );
                        }
                    }
                }
            }
        }
        LibraryView::Albums | LibraryView::Compilations => {
            let keys = album_keys(&refs);
            for album in albums_of(&refs, &keys, labels, collator) {
                if view == LibraryView::Compilations && !is_compilation_album(&album.tracks) {
                    continue;
                }
                if group_row(&mut rows, &album, None, 0, album_extras(&album, true)) {
                    for track in &album.tracks {
                        track_row(
                            &mut rows,
                            track,
                            &album.key,
                            1,
                            track.metadata.artist.clone(),
                            TreeRow::default(),
                        );
                    }
                }
            }
        }
        LibraryView::Playlists => {
            let by_path: HashMap<&str, &Track> = tracks
                .iter()
                .map(|track| (track.relative_path.as_str(), track))
                .collect();
            let all = songs_by_title(tracks, &labels.locale, collator);
            let group = Group {
                key: ALL_SONGS_KEY.into(),
                label: labels.all_songs.clone(),
                meta: all.len().to_string(),
                tracks: all.iter().collect(),
                known: true,
            };
            let all_open = group_row(
                &mut rows,
                &group,
                None,
                0,
                TreeRow {
                    all_songs: Some(true),
                    ..TreeRow::default()
                },
            );
            if all_open {
                for track in &all {
                    let sub = by_whom(track);
                    let extras = TreeRow {
                        framed: Some(true),
                        cover: track.metadata.cover_data_url.clone().filter(|cover| !cover.is_empty()),
                        sub: some(sub.clone()),
                        ..TreeRow::default()
                    };
                    track_row(&mut rows, track, ALL_SONGS_KEY, 1, sub, extras);
                }
            }
            // The automatic lists, drawn as "All songs" is; a song's row keyed by its list too, as
            // it may be in several open at once.
            for list in auto_lists(tracks, &labels.auto()) {
                let group = Group {
                    key: list.key.clone(),
                    label: list.name.clone(),
                    meta: list.tracks.len().to_string(),
                    tracks: list.tracks.clone(),
                    known: true,
                };
                let extras = TreeRow {
                    all_songs: Some(true),
                    ..TreeRow::default()
                };
                if !group_row(&mut rows, &group, None, 0, extras) {
                    continue;
                }
                for track in &list.tracks {
                    let sub = by_whom(track);
                    let extras = TreeRow {
                        framed: Some(true),
                        cover: track.metadata.cover_data_url.clone().filter(|cover| !cover.is_empty()),
                        sub: some(sub.clone()),
                        ..TreeRow::default()
                    };
                    track_row(&mut rows, track, &list.key, 1, sub, extras);
                    if let Some(row) = rows.last_mut() {
                        row.key = format!("{}#{}", list.key, track.id);
                    }
                }
            }
            for playlist in sorted_playlists(playlists, &labels.locale, collator) {
                let liked = is_liked_path(&playlist.path);
                let key = playlist_key(&playlist.path);
                let found: Vec<Option<&Track>> = playlist
                    .entries
                    .iter()
                    .map(|entry| entry.path.as_deref().and_then(|path| by_path.get(path).copied()))
                    .collect();
                let open = expanded.has(&key);
                rows.push(TreeRow {
                    key: key.clone(),
                    kind: Some(TreeRowKind::Album),
                    album: key.clone(),
                    label: if liked {
                        labels.liked.clone()
                    } else {
                        playlist.name.clone()
                    },
                    meta: Some(playlist.entries.len().to_string()),
                    liked: liked.then_some(true),
                    expanded: Some(open),
                    parent_key: None,
                    depth: 0,
                    track_ids: Some(found.iter().flatten().map(|track| track.id.clone()).collect()),
                    in_view: Some(view),
                    playlist: Some(playlist.path.clone()),
                    ..TreeRow::default()
                });
                if !open {
                    continue;
                }
                for (index, (entry, track)) in playlist.entries.iter().zip(&found).enumerate() {
                    let base = TreeRow {
                        key: format!("@pl:{}#{index}", playlist.path),
                        kind: Some(TreeRowKind::Track),
                        album: String::new(),
                        parent_key: Some(key.clone()),
                        depth: 1,
                        in_view: Some(view),
                        playlist: Some(playlist.path.clone()),
                        playlist_index: Some(index as u32),
                        ..TreeRow::default()
                    };
                    rows.push(match track {
                        Some(track) => TreeRow {
                            label: title_of(track),
                            track_id: Some(track.id.clone()),
                            track_number: Some(track.metadata.track_number.clone()),
                            artist: Some(track.metadata.artist.clone()),
                            relative_path: Some(track.relative_path.clone()),
                            format: Some(codec_label(&track.relative_path, track.audio.as_ref())),
                            meta: Some(track.metadata.artist.clone()),
                            sub: some(track.metadata.artist.clone()),
                            ..base
                        },
                        None => TreeRow {
                            label: match entry.title.as_deref().filter(|title| !title.is_empty()) {
                                Some(title) => title.into(),
                                None => entry
                                    .raw
                                    .rsplit(['\\', '/'])
                                    .next()
                                    .filter(|name| !name.is_empty())
                                    .unwrap_or(&entry.raw)
                                    .into(),
                            },
                            meta: Some(labels.missing.clone()),
                            missing: Some(true),
                            ..base
                        },
                    });
                }
            }
        }
        LibraryView::Files => {}
    }
    rows
}

/// Where a track is in a list of rows drawn all open: its row's key, and the keys that open the
/// rows above it, from the outermost.
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
pub struct TrackPlace {
    /// Its row's key.
    pub key: String,
    /// What opens the rows above it.
    pub open: Vec<String>,
}

/// Where a track is in rows drawn all open; none when the list has no row of it.
pub fn track_place(rows: &[TreeRow], track_id: &str) -> Option<TrackPlace> {
    let key = format!("track:{track_id}");
    let by_key: HashMap<&str, &TreeRow> = rows.iter().map(|row| (row.key.as_str(), row)).collect();
    let row = by_key.get(key.as_str())?;
    let mut open = Vec::new();
    let mut parent = row.parent_key.as_deref().and_then(|parent| by_key.get(parent));
    while let Some(above) = parent {
        open.insert(0, above.album.clone());
        parent = above.parent_key.as_deref().and_then(|parent| by_key.get(parent));
    }
    Some(TrackPlace { key, open })
}
