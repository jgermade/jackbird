//! Adding a song to, and taking one out of, an `iTunesDB` that has no SQLite library beside it and
//! no checksum: the iPod video 5G's, as Music writes it for the owner's classic (version 0x75; C3 of
//! `RECORD/2026-11-14.ipod-sync.WIP.md`). In memory, on its tree; the caller writes it.
//!
//! The same records as the nano's ([`crate::add`]), read from the classic: its songs' `mhit`s are
//! laid out as the nano's (every one of its 1756 rebuilt from its own fields is Apple's), its
//! albums' `mhia`s and playlist items' `mhip`s too. What differs:
//!
//! - no artist list (section 8): a song's artist ID (`0x1E0`) is the one Music gave its artist's
//!   other songs, or the next of those;
//! - the playlists twice, in section 2 and in section 3, byte for byte: a song goes into both;
//! - no library: albums are found by their name and artist in the `mhia`s, the kind's name in the
//!   songs of the same file type, the playlists by their name `mhod`; every pid is drawn so that no
//!   record has it yet.

use crate::add::{
    AddError, SECTION_ALBUMS, SECTION_HIDDEN_PLAYLISTS, SECTION_PLAYLISTS, SECTION_TRACKS, highest_id, i64_at, kind_of,
    list, list_mut, mhia, mhip, put, strings_of, u32_at,
};
use crate::chunk::Chunk;
use crate::remove::{RemoveError, Removed};
use crate::song::{Song, Stamp};

/// The playlists' section of the iPods before podcasts (`mhsd` type 2), which the 5G's firmware
/// reads; type 3 holds the same playlists.
pub const SECTION_OLD_PLAYLISTS: u32 = 2;

/// The sections a song's playlist items go in: both copies of the playlists, those the database has.
const PLAYLIST_SECTIONS: [u32; 2] = [SECTION_OLD_PLAYLISTS, SECTION_PLAYLISTS];

/// Whether `tree` is a database jackbird writes as the 5G's: an `iTunesDB` with its playlists in
/// section 2 and no artist list.
pub fn is_plain_database(tree: &Chunk) -> bool {
    let has = |kind: u32| {
        tree.children()
            .iter()
            .any(|s| s.name() == *b"mhsd" && kind_of(s) == kind)
    };
    has(SECTION_TRACKS) && has(SECTION_OLD_PLAYLISTS) && !has(crate::add::SECTION_ARTISTS)
}

/// Every song of a database (its `mhit`s, read by [`Song::from_mhit`]), the nano's or the 5G's.
pub fn songs(tree: &Chunk) -> Vec<Song> {
    list(tree, SECTION_TRACKS).iter().map(Song::from_mhit).collect()
}

/// Every pid the database uses: its songs', albums' and playlists'.
fn pids(tree: &Chunk) -> std::collections::HashSet<i64> {
    let mut out = std::collections::HashSet::new();
    for chunk in list(tree, SECTION_TRACKS) {
        out.insert(i64_at(&chunk.header, 0x70));
    }
    for chunk in list(tree, SECTION_ALBUMS) {
        out.insert(i64_at(&chunk.header, 0x14));
    }
    for section in PLAYLIST_SECTIONS {
        for chunk in list(tree, section) {
            out.insert(i64_at(&chunk.header, 0x1c));
        }
    }
    out
}

/// The text of a record's string `mhod` of `kind`.
fn string(chunk: &Chunk, kind: u32) -> Option<String> {
    strings_of(chunk).into_iter().find(|(k, _)| *k == kind).map(|(_, t)| t)
}

/// The name of a file type's kind in the database's language (`mhbd` `0x46`, `es` on the owner's
/// classic), when no song of that type names it yet: Spanish as the owner's nano names them
/// ("Archivo de audio MPEG", "Archivo de audio AAC"), else English.
fn kind_in_language(tree: &Chunk, file_type: crate::song::FileType) -> String {
    let spanish = tree.header.get(0x46..0x48) == Some(b"es");
    match (spanish, file_type) {
        (true, crate::song::FileType::Mp3) => "Archivo de audio MPEG".into(),
        (true, crate::song::FileType::Aac) => "Archivo de audio AAC".into(),
        (false, other) => other.kind().into(),
    }
}

/// Whether a playlist (`mhyp`) is a smart one: it has rules (`mhod` 50 or 51).
fn is_smart(playlist: &Chunk) -> bool {
    playlist
        .children()
        .iter()
        .any(|c| c.name() == *b"mhod" && matches!(kind_of(c), 50 | 51))
}

/// Adds `song` to the database: its `mhit`, its album's `mhia` when it is new, and its items in
/// the master playlist (and `playlist` when named) of both playlist sections. Its tags, audio, file
/// and `modified` are the caller's; its pid, IDs, kind's name, album and `added` (`now`) are set
/// here and given back. `random` draws the 64-bit IDs.
pub fn add(
    tree: &mut Chunk,
    song: Song,
    playlist: Option<&str>,
    now: Stamp,
    random: &mut dyn FnMut() -> u64,
) -> Result<Song, AddError> {
    let mut song = song;
    let mut next_id = highest_id(tree) + 1;
    let mut take_id = |n: u32| {
        let id = next_id;
        next_id += n;
        id
    };
    let mut used = pids(tree);
    let mut fresh_pid = || loop {
        let p = random() as i64;
        if p != 0 && used.insert(p) {
            break p;
        }
    };
    song.pid = fresh_pid();
    song.track_id = take_id(2); // and the ID after it, at 0x1F4
    song.added = now;

    // The playlists, by their pid (the same in both sections), checked before anything changes.
    let playlists = list(tree, SECTION_OLD_PLAYLISTS);
    let master = playlists
        .iter()
        .find(|p| p.header.get(0x14) == Some(&1))
        .ok_or(AddError::Missing("master playlist"))?;
    let mut targets = vec![i64_at(&master.header, 0x1c)];
    if let Some(name) = playlist {
        let found = playlists
            .iter()
            .find(|p| p.header.get(0x14) != Some(&1) && string(p, 1).as_deref() == Some(name))
            .ok_or_else(|| AddError::NoPlaylist(name.to_string()))?;
        if is_smart(found) {
            return Err(AddError::SmartPlaylist(name.to_string()));
        }
        targets.push(i64_at(&found.header, 0x1c));
    }

    // Its kind's name: the one the database's songs of its type have.
    let tracks = list(tree, SECTION_TRACKS);
    song.kind = tracks
        .iter()
        .filter(|t| u32_at(&t.header, 0x18) == song.file_type.code())
        .find_map(|t| string(t, 6))
        .unwrap_or_else(|| kind_in_language(tree, song.file_type));

    // Its artist's ID, as Music gave it to the artist's other songs; else the next of those.
    let shown_artist = song.album_artist.clone().or(song.artist.clone());
    let artist_of = |t: &Chunk| string(t, 22).or_else(|| string(t, 4));
    song.artist_id = tracks
        .iter()
        .find(|t| shown_artist.is_some() && artist_of(t) == shown_artist)
        .map(|t| u32_at(&t.header, 0x1e0))
        .unwrap_or_else(|| {
            tracks
                .iter()
                .map(|t| u32_at(&t.header, 0x1e0))
                .max()
                .map_or(0, |m| m + 1)
        });

    // Its album: one with its name and artist, or a new one.
    let album = list(tree, SECTION_ALBUMS)
        .iter()
        .find(|a| string(a, 200) == song.album && string(a, 201) == song.album.as_ref().and(shown_artist.clone()));
    let (album_id, album_pid, new_album) = match album {
        Some(a) => (u32_at(&a.header, 0x10), i64_at(&a.header, 0x14), false),
        None => (take_id(1), fresh_pid(), true),
    };
    song.album_id = album_id;
    song.album_pid = Some(album_pid);
    song.artist_pid = None;

    let item_ids: Vec<u32> = targets.iter().map(|_| take_id(1)).collect();
    let extra_ids: Vec<u64> = (0..=targets.len()).map(|_| random()).collect();

    list_mut(tree, SECTION_TRACKS, "track list")?.push(song.mhit());
    if new_album && let Ok(albums) = list_mut(tree, SECTION_ALBUMS, "album list") {
        albums.push(mhia(album_id, album_pid, &song, extra_ids[targets.len()]));
    }
    for section in PLAYLIST_SECTIONS {
        let Ok(lists) = list_mut(tree, section, "playlist list") else {
            continue;
        };
        for (i, pid) in targets.iter().enumerate() {
            let Some(mhyp) = lists.iter_mut().find(|p| i64_at(&p.header, 0x1c) == *pid) else {
                return Err(AddError::Missing("a playlist in both playlist sections"));
            };
            let count = u32_at(&mhyp.header, 0x10) + 1;
            put(&mut mhyp.header, 0x10, &count.to_le_bytes());
            mhyp.children_mut()
                .ok_or(AddError::Missing("playlist items"))?
                .push(mhip(item_ids[i], &song, now, extra_ids[i]));
        }
    }
    Ok(song)
}

/// Takes the song `pid` out of the database: its `mhit`, every playlist item that points to it in
/// every playlist section, and its album's `mhia` when no other song is on it.
pub fn remove(tree: &mut Chunk, pid: i64) -> Result<Removed, RemoveError> {
    let missing = |e: AddError| RemoveError::Missing(e.to_string());
    let tracks = list_mut(tree, SECTION_TRACKS, "track list").map_err(missing)?;
    let at = tracks
        .iter()
        .position(|t| i64_at(&t.header, 0x70) == pid)
        .ok_or(RemoveError::NoSong(pid))?;
    let gone = tracks.remove(at);
    let track_id = u32_at(&gone.header, 0x10);
    let album_id = u32_at(&gone.header, 0x120);
    let album_in_use = tracks.iter().any(|t| u32_at(&t.header, 0x120) == album_id);
    for section in [SECTION_OLD_PLAYLISTS, SECTION_PLAYLISTS, SECTION_HIDDEN_PLAYLISTS] {
        let Ok(playlists) = list_mut(tree, section, "playlist list") else {
            continue;
        };
        for playlist in playlists.iter_mut() {
            let Some(children) = playlist.children_mut() else {
                continue;
            };
            let before = children.len();
            children.retain(|c| {
                !(c.name() == *b"mhip" && (i64_at(&c.header, 0x2c) == pid || u32_at(&c.header, 0x18) == track_id))
            });
            let taken = (before - children.len()) as u32;
            if taken > 0 {
                let count = u32_at(&playlist.header, 0x10).saturating_sub(taken);
                put(&mut playlist.header, 0x10, &count.to_le_bytes());
            }
        }
    }
    if !album_in_use && let Ok(albums) = list_mut(tree, SECTION_ALBUMS, "album list") {
        albums.retain(|a| u32_at(&a.header, 0x10) != album_id);
    }
    let song = Song::from_mhit(&gone);
    Ok(Removed {
        path: (!song.path.is_empty()).then_some(song.path),
        title: song.title,
    })
}

#[cfg(test)]
mod tests;
