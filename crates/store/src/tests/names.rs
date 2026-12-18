//! Each person's names (2026-12-17): a song renamed by one is where they put it for them alone;
//! the playlists keep their songs by id, so each reads them where they see them.

use super::*;

const ANA: i64 = 1;
const LUIS: i64 = 2;
/// Where the convention puts the two songs: what anyone but the one who put them there sees.
const A: &str = "@1/Album Artist/1959 - Album/03 - Before.flac";
const B: &str = "@1/Album Artist/1959 - Album/1-03 - Before.mp3";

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

fn names_playlist(path: &str) -> bool {
    path.ends_with(".m3u")
}

fn paths(library: &Library, viewer: Viewer) -> Vec<String> {
    library
        .walk_as(viewer)
        .unwrap()
        .into_iter()
        .filter(|entry| !is_own(&entry.path) && !entry.stat.folder && !names_playlist(&entry.path))
        .map(|entry| entry.path)
        .collect()
}

#[test]
fn a_rename_is_the_renamers_alone() {
    let library = library();
    // Ana put them where she wanted: her names; the catalogue, and Luis, by the convention.
    assert_eq!(
        paths(&library, Viewer::mine(ANA)),
        ["@1/Music/a.flac", "@1/Music/b.mp3"]
    );
    assert_eq!(paths(&library, Viewer::mine(LUIS)), [A, B]);
    assert!(library.song(A).is_some());
    // Luis renames a folder: he sees it so; Ana, and the catalogue, as it was.
    assert!(library.rename_seen("@1/Album Artist", "@1/Mine", LUIS, false).unwrap());
    let (a, b) = (
        "@1/Mine/1959 - Album/03 - Before.flac",
        "@1/Mine/1959 - Album/1-03 - Before.mp3",
    );
    assert_eq!(paths(&library, Viewer::mine(LUIS)), [a, b]);
    assert_eq!(
        paths(&library, Viewer::mine(ANA)),
        ["@1/Music/a.flac", "@1/Music/b.mp3"]
    );
    assert!(library.song(A).is_some());
    let luis = Viewer::mine(LUIS);
    assert!(library.stat_as("@1/Mine", luis).unwrap().unwrap().folder);
    assert!(library.stat_as(A, luis).unwrap().is_none());
    assert_eq!(library.list_as("@1/Mine/1959 - Album", luis).unwrap().len(), 2);
    let listed: Vec<String> = library
        .tracks_as(luis)
        .unwrap()
        .into_iter()
        .map(|song| song.path)
        .collect();
    assert_eq!(listed, [a, b]);
    // His name finds the song.
    assert_eq!(library.resolve(a, Some(LUIS)), A);
    // A name of his taken: refused; a song back to the catalogue's place: no name kept.
    assert!(library.rename_seen(a, b, LUIS, false).is_err());
    assert!(library.rename_seen(a, A, LUIS, false).unwrap());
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
    library.rename_seen(A, "@1/Ours/first.flac", LUIS, false).unwrap();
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
    library.set_favourite(LUIS, A, true).unwrap();
    let favourites = String::from_utf8(library.read_as(FAVOURITES, Viewer::mine(LUIS).on(ANA)).unwrap()).unwrap();
    assert_eq!(favourites, "#EXTM3U\n../Ours/first.flac\n");
    library
        .write_as(FAVOURITES, favourites.as_bytes(), Viewer::mine(LUIS).on(ANA))
        .unwrap();
    assert_eq!(library.favourites(LUIS).unwrap(), [A]);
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

#[test]
fn a_library_from_before_moves_to_the_convention_once_and_no_one_of_its_own_sees_it() {
    let library = library();
    // As it was before the convention: the songs where Ana put them, no names.
    {
        let db = library.db();
        db.execute("update songs set path = '@1/Music/a.flac' where path = ?1", [A])
            .unwrap();
        db.execute("update songs set path = '@1/Music/b.mp3' where path = ?1", [B])
            .unwrap();
        db.execute("delete from names", []).unwrap();
    }
    library
        .write("@1/Lists/Road.m3u", b"#EXTM3U\n../Music/a.flac\n")
        .unwrap();
    assert_eq!(library.conventional().unwrap(), 2);
    // The catalogue by the convention; Ana sees hers where she put them; Luis, the convention.
    assert!(library.song(A).is_some() && library.song(B).is_some());
    assert_eq!(
        paths(&library, Viewer::mine(ANA)),
        ["@1/Music/a.flac", "@1/Music/b.mp3"]
    );
    assert_eq!(paths(&library, Viewer::mine(LUIS)), [A, B]);
    // The playlist follows, each by their names.
    let read = |viewer| String::from_utf8(library.read_as("@1/Lists/Road.m3u", viewer).unwrap()).unwrap();
    assert_eq!(read(Viewer::mine(ANA)), "#EXTM3U\n../Music/a.flac\n");
    assert_eq!(
        read(Viewer::mine(LUIS)),
        "#EXTM3U\n../Album Artist/1959 - Album/03 - Before.flac\n"
    );
    // Once.
    assert_eq!(library.conventional().unwrap(), 0);
}

#[test]
fn each_exports_by_their_names_others_music_in_its_owners_folder() {
    let library = library();
    library.rename_seen(A, "@1/Ours/first.flac", LUIS, false).unwrap();
    let retitled = Edit {
        title: Some("The family's".into()),
        ..Edit::default()
    };
    library.save(A, &retitled).unwrap();
    let owners = std::collections::HashMap::from([(ANA, "Ana".to_owned())]);
    let files = |person| {
        let to = scratch();
        let exported = library.export(&to, Some(person), &owners, |_, _| {}).unwrap();
        assert_eq!((exported.written, exported.failed.len()), (2, 0));
        let mut found = Vec::new();
        let mut folders = vec![to.clone()];
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(folder).unwrap().flatten() {
                if entry.path().is_dir() {
                    folders.push(entry.path());
                } else {
                    // Joined by `/` on every system, Windows' `\` too.
                    let relative = entry.path().strip_prefix(&to).unwrap().to_path_buf();
                    let parts: Vec<String> = relative
                        .components()
                        .map(|part| part.as_os_str().to_string_lossy().into_owned())
                        .collect();
                    found.push(parts.join("/"));
                }
            }
        }
        found.sort();
        (to, found)
    };
    // Ana: her own music at the top, by the names she gave it.
    let (to, found) = files(ANA);
    assert_eq!(found, ["Music/a.flac", "Music/b.mp3"]);
    let (tags, _) = read_back(&std::fs::read(to.join("Music/a.flac")).unwrap());
    assert_eq!(tags.fields.title, "The family's");
    // Luis: Ana's music in her folder, by his names, the convention where he renamed nothing.
    let (_, found) = files(LUIS);
    assert_eq!(
        found,
        ["Ana/Album Artist/1959 - Album/1-03 - Before.mp3", "Ana/Ours/first.flac"]
    );
}
