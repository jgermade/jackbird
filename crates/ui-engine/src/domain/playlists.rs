//! What jackbird does to a playlist's entries and files, apart from reading and writing M3U
//! (`m3u.rs`). From `src/helpers/playlists.ts`.

use super::rename::safe_name;
use super::types::{Playlist, PlaylistEntry, Track};
use std::collections::HashMap;

/// The folder at the root where a new playlist is written.
pub const PLAYLIST_FOLDER: &str = "Playlists";

fn ends_with_ignoring_case(text: &str, suffix: &str) -> bool {
    text.len() >= suffix.len()
        && text.is_char_boundary(text.len() - suffix.len())
        && text[text.len() - suffix.len()..].eq_ignore_ascii_case(suffix)
}

/// Whether a file is a playlist jackbird reads: `.m3u8` or `.m3u`.
pub fn is_playlist_file(path: &str) -> bool {
    ends_with_ignoring_case(path, ".m3u") || ends_with_ignoring_case(path, ".m3u8")
}

/// Windows-1252's characters for 0x80–0x9F (the rest are Latin-1's).
const CP1252: [u32; 32] = [
    0x20AC, 0x81, 0x201A, 0x0192, 0x201E, 0x2026, 0x2020, 0x2021, 0x02C6, 0x2030, 0x0160, 0x2039, 0x0152, 0x8D, 0x017D,
    0x8F, 0x90, 0x2018, 0x2019, 0x201C, 0x201D, 0x2022, 0x2013, 0x2014, 0x02DC, 0x2122, 0x0161, 0x203A, 0x0153, 0x9D,
    0x017E, 0x0178,
];

/// A playlist file's text: `.m3u8` is UTF-8; a `.m3u` is UTF-8 when it is valid UTF-8, else
/// Windows-1252.
pub fn decode_playlist(bytes: &[u8], path: &str) -> String {
    // `TextDecoder` drops a byte order mark.
    let without_bom = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    if ends_with_ignoring_case(path, ".m3u8") {
        return String::from_utf8_lossy(without_bom).into_owned();
    }
    match std::str::from_utf8(without_bom) {
        Ok(text) => text.to_string(),
        Err(_) => bytes
            .iter()
            .map(|&byte| match byte {
                0x80..=0x9F => char::from_u32(CP1252[usize::from(byte - 0x80)]).unwrap_or('\u{FFFD}'),
                _ => char::from(byte),
            })
            .collect(),
    }
}

/// Where a new playlist named `name` goes: `Playlists/<name>.m3u8`; none when nothing is left of it.
pub fn new_playlist_path(name: &str) -> Option<String> {
    let safe = safe_name(name);
    (!safe.is_empty()).then(|| format!("{PLAYLIST_FOLDER}/{safe}.m3u8"))
}

/// Where a playlist renamed `name` is written: beside where it was, as `.m3u8`; none with no name.
pub fn renamed_playlist_path(path: &str, name: &str) -> Option<String> {
    let safe = safe_name(name);
    if safe.is_empty() {
        return None;
    }
    let folder = path.rfind('/').map_or("", |slash| &path[..=slash]);
    Some(format!("{folder}{safe}.m3u8"))
}

/// Whether `path` is one of `taken`, compared without case.
pub fn path_taken(path: &str, taken: &[String]) -> bool {
    let key = path.to_lowercase();
    taken.iter().any(|one| one.to_lowercase() == key)
}

/// A track's entry: its path, and "Artist - Title" (or the title alone) for `#EXTINF`.
pub fn entry_for(track: &Track) -> PlaylistEntry {
    let title = track.metadata.title.trim();
    let artist = track.metadata.artist.trim();
    PlaylistEntry {
        path: Some(track.relative_path.clone()),
        raw: track.relative_path.clone(),
        title: (!title.is_empty()).then(|| {
            if artist.is_empty() {
                title.to_string()
            } else {
                format!("{artist} - {title}")
            }
        }),
        duration: None,
    }
}

/// `entries` with the one at `from` moved to `to`; as they were when either is out of range.
pub fn move_entry(entries: &[PlaylistEntry], from: i64, to: i64) -> Vec<PlaylistEntry> {
    let length = entries.len() as i64;
    let mut next = entries.to_vec();
    if from == to || from < 0 || to < 0 || from >= length || to >= length {
        return next;
    }
    let moved = next.remove(from as usize);
    next.insert(to as usize, moved);
    next
}

/// `entries` without the one at `index`.
pub fn without_entry(entries: &[PlaylistEntry], index: i64) -> Vec<PlaylistEntry> {
    entries
        .iter()
        .enumerate()
        .filter(|(at, _)| *at as i64 != index)
        .map(|(_, entry)| entry.clone())
        .collect()
}

/// `entries` following renamed files (old path to new); none when none of them was renamed.
pub fn renamed_entries(entries: &[PlaylistEntry], renames: &HashMap<String, String>) -> Option<Vec<PlaylistEntry>> {
    let mut changed = false;
    let next = entries
        .iter()
        .map(|entry| {
            match entry
                .path
                .as_ref()
                .and_then(|path| renames.get(path))
                .filter(|to| !to.is_empty())
            {
                Some(to) => {
                    changed = true;
                    PlaylistEntry {
                        path: Some(to.clone()),
                        raw: to.clone(),
                        ..entry.clone()
                    }
                }
                None => entry.clone(),
            }
        })
        .collect();
    changed.then_some(next)
}

/// `playlists` with `playlist` in place of the one at its path, or added.
pub fn with_playlist(playlists: &[Playlist], playlist: &Playlist) -> Vec<Playlist> {
    if playlists.iter().any(|one| one.path == playlist.path) {
        playlists
            .iter()
            .map(|one| {
                if one.path == playlist.path {
                    playlist.clone()
                } else {
                    one.clone()
                }
            })
            .collect()
    } else {
        playlists.iter().cloned().chain([playlist.clone()]).collect()
    }
}

/// The liked songs' list, at a fixed path at the folder's root.
pub const LIKED_PATH: &str = "Liked.m3u8";

/// Whether `path` is the liked songs' list (compared without case).
pub fn is_liked_path(path: &str) -> bool {
    path.to_lowercase() == LIKED_PATH.to_lowercase()
}

/// The liked songs' list among a folder's playlists; none while none is liked.
pub fn liked_of(playlists: &[Playlist]) -> Option<&Playlist> {
    playlists.iter().find(|playlist| is_liked_path(&playlist.path))
}

/// Whether a track (by its path in the folder) is in the liked songs' list.
pub fn is_liked(playlists: &[Playlist], relative_path: &str) -> bool {
    liked_of(playlists).is_some_and(|liked| {
        liked
            .entries
            .iter()
            .any(|entry| entry.path.as_deref() == Some(relative_path))
    })
}

/// The liked songs' list with a track liked (at its end) or no longer; made when there was none.
pub fn toggled_like(playlists: &[Playlist], track: &Track) -> Playlist {
    let liked = liked_of(playlists).cloned().unwrap_or_else(|| Playlist {
        path: LIKED_PATH.into(),
        name: LIKED_PATH.trim_end_matches(".m3u8").into(),
        entries: Vec::new(),
    });
    let here = |entry: &PlaylistEntry| entry.path.as_deref() == Some(track.relative_path.as_str());
    let entries = if liked.entries.iter().any(here) {
        liked.entries.iter().filter(|entry| !here(entry)).cloned().collect()
    } else {
        liked.entries.iter().cloned().chain([entry_for(track)]).collect()
    };
    Playlist { entries, ..liked }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entries_follow_renamed_files() {
        let entry = |path: &str| PlaylistEntry {
            path: Some(path.into()),
            raw: path.into(),
            title: None,
            duration: None,
        };
        let renames = HashMap::from([("a.mp3".to_string(), "b.mp3".to_string())]);
        assert_eq!(
            renamed_entries(&[entry("a.mp3"), entry("c.mp3")], &renames),
            Some(vec![entry("b.mp3"), entry("c.mp3")])
        );
        assert_eq!(renamed_entries(&[entry("c.mp3")], &renames), None);
    }
}
