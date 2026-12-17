//! Each person's names (2026-12-17): a song renamed by one is where they put it for them alone;
//! the playlists keep their songs by id, so each reads them where they see them.

use super::*;

const ANA: i64 = 1;
const LUIS: i64 = 2;

fn library() -> Library {
    let library = Library::open(&scratch()).unwrap();
    for (name, to) in [
        ("flac-full.flac", "@1/Music/a.flac"),
        ("mp3-v24-padded.mp3", "@1/Music/b.mp3"),
    ] {
        library
            .import_file(&fixtures().join(name), to, "Ana", Some(ANA), false)
            .unwrap();
    }
    library
}

fn paths(library: &Library, viewer: Viewer) -> Vec<String> {
    library
        .walk_as(viewer)
        .unwrap()
        .into_iter()
        .filter(|entry| !is_own(&entry.path))
        .map(|entry| entry.path)
        .collect()
}

#[test]
fn a_rename_is_the_renamers_alone() {
    let library = library();
    // Luis renames a folder: he sees it so; Ana, and the catalogue, as it was.
    assert!(library.rename_seen("@1/Music", "@1/Mine", LUIS, false).unwrap());
    assert_eq!(paths(&library, Viewer::mine(LUIS)), ["@1/Mine/a.flac", "@1/Mine/b.mp3"]);
    assert_eq!(
        paths(&library, Viewer::mine(ANA)),
        ["@1/Music/a.flac", "@1/Music/b.mp3"]
    );
    assert!(library.song("@1/Music/a.flac").is_some());
    let luis = Viewer::mine(LUIS);
    assert!(library.stat_as("@1/Mine", luis).unwrap().unwrap().folder);
    assert!(library.stat_as("@1/Music/a.flac", luis).unwrap().is_none());
    assert_eq!(library.list_as("@1/Mine", luis).unwrap().len(), 2);
    let listed: Vec<String> = library
        .tracks_as(luis)
        .unwrap()
        .into_iter()
        .map(|song| song.path)
        .collect();
    assert_eq!(listed, ["@1/Mine/a.flac", "@1/Mine/b.mp3"]);
    // His name finds the song.
    assert_eq!(library.resolve("@1/Mine/a.flac", Some(LUIS)), "@1/Music/a.flac");
    // A name of his taken: refused; a song back to the catalogue's place: no name kept.
    assert!(
        library
            .rename_seen("@1/Mine/a.flac", "@1/Mine/b.mp3", LUIS, false)
            .is_err()
    );
    assert!(
        library
            .rename_seen("@1/Mine/a.flac", "@1/Music/a.flac", LUIS, false)
            .unwrap()
    );
    assert_eq!(library.names_of(LUIS).len(), 1);
    // Nothing of his there: not his to rename (a small file, the caller's).
    assert!(!library.rename_seen("@1/Nothing", "@1/Else", LUIS, false).unwrap());
    // To the trash by his name.
    library.delete_seen("@1/Mine", "Luis", Some(LUIS)).unwrap();
    assert_eq!(paths(&library, Viewer::mine(ANA)), ["@1/Music/a.flac"]);
}

#[test]
fn playlists_keep_their_songs_by_id_and_each_reads_them_by_their_names() {
    let library = library();
    let ana = Viewer::mine(ANA);
    library
        .write_as(
            "@1/Lists/Road.m3u",
            b"#EXTM3U\n#EXTINF:1,A\n../Music/a.flac\n../Elsewhere/z.mp3\n",
            ana,
        )
        .unwrap();
    // Kept by id: the song's line, the unknown one as it was.
    let kept = String::from_utf8(library.read("@1/Lists/Road.m3u").unwrap()).unwrap();
    assert!(
        kept.contains("#JACKBIRD-SONG:") && kept.contains("../Elsewhere/z.mp3"),
        "{kept}"
    );
    // Luis renamed the song: he reads it where he sees it; Ana, where she does.
    library
        .rename_seen("@1/Music/a.flac", "@1/Ours/first.flac", LUIS, false)
        .unwrap();
    let read = |viewer| String::from_utf8(library.read_as("@1/Lists/Road.m3u", viewer).unwrap()).unwrap();
    assert_eq!(
        read(Viewer::mine(LUIS)),
        "#EXTM3U\n#EXTINF:1,A\n../Ours/first.flac\n../Elsewhere/z.mp3\n"
    );
    assert_eq!(read(ana), "#EXTM3U\n#EXTINF:1,A\n../Music/a.flac\n../Elsewhere/z.mp3\n");
    // Written back by Luis with his names: the same song.
    library
        .write_as(
            "@1/Lists/Road.m3u",
            read(Viewer::mine(LUIS)).as_bytes(),
            Viewer::mine(LUIS),
        )
        .unwrap();
    assert_eq!(read(ana), "#EXTM3U\n#EXTINF:1,A\n../Music/a.flac\n../Elsewhere/z.mp3\n");
    // One's own playlists and favourites too.
    library
        .write_as(
            "My playlists/Mine.m3u",
            b"#EXTM3U\n../Ours/first.flac\n",
            Viewer::mine(LUIS).on(ANA),
        )
        .ok();
    library.set_favourite(LUIS, "@1/Music/a.flac", true).unwrap();
    let favourites = String::from_utf8(library.read_as(FAVOURITES, Viewer::mine(LUIS).on(ANA)).unwrap()).unwrap();
    assert_eq!(favourites, "#EXTM3U\n../Ours/first.flac\n");
    library
        .write_as(FAVOURITES, favourites.as_bytes(), Viewer::mine(LUIS).on(ANA))
        .unwrap();
    assert_eq!(library.favourites(LUIS).unwrap(), ["@1/Music/a.flac"]);
}

#[test]
fn own_playlists_follow_ones_names() {
    let library = library();
    let ana = Viewer::mine(ANA);
    library
        .rename_seen("@1/Music/b.mp3", "@1/Fav/b.mp3", ANA, false)
        .unwrap();
    library
        .write_as("My playlists/Mix.m3u", b"#EXTM3U\n../Fav/b.mp3\n", ana)
        .unwrap();
    library
        .rename_seen("@1/Fav/b.mp3", "@1/Fav/renamed.mp3", ANA, false)
        .unwrap();
    let read = String::from_utf8(library.read_as("My playlists/Mix.m3u", ana).unwrap()).unwrap();
    assert_eq!(read, "#EXTM3U\n../Fav/renamed.mp3\n");
}
