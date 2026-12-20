//! The file's key and style in the catalogue (2026-12-20, 2e): kept at import, and once read again
//! from the blobs of the songs imported before.

use super::*;

/// A fixture with its own audio (`extra` bytes more) and the key and style given in its tags.
fn tagged(fixture: &str, extra: usize, key: &str, style: &str) -> PathBuf {
    let source = scratch().join(fixture);
    distinct(fixture, &source, extra);
    let mut bytes = fs::read(&source).unwrap();
    let tail = bytes[bytes.len().saturating_sub(TAIL_LEN)..].to_vec();
    let Layout::Known(layout) = jackbird_tags::layout(&bytes, &tail, bytes.len() as u64).unwrap() else {
        panic!("no layout")
    };
    let edit = Edit {
        key: Some(key.into()),
        style: Some(style.into()),
        ..Edit::default()
    };
    let splice = jackbird_tags::write_head(&bytes[layout.tags.start as usize..], &layout, &edit).unwrap();
    bytes.splice(splice.replace.start as usize..splice.replace.end as usize, splice.with);
    fs::write(&source, bytes).unwrap();
    source
}

fn file_of(library: &Library, path: &str) -> FieldsJson {
    let songs = library.songs().unwrap();
    let song = songs.iter().find(|song| song.path.ends_with(path)).unwrap();
    song.file.clone()
}

#[test]
fn an_import_keeps_the_files_key_and_style() {
    let library = Library::open(&scratch()).unwrap();
    let source = tagged("flac-full.flac", 8, "8A", "Deep House; Minimal");
    library
        .import_file(&source, "Music/a.flac", "test", None, false)
        .unwrap();
    let file = file_of(&library, "a.flac");
    assert_eq!(file.key, "8A");
    assert_eq!(file.style, "Deep House; Minimal");
    // And what everyone sees, as the tags' fields (the service's `Listed`).
    let song = &library.songs().unwrap()[0];
    let fields = Fields::from(&song.fields());
    assert_eq!(
        (fields.key.as_str(), fields.style.as_str()),
        ("8A", "Deep House; Minimal")
    );
}

#[test]
fn the_songs_imported_before_take_their_key_and_style_once() {
    let library = Library::open(&scratch()).unwrap();
    let flac = tagged("flac-full.flac", 8, "Am", "Techno");
    let mp3 = tagged("mp3-v24-padded.mp3", 8, "11B", "");
    let plain = scratch().join("plain.flac");
    distinct("flac-no-padding.flac", &plain, 16);
    for (source, path) in [(&flac, "Music/a.flac"), (&mp3, "Music/b.mp3"), (&plain, "Music/c.flac")] {
        library.import_file(source, path, "test", None, false).unwrap();
    }
    // As a catalogue from before: no key, no style.
    let before: Vec<(i64, String)> = library
        .songs()
        .unwrap()
        .into_iter()
        .map(|song| {
            let file = FieldsJson {
                key: String::new(),
                style: String::new(),
                ..song.file
            };
            (song.id, serde_json::to_string(&file).unwrap())
        })
        .collect();
    for (id, file) in &before {
        library
            .db()
            .execute("update songs set file = ?1 where id = ?2", params![file, id])
            .unwrap();
    }
    let versions: Vec<i64> = library.songs().unwrap().iter().map(|song| song.version).collect();
    assert_eq!(file_of(&library, "a.flac").key, "");

    assert_eq!(library.keys_and_styles().unwrap(), 2, "the untagged one left alone");
    let a = file_of(&library, "a.flac");
    assert_eq!((a.key.as_str(), a.style.as_str()), ("Am", "Techno"));
    let b = file_of(&library, "b.mp3");
    assert_eq!((b.key.as_str(), b.style.as_str()), ("11B", ""));
    assert_eq!(file_of(&library, "c.flac").key, "");
    assert_eq!(
        library
            .songs()
            .unwrap()
            .iter()
            .map(|song| song.version)
            .collect::<Vec<_>>(),
        versions,
        "no version changed: nothing to read again"
    );
    // Once.
    library
        .db()
        .execute(
            "update songs set file = ?1 where id = ?2",
            params![&before[0].1, before[0].0],
        )
        .unwrap();
    assert_eq!(library.keys_and_styles().unwrap(), 0);
    library
        .db()
        .execute(
            "update songs set file = ?1 where id = ?2",
            params![serde_json::to_string(&a).unwrap(), before[0].0],
        )
        .unwrap();
    // The same file brought again is the same song, not a suggestion.
    let again = library.import_file(&mp3, "Music/b2.mp3", "test", None, false).unwrap();
    assert!(matches!(again, Imported::Existing(_)), "{again:?}");
}
