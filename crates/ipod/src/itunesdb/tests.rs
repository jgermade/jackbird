//! Songs added to and taken out of a small iPod video 5G database built here, laid out as the
//! owner's classic's (sections 4, 1, 3, 2, 5; the playlists twice; no artist list).

use super::*;
use crate::add::tests::{chunk, counter, playlist, section, song};
use crate::add::{SECTION_ALBUMS, SECTION_HIDDEN_PLAYLISTS, SECTION_PLAYLISTS, SECTION_TRACKS};
use crate::chunk::Body;
use crate::song::{FileType, MP3_KIND, Stamp};

const NOW: Stamp = Stamp {
    unix: 1_764_000_000,
    offset: 3600,
};

fn playlists() -> Vec<Chunk> {
    let mut smart = playlist(99, false, "Smart");
    if let Body::Children(kids) = &mut smart.body {
        kids.push(chunk(b"mhod", 0x18, |h| h[0x0c] = 50, Body::Raw(vec![0; 8])));
    }
    vec![playlist(77, true, "iPod"), playlist(88, false, "Mine"), smart]
}

fn database() -> Chunk {
    chunk(
        b"mhbd",
        0xf4,
        |h| {
            h[0x10] = 0x75;
            h[0x14] = 5;
        },
        Body::Children(vec![
            section(SECTION_ALBUMS, b"mhla", vec![]),
            section(SECTION_TRACKS, b"mhlt", vec![]),
            section(SECTION_PLAYLISTS, b"mhlp", playlists()),
            section(SECTION_OLD_PLAYLISTS, b"mhlp", playlists()),
            section(SECTION_HIDDEN_PLAYLISTS, b"mhlp", vec![]),
        ]),
    )
}

/// The items of the playlist `pid` in `section`.
fn items(tree: &Chunk, section: u32, pid: i64) -> usize {
    list(tree, section)
        .iter()
        .find(|p| i64_at(&p.header, 0x1c) == pid)
        .map_or(0, |p| p.children().iter().filter(|c| c.name() == *b"mhip").count())
}

#[test]
fn a_song_goes_into_both_playlist_sections_and_an_album_is_shared() {
    let mut tree = database();
    assert!(is_plain_database(&tree));
    let mut random = counter();
    let a = add(&mut tree, song("One", "F01/AAAA.mp3"), None, NOW, &mut random).unwrap();
    let b = add(&mut tree, song("Two", "F02/BBBB.m4a"), Some("Mine"), NOW, &mut random).unwrap();
    assert_ne!(a.pid, b.pid);
    assert!(b.track_id > a.track_id + 1);
    assert_eq!(a.album_id, b.album_id, "the same album, by its name and artist");
    assert_eq!(a.artist_id, b.artist_id, "the same artist ID");
    assert_eq!(a.kind, MP3_KIND);
    assert_eq!(list(&tree, SECTION_TRACKS).len(), 2);
    assert_eq!(list(&tree, SECTION_ALBUMS).len(), 1);
    for section in [SECTION_PLAYLISTS, SECTION_OLD_PLAYLISTS] {
        assert_eq!((items(&tree, section, 77), items(&tree, section, 88)), (2, 1));
        let master = list(&tree, section)
            .iter()
            .find(|p| i64_at(&p.header, 0x1c) == 77)
            .unwrap();
        assert_eq!(u32_at(&master.header, 0x10), 2);
    }
    // The two copies of the playlists stay byte for byte the same.
    let bytes = |s: u32| list(&tree, s).iter().map(|p| p.write().unwrap()).collect::<Vec<_>>();
    assert_eq!(bytes(SECTION_PLAYLISTS), bytes(SECTION_OLD_PLAYLISTS));
    // Read back as a device's songs are.
    let db = crate::db::parse(&tree.write().unwrap()).unwrap();
    assert_eq!(db.tracks.len(), 2);
    assert_eq!(db.tracks[0].title.as_deref(), Some("One"));
    // A smart or missing playlist is refused, and nothing changes.
    let before = tree.write().unwrap();
    assert!(matches!(
        add(&mut tree, song("X", "F03/X.mp3"), Some("Smart"), NOW, &mut random),
        Err(AddError::SmartPlaylist(_))
    ));
    assert!(matches!(
        add(&mut tree, song("X", "F03/X.mp3"), Some("Nope"), NOW, &mut random),
        Err(AddError::NoPlaylist(_))
    ));
    assert_eq!(tree.write().unwrap(), before);
}

#[test]
fn a_songs_kind_and_artist_id_come_from_the_songs_already_there() {
    let mut tree = database();
    let mut random = counter();
    let mut theirs = song("Theirs", "F01/OLD.mp3");
    theirs.kind = "Archivo de audio MPEG".into();
    theirs.artist_id = 18_290;
    list_mut(&mut tree, SECTION_TRACKS, "tracks")
        .unwrap()
        .push(theirs.mhit());
    let mine = add(&mut tree, song("Mine", "F02/NEW.mp3"), None, NOW, &mut random).unwrap();
    assert_eq!((mine.kind.as_str(), mine.artist_id), ("Archivo de audio MPEG", 18_290));
    let other = Song {
        artist: Some("Someone Else".into()),
        file_type: FileType::Aac,
        ..song("Other", "F03/NEW.m4a")
    };
    let other = add(&mut tree, other, None, NOW, &mut random).unwrap();
    assert_eq!((other.kind.as_str(), other.artist_id), (crate::song::AAC_KIND, 18_291));
    // A database in Spanish names a new kind in Spanish.
    let mut spanish = database();
    spanish.header[0x46..0x48].copy_from_slice(b"es");
    let aac = Song {
        file_type: FileType::Aac,
        ..song("Uno", "F01/UNO.m4a")
    };
    let aac = add(&mut spanish, aac, None, NOW, &mut random).unwrap();
    assert_eq!(aac.kind, "Archivo de audio AAC");
}

#[test]
fn removing_gives_the_database_back() {
    let mut tree = database();
    let before = tree.write().unwrap();
    let mut random = counter();
    let a = add(&mut tree, song("One", "F01/AAAA.mp3"), Some("Mine"), NOW, &mut random).unwrap();
    let b = add(&mut tree, song("Two", "F02/BBBB.mp3"), None, NOW, &mut random).unwrap();
    let gone = remove(&mut tree, a.pid).unwrap();
    assert_eq!(
        (gone.path.as_deref(), gone.title.as_deref()),
        (Some("F01/AAAA.mp3"), Some("One"))
    );
    assert_eq!(
        list(&tree, SECTION_ALBUMS).len(),
        1,
        "the album stays while a song is on it"
    );
    remove(&mut tree, b.pid).unwrap();
    assert_eq!(tree.write().unwrap(), before);
    assert!(matches!(remove(&mut tree, 5), Err(RemoveError::NoSong(5))));
}
