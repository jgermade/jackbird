//! The nano the web's sends are tested on (`fixtures/ipod/web-nano/`, B4 of
//! `RECORD/2026-12-23.ipod-web-writing.WIP.md`), made here with the desktop's own writers, so the
//! repository holds no one's library: three songs, a playlist, an `iTunesCDB` signed with `hashAB`
//! for a made-up GUID, and the SQLite library with its checksum book.
//! `JACKBIRD_WRITE_FIXTURES=1 cargo test -p jackbird-ipod-sync --test web_nano` writes it again.

use std::path::{Path, PathBuf};

use jackbird_ipod::add::{Ipod, add};
use jackbird_ipod::chunk::{Body, Chunk};
use jackbird_ipod::library::{Rows, Table, Value, columns, post_process, schema::FILES};
use jackbird_ipod::song::{FileType, Song, Stamp, mhod_string};
use jackbird_ipod::{cdb, hashab};
use jackbird_ipod_sqlite as sqlite;

const GUID: [u8; 8] = [0x00, 0x0A, 0x27, 0x00, 0x11, 0x22, 0x33, 0x44];
const NOW: Stamp = Stamp {
    unix: 1_763_150_000,
    offset: 3600,
};

/// A `SysInfoExtended` with what a send reads: the GUID, one small cover size, and a post-process
/// of our own, in the shapes of a nano's (a column that is there already, rows made and linked, a
/// table, an index, and one command reaching each way between the attached files).
const SYSINFO: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0">
<dict>
<key>FireWireGUID</key>
<string>000A270011223344</string>
<key>AlbumArt2</key>
<array>
<dict><key>FormatId</key><integer>1010</integer><key>RenderWidth</key><integer>12</integer><key>RenderHeight</key><integer>12</integer><key>PixelFormat</key><string>4C353635</string></dict>
</array>
<key>com.apple.mobile.iTunes.SQLMusicLibraryPostProcessCommands</key>
<dict>
<key>SQLCommands</key>
<dict>
<key>AddArtistIsUnknown</key>
<string>ALTER TABLE artist ADD COLUMN is_unknown INTEGER DEFAULT 0;</string>
<key>CreateUnknownArtist</key>
<string>INSERT INTO artist (kind, name, name_order, sort_name, is_unknown) SELECT 2, 'Unknown Artist', 4294967295, 'Unknown Artist', 1 FROM item WHERE artist IS NULL GROUP BY artist;</string>
<key>LinkUnknownArtist</key>
<string>UPDATE item SET artist_pid = (SELECT pid FROM artist WHERE is_unknown == 1) WHERE artist IS NULL;</string>
<key>PopulateAlbumItemCount</key>
<string>UPDATE album SET item_count = (SELECT COUNT(item.pid) FROM item WHERE item.album_pid == album.pid);</string>
<key>CreateTrackSize</key>
<string>CREATE TABLE track_size_calc (pid INTEGER NOT NULL, kind TEXT NOT NULL, size INTEGER NOT NULL, PRIMARY KEY (pid), UNIQUE (kind));</string>
<key>PopulateTrackSize</key>
<string>INSERT INTO track_size_calc (pid, kind, size) SELECT 1, 'songs', IFNULL(SUM(file_size), 0) FROM item JOIN location ON location.item_pid == item.pid;</string>
<key>CreateItemGenreIdIndex</key>
<string>CREATE INDEX item_genre_id_idx ON item (genre_id);</string>
<key>UpdatePlayCountUserOriginal</key>
<string>UPDATE item_stats SET play_count_user_original = play_count_user;</string>
</dict>
<key>UserVersionCommandSets</key>
<dict>
<key>9</key>
<dict>
<key>Commands</key>
<array>
<string>AddArtistIsUnknown</string>
<string>CreateUnknownArtist</string>
<string>LinkUnknownArtist</string>
<string>PopulateAlbumItemCount</string>
<string>CreateTrackSize</string>
<string>PopulateTrackSize</string>
<string>CreateItemGenreIdIndex</string>
<string>UpdatePlayCountUserOriginal</string>
</array>
</dict>
</dict>
</dict>
</dict>
</plist>
"#;

fn chunk(name: &[u8; 4], len: usize, set: impl FnOnce(&mut [u8]), body: Body) -> Chunk {
    let mut header = vec![0u8; len];
    header[..4].copy_from_slice(name);
    header[4..8].copy_from_slice(&(len as u32).to_le_bytes());
    set(&mut header);
    Chunk { header, body }
}

fn put(h: &mut [u8], at: usize, bytes: &[u8]) {
    h[at..at + bytes.len()].copy_from_slice(bytes);
}

fn section(kind: u32, list: &[u8; 4], items: Vec<Chunk>) -> Chunk {
    chunk(
        b"mhsd",
        0x60,
        |h| put(h, 0x0c, &kind.to_le_bytes()),
        Body::Children(vec![chunk(list, 0x5c, |_| {}, Body::List(items))]),
    )
}

/// An iPod with no song, and two playlists.
fn empty() -> Ipod {
    let playlists = [(77i64, "Test nano"), (88, "Mine")];
    let mhyps = playlists.map(|(pid, name)| {
        chunk(
            b"mhyp",
            0xb8,
            |h| {
                put(h, 0x0c, &1u32.to_le_bytes());
                h[0x14] = u8::from(pid == 77);
                put(h, 0x1c, &pid.to_le_bytes());
            },
            Body::Children(vec![mhod_string(1, name)]),
        )
    });
    let tree = chunk(
        b"mhbd",
        0xf4,
        |h| {
            put(h, 0x0c, &1u32.to_le_bytes());
            put(h, 0x10, &0x75u32.to_le_bytes());
            put(h, 0x14, &4u32.to_le_bytes());
            put(h, 0x18, &0x1122_3344_5566_7788u64.to_le_bytes());
            put(h, 0x30, &3u16.to_le_bytes());
        },
        Body::Children(vec![
            section(4, b"mhla", vec![]),
            section(8, b"mhli", vec![]),
            section(1, b"mhlt", vec![]),
            section(3, b"mhlp", mhyps.into()),
        ]),
    );
    let table = |name: &str| Table {
        name: name.into(),
        columns: columns(name).unwrap().into_iter().map(|(c, _)| c).collect(),
        rows: vec![],
    };
    let mut rows: Vec<Rows> = FILES
        .iter()
        .map(|f| Rows {
            file: f.name.into(),
            tables: f.tables.iter().map(|(name, _)| table(name)).collect(),
        })
        .collect();
    let info = rows[0].table_mut("db_info").unwrap();
    info.push(&[
        ("pid", Value::Integer(1)),
        ("primary_container_pid", Value::Integer(77)),
    ])
    .unwrap();
    for (pid, name) in playlists {
        let containers = rows[0].table_mut("container").unwrap();
        containers
            .push(&[
                ("pid", Value::Integer(pid)),
                ("name", Value::Text(name.into())),
                ("distinguished_kind", Value::Integer(0)),
            ])
            .unwrap();
    }
    Ipod { tree, rows }
}

fn songs() -> [Song; 3] {
    let first = Song {
        title: Some("First song".into()),
        artist: Some("The Fixtures".into()),
        album: Some("Fixtures".into()),
        genre: Some("Rock".into()),
        path: "F00/AAAA.mp3".into(),
        size: 1000,
        length_ms: 2000,
        samples: 88_200,
        bitrate: 128,
        sample_rate: 44_100,
        ..Song::default()
    };
    let second = Song {
        title: Some("Second song".into()),
        path: "F01/BBBB.mp3".into(),
        ..first.clone()
    };
    let third = Song {
        title: Some("Sin artista \"ni año\" 🎧".into()),
        artist: None,
        album: Some("Otro".into()),
        path: "F01/CCCC.m4a".into(),
        file_type: FileType::Aac,
        ..first.clone()
    };
    [first, second, third]
}

/// Pids that need their 64 bits, the same on every run.
fn counter() -> impl FnMut() -> u64 {
    let mut n = 0x9E37_79B9_7F4A_7C15u64;
    move || {
        n = n.wrapping_mul(0xBF58_476D_1CE4_E5B9).rotate_left(23) ^ 0x1234_5678;
        n
    }
}

/// Writes the fixture's iPod under `root`.
fn write_nano(root: &Path) {
    let itunes = root.join("iPod_Control/iTunes");
    let itlp = itunes.join("iTunes Library.itlp");
    std::fs::create_dir_all(&itlp).unwrap();
    std::fs::create_dir_all(root.join("iPod_Control/Device")).unwrap();
    let mut ipod = empty();
    let mut random = counter();
    for (i, song) in songs().into_iter().enumerate() {
        let added = add(&mut ipod, song, (i == 1).then_some("Mine"), NOW, &mut random).unwrap();
        // A blob, and an empty one.
        let chapters = ipod.rows.iter_mut().find(|r| r.file == "Extras.itdb").unwrap();
        let data = if i == 0 { vec![0, 1, 0, 255] } else { vec![] };
        chapters
            .table_mut("chapter")
            .unwrap()
            .push(&[("item_pid", Value::Integer(added.pid)), ("data", Value::Blob(data))])
            .unwrap();
    }
    let commands = post_process(SYSINFO, FILES[0].user_version).unwrap();
    let failed = sqlite::write(&itlp, &ipod.rows, &commands).unwrap();
    assert!(
        failed.len() == 1 && failed[0].is_duplicate_column(),
        "only the column that is there: {failed:?}"
    );
    let locations = std::fs::read(itlp.join("Locations.itdb")).unwrap();
    let book = hashab::checksum_book(&locations, &GUID, &[7; 23]);
    std::fs::write(itlp.join("Locations.itdb.cbk"), book).unwrap();
    let mut database = cdb::compress(&ipod.tree.write().unwrap(), cdb::LEVEL).unwrap();
    assert!(hashab::sign_database(&mut database, &GUID, &[9; 23]));
    std::fs::write(itunes.join("iTunesCDB"), database).unwrap();
    std::fs::write(root.join("iPod_Control/Device/SysInfoExtended"), SYSINFO).unwrap();
}

/// The files under `root`, by path.
fn files(root: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    fn walk(root: &Path, dir: &Path, out: &mut Vec<(PathBuf, Vec<u8>)>) {
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(root, &path, out);
            } else {
                out.push((
                    path.strip_prefix(root).unwrap().to_path_buf(),
                    std::fs::read(&path).unwrap(),
                ));
            }
        }
    }
    let mut out = Vec::new();
    walk(root, root, &mut out);
    out.sort();
    out
}

fn scratch(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("jackbird-web-nano-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    root
}

#[test]
fn the_fixture_on_disk_is_the_writers() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/ipod/web-nano");
    if std::env::var_os("JACKBIRD_WRITE_FIXTURES").is_some() {
        let _ = std::fs::remove_dir_all(&fixture);
        write_nano(&fixture);
    }
    let made = scratch("made");
    write_nano(&made);
    let (made_files, on_disk) = (files(&made), files(&fixture));
    let _ = std::fs::remove_dir_all(&made);
    let names = |all: &[(PathBuf, Vec<u8>)]| all.iter().map(|(p, _)| p.clone()).collect::<Vec<_>>();
    assert_eq!(names(&made_files), names(&on_disk));
    for ((path, made), (_, disk)) in made_files.iter().zip(&on_disk) {
        assert!(
            made == disk,
            "{} is not what the writers make: run JACKBIRD_WRITE_FIXTURES=1 cargo test -p jackbird-ipod-sync --test web_nano",
            path.display()
        );
    }
}

/// The desktop's own send to it, whole: what the web's is held to.
#[test]
fn the_desktop_sends_to_it() {
    let root = scratch("send");
    write_nano(&root);
    for folder in ["F00", "F01"] {
        std::fs::create_dir_all(root.join("iPod_Control/Music").join(folder)).unwrap();
    }
    let song = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/tags/mp3-v23-padded.mp3");
    let mut device = jackbird_ipod_sync::open(&root).unwrap();
    let new = jackbird_ipod_sync::read_song(&song, &|_| 0).unwrap();
    let cover = jackbird_ipod_sync::read_cover(&song);
    let added = device.add(&song, new, Some("Mine"), NOW, cover.as_ref()).unwrap();
    assert!(added.artwork_id.is_some());
    // The five files, their book, and the iTunesCDB (it had no ArtworkDB).
    assert_eq!(device.commit().unwrap().len(), 7);

    let itunes = root.join("iPod_Control/iTunes");
    let itlp = itunes.join("iTunes Library.itlp");
    assert!(hashab::verify_database(
        &std::fs::read(itunes.join("iTunesCDB")).unwrap(),
        &GUID
    ));
    let locations = std::fs::read(itlp.join("Locations.itdb")).unwrap();
    let book = std::fs::read(itlp.join("Locations.itdb.cbk")).unwrap();
    assert!(hashab::verify_checksum_book(&book, &locations, &GUID));
    let rows = sqlite::read(&itlp).unwrap();
    assert_eq!(rows[0].table("item").unwrap().rows.len(), 4);
    jackbird_ipod_sync::open(&root).unwrap();
    let _ = std::fs::remove_dir_all(&root);
}
