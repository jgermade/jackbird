//! The library's reading, as `roots.ts` does it: inputs in, effects and patches out.

use super::*;
use crate::domain::types::Ordered;
use std::cell::Cell;
use std::rc::Rc;

/// A clock the test moves.
struct Fixed(Rc<Cell<f64>>);

impl Clock for Fixed {
    fn now(&self) -> f64 {
        self.0.get()
    }
}

/// 2026-12-04T09:00:00.000Z.
const NOW: f64 = 1_796_374_800_000.0;

fn library() -> Library {
    Library::new(Box::new(Fixed(Rc::new(Cell::new(NOW)))))
}

fn add(library: &mut Library, caps: Caps) -> Output {
    library.input(Input::Intent(Intent::AddRoot {
        id: Some("r".into()),
        label: "Music".into(),
        caps,
        view: None,
        expanded_albums: vec![],
        active_row_key: None,
        activate: true,
    }))
}

fn done(library: &mut Library, id: u64, outcome: Outcome) -> Output {
    library.input(Input::Done(Done { id, outcome }))
}

fn file(path: &str, size: f64, modified: f64) -> WalkedFile {
    WalkedFile {
        path: path.into(),
        size,
        modified,
    }
}

fn effects(output: &Output) -> Vec<&Effect> {
    output.requests.iter().map(|request| &request.effect).collect()
}

fn id_of(output: &Output, test: impl Fn(&Effect) -> bool) -> u64 {
    output
        .requests
        .iter()
        .find(|request| test(&request.effect))
        .map(|request| request.id)
        .expect("the effect asked for")
}

fn root_view(output: &Output) -> Option<&RootView> {
    output.patches.iter().find_map(|patch| match patch {
        Patch::Roots { roots } => roots.first(),
        _ => None,
    })
}

fn tracks_patch(output: &Output) -> Option<(bool, Vec<String>, Vec<String>)> {
    output.patches.iter().find_map(|patch| match patch {
        Patch::Tracks {
            reset, put, removed, ..
        } => Some((
            *reset,
            put.iter().map(|track| track.id.clone()).collect(),
            removed.clone(),
        )),
        _ => None,
    })
}

fn notice(output: &Output) -> Option<&Notice> {
    output.patches.iter().find_map(|patch| match patch {
        Patch::Notice(notice) => Some(notice),
        _ => None,
    })
}

fn inspection(sum: &str, title: &str) -> Inspection {
    Inspection {
        size: 10.0,
        last_modified: Some(5.0),
        full_checksum: sum.into(),
        audio_checksum: format!("a{sum}"),
        metadata: Some(TrackMetadata {
            title: title.into(),
            ..TrackMetadata::default()
        }),
        audio: None,
    }
}

/// A record as `.meta/` keeps it, read with every field.
fn record(sum: &str, size: f64, modified: f64, title: &str) -> MetaRecord {
    MetaRecord {
        checksum: sum.into(),
        full_checksum: Some(sum.into()),
        audio_checksum: Some(format!("a{sum}")),
        size: Some(size),
        last_modified: Some(modified),
        last_verified_at: Some("2026-12-01T00:00:00.000Z".into()),
        metadata: TrackMetadata {
            title: title.into(),
            ..TrackMetadata::default()
        },
        audio: Some(None),
        updated_at: "2026-12-01T00:00:00.000Z".into(),
    }
}

fn meta_text(records: &[(&str, MetaRecord)]) -> String {
    let mut tracks = Ordered::default();
    for (path, record) in records {
        tracks.set(path, record.clone());
    }
    serialize_meta_snapshot(&MetaSnapshot {
        version: 1,
        tracks,
        artists: None,
    })
}

/// Opens the root up to its walk: the meta's text given, the walk and the covers' ids returned.
fn opened(library: &mut Library, caps: Caps, meta: Option<String>) -> Output {
    let output = add(library, caps);
    assert_eq!(effects(&output), vec![&Effect::ReadMeta { root: "r".into() }]);
    let meta_id = output.requests[0].id;
    done(
        library,
        meta_id,
        Outcome::Meta {
            text: meta,
            older: false,
        },
    )
}

fn walk_id(output: &Output) -> u64 {
    id_of(output, |effect| matches!(effect, Effect::Walk { .. }))
}

fn missing_id(output: &Output) -> u64 {
    id_of(output, |effect| matches!(effect, Effect::MissingCovers { .. }))
}

#[test]
fn a_folder_with_no_meta_lists_its_files_at_once_then_reads_each() {
    let mut library = library();
    let output = add(&mut library, Caps::default());
    let root = root_view(&output).expect("the root's tab");
    assert!(root.active && root.loading);
    assert_eq!(root.view, LibraryView::AlbumsByArtist);

    let output = done(
        &mut library,
        1,
        Outcome::Meta {
            text: None,
            older: false,
        },
    );
    assert_eq!(effects(&output).len(), 2, "the walk and the covers, no list");
    let (walk, missing) = (walk_id(&output), missing_id(&output));
    done(&mut library, missing, Outcome::Missing { names: vec![] });
    let output = done(
        &mut library,
        walk,
        Outcome::Walked {
            files: vec![
                file("A/01 - So What.mp3", 10.0, 5.0),
                file("A/cover.jpg", 1.0, 1.0),
                file("A/notes.m3u8", 1.0, 1.0),
                file("A/02 - Blue in Green.flac", 10.0, 5.0),
            ],
        },
    );
    // Listed with what their names say, loading.
    let (reset, put, _) = tracks_patch(&output).expect("the new tracks");
    assert!(!reset);
    assert_eq!(put, vec!["A/01 - So What.mp3", "A/02 - Blue in Green.flac"]);
    let shown = library.tracks("r").unwrap();
    assert_eq!(shown[0].metadata.title, "So What");
    assert_eq!(shown[0].pending, Some(true));
    let root = root_view(&output).unwrap();
    assert_eq!((root.loaded, root.total), (0, Some(2)));
    // The playlists among every file; each track inspected, none known.
    assert!(effects(&output).contains(&&Effect::LoadPlaylists {
        root: "r".into(),
        files: vec![
            "A/01 - So What.mp3".into(),
            "A/cover.jpg".into(),
            "A/notes.m3u8".into(),
            "A/02 - Blue in Green.flac".into(),
        ],
    }));
    let inspects: Vec<&Effect> = effects(&output)
        .into_iter()
        .filter(|effect| matches!(effect, Effect::Inspect { .. }))
        .collect();
    assert_eq!(
        inspects,
        vec![
            &Effect::Inspect {
                root: "r".into(),
                path: "A/01 - So What.mp3".into(),
                known: None,
            },
            &Effect::Inspect {
                root: "r".into(),
                path: "A/02 - Blue in Green.flac".into(),
                known: None,
            },
        ]
    );
    let first = id_of(
        &output,
        |effect| matches!(effect, Effect::Inspect { path, .. } if path.starts_with("A/01")),
    );
    let second = id_of(
        &output,
        |effect| matches!(effect, Effect::Inspect { path, .. } if path.starts_with("A/02")),
    );

    let output = done(
        &mut library,
        first,
        Outcome::Inspected {
            inspection: inspection("s1", "So What"),
        },
    );
    assert_eq!(tracks_patch(&output).unwrap().1, vec!["A/01 - So What.mp3"]);
    assert!(output.requests.is_empty(), "no write until the last");
    let output = done(
        &mut library,
        second,
        Outcome::Inspected {
            inspection: inspection("s2", "Blue in Green"),
        },
    );
    let root = root_view(&output).unwrap();
    assert!(!root.loading);
    assert_eq!(root.loaded, 2);
    let tracks = library.tracks("r").unwrap();
    assert!(tracks.iter().all(|track| track.pending.is_none()));
    assert_eq!(tracks[1].full_checksum.as_deref(), Some("s2"));
    // `.meta/` written once, with both records, verified now.
    let Effect::WriteMeta { text, .. } = effects(&output)[0] else {
        panic!("the meta written");
    };
    let written = parse_meta_snapshot(text);
    assert_eq!(written.tracks.0.len(), 2);
    let kept = written.tracks.get("A/01 - So What.mp3").unwrap();
    assert_eq!(kept.last_verified_at.as_deref(), Some("2026-12-04T09:00:00.000Z"));
    assert_eq!(kept.metadata.title, "So What");
    assert_eq!(kept.audio, Some(None));
}

#[test]
fn a_folder_its_meta_knows_shows_at_once_and_reads_nothing() {
    let mut library = library();
    let meta = meta_text(&[("a.mp3", record("s1", 10.0, 5.0, "One"))]);
    let output = opened(&mut library, Caps::default(), Some(meta));
    let (reset, put, _) = tracks_patch(&output).unwrap();
    assert!(reset);
    assert_eq!(put, vec!["a.mp3"]);
    assert_eq!(library.tracks("r").unwrap()[0].metadata.title, "One");
    assert_eq!(
        effects(&output)[1],
        &Effect::MissingCovers {
            root: "r".into(),
            names: vec![],
        }
    );
    let (walk, missing) = (walk_id(&output), missing_id(&output));
    done(&mut library, missing, Outcome::Missing { names: vec![] });
    let output = done(
        &mut library,
        walk,
        Outcome::Walked {
            files: vec![file("a.mp3", 10.0, 5.0)],
        },
    );
    assert_eq!(
        effects(&output),
        vec![&Effect::LoadPlaylists {
            root: "r".into(),
            files: vec!["a.mp3".into()],
        }],
        "nothing read, nothing written"
    );
    assert!(!root_view(&output).unwrap().loading);
}

#[test]
fn an_older_meta_is_written_again_even_when_nothing_changed() {
    let mut library = library();
    let output = add(&mut library, Caps::default());
    let meta = meta_text(&[("a.mp3", record("s1", 10.0, 5.0, "One"))]);
    let output = done(
        &mut library,
        output.requests[0].id,
        Outcome::Meta {
            text: Some(meta),
            older: true,
        },
    );
    done(&mut library, missing_id(&output), Outcome::Missing { names: vec![] });
    let output = done(
        &mut library,
        walk_id(&output),
        Outcome::Walked {
            files: vec![file("a.mp3", 10.0, 5.0)],
        },
    );
    assert!(
        effects(&output)
            .iter()
            .any(|effect| matches!(effect, Effect::WriteMeta { .. }))
    );
}

#[test]
fn changed_gone_and_incomplete_files_are_read_again() {
    let mut library = library();
    let mut old = record("s3", 10.0, 5.0, "Three");
    old.audio = None;
    let meta = meta_text(&[
        ("same.mp3", record("s1", 10.0, 5.0, "One")),
        ("grown.mp3", record("s2", 10.0, 5.0, "Two")),
        ("no-audio.mp3", old),
        ("gone.mp3", record("s4", 10.0, 5.0, "Four")),
    ]);
    // A record kept before the later fields: read again, its tags too.
    let meta = meta.replacen("\"albumArtist\": \"\",", "", 1);
    let output = opened(&mut library, Caps::default(), Some(meta));
    done(&mut library, missing_id(&output), Outcome::Missing { names: vec![] });
    let output = done(
        &mut library,
        walk_id(&output),
        Outcome::Walked {
            files: vec![
                file("same.mp3", 10.0, 5.0),
                file("grown.mp3", 11.0, 5.0),
                file("no-audio.mp3", 10.0, 5.0),
            ],
        },
    );
    let (_, _, removed) = tracks_patch(&output).unwrap();
    assert_eq!(removed, vec!["gone.mp3"]);
    assert!(library.meta_snapshot("r").unwrap().tracks.get("gone.mp3").is_none());
    let inspects: Vec<(String, Option<String>)> = effects(&output)
        .into_iter()
        .filter_map(|effect| match effect {
            Effect::Inspect { path, known, .. } => Some((path.clone(), known.clone())),
            _ => None,
        })
        .collect();
    assert_eq!(
        inspects,
        vec![
            ("same.mp3".into(), None),
            ("grown.mp3".into(), Some("s2".into())),
            ("no-audio.mp3".into(), Some("s3".into())),
        ]
    );
    let root = root_view(&output).unwrap();
    assert_eq!((root.loaded, root.total), (0, Some(3)));
}

#[test]
fn a_file_saved_while_it_was_read_keeps_what_the_save_recorded() {
    let mut library = library();
    let meta = meta_text(&[("a.mp3", record("s1", 10.0, 5.0, "One"))]);
    let output = opened(&mut library, Caps::default(), Some(meta));
    done(&mut library, missing_id(&output), Outcome::Missing { names: vec![] });
    let output = done(
        &mut library,
        walk_id(&output),
        Outcome::Walked {
            files: vec![file("a.mp3", 11.0, 6.0)],
        },
    );
    let read = id_of(&output, |effect| matches!(effect, Effect::Inspect { .. }));
    // The engine's own record moved on meanwhile (a save, P3): the read is older and is dropped.
    let wait = library.waiting.get_mut(&read).unwrap();
    wait.kind = Kind::Inspect {
        path: "a.mp3".into(),
        read_from: "older".into(),
    };
    let output = done(
        &mut library,
        read,
        Outcome::Inspected {
            inspection: inspection("s9", "Nine"),
        },
    );
    assert_eq!(library.tracks("r").unwrap()[0].metadata.title, "One");
    assert!(!root_view(&output).unwrap().loading);
}

#[test]
fn six_files_are_inspected_at_once() {
    let mut library = library();
    let output = opened(&mut library, Caps::default(), None);
    done(&mut library, missing_id(&output), Outcome::Missing { names: vec![] });
    let files: Vec<WalkedFile> = (0..8).map(|at| file(&format!("{at}.mp3"), 1.0, 1.0)).collect();
    let output = done(&mut library, walk_id(&output), Outcome::Walked { files });
    let inspects: Vec<u64> = output
        .requests
        .iter()
        .filter(|request| matches!(request.effect, Effect::Inspect { .. }))
        .map(|request| request.id)
        .collect();
    assert_eq!(inspects.len(), READ_CONCURRENCY);
    let output = done(
        &mut library,
        inspects[0],
        Outcome::Failed {
            code: "io".into(),
            message: "gone".into(),
        },
    );
    assert_eq!(effects(&output).len(), 1, "the seventh asked for as one ends");
    let mut ids: Vec<u64> = inspects[1..].to_vec();
    ids.push(output.requests[0].id);
    let mut last = Output::default();
    for id in ids {
        last = done(
            &mut library,
            id,
            Outcome::Inspected {
                inspection: inspection("s", "T"),
            },
        );
        if let Some(request) = last
            .requests
            .iter()
            .find(|request| matches!(request.effect, Effect::Inspect { .. }))
        {
            last = done(
                &mut library,
                request.id,
                Outcome::Inspected {
                    inspection: inspection("s", "T"),
                },
            );
        }
    }
    let said = notice(&last)
        .and_then(|notice| notice.error.clone())
        .expect("the failure said");
    assert_eq!(said, Text::counted("message.readFailed", 1).with("name", "Music"));
    assert!(!library.root("r").unwrap().loading);
}

#[test]
fn a_bulk_source_is_scanned_in_batches_and_its_covers_come_after() {
    let mut library = library();
    let caps = Caps {
        bulk: true,
        ..Caps::default()
    };
    let output = opened(&mut library, caps, None);
    done(&mut library, missing_id(&output), Outcome::Missing { names: vec![] });
    let output = done(
        &mut library,
        walk_id(&output),
        Outcome::Walked {
            files: vec![file("a.mp3", 1.0, 1.0), file("b.mp3", 1.0, 1.0)],
        },
    );
    let scan = id_of(&output, |effect| matches!(effect, Effect::ScanTags { .. }));
    assert!(effects(&output).contains(&&Effect::ScanTags {
        root: "r".into(),
        paths: vec!["a.mp3".into(), "b.mp3".into()],
    }));
    let scanned = |path: &str| Scanned {
        path: path.into(),
        size: 1.0,
        last_modified: 1.0,
        metadata: TrackMetadata {
            title: path.into(),
            ..TrackMetadata::default()
        },
        audio: None,
    };
    let output = done(
        &mut library,
        scan,
        Outcome::Tags {
            done: false,
            tracks: vec![scanned("a.mp3")],
            covered: vec![],
            unread: vec![],
        },
    );
    assert_eq!(tracks_patch(&output).unwrap().1, vec!["a.mp3"]);
    assert_eq!(root_view(&output).unwrap().loaded, 1);
    let cover = "jackbird-cover:0123456789abcdef-1f.jpg";
    let output = done(
        &mut library,
        scan,
        Outcome::Tags {
            done: true,
            tracks: vec![],
            covered: vec![Covered {
                path: "a.mp3".into(),
                cover: cover.into(),
            }],
            unread: vec![Unread {
                path: "b.mp3".into(),
                message: "noise".into(),
            }],
        },
    );
    let tracks = library.tracks("r").unwrap();
    assert_eq!(tracks[0].metadata.cover_data_url.as_deref(), Some(cover));
    assert_eq!(
        tracks[0].full_checksum.as_deref(),
        Some(""),
        "summed later, by the verifier"
    );
    assert_eq!(tracks[1].pending, None, "unread, it keeps what its name said");
    assert!(
        effects(&output)
            .iter()
            .any(|effect| matches!(effect, Effect::WriteMeta { .. }))
    );
    assert!(notice(&output).unwrap().error.is_some());
}

#[test]
fn a_servers_library_is_listed_and_nothing_inspected() {
    let mut library = library();
    let caps = Caps {
        listed: true,
        ..Caps::default()
    };
    let output = opened(&mut library, caps, None);
    let list = id_of(&output, |effect| matches!(effect, Effect::ListTracks { .. }));
    done(&mut library, missing_id(&output), Outcome::Missing { names: vec![] });
    let walk = walk_id(&output);
    let output = done(
        &mut library,
        walk,
        Outcome::Walked {
            files: vec![file("a.mp3", 10.0, 5.0)],
        },
    );
    assert!(output.requests.is_empty(), "waiting for the list");
    let output = done(
        &mut library,
        list,
        Outcome::Listed {
            tracks: Some(vec![Listed {
                path: "a.mp3".into(),
                inspection: inspection("s1", "Listed"),
            }]),
        },
    );
    assert!(
        !effects(&output)
            .iter()
            .any(|effect| matches!(effect, Effect::Inspect { .. }))
    );
    assert_eq!(library.tracks("r").unwrap()[0].metadata.title, "Listed");
    assert!(!library.root("r").unwrap().loading);
    assert!(
        effects(&output)
            .iter()
            .any(|effect| matches!(effect, Effect::WriteMeta { .. }))
    );
}

#[test]
fn a_song_listed_with_another_version_is_read_again() {
    let mut library = library();
    let caps = Caps {
        listed: true,
        ..Caps::default()
    };
    let meta = meta_text(&[("a.mp3", record("s1", 10.0, 5.0, "One"))]);
    let output = opened(&mut library, caps, Some(meta));
    let list = id_of(&output, |effect| matches!(effect, Effect::ListTracks { .. }));
    done(&mut library, missing_id(&output), Outcome::Missing { names: vec![] });
    done(
        &mut library,
        walk_id(&output),
        Outcome::Walked {
            files: vec![file("a.mp3", 10.0, 5.0)],
        },
    );
    // The list failed: each song inspected instead.
    let output = done(
        &mut library,
        list,
        Outcome::Failed {
            code: "http".into(),
            message: "502".into(),
        },
    );
    assert!(
        !effects(&output)
            .iter()
            .any(|effect| matches!(effect, Effect::Inspect { .. }))
    );
    assert!(
        !library.root("r").unwrap().loading,
        "nothing changed that the walk can tell"
    );
    let mut library = self::library();
    let meta = meta_text(&[("a.mp3", record("s1", 10.0, 5.0, "One"))]);
    let output = opened(&mut library, caps, Some(meta));
    let list = id_of(&output, |effect| matches!(effect, Effect::ListTracks { .. }));
    done(&mut library, missing_id(&output), Outcome::Missing { names: vec![] });
    done(
        &mut library,
        walk_id(&output),
        Outcome::Walked {
            files: vec![file("a.mp3", 10.0, 5.0)],
        },
    );
    done(
        &mut library,
        list,
        Outcome::Listed {
            tracks: Some(vec![Listed {
                path: "a.mp3".into(),
                inspection: inspection("s2", "Mine"),
            }]),
        },
    );
    assert_eq!(library.tracks("r").unwrap()[0].metadata.title, "Mine");
}

#[test]
fn a_missing_cover_reads_its_track_again() {
    let mut library = library();
    let cover = "jackbird-cover:0123456789abcdef-1f.jpg";
    let mut kept = record("s1", 10.0, 5.0, "One");
    kept.metadata.cover_data_url = Some(cover.into());
    let output = opened(&mut library, Caps::default(), Some(meta_text(&[("a.mp3", kept)])));
    assert!(effects(&output).contains(&&Effect::MissingCovers {
        root: "r".into(),
        names: vec!["0123456789abcdef-1f.jpg".into()],
    }));
    done(
        &mut library,
        missing_id(&output),
        Outcome::Missing {
            names: vec!["0123456789abcdef-1f.jpg".into()],
        },
    );
    let output = done(
        &mut library,
        walk_id(&output),
        Outcome::Walked {
            files: vec![file("a.mp3", 10.0, 5.0)],
        },
    );
    assert!(effects(&output).contains(&&Effect::Inspect {
        root: "r".into(),
        path: "a.mp3".into(),
        known: None,
    }));
}

#[test]
fn the_quarantine_is_left_out_and_its_expired_songs_deleted() {
    let mut library = library();
    let output = opened(&mut library, Caps::default(), None);
    done(&mut library, missing_id(&output), Outcome::Missing { names: vec![] });
    let output = done(
        &mut library,
        walk_id(&output),
        Outcome::Walked {
            files: vec![
                file(".jackbird-trash/2026-10-01/old.mp3", 1.0, 1.0),
                file(".jackbird-trash/2026-12-01/new.mp3", 1.0, 1.0),
            ],
        },
    );
    assert_eq!(
        effects(&output)[0],
        &Effect::Delete {
            root: "r".into(),
            paths: vec![".jackbird-trash/2026-10-01/old.mp3".into()],
        }
    );
    assert!(library.tracks("r").unwrap().is_empty());
    // Not on an iPod.
    let mut library = self::library();
    let caps = Caps {
        ipod: true,
        all_tracks: true,
        ..Caps::default()
    };
    let output = opened(&mut library, caps, None);
    done(&mut library, missing_id(&output), Outcome::Missing { names: vec![] });
    let output = done(
        &mut library,
        walk_id(&output),
        Outcome::Walked {
            files: vec![
                file(".jackbird-trash/2026-10-01/old.mp3", 1.0, 1.0),
                file("iPod_Control/Music/F00/ABCD", 1.0, 1.0),
            ],
        },
    );
    assert!(
        !effects(&output)
            .iter()
            .any(|effect| matches!(effect, Effect::Delete { .. }))
    );
    assert_eq!(
        library.tracks("r").unwrap().len(),
        1,
        "every file of an iPod is a track"
    );
}

#[test]
fn writes_of_meta_never_overlap() {
    let mut library = library();
    let output = opened(&mut library, Caps::default(), None);
    done(&mut library, missing_id(&output), Outcome::Missing { names: vec![] });
    let output = done(
        &mut library,
        walk_id(&output),
        Outcome::Walked {
            files: vec![file("a.mp3", 1.0, 1.0)],
        },
    );
    let read = id_of(&output, |effect| matches!(effect, Effect::Inspect { .. }));
    let output = done(
        &mut library,
        read,
        Outcome::Inspected {
            inspection: inspection("s1", "One"),
        },
    );
    let write = id_of(&output, |effect| matches!(effect, Effect::WriteMeta { .. }));
    // Another write asked for meanwhile waits for the first.
    library.write_meta("r", &mut Vec::new());
    let output = done(&mut library, write, Outcome::Finished);
    assert!(
        effects(&output)
            .iter()
            .any(|effect| matches!(effect, Effect::WriteMeta { .. }))
    );
    let again = id_of(&output, |effect| matches!(effect, Effect::WriteMeta { .. }));
    let output = done(&mut library, again, Outcome::Finished);
    assert!(output.requests.is_empty());
}

#[test]
fn a_read_only_folders_quarantine_is_kept_and_its_meta_still_written() {
    let mut library = library();
    let caps = Caps {
        read_only: true,
        ..Caps::default()
    };
    let output = opened(&mut library, caps, None);
    done(&mut library, missing_id(&output), Outcome::Missing { names: vec![] });
    let output = done(
        &mut library,
        walk_id(&output),
        Outcome::Walked {
            files: vec![
                file(".jackbird-trash/2026-10-01/old.mp3", 1.0, 1.0),
                file("a.mp3", 1.0, 1.0),
            ],
        },
    );
    assert!(
        !effects(&output)
            .iter()
            .any(|effect| matches!(effect, Effect::Delete { .. }))
    );
    let read = id_of(&output, |effect| matches!(effect, Effect::Inspect { .. }));
    let output = done(
        &mut library,
        read,
        Outcome::Inspected {
            inspection: inspection("s1", "One"),
        },
    );
    assert!(
        effects(&output)
            .iter()
            .any(|effect| matches!(effect, Effect::WriteMeta { .. }))
    );
}

#[test]
fn a_failed_walk_keeps_what_meta_had() {
    let mut library = library();
    let meta = meta_text(&[("a.mp3", record("s1", 10.0, 5.0, "One"))]);
    let output = opened(&mut library, Caps::default(), Some(meta));
    let output = done(
        &mut library,
        walk_id(&output),
        Outcome::Failed {
            code: "io".into(),
            message: "gone".into(),
        },
    );
    assert!(!root_view(&output).unwrap().loading);
    assert_eq!(library.tracks("r").unwrap().len(), 1);
}

/// Opens a root with one track read and settled.
fn settled(library: &mut Library) {
    let meta = meta_text(&[("A/a.mp3", record("s1", 10.0, 5.0, "One"))]);
    let output = opened(library, Caps::default(), Some(meta));
    done(library, missing_id(&output), Outcome::Missing { names: vec![] });
    let output = done(
        library,
        walk_id(&output),
        Outcome::Walked {
            files: vec![file("A/a.mp3", 10.0, 5.0)],
        },
    );
    let lists = id_of(&output, |effect| matches!(effect, Effect::LoadPlaylists { .. }));
    done(library, lists, Outcome::Playlists { playlists: vec![] });
}

#[test]
fn a_tab_chosen_is_read_again_only_when_its_tracks_changed() {
    let mut library = library();
    settled(&mut library);
    let select = || Input::Intent(Intent::SelectRoot { root: "r".into() });
    let output = library.input(select());
    let walk = walk_id(&output);
    let output = done(
        &mut library,
        walk,
        Outcome::Walked {
            files: vec![file("A/a.mp3", 10.0, 5.0)],
        },
    );
    assert!(output.requests.is_empty());

    let output = library.input(select());
    let walk = walk_id(&output);
    let output = done(
        &mut library,
        walk,
        Outcome::Walked {
            files: vec![
                file("A/a.mp3", 10.0, 5.0),
                file("A/b.mp3", 1.0, 1.0),
                file("A/list.m3u", 1.0, 1.0),
            ],
        },
    );
    assert_eq!(
        notice(&output).unwrap().info,
        Some(Text::new("message.resyncing").with("name", "Music"))
    );
    assert!(effects(&output).contains(&&Effect::ReadMeta { root: "r".into() }));
    assert!(
        effects(&output)
            .iter()
            .any(|effect| matches!(effect, Effect::LoadPlaylists { .. }))
    );
    // While it is read, neither a rescan nor another check.
    let output = library.input(Input::Intent(Intent::RescanRoot { root: "r".into() }));
    assert!(output.requests.is_empty());
    let output = library.input(Input::Intent(Intent::RefreshRoot { root: "r".into() }));
    assert!(output.requests.is_empty());
}

#[test]
fn a_rescan_reads_the_root_again_and_drops_the_older_reading() {
    let mut library = library();
    settled(&mut library);
    let output = library.input(Input::Intent(Intent::RescanRoot { root: "r".into() }));
    let meta = output.requests[0].id;
    let output = done(
        &mut library,
        meta,
        Outcome::Meta {
            text: None,
            older: false,
        },
    );
    let walk = walk_id(&output);
    // The tracks are those of `.meta/` as it is now: none.
    assert_eq!(tracks_patch(&output).unwrap(), (true, vec![], vec![]));
    // Added again under the same id: the outcomes of the reading before are dropped.
    add(&mut library, Caps::default());
    let output = done(
        &mut library,
        walk,
        Outcome::Walked {
            files: vec![file("x.mp3", 1.0, 1.0)],
        },
    );
    assert!(output.requests.is_empty());
}

#[test]
fn a_root_added_again_keeps_its_view() {
    let mut library = library();
    library.input(Input::Intent(Intent::AddRoot {
        id: Some("r".into()),
        label: "Music".into(),
        caps: Caps::default(),
        view: Some(LibraryView::Files),
        expanded_albums: vec!["A".into()],
        active_row_key: Some("album:A".into()),
        activate: true,
    }));
    add(&mut library, Caps::default());
    let root = library.root("r").unwrap();
    assert_eq!(root.view, LibraryView::Files);
    assert_eq!(root.expanded_albums, vec!["A"]);
    assert_eq!(library.roots.len(), 1);
}

#[test]
fn closing_a_tab_releases_its_source_and_its_neighbour_comes_forward() {
    let mut library = library();
    for id in ["a", "b", "c"] {
        library.input(Input::Intent(Intent::AddRoot {
            id: Some(id.into()),
            label: id.into(),
            caps: Caps::default(),
            view: None,
            expanded_albums: vec![],
            active_row_key: None,
            activate: true,
        }));
    }
    library.input(Input::Intent(Intent::ActivateRoot { root: Some("b".into()) }));
    library.input(Input::Intent(Intent::ActivateRoot {
        root: Some("nope".into()),
    }));
    assert_eq!(library.active.as_deref(), Some("b"));
    let output = library.input(Input::Intent(Intent::CloseRoot { root: "b".into() }));
    assert_eq!(effects(&output), vec![&Effect::Release { root: "b".into() }]);
    assert_eq!(library.active.as_deref(), Some("c"));
    library.input(Input::Intent(Intent::CloseRoot { root: "c".into() }));
    assert_eq!(library.active.as_deref(), Some("a"));
    library.input(Input::Intent(Intent::CloseRoot { root: "a".into() }));
    assert_eq!(library.active, None);
    // Its outcomes are dropped.
    assert!(library.waiting.is_empty());
    let output = done(
        &mut library,
        1,
        Outcome::Meta {
            text: None,
            older: false,
        },
    );
    assert!(output.requests.is_empty());
}

#[test]
fn a_track_shown_opens_its_folders() {
    let mut library = library();
    settled(&mut library);
    let output = library.input(Input::Intent(Intent::ShowTrack {
        root: "r".into(),
        track: "A/a.mp3".into(),
    }));
    let root = root_view(&output).unwrap();
    assert_eq!(root.expanded_albums, vec!["A"]);
    assert_eq!(root.active_row_key.as_deref(), Some("track:A/a.mp3"));
    // A track it does not have: nothing.
    let output = library.input(Input::Intent(Intent::ShowTrack {
        root: "r".into(),
        track: "nope".into(),
    }));
    assert!(output.patches.is_empty());
}

#[test]
fn a_snapshot_sends_every_view_model_again() {
    let mut library = library();
    settled(&mut library);
    let patches = library.snapshot();
    assert!(patches.iter().any(|patch| matches!(patch, Patch::Roots { .. })));
    assert!(
        patches
            .iter()
            .any(|patch| matches!(patch, Patch::Tracks { reset: true, put, .. } if put.len() == 1))
    );
    assert!(patches.iter().any(|patch| matches!(patch, Patch::Playlists { .. })));
    assert!(patches.iter().any(|patch| matches!(patch, Patch::Notice(_))));
}

#[test]
fn a_root_with_no_id_is_given_one() {
    let mut library = library();
    let output = library.input(Input::Intent(Intent::AddRoot {
        id: None,
        label: "Music".into(),
        caps: Caps::default(),
        view: None,
        expanded_albums: vec![],
        active_row_key: None,
        activate: false,
    }));
    let root = root_view(&output).unwrap();
    assert_eq!(root.id, "1796374800000-1");
    assert!(!root.active);
}

#[test]
fn the_wire_reads_as_the_executor_writes_it() {
    let done: Done = serde_json::from_str(
        r#"{"id":3,"outcome":{"type":"inspected","inspection":{"size":1,"lastModified":2,"fullChecksum":"f","audioChecksum":"a","metadata":null}}}"#,
    )
    .unwrap();
    assert_eq!(
        done.outcome,
        Outcome::Inspected {
            inspection: Inspection {
                size: 1.0,
                last_modified: Some(2.0),
                full_checksum: "f".into(),
                audio_checksum: "a".into(),
                metadata: None,
                audio: None,
            },
        }
    );
    let listed: Listed =
        serde_json::from_str(r#"{"path":"a.mp3","size":1,"fullChecksum":"f","audioChecksum":"a"}"#).unwrap();
    assert_eq!(listed.path, "a.mp3");
    let intent: Intent = serde_json::from_str(r#"{"type":"addRoot","label":"Music","caps":{"bulk":true}}"#).unwrap();
    assert!(matches!(
        intent,
        Intent::AddRoot {
            activate: true,
            caps: Caps { bulk: true, .. },
            ..
        }
    ));
    let effect = serde_json::to_string(&Effect::Inspect {
        root: "r".into(),
        path: "a".into(),
        known: None,
    })
    .unwrap();
    assert_eq!(effect, r#"{"type":"inspect","root":"r","path":"a","known":null}"#);
}

#[test]
fn what_the_modules_not_moved_record_is_kept_and_written_when_asked() {
    let mut library = library();
    settled(&mut library);
    let mut edited = library.tracks("r").unwrap()[0].clone();
    edited.metadata.title = "Edited".into();
    let added = Track {
        id: "A/b.mp3".into(),
        relative_path: "A/b.mp3".into(),
        ..Track::default()
    };
    let mut records = Ordered::default();
    records.set("A/a.mp3", record("s9", 10.0, 5.0, "Edited"));
    let output = library.input(Input::Intent(Intent::Record {
        root: "r".into(),
        put: vec![edited, added],
        removed: vec![],
        records,
        records_removed: vec![],
        artists: Some(None),
        playlists: Some(vec![]),
    }));
    assert!(output.patches.is_empty(), "the interfaces have it already");
    let tracks = library.tracks("r").unwrap();
    assert_eq!(tracks[0].metadata.title, "Edited");
    assert_eq!(tracks.len(), 2);
    library.input(Input::Intent(Intent::Record {
        root: "r".into(),
        put: vec![],
        removed: vec!["A/b.mp3".into()],
        records: Ordered::default(),
        records_removed: vec!["A/a.mp3".into()],
        artists: None,
        playlists: None,
    }));
    assert_eq!(library.tracks("r").unwrap().len(), 1);
    assert!(library.meta_snapshot("r").unwrap().tracks.0.is_empty());
    let output = library.input(Input::Intent(Intent::FlushMeta { root: "r".into() }));
    assert!(matches!(effects(&output)[..], [Effect::WriteMeta { .. }]));
}

#[test]
fn a_tracks_patch_carries_their_records() {
    let mut library = library();
    let output = opened(&mut library, Caps::default(), None);
    let Some(Patch::Tracks { meta, .. }) = output
        .patches
        .iter()
        .find(|patch| matches!(patch, Patch::Tracks { .. }))
    else {
        panic!("the tracks");
    };
    assert_eq!(
        meta.as_ref().map(|meta| meta.tracks.0.len()),
        Some(0),
        "the whole snapshot on a reset"
    );
    done(&mut library, missing_id(&output), Outcome::Missing { names: vec![] });
    let output = done(
        &mut library,
        walk_id(&output),
        Outcome::Walked {
            files: vec![file("a.mp3", 1.0, 1.0)],
        },
    );
    let read = id_of(&output, |effect| matches!(effect, Effect::Inspect { .. }));
    let output = done(
        &mut library,
        read,
        Outcome::Inspected {
            inspection: inspection("s1", "One"),
        },
    );
    let Some(Patch::Tracks { records, meta, .. }) = output
        .patches
        .iter()
        .find(|patch| matches!(patch, Patch::Tracks { .. }))
    else {
        panic!("the tracks");
    };
    assert!(meta.is_none());
    assert_eq!(records.get("a.mp3").map(|record| record.checksum.as_str()), Some("s1"));
}
