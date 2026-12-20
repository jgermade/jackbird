use super::*;

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/tags")
}

/// A new folder of its own, under the system's temporary one.
fn scratch(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("jackbird-landing-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

#[test]
fn files_dropped_are_read_folders_walked_and_what_is_not_a_song_left_out() {
    let dropped = scratch("dropped");
    std::fs::create_dir_all(dropped.join("Album/.meta")).unwrap();
    std::fs::copy(fixtures().join("mp3-junk.mp3"), dropped.join("Album/one.mp3")).unwrap();
    std::fs::copy(fixtures().join("flac-full.flac"), dropped.join("two.flac")).unwrap();
    std::fs::write(dropped.join("Album/notes.txt"), "not a song").unwrap();
    std::fs::write(dropped.join("Album/.meta/hidden.mp3"), "hidden").unwrap();
    let paths = [dropped.join("Album"), dropped.join("two.flac")].map(|path| path.to_string_lossy().into_owned());
    let (handles, songs, left_out) = read_dropped(&paths, 7);
    assert_eq!(left_out, 1, "the text file");
    let froms: Vec<_> = songs.iter().map(|song| song.from.as_str()).collect();
    assert_eq!(froms, ["Album/one.mp3", "two.flac"]);
    assert_eq!(handles[0], ("drop-7".to_string(), dropped.join("Album/one.mp3")));
    assert_eq!(songs[1].handle, "drop-8");
    assert!(songs[1].size > 0.0);
    assert!(!songs[1].read.title.is_empty(), "its tags read: {:?}", songs[1].read);
    let _ = std::fs::remove_dir_all(dropped);
}

#[test]
fn a_song_lands_with_the_tags_it_is_given_and_its_own_cover() {
    let folder = scratch("target");
    let file = fixtures().join("flac-full.flac");
    let (metadata, _) = tags_of(&file).unwrap();
    let source = Source::Path(file);
    let had_cover = metadata.cover_data_url.is_some();
    let mut tags = engine_of(&metadata).unwrap();
    tags.title = "Landed".into();
    // A listing with no cover: the file's is kept.
    tags.cover_data_url = None;
    let target = Root::open(&folder).unwrap();
    let outcome = land(&source, &target, "Artist/Landed.flac", &tags, &[]);
    assert_eq!(outcome, copied(CopyResult::Added, ""));
    let (after, _) = tags_of(&folder.join("Artist/Landed.flac")).unwrap();
    assert_eq!(after.title, "Landed");
    assert_eq!(after.cover_data_url.is_some(), had_cover);
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn the_same_tags_land_the_same_bytes_and_a_missing_cover_fails_it() {
    let folder = scratch("same");
    let file = fixtures().join("mp3-odd-years.mp3");
    let (metadata, _) = tags_of(&file).unwrap();
    let source = Source::Path(file.clone());
    let tags = engine_of(&metadata).unwrap();
    let target = Root::open(&folder).unwrap();
    assert_eq!(
        land(&source, &target, "same.mp3", &tags, &[]),
        copied(CopyResult::Added, "")
    );
    assert_eq!(
        std::fs::read(folder.join("same.mp3")).unwrap(),
        std::fs::read(&file).unwrap()
    );
    // A cover by reference that is nowhere: not landed, and nothing left behind.
    let mut covered = tags.clone();
    covered.cover_data_url = Some("jackbird-cover:nowhere.jpg".into());
    let Outcome::Copied { result, .. } = land(&source, &target, "covered.mp3", &covered, &[]) else {
        panic!("not a copy's outcome");
    };
    assert_eq!(result, CopyResult::Failed);
    assert!(!folder.join("covered.mp3").exists());
    // One kept by name in a folder of covers: written.
    let covers = scratch("covers");
    std::fs::copy(fixtures().join("covers/cover1.jpg"), covers.join("one.jpg")).unwrap();
    covered.cover_data_url = Some("jackbird-cover:one.jpg".into());
    assert_eq!(
        land(&source, &target, "covered.mp3", &covered, std::slice::from_ref(&covers)),
        copied(CopyResult::Added, "")
    );
    let (after, _) = tags_of(&folder.join("covered.mp3")).unwrap();
    assert!(after.cover_data_url.is_some());
    let _ = std::fs::remove_dir_all(folder);
    let _ = std::fs::remove_dir_all(covers);
}

#[test]
fn a_song_landing_on_a_server_is_written_aside_with_its_tags_then_sent() {
    let aside = scratch("aside");
    let file = fixtures().join("flac-full.flac");
    let (metadata, _) = tags_of(&file).unwrap();
    let mut tags = engine_of(&metadata).unwrap();
    tags.title = "Sent".into();
    let source = Source::Path(file);
    let mut given = None;
    let outcome = land_aside(&source, &aside, "Artist/Album/Sent.flac", &tags, &[], |landed| {
        given = tags_of(landed).map(|(metadata, _)| (landed.to_path_buf(), metadata.title));
        copied(CopyResult::Existing, "")
    });
    assert_eq!(outcome, copied(CopyResult::Existing, ""), "what sending it said");
    assert_eq!(given, Some((aside.join("Sent.flac"), "Sent".to_string())));
    // Not landed aside (a cover nowhere): not sent.
    tags.cover_data_url = Some("jackbird-cover:nowhere.jpg".into());
    let outcome = land_aside(&source, &aside, "Other.flac", &tags, &[], |_| panic!("not sent"));
    assert!(matches!(
        outcome,
        Outcome::Copied {
            result: CopyResult::Failed,
            ..
        }
    ));
    let _ = std::fs::remove_dir_all(aside);
}

#[test]
fn a_song_of_a_server_s_folder_into_one_s_music_there_is_asked_of_the_server() {
    let covers = scratch("copy-in-covers");
    std::fs::write(covers.join("kept.png"), [1u8, 2, 3]).unwrap();
    let (metadata, _) = tags_of(&fixtures().join("flac-full.flac")).unwrap();
    let mut tags = engine_of(&metadata).unwrap();
    tags.title = "Copied".into();
    tags.cover_data_url = Some("jackbird-cover:kept.png".into());
    let body = copy_in_body(
        "/srv/music",
        "A/song.flac",
        "Artist/Copied.flac",
        &tags,
        std::slice::from_ref(&covers),
    )
    .unwrap();
    assert_eq!(body["root"], "/srv/music");
    assert_eq!(body["path"], "A/song.flac");
    assert_eq!(body["to"], "Artist/Copied.flac");
    assert_eq!(body["tags"]["title"], "Copied");
    // The cover by reference sent as the picture; one not found leaves the file's.
    assert_eq!(body["tags"]["coverDataUrl"], "data:image/png;base64,AQID");
    tags.cover_data_url = Some("jackbird-cover:nowhere.jpg".into());
    let body = copy_in_body(
        "/srv/music",
        "A/song.flac",
        "B.flac",
        &tags,
        std::slice::from_ref(&covers),
    )
    .unwrap();
    assert!(body["tags"]["coverDataUrl"].is_null());

    // The server's answers, as the song landed.
    let answer = |json: &str| copied_in(&serde_json::from_str(json).unwrap());
    assert_eq!(
        answer(r#"{"result":"added","path":"B.flac"}"#),
        copied(CopyResult::Added, "")
    );
    assert_eq!(answer(r#"{"result":"suggested"}"#), copied(CopyResult::Added, ""));
    assert_eq!(answer(r#"{"result":"existing"}"#), copied(CopyResult::Existing, ""));
    assert_eq!(
        answer(r#"{"result":"unreadable","why":"not a song"}"#),
        copied(CopyResult::Failed, "not a song")
    );
    let _ = std::fs::remove_dir_all(covers);
}
