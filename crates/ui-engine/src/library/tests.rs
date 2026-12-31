//! The library's reading, as `roots.ts` does it: inputs in, effects and patches out.

use super::*;
use crate::domain::lists::{ListKind, SmartList};
use crate::domain::order::Repeat;
use crate::domain::queue::{PlaybackQueue, QueueItem};
use crate::domain::roles::Role;
use crate::domain::types::{Classification, Ordered, TreeRow};
use crate::domain::views::ViewLabels;
use std::collections::HashSet;
use std::sync::{Arc, Mutex};

/// A clock the test moves.
struct Fixed(Arc<Mutex<f64>>);

impl Clock for Fixed {
    fn now(&self) -> f64 {
        *self.0.lock().unwrap()
    }

    fn random(&self, bytes: &mut [u8; 16]) {
        bytes.fill(0xab);
    }
}

/// 2026-12-04T09:00:00.000Z.
const NOW: f64 = 1_796_374_800_000.0;

/// Text sorted without case: enough for these tests (the collators have their own).
struct Plain;

impl crate::text::Collator for Plain {
    fn compare(&self, left: &str, right: &str, _locale: &str) -> std::cmp::Ordering {
        left.to_lowercase().cmp(&right.to_lowercase())
    }
}

/// A library whose tree shows the songs (as most tests here look at them; off by default).
fn library() -> Library {
    let mut library = bare_library();
    library.prefer(PreferencesChange {
        songs_in_folders: Some(true),
        songs_in_views: Some(true),
        ..PreferencesChange::default()
    });
    library
}

/// A library with the default preferences, not yet restored.
fn bare_library() -> Library {
    Library::new(Box::new(Fixed(Arc::new(Mutex::new(NOW)))), Box::new(Plain))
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
    assert!(effects(&output).contains(&&Effect::ReadPlaylists {
        root: "r".into(),
        paths: vec!["A/notes.m3u8".into()],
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
    assert_eq!(written.tracks.len(), 2);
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
        effects(&output)
            .into_iter()
            .filter(|effect| !matches!(effect, Effect::Wait { .. }))
            .collect::<Vec<_>>(),
        vec![&Effect::ReadPlaylists {
            root: "r".into(),
            paths: vec![],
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
                classification: Some(Classification {
                    bpm: Some(124.0),
                    ..Classification::default()
                }),
            }]),
        },
    );
    assert!(
        !effects(&output)
            .iter()
            .any(|effect| matches!(effect, Effect::Inspect { .. }))
    );
    assert_eq!(library.tracks("r").unwrap()[0].metadata.title, "Listed");
    let classified = library.tracks("r").unwrap()[0].classification.clone();
    assert_eq!(
        classified.and_then(|found| found.bpm),
        Some(124.0),
        "the service's classification"
    );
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
                classification: None,
            }]),
        },
    );
    assert_eq!(library.tracks("r").unwrap()[0].metadata.title, "Mine");
}

#[test]
fn a_song_listed_unchanged_takes_its_classification() {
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
    done(
        &mut library,
        list,
        Outcome::Listed {
            tracks: Some(vec![Listed {
                path: "a.mp3".into(),
                inspection: inspection("s1", "One"),
                classification: Some(Classification {
                    camelot: Some("8A".into()),
                    ..Classification::default()
                }),
            }]),
        },
    );
    let track = &library.tracks("r").unwrap()[0];
    assert_eq!(track.metadata.title, "One", "not read again");
    assert_eq!(
        track.classification.as_ref().and_then(|found| found.camelot.as_deref()),
        Some("8A")
    );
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
    let lists = id_of(&output, |effect| matches!(effect, Effect::ReadPlaylists { .. }));
    done(library, lists, Outcome::Texts { texts: vec![] });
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
            .any(|effect| matches!(effect, Effect::ReadPlaylists { .. }))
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
        active_row_key: Some("folder:A".into()),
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
    let output = library.input(Input::Intent(Intent::CloseRoot {
        root: "b".into(),
        sure: false,
    }));
    assert_eq!(effects(&output), vec![&Effect::Release { root: "b".into() }]);
    assert_eq!(library.active.as_deref(), Some("c"));
    library.input(Input::Intent(Intent::CloseRoot {
        root: "c".into(),
        sure: false,
    }));
    assert_eq!(library.active.as_deref(), Some("a"));
    library.input(Input::Intent(Intent::CloseRoot {
        root: "a".into(),
        sure: false,
    }));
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
    // In a view (a new root's: Albums by artist), the groups above it.
    let output = library.input(Input::Intent(Intent::ShowTrack {
        root: "r".into(),
        track: "A/a.mp3".into(),
        details: false,
    }));
    let root = root_view(&output).unwrap();
    assert_eq!(root.view, LibraryView::AlbumsByArtist);
    assert_eq!(root.expanded_albums.len(), 2, "its artist and its album");
    // In Files, its folders.
    library.input(Input::Intent(Intent::SetView {
        view: LibraryView::Files,
    }));
    library.input(Input::Intent(Intent::ShowTrack {
        root: "r".into(),
        track: "A/a.mp3".into(),
        details: true,
    }));
    let root = library.root("r").unwrap();
    assert_eq!(root.view, LibraryView::Files);
    assert!(
        root.expanded_albums.contains(&"A".to_string()),
        "another view's groups stay"
    );
    assert_eq!(root.active_row_key.as_deref(), Some("track:A/a.mp3"));
    // A track it does not have: nothing.
    let output = library.input(Input::Intent(Intent::ShowTrack {
        root: "r".into(),
        track: "nope".into(),
        details: false,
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
    let intent: Intent = serde_json::from_str(
        r#"{"type":"saveTags","job":4,"root":"r","items":[{"track":"t","metadata":{"title":"T","artist":"","album":"","year":"","genre":"","trackNumber":"","coverDataUrl":null}}],"scope":"mine"}"#,
    )
    .unwrap();
    assert!(
        matches!(intent, Intent::SaveTags { job: 4, scope: Scope::Mine, ref items, .. } if items[0].metadata.title == "T")
    );
    let patches = serde_json::to_string(&[
        Patch::Writing(Writing {
            at: 1,
            total: 2,
            name: "a.mp3".into(),
        }),
        Patch::JobDone {
            job: 4,
            ok: true,
            stale: false,
        },
    ])
    .unwrap();
    assert_eq!(
        patches,
        r#"[{"part":"writing","at":1,"total":2,"name":"a.mp3"},{"part":"jobDone","job":4,"ok":true,"stale":false}]"#
    );
}

/// Tracks changed in place, as a test sets them up (no module writes through the engine but its
/// own any more: P3).
fn put(library: &mut Library, tracks: Vec<Track>) {
    library.indexes.remove("r");
    library.shelf_dirty = true;
    let root = library.root_mut("r").unwrap();
    for track in tracks {
        if let Some(one) = root.tracks.iter_mut().find(|one| one.id == track.id) {
            *one = track;
        }
    }
}

#[test]
fn an_artists_picture_is_kept_said_and_written_when_asked() {
    let mut library = library();
    settled(&mut library);
    let output = library.input(Input::Intent(Intent::ArtistPicture {
        root: "r".into(),
        artist: "AC/DC".into(),
        picture: Some("jackbird-cover:abc.jpg".into()),
    }));
    let artists = output
        .patches
        .iter()
        .find_map(|patch| match patch {
            Patch::Artists { artists, .. } => artists.clone(),
            _ => None,
        })
        .expect("said");
    assert_eq!(artists.len(), 1);
    assert_eq!(library.meta_snapshot("r").unwrap().artists, Some(artists));
    let output = library.input(Input::Intent(Intent::FlushMeta { root: "r".into() }));
    assert!(matches!(effects(&output)[..], [Effect::WriteMeta { .. }]));
    // Taken away.
    library.input(Input::Intent(Intent::ArtistPicture {
        root: "r".into(),
        artist: "AC/DC".into(),
        picture: None,
    }));
    assert!(library.meta_snapshot("r").unwrap().artists.as_ref().unwrap().is_empty());
}

#[test]
fn a_root_read_whole_sends_its_artists_pictures_not_its_meta() {
    let mut library = library();
    let mut artists = Ordered::default();
    artists.set("ac/dc", "cover:acdc.jpg".to_string());
    let meta = serialize_meta_snapshot(&MetaSnapshot {
        version: 1,
        tracks: Ordered::default(),
        artists: Some(artists.clone()),
    });
    let output = opened(&mut library, Caps::default(), Some(meta));
    let tracks = output
        .patches
        .iter()
        .position(|patch| matches!(patch, Patch::Tracks { reset: true, .. }));
    let pictures = output.patches.iter().position(
        |patch| matches!(patch, Patch::Artists { root, artists: Some(sent) } if root == "r" && *sent == artists),
    );
    assert!(tracks.is_some() && pictures.is_some(), "{:?}", output.patches);
    // Read without pictures, a root sends none.
    let mut library = self::library();
    let output = opened(&mut library, Caps::default(), None);
    assert!(
        !output
            .patches
            .iter()
            .any(|patch| matches!(patch, Patch::Artists { .. }))
    );
}

// The shelf (P2, step 3): the tree, Details, the selection and the keys.

/// A root read whole, listed by its folders: A/a, A/b, B/c and a song at its top.
fn shelf_root(library: &mut Library) {
    shelf_root_with(library, Caps::default());
}

fn shelf_root_with(library: &mut Library, caps: Caps) {
    let paths = ["A/a.mp3", "A/b.mp3", "B/c.mp3", "top.mp3"];
    let records: Vec<(&str, MetaRecord)> = paths
        .iter()
        .map(|path| (*path, record(path, 10.0, 5.0, path)))
        .collect();
    let output = opened(library, caps, Some(meta_text(&records)));
    done(library, missing_id(&output), Outcome::Missing { names: vec![] });
    let output = done(
        library,
        walk_id(&output),
        Outcome::Walked {
            files: paths.iter().map(|path| file(path, 10.0, 5.0)).collect(),
        },
    );
    let lists = id_of(&output, |effect| matches!(effect, Effect::ReadPlaylists { .. }));
    done(library, lists, Outcome::Texts { texts: vec![] });
    library.input(intent(Intent::SetView {
        view: LibraryView::Files,
    }));
}

fn intent(intent: Intent) -> Input {
    Input::Intent(intent)
}

fn shelf(output: &Output) -> Option<&ShelfPatch> {
    output.patches.iter().find_map(|patch| match patch {
        Patch::Shelf(shelf) => Some(&**shelf),
        _ => None,
    })
}

fn keys(rows: &[TreeRow]) -> Vec<&str> {
    rows.iter().map(|row| row.key.as_str()).collect()
}

/// The queue an output sent: its tracks' ids and the current one's place.
fn played(output: &Output) -> Option<(Vec<String>, u32)> {
    output.patches.iter().find_map(|patch| match patch {
        Patch::Queue(view) => Some((
            view.queue
                .iter()
                .flat_map(|queue| &queue.items)
                .map(|item| item.track_id.clone())
                .collect(),
            view.index,
        )),
        _ => None,
    })
}

/// What an output asked of the interface's player.
fn player_acts(output: &Output) -> Vec<PlayerAct> {
    output
        .patches
        .iter()
        .filter_map(|patch| match patch {
            Patch::Player { act } => Some(*act),
            _ => None,
        })
        .collect()
}

fn selected(library: &Library) -> (Vec<String>, Option<String>) {
    let root = library.root("r").unwrap();
    (root.selected.clone(), root.anchor.clone())
}

#[test]
fn the_shelf_lays_out_the_active_root_and_sends_what_changed() {
    let mut library = library();
    shelf_root(&mut library);
    let output = library.input(intent(Intent::ToggleFolder { folder: "A".into() }));
    let patch = shelf(&output).expect("the folder opened");
    let rows = patch.rows.as_ref().unwrap();
    assert!(keys(rows).contains(&"track:A/a.mp3"));
    assert!(!keys(rows).contains(&"track:B/c.mp3"));
    assert_eq!(patch.root.as_deref(), Some("r"));
    assert!(
        patch.scope.is_none() && patch.albums.is_none(),
        "Details shows the whole root still: not sent again"
    );
    // Nothing changed: no patch.
    let output = library.input(intent(Intent::SetView {
        view: LibraryView::Files,
    }));
    assert!(shelf(&output).is_none());
    // A snapshot sends every part.
    let patches = library.snapshot();
    let whole = patches.iter().find_map(|patch| match patch {
        Patch::Shelf(shelf) => Some(shelf),
        _ => None,
    });
    let whole = whole.expect("the shelf");
    let scope = whole.scope.as_ref().unwrap();
    assert!(scope.whole && !scope.ordered);
    assert!(
        scope.track_ids.is_empty(),
        "not in an order of its own: its albums name its tracks"
    );
    assert_eq!(whole.albums.as_ref().unwrap().len(), 1, "one album without a title");
    assert_eq!(album_ids(whole).len(), 4);
    assert!(whole.lists.as_ref().unwrap().is_empty());
    assert!(whole.levels.is_some() && whole.crumbs.is_some());
}

#[test]
fn a_folder_made_current_scopes_details_and_its_crumbs() {
    let mut library = library();
    shelf_root(&mut library);
    let output = library.input(intent(Intent::CurrentRow {
        row: Some("folder:A".into()),
    }));
    let patch = shelf(&output).unwrap();
    let scope = patch.scope.as_ref().unwrap();
    assert_eq!(scope.label, "A");
    assert_eq!(album_ids(patch), vec!["A/a.mp3", "A/b.mp3"]);
    assert!(patch.crumbs.is_some());
    // Back to the whole root.
    let output = library.input(intent(Intent::CurrentRow { row: None }));
    assert_eq!(album_ids(shelf(&output).unwrap()).len(), 4);
}

/// The tracks a shelf patch's albums name, in their order.
fn album_ids(patch: &ShelfPatch) -> Vec<&str> {
    let albums = patch.albums.as_ref().expect("its albums");
    albums
        .iter()
        .flat_map(|album| &album.discs)
        .flat_map(|disc| &disc.track_ids)
        .map(String::as_str)
        .collect()
}

#[test]
fn details_albums_are_grouped_again_when_a_track_changes_in_the_same_scope() {
    let mut library = library();
    shelf_root(&mut library);
    let root = library.roots.iter_mut().find(|root| root.id == "r").unwrap();
    root.tracks[0].metadata.album = "Another".into();
    let id = root.tracks[0].id.clone();
    root.touch([&id]);
    let output = library.input(intent(Intent::ToggleFolder { folder: "A".into() }));
    let patch = shelf(&output).unwrap();
    assert!(patch.scope.is_none(), "the same tracks in scope");
    assert_eq!(patch.albums.as_ref().expect("grouped again").len(), 2);
}

#[test]
fn clicks_select_tracks_in_the_trees_order() {
    let mut library = library();
    shelf_root(&mut library);
    library.input(intent(Intent::ToggleFolder { folder: "A".into() }));
    library.input(intent(Intent::Pick {
        track: "A/a.mp3".into(),
        range: false,
    }));
    let output = library.input(intent(Intent::Pick {
        track: "top.mp3".into(),
        range: true,
    }));
    // A/a, A/b and the top's song, as the tree shows them (B closed).
    let root = root_view(&output).unwrap();
    assert_eq!(root.selected, vec!["A/a.mp3", "A/b.mp3", "top.mp3"]);
    assert_eq!(root.anchor.as_deref(), Some("A/a.mp3"));
    // A disc's box: all of them off.
    library.input(intent(Intent::PickMany {
        tracks: vec!["A/a.mp3".into(), "A/b.mp3".into(), "top.mp3".into()],
        on: false,
    }));
    assert_eq!(selected(&library), (vec![], None));
    library.input(intent(Intent::PickMany {
        tracks: vec!["B/c.mp3".into()],
        on: true,
    }));
    assert_eq!(selected(&library).0, vec!["B/c.mp3"]);
    library.input(intent(Intent::ClearSelection));
    assert_eq!(selected(&library), (vec![], None));
}

#[test]
fn the_trees_keys_move_open_pick_and_play() {
    let mut library = library();
    shelf_root(&mut library);
    let key = |library: &mut Library, key: &str, shift: bool| {
        library.input(intent(Intent::TreeKey {
            key: key.into(),
            shift,
            levels: false,
        }))
    };
    key(&mut library, "ArrowDown", false);
    assert_eq!(library.root("r").unwrap().active_row_key.as_deref(), Some("folder:A"));
    key(&mut library, "ArrowRight", false);
    assert_eq!(library.root("r").unwrap().expanded_albums, vec!["A"]);
    key(&mut library, "ArrowDown", false);
    assert_eq!(
        library.root("r").unwrap().active_row_key.as_deref(),
        Some("track:A/a.mp3")
    );
    key(&mut library, " ", false);
    assert_eq!(selected(&library).0, vec!["A/a.mp3"]);
    key(&mut library, "ArrowDown", false);
    let output = key(&mut library, "Enter", false);
    let (ids, index) = played(&output).expect("its folder played from it");
    assert_eq!((ids, index), (vec!["A/b.mp3".to_string()], 0));
    assert_eq!(player_acts(&output), vec![PlayerAct::Play]);
    // On a phone's levels: the arrow into a folder enters it.
    let mut library = self::library();
    shelf_root(&mut library);
    library.input(intent(Intent::CurrentRow {
        row: Some("folder:B".into()),
    }));
    library.input(intent(Intent::TreeKey {
        key: "ArrowRight".into(),
        shift: false,
        levels: true,
    }));
    assert_eq!(library.root("r").unwrap().expanded_albums, vec!["B"]);
    library.input(intent(Intent::TreeKey {
        key: "ArrowLeft".into(),
        shift: false,
        levels: true,
    }));
    assert!(library.root("r").unwrap().expanded_albums.is_empty());
}

#[test]
fn what_plays_becomes_the_queue() {
    let mut library = library();
    shelf_root(&mut library);
    let play = |library: &mut Library, row: Option<&str>, track: Option<&str>, how| {
        library.input(intent(Intent::Play {
            row: row.map(String::from),
            track: track.map(String::from),
            how,
        }))
    };
    // Queued into an empty queue: it becomes the queue, its first track loaded paused.
    let output = play(&mut library, Some("folder:A"), None, How::Next);
    assert_eq!(played(&output), Some((vec!["A/a.mp3".into(), "A/b.mp3".into()], 0)));
    let view = library.queue_view();
    assert_eq!(view.cue.as_deref(), Some("r:A/a.mp3"));
    assert_eq!(view.label, Some(Text::plain("A")));
    assert_eq!(view.upcoming, vec![1]);
    assert!(view.has_next && !view.has_previous);
    // At the end, after the ones queued; the queue keeps its name.
    play(&mut library, Some("folder:B"), None, How::End);
    let view = library.queue_view();
    let ids: Vec<&str> = view
        .queue
        .as_ref()
        .unwrap()
        .items
        .iter()
        .map(|item| item.track_id.as_str())
        .collect();
    assert_eq!(ids, vec!["A/a.mp3", "A/b.mp3", "B/c.mp3"]);
    assert_eq!(view.label, Some(Text::plain("A")));
    assert_eq!(
        view.cue.as_deref(),
        Some("r:A/a.mp3"),
        "still paused: two additions do not start it"
    );
    // Details' track played while tracks are queued on purpose: the person is asked first.
    let output = play(&mut library, None, Some("B/c.mp3"), How::Play);
    assert_eq!(
        played(&output).map(|(ids, _)| ids.len()),
        Some(3),
        "the queue as it was"
    );
    assert!(library.queue_view().asking);
    // Kept: the disc comes in as the track playing, the queued ones still next.
    let output = library.input(intent(Intent::AnswerReplace {
        choice: Some(Replace::Keep),
    }));
    let (ids, index) = played(&output).unwrap();
    assert_eq!(ids[index as usize], "B/c.mp3");
    assert_eq!(index, 1, "after the track that was current");
    assert_eq!(player_acts(&output), vec![PlayerAct::Play]);
    let view = library.queue_view();
    assert!(!view.asking && view.cue.is_none());
    // The track playing clicked again: it pauses or resumes.
    let output = play(&mut library, None, Some("B/c.mp3"), How::Play);
    assert_eq!(player_acts(&output), vec![PlayerAct::Toggle]);
    // A row it does not show, a track not in it: nothing.
    let before = library.queue_view();
    play(&mut library, Some("track:A/a.mp3"), None, How::Play);
    play(&mut library, None, Some("nope"), How::Play);
    assert_eq!(library.queue_view(), before);
}

#[test]
fn the_queue_goes_on_in_its_order_and_repeats() {
    let mut library = library();
    shelf_root(&mut library);
    let tracks: Vec<String> = ["A/a.mp3", "A/b.mp3", "B/c.mp3"].map(String::from).to_vec();
    let output = library.input(intent(Intent::PlayTracks {
        root: "r".into(),
        tracks: tracks.clone(),
        at: 0,
        label: "Mine".into(),
        toggle: true,
        shuffle: false,
    }));
    assert_eq!(played(&output), Some((tracks.clone(), 0)));
    assert_eq!(library.queue_view().label, Some(Text::plain("Mine")));
    library.input(intent(Intent::Playing { on: true }));
    library.input(intent(Intent::QueueNext));
    assert_eq!(library.queue_view().index, 1);
    library.input(intent(Intent::QueuePrevious));
    assert_eq!(library.queue_view().index, 0);
    // A track ended: the next one; the last one ended: the music stops there.
    library.input(intent(Intent::TrackEnded));
    assert_eq!(library.queue_view().index, 1);
    library.input(intent(Intent::QueueAt { at: 2 }));
    let view = library.queue_view();
    assert!(view.index == 2 && !view.has_next && view.upcoming.is_empty());
    let output = library.input(intent(Intent::TrackEnded));
    assert!(player_acts(&output).is_empty() && library.queue_view().index == 2);
    // Repeating all: round to the first; repeating one: the same again.
    library.input(intent(Intent::TurnRepeat));
    let view = library.queue_view();
    // Round again: the first, the second, then the last once more.
    assert_eq!(
        (view.repeat, view.upcoming.clone(), view.has_next),
        (Repeat::All, vec![0, 1, 2], true)
    );
    library.input(intent(Intent::TrackEnded));
    assert_eq!(library.queue_view().index, 0);
    library.input(intent(Intent::TurnRepeat));
    let output = library.input(intent(Intent::TrackEnded));
    assert_eq!(player_acts(&output), vec![PlayerAct::Restart]);
    // The next key still moves on, repeating one.
    library.input(intent(Intent::QueueNext));
    assert_eq!(library.queue_view().index, 1);
    // The current one chosen: it pauses or resumes; another plays.
    let output = library.input(intent(Intent::QueueAt { at: 1 }));
    assert_eq!(player_acts(&output), vec![PlayerAct::Toggle]);
    // The player went on by itself to the next one it had.
    library.input(intent(Intent::QueueAdvanced { at: 2 }));
    assert_eq!(library.queue_view().index, 2);
}

#[test]
fn the_queue_is_edited_and_follows_the_library() {
    let mut library = library();
    shelf_root(&mut library);
    let tracks: Vec<String> = ["A/a.mp3", "A/b.mp3", "B/c.mp3", "top.mp3"].map(String::from).to_vec();
    // From a song of them: the others suggested.
    library.input(intent(Intent::PlayTracks {
        root: "r".into(),
        tracks,
        at: 0,
        label: String::new(),
        toggle: true,
        shuffle: false,
    }));
    assert_eq!(library.queue_view().label, None);
    let ids = |library: &Library| -> Vec<String> {
        library.queue_view().queue.map_or(Vec::new(), |queue| {
            queue.items.into_iter().map(|item| item.track_id).collect()
        })
    };
    library.input(intent(Intent::MoveInQueue {
        from: 3,
        to: 1,
        queued: Some(true),
    }));
    assert_eq!(ids(&library), vec!["A/a.mp3", "top.mp3", "A/b.mp3", "B/c.mp3"]);
    library.input(intent(Intent::RemoveFromQueue { at: 2 }));
    assert_eq!(ids(&library), vec!["A/a.mp3", "top.mp3", "B/c.mp3"]);
    library.input(intent(Intent::MarkInQueue { at: 1, queued: false }));
    assert_eq!(library.queue_view().queue.unwrap().items[1].queued, None);
    library.input(intent(Intent::QueueAt { at: 1 }));
    library.input(intent(Intent::ClearPlayed));
    assert_eq!(ids(&library), vec!["top.mp3", "B/c.mp3"]);
    // A track deleted from the library leaves the queue; the current one gone, the next is
    // current, paused as the music was.
    library.input(intent(Intent::TracksGone {
        root: "r".into(),
        tracks: vec!["top.mp3".into()],
    }));
    let view = library.queue_view();
    assert_eq!(ids(&library), vec!["B/c.mp3"]);
    assert_eq!(view.cue.as_deref(), Some("r:B/c.mp3"));
    // Mixed: the queue loses its name; emptied: nothing plays.
    library.input(intent(Intent::ShuffleQueue));
    assert_eq!(library.queue_view().label, None);
    library.input(intent(Intent::ClearQueue));
    assert!(library.queue_view().queue.is_none());
    // Another frame's queue, then a closed root's tracks leave it.
    library.input(intent(Intent::SetQueue {
        queue: Some(PlaybackQueue {
            items: vec![QueueItem {
                root_id: "r".into(),
                track_id: "A/a.mp3".into(),
                ..QueueItem::default()
            }],
            source_label: "Theirs".into(),
        }),
        index: 0,
        repeat: Repeat::One,
    }));
    let view = library.queue_view();
    assert_eq!((view.label, view.repeat), (Some(Text::plain("Theirs")), Repeat::One));
    // Its song in the queue: asked first, and left open when the answer is no.
    library.input(intent(Intent::CloseRoot {
        root: "r".into(),
        sure: false,
    }));
    let view = library.queue_view();
    assert_eq!(
        view.closing,
        Some(Closing {
            root: "r".into(),
            songs: 1,
            playing: true,
        })
    );
    assert!(view.queue.is_some());
    library.input(intent(Intent::AnswerClose { close: false }));
    let view = library.queue_view();
    assert_eq!((view.closing, view.queue.is_some()), (None, true));
    // Yes: closed, its song out of the queue.
    library.input(intent(Intent::CloseRoot {
        root: "r".into(),
        sure: false,
    }));
    library.input(intent(Intent::AnswerClose { close: true }));
    let view = library.queue_view();
    assert!(view.queue.is_none() && view.closing.is_none());
    assert!(library.roots.is_empty());
}

#[test]
fn a_disc_waiting_replaces_the_queue_once_it_is_saved() {
    let mut library = library();
    shelf_root(&mut library);
    library.input(intent(Intent::Play {
        row: Some("folder:A".into()),
        track: None,
        how: How::End,
    }));
    library.input(intent(Intent::PlayTracks {
        root: "r".into(),
        tracks: vec!["B/c.mp3".into()],
        at: 0,
        label: "B".into(),
        toggle: false,
        shuffle: false,
    }));
    assert!(library.queue_view().asking);
    // Saved first: the dialog closed unsaved, nothing plays.
    library.input(intent(Intent::AnswerReplace {
        choice: Some(Replace::Save),
    }));
    library.input(intent(Intent::OpenPlaylistDialog {
        mode: PlaylistMode::Queue,
        root: Some("r".into()),
        tracks: Vec::new(),
        path: None,
        name: String::new(),
        label: String::new(),
        sub: false,
    }));
    library.input(intent(Intent::ClosePlaylistDialog));
    assert_eq!(library.queue_view().label, Some(Text::plain("A")));
    // Asked again, saved: the playlist holds the queue's songs, then the disc plays.
    library.input(intent(Intent::PlayTracks {
        root: "r".into(),
        tracks: vec!["B/c.mp3".into()],
        at: 0,
        label: "B".into(),
        toggle: false,
        shuffle: false,
    }));
    library.input(intent(Intent::AnswerReplace {
        choice: Some(Replace::Save),
    }));
    library.input(intent(Intent::OpenPlaylistDialog {
        mode: PlaylistMode::Queue,
        root: Some("r".into()),
        tracks: Vec::new(),
        path: None,
        name: String::new(),
        label: String::new(),
        sub: false,
    }));
    library.input(intent(Intent::PlaylistName { name: "Saved".into() }));
    let output = library.input(intent(Intent::SubmitPlaylist { job: 5 }));
    let stat = id_of(&output, |effect| matches!(effect, Effect::Stat { .. }));
    let output = done(&mut library, stat, Outcome::Stat { found: false });
    let write = output
        .requests
        .iter()
        .find_map(|request| match &request.effect {
            Effect::WritePlaylist { text, .. } => Some((request.id, text.clone())),
            _ => None,
        })
        .expect("the playlist written");
    assert!(write.1.contains("A/a.mp3") && write.1.contains("A/b.mp3"));
    let output = done(&mut library, write.0, Outcome::Finished);
    assert_eq!(job_done(&output), Some((5, true, false)));
    let view = library.queue_view();
    assert_eq!(view.label, Some(Text::plain("B")));
    assert_eq!(played(&output).map(|(ids, _)| ids), Some(vec!["B/c.mp3".to_string()]));
}

#[test]
fn a_click_opens_a_folder_that_closes_as_the_row_leaves_it() {
    let mut library = library();
    shelf_root(&mut library);
    library.input(intent(Intent::FollowRow { row: "folder:A".into() }));
    assert_eq!(library.root("r").unwrap().expanded_albums, vec!["A"]);
    library.input(intent(Intent::FollowRow { row: "folder:B".into() }));
    assert_eq!(library.root("r").unwrap().expanded_albums, vec!["B"]);
    // Its caret keeps it open.
    library.input(intent(Intent::ToggleFolder { folder: "B".into() }));
    library.input(intent(Intent::ToggleFolder { folder: "B".into() }));
    library.input(intent(Intent::FollowRow {
        row: "track:top.mp3".into(),
    }));
    assert_eq!(library.root("r").unwrap().expanded_albums, vec!["B"]);
}

#[test]
fn a_phones_levels_enter_and_leave() {
    let mut library = library();
    shelf_root(&mut library);
    let output = library.input(intent(Intent::EnterLevel { row: "folder:A".into() }));
    let patch = shelf(&output).unwrap();
    let levels = patch.levels.as_ref().unwrap();
    assert_eq!(keys(&levels.open), vec!["folder:A"]);
    assert_eq!(keys(&levels.rows), vec!["track:A/a.mp3", "track:A/b.mp3"]);
    library.input(intent(Intent::LeaveLevel {
        row: "folder:A".into(),
        keep: false,
    }));
    let root = library.root("r").unwrap();
    assert!(root.expanded_albums.is_empty() && root.active_row_key.is_none());
    // Left keeping the current row: the level closes, what was chosen inside it stays current.
    library.input(intent(Intent::EnterLevel { row: "folder:A".into() }));
    library.input(intent(Intent::CurrentRow {
        row: Some("track:A/b.mp3".into()),
    }));
    library.input(intent(Intent::LeaveLevel {
        row: "folder:A".into(),
        keep: true,
    }));
    let root = library.root("r").unwrap();
    assert!(root.expanded_albums.is_empty());
    assert_eq!(root.active_row_key.as_deref(), Some("track:A/b.mp3"));
    // Details still finds it in its folder, closed as it is: not the whole root.
    let crumbs = library.shelf_of().crumbs;
    assert_eq!(crumbs.last().and_then(|crumb| crumb.key.as_deref()), Some("folder:A"));
    library.input(intent(Intent::EnterLevel { row: "folder:A".into() }));
    library.input(intent(Intent::LeaveLevel {
        row: "folder:A".into(),
        keep: true,
    }));
    assert_eq!(library.root("r").unwrap().active_row_key.as_deref(), Some("folder:A"));
    library.input(intent(Intent::LeaveLevel {
        row: "folder:A".into(),
        keep: false,
    }));
    // A row it does not have: nothing.
    library.input(intent(Intent::EnterLevel { row: "nope".into() }));
    library.input(intent(Intent::LeaveLevel {
        row: "nope".into(),
        keep: false,
    }));
    assert!(library.root("r").unwrap().active_row_key.is_none());
}

#[test]
fn the_settings_hide_the_songs_and_a_view_groups_them() {
    let mut library = library();
    shelf_root(&mut library);
    library.input(intent(Intent::ToggleFolder { folder: "A".into() }));
    let output = library.input(intent(Intent::Prefer(PreferencesChange {
        songs_in_folders: Some(false),
        ..PreferencesChange::default()
    })));
    let rows = shelf(&output).unwrap().rows.clone().unwrap();
    assert_eq!(keys(&rows), vec!["folder:A", "folder:B"]);
    // Albums: one group without a title; a track's album shown.
    library.input(intent(Intent::GoToGroup {
        track: "A/a.mp3".into(),
        group: Group::Album,
    }));
    let root = library.root("r").unwrap();
    assert_eq!(root.view, LibraryView::Albums);
    assert!(root.active_row_key.as_deref().unwrap().starts_with("@album:"));
    // Its artist: in Albums by artist, by the album's artist there.
    library.input(intent(Intent::GoToGroup {
        track: "A/a.mp3".into(),
        group: Group::Artist,
    }));
    let root = library.root("r").unwrap();
    assert_eq!(root.view, LibraryView::AlbumsByArtist);
    assert!(root.active_row_key.as_deref().unwrap().starts_with("@artist:"));
    // A view kept as Artists (no more, 2026-12-17) reads as Albums by artist.
    assert_eq!(
        serde_json::from_str::<LibraryView>("\"artists\"").unwrap(),
        LibraryView::AlbumsByArtist
    );
    // Albums by artist: one artist open at a time.
    library.input(intent(Intent::SetView {
        view: LibraryView::AlbumsByArtist,
    }));
    let top = library.root("r").unwrap().expanded_albums.clone();
    library.input(intent(Intent::FollowRow { row: "@artist:".into() }));
    assert_ne!(library.root("r").unwrap().expanded_albums, top);
}

#[test]
fn the_lists_view_shows_its_cards() {
    let mut library = library();
    shelf_root(&mut library);
    let output = library.input(intent(Intent::SetView {
        view: LibraryView::Playlists,
    }));
    let lists = shelf(&output).unwrap().lists.clone().unwrap();
    assert!(!lists.is_empty(), "All songs, at least");
    let output = library.input(intent(Intent::CurrentRow {
        row: Some(lists[0].key.clone()),
    }));
    assert!(shelf(&output).is_some());
}

#[test]
fn the_lists_view_has_automatic_lists_once_songs_are_classified() {
    let mut library = library();
    shelf_root(&mut library);
    library.input(intent(Intent::Settings(Settings {
        labels: ViewLabels {
            all_songs: "All songs".into(),
            by_tempo: "By tempo".into(),
            by_key: "By key".into(),
            unclassified: "Not classified yet".into(),
            ..ViewLabels::default()
        },
        ..Settings::default()
    })));
    let output = library.input(intent(Intent::SetView {
        view: LibraryView::Playlists,
    }));
    let autos = |rows: &[TreeRow]| -> Vec<String> {
        rows.iter()
            .filter(|row| row.key.starts_with("@auto:") && row.depth == 0)
            .map(|row| format!("{} {}", row.label, row.meta.clone().unwrap_or_default()))
            .collect()
    };
    let rows = shelf(&output).unwrap().rows.clone().unwrap();
    assert!(autos(&rows).is_empty(), "none while nothing is classified");
    // A/a at 128 in 8A, B/c at 100 in 5A, A/b tagged 95 (not classified), top.mp3 nothing.
    let mut tracks: Vec<Track> = library.tracks("r").unwrap().to_vec();
    let classified = |bpm: f64, camelot: &str| {
        Some(Classification {
            bpm: Some(bpm),
            camelot: Some(camelot.into()),
            ..Classification::default()
        })
    };
    tracks[0].classification = classified(128.0, "8A");
    tracks[1].metadata.bpm = "95".into();
    tracks[2].classification = classified(100.0, "5A");
    put(&mut library, tracks);
    library.input(intent(Intent::SetView {
        view: LibraryView::Files,
    }));
    let output = library.input(intent(Intent::SetView {
        view: LibraryView::Playlists,
    }));
    let rows = shelf(&output).unwrap().rows.clone().unwrap();
    assert_eq!(
        autos(&rows),
        vec![
            "By tempo 3",
            "By key 2",
            "90–110 BPM 2",
            "125–140 BPM 1",
            "Not classified yet 2"
        ]
    );
    assert!(
        rows.iter()
            .filter(|row| row.key.starts_with("@auto:"))
            .all(|row| row.all_songs == Some(true))
    );
    // Their cards in Details, in their order: slowest first; the wheel's order.
    let lists = shelf(&output).unwrap().lists.clone().unwrap();
    let card = |key: &str| lists.iter().find(|card| card.key == key).unwrap().track_ids.clone();
    assert_eq!(card("@auto:tempo"), vec!["A/b.mp3", "B/c.mp3", "A/a.mp3"]);
    assert_eq!(card("@auto:key"), vec!["B/c.mp3", "A/a.mp3"]);
    assert_eq!(card("@auto:unclassified"), vec!["A/b.mp3", "top.mp3"]);
    assert!(
        lists
            .iter()
            .filter(|card| card.key.starts_with("@auto:"))
            .all(|card| card.kind == ListKind::All)
    );
    // One chosen: its card alone, and its rows keyed by it when open.
    let output = library.input(intent(Intent::CurrentRow {
        row: Some("@auto:key".into()),
    }));
    let lists = shelf(&output).unwrap().lists.clone().unwrap();
    assert_eq!(
        lists.iter().map(|card| card.key.as_str()).collect::<Vec<_>>(),
        vec!["@auto:key"]
    );
}

#[test]
fn while_a_root_is_read_the_shelf_waits_between_layouts() {
    let clock = Arc::new(Mutex::new(NOW));
    let mut library = Library::new(Box::new(Fixed(clock.clone())), Box::new(Plain));
    let output = add(&mut library, Caps::default());
    let meta = output.requests[0].id;
    let output = done(
        &mut library,
        meta,
        Outcome::Meta {
            text: None,
            older: false,
        },
    );
    assert!(library.shelf_sent.is_some(), "laid out with nothing in it");
    let walk = walk_id(&output);
    done(&mut library, missing_id(&output), Outcome::Missing { names: vec![] });
    let output = done(
        &mut library,
        walk,
        Outcome::Walked {
            files: vec![file("A/a.mp3", 1.0, 1.0)],
        },
    );
    assert!(shelf(&output).is_none(), "laid out a moment ago");
    *clock.lock().unwrap() = NOW + 1000.0;
    let inspect = id_of(&output, |effect| matches!(effect, Effect::Inspect { .. }));
    let output = done(
        &mut library,
        inspect,
        Outcome::Inspected {
            inspection: Inspection {
                size: 1.0,
                last_modified: Some(1.0),
                full_checksum: "f".into(),
                audio_checksum: "a".into(),
                metadata: None,
                audio: None,
            },
        },
    );
    assert!(shelf(&output).is_some(), "laid out again once due");
}

// The search (P2, step 4).

fn searched(output: &Output) -> Option<&SearchView> {
    output.patches.iter().find_map(|patch| match patch {
        Patch::Search(view) => Some(view),
        _ => None,
    })
}

fn search(library: &mut Library, query: &str) -> Output {
    library.input(intent(Intent::Search { query: query.into() }))
}

#[test]
fn the_search_finds_songs_artists_and_albums_in_the_active_root() {
    let mut library = library();
    shelf_root(&mut library);
    // A/a and A/b by AC/DC, on Back in Black.
    let tagged: Vec<Track> = library.tracks("r").unwrap()[..2]
        .iter()
        .map(|track| {
            let mut track = track.clone();
            track.metadata.artist = "AC/DC".into();
            track.metadata.album = "Back in Black".into();
            track
        })
        .collect();
    put(&mut library, tagged);
    let output = search(&mut library, "acdc");
    let view = searched(&output).expect("what it finds");
    assert_eq!(view.query, "acdc");
    assert_eq!(view.total, 2);
    assert_eq!(view.artists.len(), 1);
    assert_eq!((view.artists[0].title.as_str(), view.artists[0].count), ("AC/DC", 2));
    assert_eq!(view.artists[0].kind, GroupKind::Artist);
    assert_eq!(view.albums.len(), 1, "an album is searched by its artist too");
    let output = search(&mut library, "back");
    let view = searched(&output).unwrap();
    assert_eq!(view.albums.len(), 1);
    assert_eq!(view.albums[0].sub, "AC/DC");
    assert_eq!(view.albums[0].kind, GroupKind::Album);
    // Titles beginning with it first: "top.mp3" before those that only have it.
    let output = search(&mut library, "top");
    let view = searched(&output).unwrap();
    assert_eq!(view.results[0].id, "top.mp3");
    assert_eq!(view.results[0].codec, "mp3");
    // The same again: nothing sent. Nothing typed: nothing found.
    assert!(searched(&search(&mut library, "top")).is_none());
    let output = search(&mut library, "  ");
    let view = searched(&output).unwrap();
    assert!(view.results.is_empty() && view.total == 0);
}

#[test]
fn the_search_filters_by_tempo_key_genre_and_style() {
    let mut library = library();
    shelf_root(&mut library);
    // A/a: 124 BPM, A minor, deep house; A/b: tagged 90, not classified; the rest, neither.
    let mut tracks: Vec<Track> = library.tracks("r").unwrap()[..2].to_vec();
    tracks[0].metadata.genre = "Electronic; House".into();
    tracks[0].classification = Some(Classification {
        bpm: Some(124.0),
        key: Some("Am".into()),
        camelot: Some("8A".into()),
        style: Some("Deep House".into()),
        ..Classification::default()
    });
    tracks[1].metadata.bpm = "90".into();
    put(&mut library, tracks);
    let ids = |library: &mut Library, query: &str| -> (Vec<String>, u32, usize) {
        let output = search(library, query);
        let view = searched(&output).expect("what it finds");
        (
            view.results.iter().map(|found| found.id.clone()).collect(),
            view.total,
            view.artists.len() + view.albums.len(),
        )
    };
    assert_eq!(ids(&mut library, "bpm:120-128"), (vec!["A/a.mp3".into()], 1, 0));
    assert_eq!(ids(&mut library, "key:am").0, vec!["A/a.mp3".to_string()]);
    assert_eq!(
        ids(&mut library, "style:\"deep house\" genre:house").0,
        vec!["A/a.mp3".to_string()]
    );
    assert_eq!(ids(&mut library, "bpm:-100").0, vec!["A/b.mp3".to_string()]);
    // Words and filters: both.
    assert_eq!(
        ids(&mut library, "bpm:80- a").0,
        vec!["A/a.mp3".to_string(), "A/b.mp3".into()]
    );
    assert_eq!(ids(&mut library, "bpm:80- top").1, 0);
    assert_eq!(ids(&mut library, "key:9A").1, 0);
    // A filter being written: suggested, not searched; the words before it still are.
    let output = search(&mut library, "key:");
    let view = searched(&output).unwrap();
    assert_eq!(view.total, 0);
    let texts: Vec<&str> = view.suggestions.iter().map(|one| one.text.as_str()).collect();
    assert_eq!(texts, vec!["key:8A"]);
    assert_eq!(view.suggestions[0].count, Some(1));
    let output = search(&mut library, "top bpm:");
    let view = searched(&output).unwrap();
    assert_eq!(view.total, 1, "top.mp3, by its words");
    // The bands of the songs the filters let through (the words do not narrow them): 90 is in
    // two, 124 in one.
    let bands: Vec<&str> = view.suggestions.iter().map(|one| one.text.as_str()).collect();
    assert_eq!(bands, vec!["bpm:-90", "bpm:90-110", "bpm:110-125"]);
    assert_eq!(
        searched(&search(&mut library, "a sty")).unwrap().suggestions[0].query,
        "a style:"
    );
}

#[test]
fn the_search_follows_the_roots_tracks() {
    let mut library = library();
    shelf_root(&mut library);
    let view = searched(&search(&mut library, "mp3")).unwrap().clone();
    assert_eq!(view.total, 4);
    library.input(intent(Intent::TracksGone {
        root: "r".into(),
        tracks: vec!["top.mp3".into()],
    }));
    let view = &library.search_sent.as_ref().unwrap();
    assert_eq!(view.total, 3, "found again without it");
    // No root in front: nothing.
    library.input(intent(Intent::CloseRoot {
        root: "r".into(),
        sure: true,
    }));
    assert_eq!(library.search_sent.as_ref().unwrap().total, 0);
}

// Duplicates (P7 step 4).

fn duplicates_of(output: &Output) -> Option<&DuplicatesView> {
    output.patches.iter().find_map(|patch| match patch {
        Patch::Duplicates(view) => Some(&**view),
        _ => None,
    })
}

/// A root with a song twice (the same audio), a song in two qualities (the same title and artist,
/// other audio), and one whose audio is not summed yet.
fn duplicates_root(library: &mut Library) {
    let tagged = |path: &str, audio: Option<&str>, title: &str, artist: &str| {
        let mut record = record(path, 10.0, 5.0, title);
        record.audio_checksum = audio.map(str::to_string);
        record.metadata.artist = artist.into();
        record
    };
    let mut flac = tagged("C/other.flac", Some("o1"), "Other", "Y");
    flac.audio = Some(Some(crate::domain::types::AudioProps {
        duration_ms: 197_000.0,
        bitrate: 900.0,
        sample_rate: 44_100.0,
        bits: 16.0,
        ..crate::domain::types::AudioProps::default()
    }));
    flac.metadata.cover_data_url = Some("jackbird-cover:x.jpg".into());
    let records = vec![
        ("A/song.mp3", tagged("A/song.mp3", Some("same"), "Song", "X")),
        ("B/song copy.mp3", tagged("B/song copy.mp3", Some("same"), "Song", "X")),
        ("C/other.flac", flac),
        ("D/other.mp3", tagged("D/other.mp3", Some("o2"), "Other", "Y")),
        ("E/new.mp3", tagged("E/new.mp3", None, "New", "Z")),
    ];
    let output = opened(library, Caps::default(), Some(meta_text(&records)));
    done(library, missing_id(&output), Outcome::Missing { names: vec![] });
    let output = done(
        library,
        walk_id(&output),
        Outcome::Walked {
            files: records.iter().map(|(path, _)| file(path, 10.0, 5.0)).collect(),
        },
    );
    let lists = id_of(&output, |effect| matches!(effect, Effect::ReadPlaylists { .. }));
    done(library, lists, Outcome::Texts { texts: vec![] });
}

#[test]
fn a_roots_duplicates_are_said_while_asked_for() {
    let mut library = library();
    duplicates_root(&mut library);
    let ask = |library: &mut Library, root: Option<&str>| {
        library.input(intent(Intent::Duplicates {
            root: root.map(str::to_string),
        }))
    };
    let output = ask(&mut library, Some("r"));
    let view = duplicates_of(&output).expect("what it finds").clone();
    assert_eq!(view.root, "r");
    // The same audio: kept, the one with the shorter path (the rest being equal).
    assert_eq!(view.exact.len(), 1);
    let exact = &view.exact[0];
    assert_eq!((exact.title.as_str(), exact.artist.as_str()), ("Song", "X"));
    let paths: Vec<&str> = exact.copies.iter().map(|copy| copy.path.as_str()).collect();
    assert_eq!(paths, ["A/song.mp3", "B/song copy.mp3"]);
    assert_eq!(exact.chosen, "A/song.mp3");
    // The same song, other audio: the lossless one the best; its facts as the page writes them.
    assert_eq!(view.probable.len(), 1);
    let probable = &view.probable[0];
    assert_eq!(probable.chosen, "C/other.flac");
    let flac = probable.copies.iter().find(|copy| copy.id == "C/other.flac").unwrap();
    assert_eq!(flac.facts, "FLAC · 900 kbps · 44.1 kHz · 16 bits · 3:17 · 10.00 Bytes");
    assert!(flac.cover);
    let mp3 = probable.copies.iter().find(|copy| copy.id == "D/other.mp3").unwrap();
    assert_eq!(mp3.facts, "MP3 · 10.00 Bytes");
    assert!(!mp3.cover);
    assert_eq!(view.unchecked, 1, "a song not summed yet");
    // Nothing changed: nothing sent again. The language changed: its facts written in it.
    assert!(duplicates_of(&ask(&mut library, Some("r"))).is_none_or(|again| *again == view));
    assert!(duplicates_of(&library.input(intent(Intent::Search { query: "x".into() }))).is_none());
    let output = library.input(intent(Intent::Prefer(PreferencesChange {
        language: Some("es".into()),
        ..PreferencesChange::default()
    })));
    let spanish = duplicates_of(&output).expect("written again");
    let flac = spanish.probable[0]
        .copies
        .iter()
        .find(|copy| copy.id == "C/other.flac")
        .unwrap();
    assert_eq!(flac.facts, "FLAC · 900 kbps · 44,1 kHz · 16 bits · 3:17 · 10.00 Bytes");
    // Its tracks changed: found again (one copy gone, no exact group left).
    let output = library.input(intent(Intent::TracksGone {
        root: "r".into(),
        tracks: vec!["B/song copy.mp3".into()],
    }));
    let view = duplicates_of(&output).expect("found again");
    assert!(view.exact.is_empty());
    assert_eq!(view.probable.len(), 1);
    // No longer asked for: nothing, whatever changes.
    ask(&mut library, None);
    let output = library.input(intent(Intent::TracksGone {
        root: "r".into(),
        tracks: vec!["D/other.mp3".into()],
    }));
    assert!(duplicates_of(&output).is_none());
    // A root not open: none found.
    let output = ask(&mut library, Some("elsewhere"));
    let view = duplicates_of(&output).unwrap();
    assert!(view.exact.is_empty() && view.probable.is_empty() && view.unchecked == 0);
}

// The verifier (P2, step 5).

/// `shelf_root`'s root read with these caps; the output of its last step (the verifier's first
/// pause asked for).
fn ready_root(library: &mut Library, caps: Caps) -> Output {
    let paths = ["A/a.mp3", "A/b.mp3", "B/c.mp3", "top.mp3"];
    let records: Vec<(&str, MetaRecord)> = paths
        .iter()
        .map(|path| (*path, record(path, 10.0, 5.0, path)))
        .collect();
    let output = opened(library, caps, Some(meta_text(&records)));
    done(library, missing_id(&output), Outcome::Missing { names: vec![] });
    let output = done(
        library,
        walk_id(&output),
        Outcome::Walked {
            files: paths.iter().map(|path| file(path, 10.0, 5.0)).collect(),
        },
    );
    let lists = id_of(&output, |effect| matches!(effect, Effect::ReadPlaylists { .. }));
    let after = done(library, lists, Outcome::Texts { texts: vec![] });
    // Ready once walked: the verifier's first pause asked for then.
    if wait_of(&output).is_some() { output } else { after }
}

fn wait_of(output: &Output) -> Option<(u64, f64)> {
    output.requests.iter().find_map(|request| match request.effect {
        Effect::Wait { ms, .. } => Some((request.id, ms)),
        _ => None,
    })
}

fn inspect_of(output: &Output) -> Option<(u64, String, Option<String>)> {
    output.requests.iter().find_map(|request| match &request.effect {
        Effect::Inspect { path, known, .. } => Some((request.id, path.clone(), known.clone())),
        _ => None,
    })
}

fn sums_found(sum: &str) -> Inspection {
    Inspection {
        size: 10.0,
        last_modified: Some(5.0),
        full_checksum: format!("new-{sum}"),
        audio_checksum: format!("audio-{sum}"),
        metadata: None,
        audio: None,
    }
}

#[test]
fn the_verifier_reads_each_track_again_after_a_pause_and_writes_meta() {
    let mut library = library();
    let output = ready_root(&mut library, Caps::default());
    let (wait, ms) = wait_of(&output).expect("a pause before it starts");
    assert_eq!(ms, 3000.0);
    let mut output = done(&mut library, wait, Outcome::Finished);
    let mut read = Vec::new();
    for _ in 0..4 {
        let (wait, ms) = wait_of(&output).expect("a pause before each track");
        assert_eq!(ms, 300.0);
        output = done(&mut library, wait, Outcome::Finished);
        let (id, path, known) = inspect_of(&output).expect("the track read again");
        assert_eq!(
            known.as_deref(),
            Some(path.as_str()),
            "its checksum known: its tags are not read"
        );
        output = done(
            &mut library,
            id,
            Outcome::Inspected {
                inspection: sums_found(&path),
            },
        );
        let (_, put, _) = tracks_patch(&output).expect("the track recorded");
        assert_eq!(put, vec![path.clone()]);
        read.push(path);
    }
    assert_eq!(read.len(), 4);
    assert!(
        effects(&output)
            .iter()
            .any(|effect| matches!(effect, Effect::WriteMeta { .. }))
    );
    assert!(wait_of(&output).is_none(), "done until the root in front changes");
    let tracks = library.tracks("r").unwrap();
    assert!(tracks.iter().all(|track| track.checksum.starts_with("new-")));
    assert!(tracks.iter().all(|track| track.last_verified_at.is_some()));
}

#[test]
fn the_verifier_waits_for_a_save_and_reads_again_what_a_save_crossed() {
    let mut library = library();
    let output = ready_root(&mut library, Caps::default());
    let output = done(&mut library, wait_of(&output).unwrap().0, Outcome::Finished);
    library.input(intent(Intent::Saving { on: true }));
    let output = done(&mut library, wait_of(&output).unwrap().0, Outcome::Finished);
    assert!(inspect_of(&output).is_none(), "nothing read while a save is under way");
    library.input(intent(Intent::Saving { on: false }));
    let output = done(&mut library, wait_of(&output).unwrap().0, Outcome::Finished);
    let (id, path, _) = inspect_of(&output).unwrap();
    // A save starts while it is read: read again.
    library.input(intent(Intent::Saving { on: true }));
    let output = done(
        &mut library,
        id,
        Outcome::Inspected {
            inspection: sums_found(&path),
        },
    );
    assert!(tracks_patch(&output).is_none(), "not recorded");
    library.input(intent(Intent::Saving { on: false }));
    let output = done(&mut library, wait_of(&output).unwrap().0, Outcome::Finished);
    let (id, again, _) = inspect_of(&output).unwrap();
    assert_eq!(again, path);
    // A file that changed: its tags recorded too; one that cannot be read is skipped.
    let mut found = sums_found(&path);
    found.metadata = Some(TrackMetadata {
        title: "Read again".into(),
        ..TrackMetadata::default()
    });
    let output = done(&mut library, id, Outcome::Inspected { inspection: found });
    assert_eq!(
        library
            .tracks("r")
            .unwrap()
            .iter()
            .find(|t| t.id == path)
            .unwrap()
            .metadata
            .title,
        "Read again"
    );
    let output = done(&mut library, wait_of(&output).unwrap().0, Outcome::Finished);
    let (id, _, _) = inspect_of(&output).unwrap();
    let output = done(
        &mut library,
        id,
        Outcome::Failed {
            code: "source".into(),
            message: "gone".into(),
        },
    );
    assert!(wait_of(&output).is_some(), "on to the next");
}

#[test]
fn the_verifiers_run_ends_when_the_root_in_front_changes() {
    let mut library = library();
    let output = ready_root(&mut library, Caps::default());
    let (wait, _) = wait_of(&output).unwrap();
    let output = library.input(intent(Intent::ActivateRoot { root: None }));
    assert!(wait_of(&output).is_none());
    let output = done(&mut library, wait, Outcome::Finished);
    assert!(output.requests.is_empty(), "its outcome dropped");
    // In front again: a new run.
    let output = library.input(intent(Intent::ActivateRoot { root: Some("r".into()) }));
    assert_eq!(wait_of(&output).map(|(_, ms)| ms), Some(3000.0));
    // An iPod's is not verified.
    let mut library = self::library();
    let output = ready_root(
        &mut library,
        Caps {
            ipod: true,
            ..Caps::default()
        },
    );
    assert!(wait_of(&output).is_none());
}

#[test]
fn the_checksums_missing_are_worked_out_in_bulk_first() {
    let mut library = library();
    let caps = Caps {
        sums: true,
        ..Caps::default()
    };
    ready_root(&mut library, caps);
    // Two tracks' checksums gone (a folder just read), the root put in front again.
    let blank: Vec<Track> = library.tracks("r").unwrap()[..2]
        .iter()
        .map(|track| Track {
            checksum: String::new(),
            full_checksum: None,
            ..track.clone()
        })
        .collect();
    put(&mut library, blank);
    library.input(intent(Intent::ActivateRoot { root: None }));
    let output = library.input(intent(Intent::ActivateRoot { root: Some("r".into()) }));
    let (wait, ms) = wait_of(&output).unwrap();
    assert_eq!(ms, 300.0, "soon, where the source sums in bulk");
    let output = done(&mut library, wait, Outcome::Finished);
    let sums = id_of(
        &output,
        |effect| matches!(effect, Effect::Sums { paths, .. } if paths == &vec!["A/a.mp3".to_string(), "A/b.mp3".into()]),
    );
    let sum = |path: &str| SumFound {
        path: path.into(),
        size: 10.0,
        last_modified: 5.0,
        full_checksum: format!("bulk-{path}"),
        audio_checksum: "a".into(),
    };
    let output = done(
        &mut library,
        sums,
        Outcome::Sums {
            done: false,
            sums: vec![sum("A/a.mp3")],
            unread: vec![],
        },
    );
    assert!(
        tracks_patch(&output).is_none(),
        "applied a few times a second, not at once"
    );
    let output = done(
        &mut library,
        sums,
        Outcome::Sums {
            done: true,
            sums: vec![sum("A/b.mp3")],
            unread: vec![],
        },
    );
    let (_, put, _) = tracks_patch(&output).expect("both applied at the end");
    assert_eq!(put.len(), 2);
    assert!(
        effects(&output)
            .iter()
            .any(|effect| matches!(effect, Effect::WriteMeta { .. }))
    );
    assert_eq!(wait_of(&output).map(|(_, ms)| ms), Some(300.0), "then one at a time");
}

fn kept(output: &Output) -> Option<&Kept> {
    output.requests.iter().find_map(|request| match &request.effect {
        Effect::Keep { session } => Some(session),
        _ => None,
    })
}

fn restore(library: &mut Library, id: &str, caps: Caps, meta: Option<String>) {
    let output = library.input(intent(Intent::AddRoot {
        id: Some(id.into()),
        label: id.to_uppercase(),
        caps,
        view: Some(LibraryView::Albums),
        expanded_albums: vec!["folder:A".into()],
        active_row_key: Some("folder:A".into()),
        activate: false,
    }));
    assert!(kept(&output).is_none(), "nothing kept while restoring");
    let meta_id = id_of(&output, |effect| matches!(effect, Effect::ReadMeta { .. }));
    let output = done(
        library,
        meta_id,
        Outcome::Meta {
            text: meta,
            older: false,
        },
    );
    assert!(kept(&output).is_none(), "nothing kept while restoring");
}

#[test]
fn a_restored_session_puts_its_active_root_back_and_is_kept_as_it_changes() {
    let mut library = library();
    let songs = meta_text(&[("A/a.mp3", record("s", 10.0, 5.0, "a"))]);
    restore(&mut library, "empty", Caps::default(), None);
    restore(&mut library, "full", Caps::default(), Some(songs.clone()));
    let picked = Caps {
        read_only: true,
        ..Caps::default()
    };
    restore(&mut library, "picked", picked, Some(songs));

    // The saved one in front was not reopened: the first with songs, not the first.
    let output = library.input(intent(Intent::Restored {
        active: Some("gone".into()),
    }));
    let session = kept(&output).expect("the session kept once restored");
    assert_eq!(session.active_root_id.as_deref(), Some("full"));
    // A folder read only cannot be reopened: not kept.
    let ids: Vec<&str> = session.roots.iter().map(|root| root.id.as_str()).collect();
    assert_eq!(ids, vec!["empty", "full"]);
    assert_eq!(session.roots[1].view, LibraryView::Albums);
    assert_eq!(session.roots[1].expanded_albums, vec!["folder:A".to_string()]);
    assert_eq!(session.roots[1].active_row_key.as_deref(), Some("folder:A"));

    // Nothing changed: nothing kept again.
    let output = library.input(intent(Intent::Search { query: "a".into() }));
    assert!(kept(&output).is_none());

    // Another view, another root in front, a tab closed: each kept.
    let output = library.input(intent(Intent::SetView {
        view: LibraryView::Files,
    }));
    assert_eq!(kept(&output).expect("kept").roots[1].view, LibraryView::Files);
    let output = library.input(intent(Intent::ActivateRoot {
        root: Some("empty".into()),
    }));
    assert_eq!(kept(&output).expect("kept").active_root_id.as_deref(), Some("empty"));
    let output = library.input(intent(Intent::CloseRoot {
        root: "empty".into(),
        sure: true,
    }));
    let session = kept(&output).expect("kept");
    assert_eq!(session.roots.len(), 1);
    assert_eq!(session.active_root_id.as_deref(), Some("full"));
}

#[test]
fn the_saved_active_root_comes_back_in_front_and_a_new_source_is_kept_again() {
    let mut library = library();
    restore(&mut library, "a", Caps::default(), None);
    restore(&mut library, "b", Caps::default(), None);
    let output = library.input(intent(Intent::Restored {
        active: Some("b".into()),
    }));
    assert_eq!(kept(&output).expect("kept").active_root_id.as_deref(), Some("b"));
    // The same root read from a new source (an iPod's other library): its handle changed, so it is
    // kept again though nothing the engine keeps did.
    let output = library.input(intent(Intent::AddRoot {
        id: Some("b".into()),
        label: "B".into(),
        caps: Caps::default(),
        view: None,
        expanded_albums: vec![],
        active_row_key: None,
        activate: true,
    }));
    assert!(kept(&output).is_some());
}

#[test]
fn nothing_is_kept_before_the_session_is_restored() {
    let mut library = library();
    let output = add(&mut library, Caps::default());
    assert!(kept(&output).is_none());
    let output = library.input(intent(Intent::Restored { active: None }));
    assert_eq!(kept(&output).expect("kept").active_root_id.as_deref(), Some("r"));
}

fn job_done(output: &Output) -> Option<(u64, bool, bool)> {
    output.patches.iter().find_map(|patch| match patch {
        Patch::JobDone { job, ok, stale } => Some((*job, *ok, *stale)),
        _ => None,
    })
}

fn writing(output: &Output) -> Option<&Writing> {
    output.patches.iter().find_map(|patch| match patch {
        Patch::Writing(writing) => Some(writing),
        _ => None,
    })
}

fn titled(title: &str) -> TrackMetadata {
    TrackMetadata {
        title: title.into(),
        year: "1959".into(),
        ..TrackMetadata::default()
    }
}

fn save(library: &mut Library, job: u64, items: &[(&str, &str)], scope: Scope) -> Output {
    library.input(intent(Intent::SaveTags {
        job,
        root: "r".into(),
        items: items
            .iter()
            .map(|(track, title)| SaveItem {
                track: (*track).into(),
                metadata: titled(title),
            })
            .collect(),
        scope,
    }))
}

fn save_id(output: &Output) -> u64 {
    id_of(output, |effect| matches!(effect, Effect::SaveTags { .. }))
}

#[test]
fn tags_are_written_one_file_at_a_time_then_recorded_and_meta_written_once() {
    let mut library = library();
    shelf_root(&mut library);
    let output = save(
        &mut library,
        7,
        &[("A/a.mp3", "One"), ("A/b.mp3", "Two")],
        Scope::Family,
    );
    let Effect::SaveTags {
        path,
        previous,
        metadata,
        expected,
        ..
    } = effects(&output)[0]
    else {
        panic!("the first file written")
    };
    assert_eq!(path, "A/a.mp3");
    assert_eq!(previous.title, "A/a.mp3");
    assert_eq!(metadata.title, "One");
    // jackbird's own id, the first time it writes the file's tags.
    assert_eq!(
        metadata.jackbird_track_id.as_deref(),
        Some("abababab-abab-4bab-abab-abababababab")
    );
    assert_eq!(*expected, None, "not the family library");
    assert_eq!(
        writing(&output),
        Some(&Writing {
            at: 1,
            total: 2,
            name: "a.mp3".into()
        })
    );
    assert!(library.busy());

    let output = done(
        &mut library,
        save_id(&output),
        Outcome::Saved {
            inspection: inspection("n1", "One"),
        },
    );
    // Recorded at once, the next file asked for.
    assert_eq!(tracks_patch(&output).unwrap().1, vec!["A/a.mp3"]);
    let track = &library.tracks("r").unwrap()[0];
    assert_eq!((track.checksum.as_str(), track.metadata.title.as_str()), ("n1", "One"));
    assert_eq!(track.last_modified, Some(5.0));
    let snapshot = library.meta_snapshot("r").unwrap();
    assert_eq!(
        snapshot.tracks.get("A/a.mp3").unwrap().audio_checksum.as_deref(),
        Some("an1")
    );
    assert_eq!(writing(&output).map(|writing| writing.at), Some(2));
    assert!(
        !effects(&output)
            .iter()
            .any(|effect| matches!(effect, Effect::WriteMeta { .. }))
    );

    let output = done(
        &mut library,
        save_id(&output),
        Outcome::Saved {
            inspection: inspection("n2", "Two"),
        },
    );
    assert_eq!(writing(&output), Some(&Writing::default()));
    let write = id_of(&output, |effect| matches!(effect, Effect::WriteMeta { .. }));
    assert_eq!(job_done(&output), None, "not before `.meta/` is written");
    let output = done(&mut library, write, Outcome::Finished);
    assert_eq!(job_done(&output), Some((7, true, false)));
    let info = notice(&output).unwrap().info.clone().unwrap();
    assert_eq!(info.key, "message.saved");
    assert_eq!(info.texts["target"], Text::counted("tracks.count", 2));
    assert!(!library.busy());
}

#[test]
fn a_refusal_stops_the_save_and_says_which_file_and_why() {
    let mut library = library();
    shelf_root(&mut library);
    let output = save(
        &mut library,
        1,
        &[("A/a.mp3", "One"), ("A/b.mp3", "Two"), ("B/c.mp3", "Three")],
        Scope::Family,
    );
    let output = done(
        &mut library,
        save_id(&output),
        Outcome::Saved {
            inspection: inspection("n1", "One"),
        },
    );
    let output = done(
        &mut library,
        save_id(&output),
        Outcome::Failed {
            code: "invalid-year".into(),
            message: "bad year".into(),
        },
    );
    assert!(
        !effects(&output)
            .iter()
            .any(|effect| matches!(effect, Effect::SaveTags { .. }))
    );
    // The one saved before it is kept: `.meta/` written.
    let write = id_of(&output, |effect| matches!(effect, Effect::WriteMeta { .. }));
    let output = done(&mut library, write, Outcome::Finished);
    assert_eq!(job_done(&output), Some((1, false, false)));
    let error = notice(&output).unwrap().error.clone().unwrap();
    assert_eq!(
        error,
        Text::counted("message.saveFailedAfter", 1)
            .with("name", "b.mp3")
            .with_text("reason", Text::new("tags.error.invalid-year").with("year", "1959"))
    );
    assert_eq!(library.tracks("r").unwrap()[1].metadata.title, "A/b.mp3");

    // An error of another kind is said as it came.
    let output = save(&mut library, 2, &[("top.mp3", "Top")], Scope::Family);
    let output = done(
        &mut library,
        save_id(&output),
        Outcome::Failed {
            code: "io".into(),
            message: "disk full".into(),
        },
    );
    assert_eq!(job_done(&output), Some((2, false, false)));
    assert_eq!(
        notice(&output).unwrap().error,
        Some(
            Text::new("message.saveFailedFor")
                .with("name", "top.mp3")
                .with_text("reason", Text::plain("disk full"))
        )
    );
}

#[test]
fn one_save_at_a_time() {
    let mut library = library();
    shelf_root(&mut library);
    save(&mut library, 1, &[("A/a.mp3", "One")], Scope::Family);
    let output = save(&mut library, 2, &[("A/b.mp3", "Two")], Scope::Family);
    assert_eq!(job_done(&output), Some((2, false, false)));
    assert!(output.requests.is_empty());
    // Closing its root ends it.
    let output = library.input(intent(Intent::CloseRoot {
        root: "r".into(),
        sure: true,
    }));
    assert_eq!(job_done(&output), Some((1, false, false)));
    assert!(!library.busy());
}

#[test]
fn in_the_family_library_the_version_read_goes_with_it_and_a_stale_one_is_read_again() {
    let mut library = library();
    let paths = ["a.mp3"];
    let records: Vec<(&str, MetaRecord)> = paths
        .iter()
        .map(|path| (*path, record("s1", 10.0, 5.0, "Old")))
        .collect();
    let caps = Caps {
        family: true,
        ..Caps::default()
    };
    let output = opened(&mut library, caps, Some(meta_text(&records)));
    done(&mut library, missing_id(&output), Outcome::Missing { names: vec![] });
    done(
        &mut library,
        walk_id(&output),
        Outcome::Walked {
            files: vec![file("a.mp3", 10.0, 5.0)],
        },
    );
    // One's own version gets no id of jackbird's.
    let output = save(&mut library, 3, &[("a.mp3", "Mine")], Scope::Mine);
    let Effect::SaveTags {
        metadata,
        expected,
        scope,
        ..
    } = effects(&output)[0]
    else {
        panic!("the file written")
    };
    assert_eq!(
        (metadata.jackbird_track_id.as_deref(), expected.as_deref(), *scope),
        (None, Some("s1"), Scope::Mine)
    );
    let output = done(
        &mut library,
        save_id(&output),
        Outcome::Failed {
            code: "stale".into(),
            message: "changed".into(),
        },
    );
    let read = id_of(&output, |effect| matches!(effect, Effect::Inspect { known: None, .. }));
    let output = done(
        &mut library,
        read,
        Outcome::Inspected {
            inspection: inspection("s9", "Theirs"),
        },
    );
    assert_eq!(job_done(&output), Some((3, false, true)));
    assert!(
        !effects(&output)
            .iter()
            .any(|effect| matches!(effect, Effect::WriteMeta { .. })),
        "nothing saved"
    );
    let track = &library.tracks("r").unwrap()[0];
    assert_eq!(
        (track.metadata.title.as_str(), track.full_checksum.as_deref()),
        ("Theirs", Some("s9"))
    );
    assert_eq!(tracks_patch(&output).unwrap().1, vec!["a.mp3"]);
}

fn dialog(output: &Output) -> Option<&DialogView> {
    output.patches.iter().find_map(|patch| match patch {
        Patch::Dialog(view) => Some(view),
        _ => None,
    })
}

fn dialog_form(output: &Output) -> Option<&TrackMetadata> {
    output.patches.iter().find_map(|patch| match patch {
        Patch::DialogForm(form) => Some(&**form),
        _ => None,
    })
}

/// The dialog opened by an editor, or (not `editor`) by a listener, signed in for it and then
/// signed in as an editor again (one's role is the account's).
fn open_dialog(library: &mut Library, tab: DialogTab, track: Option<&str>, editor: bool) -> Output {
    if !editor {
        sign_in_as(library, "listener");
    }
    let output = library.input(intent(Intent::OpenDialog {
        tab,
        track: track.map(Into::into),
    }));
    if !editor {
        sign_in_as(library, "editor");
    }
    output
}

#[test]
fn the_dialog_opens_on_the_selection_or_a_menus_track_with_what_they_share() {
    let mut library = library();
    shelf_root(&mut library);
    let output = open_dialog(&mut library, DialogTab::Edit, None, true);
    assert_eq!(dialog(&output), None, "nothing selected: nothing opens");
    library.input(intent(Intent::PickMany {
        tracks: vec!["A/a.mp3".into(), "A/b.mp3".into()],
        on: true,
    }));
    let output = open_dialog(&mut library, DialogTab::Edit, None, true);
    let view = dialog(&output).unwrap();
    assert!(view.open);
    assert_eq!(
        (view.tab, view.targets.clone(), view.scope),
        (DialogTab::Edit, None, Scope::Family)
    );
    assert_eq!(view.varied, vec!["title".to_string()]);
    assert_eq!(dialog_form(&output).unwrap().title, "", "the titles differ");

    // A listener sees the info only, and saves their own version.
    let output = open_dialog(&mut library, DialogTab::Edit, None, false);
    assert_eq!(
        (dialog(&output).unwrap().tab, dialog(&output).unwrap().scope),
        (DialogTab::Info, Scope::Mine)
    );

    // A menu's track not selected: that track alone, the selection kept.
    let output = open_dialog(&mut library, DialogTab::Rename, Some("top.mp3"), true);
    let view = dialog(&output).unwrap();
    assert_eq!(
        (view.tab, view.targets.clone()),
        (DialogTab::Rename, Some(vec!["top.mp3".into()]))
    );
    assert!(view.varied.is_empty());
    assert_eq!(dialog_form(&output).unwrap().title, "top.mp3");
    // One selected: the selection.
    let output = open_dialog(&mut library, DialogTab::Edit, Some("A/a.mp3"), true);
    assert_eq!(dialog(&output).unwrap().targets, None);

    let output = library.input(intent(Intent::DialogTab { tab: DialogTab::Danger }));
    assert_eq!(dialog(&output).unwrap().tab, DialogTab::Danger);
    let output = library.input(intent(Intent::CloseDialog));
    assert!(!dialog(&output).unwrap().open);
}

#[test]
fn what_is_typed_is_not_sent_back_but_the_engines_changes_are() {
    let mut library = library();
    shelf_root(&mut library);
    library.input(intent(Intent::PickMany {
        tracks: vec!["A/a.mp3".into(), "A/b.mp3".into()],
        on: true,
    }));
    open_dialog(&mut library, DialogTab::Edit, None, true);
    let output = library.input(intent(Intent::EditField {
        field: "artist".into(),
        value: "Miles".into(),
    }));
    assert_eq!(dialog_form(&output), None);
    assert_eq!(dialog(&output), None);
    let output = library.input(intent(Intent::ConfirmField {
        field: "title".into(),
        on: true,
    }));
    assert_eq!(dialog(&output).unwrap().confirmed, vec!["title".to_string()]);
    assert_eq!(dialog_form(&output), None);
    let output = library.input(intent(Intent::ConfirmField {
        field: "artist".into(),
        on: false,
    }));
    assert_eq!(dialog_form(&output).unwrap().artist, "", "unticked: emptied");
    let output = library.input(intent(Intent::SetCompilation { on: true }));
    assert_eq!(dialog_form(&output).unwrap().compilation, "1");
    let output = library.input(intent(Intent::SetCompilation { on: false }));
    assert!(dialog(&output).unwrap().confirmed.contains(&"compilation".to_string()));
    let output = library.input(intent(Intent::SetCover { cover: None }));
    assert!(dialog(&output).unwrap().confirmed.contains(&"coverDataUrl".to_string()));
    let output = library.input(intent(Intent::SetScope { scope: Scope::Mine }));
    assert_eq!(dialog(&output).unwrap().scope, Scope::Mine);
}

#[test]
fn the_form_is_merged_into_each_track_and_the_dialog_closes_when_saved() {
    let mut library = library();
    shelf_root(&mut library);
    library.input(intent(Intent::PickMany {
        tracks: vec!["A/a.mp3".into(), "A/b.mp3".into()],
        on: true,
    }));
    open_dialog(&mut library, DialogTab::Edit, None, true);
    library.input(intent(Intent::EditField {
        field: "genre".into(),
        value: "Jazz".into(),
    }));
    // Their BPMs worked out, each its own.
    library.input(intent(Intent::ClearBpms));
    library.input(intent(Intent::BpmFound {
        track: "A/a.mp3".into(),
        bpm: "120".into(),
    }));
    let output = library.input(intent(Intent::BpmFound {
        track: "A/b.mp3".into(),
        bpm: "90".into(),
    }));
    assert_eq!(
        dialog(&output).unwrap().bpms.get("A/b.mp3").map(String::as_str),
        Some("90")
    );

    let output = library.input(intent(Intent::SaveDialog { job: 5 }));
    let Effect::SaveTags { metadata, .. } = effects(&output)[0] else {
        panic!("the first written")
    };
    // The title varied and was left empty: each keeps its own.
    assert_eq!(
        (metadata.title.as_str(), metadata.genre.as_str(), metadata.bpm.as_str()),
        ("A/a.mp3", "Jazz", "120")
    );
    let output = done(
        &mut library,
        save_id(&output),
        Outcome::Saved {
            inspection: inspection("n1", "x"),
        },
    );
    let Effect::SaveTags { metadata, .. } = effects(&output)[0] else {
        panic!("the second written")
    };
    assert_eq!((metadata.title.as_str(), metadata.bpm.as_str()), ("A/b.mp3", "90"));
    let output = done(
        &mut library,
        save_id(&output),
        Outcome::Saved {
            inspection: inspection("n2", "x"),
        },
    );
    let write = id_of(&output, |effect| matches!(effect, Effect::WriteMeta { .. }));
    let output = done(&mut library, write, Outcome::Finished);
    assert_eq!(job_done(&output), Some((5, true, false)));
    assert!(!dialog(&output).unwrap().open, "closed once saved");
    // The selection let go once saved (2026-12-17), not when the dialog opened.
    assert!(root_view(&output).unwrap().selected.is_empty());

    // One track: its BPM goes into the form.
    library.input(intent(Intent::ClearSelection));
    open_dialog(&mut library, DialogTab::Edit, Some("top.mp3"), true);
    let output = library.input(intent(Intent::BpmFound {
        track: "top.mp3".into(),
        bpm: "100".into(),
    }));
    assert_eq!(dialog_form(&output).unwrap().bpm, "100");
}

fn renamed_view(output: &Output) -> Option<&RenameView> {
    output.patches.iter().find_map(|patch| match patch {
        Patch::Rename(view) => Some(view),
        _ => None,
    })
}

fn moved(output: &Output) -> Option<&Vec<Moved>> {
    output.patches.iter().find_map(|patch| match patch {
        Patch::Renamed { moved, .. } => Some(moved),
        _ => None,
    })
}

fn rename_on(library: &mut Library, tracks: &[&str], pattern: &str, direction: Direction) -> Output {
    library.input(intent(Intent::PickMany {
        tracks: tracks.iter().map(|one| (*one).into()).collect(),
        on: true,
    }));
    open_dialog(library, DialogTab::Rename, None, true);
    library.input(intent(Intent::RenameDirection { direction }));
    library.input(intent(Intent::RenamePattern {
        pattern: pattern.into(),
    }))
}

#[test]
fn the_rename_tab_plans_while_it_shows_and_renames_one_file_at_a_time() {
    let mut library = library();
    shelf_root(&mut library);
    library.input(intent(Intent::CurrentRow {
        row: Some("track:A/b.mp3".into()),
    }));
    let output = rename_on(
        &mut library,
        &["A/a.mp3", "A/b.mp3"],
        "new %filename%",
        Direction::ToName,
    );
    let view = renamed_view(&output).unwrap();
    assert_eq!(
        view.plans.iter().map(|plan| plan.to.as_str()).collect::<Vec<_>>(),
        vec!["A/new a.mp3", "A/new b.mp3"]
    );
    assert!(view.runnable);
    assert_eq!(view.count, 2);
    assert_eq!(view.example.as_ref().unwrap().key, "rename.examples");

    let output = library.input(intent(Intent::RenameTracks { job: 3 }));
    let stat = id_of(
        &output,
        |effect| matches!(effect, Effect::Stat { path, .. } if path == "A/new a.mp3"),
    );
    assert_eq!(writing(&output).map(|writing| writing.at), Some(1));
    assert!(library.busy());
    // Free on disk; the same folder: moved at once.
    let output = done(&mut library, stat, Outcome::Stat { found: false });
    let moving = id_of(
        &output,
        |effect| matches!(effect, Effect::Rename { from, to, .. } if from == "A/a.mp3" && to == "A/new a.mp3"),
    );
    let output = done(&mut library, moving, Outcome::Finished);
    let stat = id_of(&output, |effect| matches!(effect, Effect::Stat { .. }));
    let output = done(&mut library, stat, Outcome::Stat { found: false });
    let moving = id_of(&output, |effect| matches!(effect, Effect::Rename { .. }));
    let output = done(&mut library, moving, Outcome::Finished);

    // The root follows at once: ids, records, selection, current row; the player is told, before
    // the tracks patch (an interface renames them in place first).
    assert_eq!(moved(&output).unwrap().len(), 2);
    let at = |renamed: bool| {
        output
            .patches
            .iter()
            .position(|patch| {
                matches!(patch, Patch::Renamed { .. }) == renamed
                    && matches!(patch, Patch::Renamed { .. } | Patch::Tracks { .. })
            })
            .unwrap()
    };
    assert!(at(true) < at(false));
    let ids: Vec<&str> = library
        .tracks("r")
        .unwrap()
        .iter()
        .map(|track| track.id.as_str())
        .collect();
    assert!(ids.contains(&"A/new a.mp3") && !ids.contains(&"A/a.mp3"));
    let track = library
        .tracks("r")
        .unwrap()
        .iter()
        .find(|track| track.id == "A/new b.mp3")
        .unwrap();
    assert_eq!(
        (track.relative_path.as_str(), track.name.as_str()),
        ("A/new b.mp3", "new b.mp3")
    );
    assert!(library.meta_snapshot("r").unwrap().tracks.get("A/new b.mp3").is_some());
    assert!(library.meta_snapshot("r").unwrap().tracks.get("A/b.mp3").is_none());
    let (_, put, removed) = tracks_patch(&output).unwrap();
    assert_eq!((put.len(), removed.len()), (2, 2));
    let root = root_view(&output).unwrap();
    assert_eq!(root.selected, vec!["A/new a.mp3".to_string(), "A/new b.mp3".into()]);
    assert_eq!(root.active_row_key.as_deref(), Some("track:A/new b.mp3"));
    assert_eq!(job_done(&output), None, "not before `.meta/` is written");

    let write = id_of(&output, |effect| matches!(effect, Effect::WriteMeta { .. }));
    let output = done(&mut library, write, Outcome::Finished);
    assert_eq!(job_done(&output), Some((3, true, false)));
    assert_eq!(notice(&output).unwrap().info, Some(Text::counted("message.renamed", 2)));
    assert!(!dialog(&output).unwrap().open, "closed once renamed");
    // The selection let go once renamed (2026-12-17).
    assert!(root_view(&output).unwrap().selected.is_empty());
    assert!(!library.busy());
}

#[test]
fn a_folder_is_made_and_a_name_taken_stops_the_renaming() {
    let mut library = library();
    shelf_root(&mut library);
    rename_on(
        &mut library,
        &["B/c.mp3", "top.mp3"],
        "made/%filename%",
        Direction::ToName,
    );
    let output = library.input(intent(Intent::RenameTracks { job: 4 }));
    let stat = id_of(
        &output,
        |effect| matches!(effect, Effect::Stat { path, .. } if path == "made/c.mp3"),
    );
    let output = done(&mut library, stat, Outcome::Stat { found: false });
    let mkdir = id_of(
        &output,
        |effect| matches!(effect, Effect::Mkdir { path, .. } if path == "made"),
    );
    let output = done(&mut library, mkdir, Outcome::Finished);
    let moving = id_of(&output, |effect| matches!(effect, Effect::Rename { .. }));
    let output = done(&mut library, moving, Outcome::Finished);
    let stat = id_of(
        &output,
        |effect| matches!(effect, Effect::Stat { path, .. } if path == "made/top.mp3"),
    );
    // A file the library does not list has that name.
    let output = done(&mut library, stat, Outcome::Stat { found: true });
    assert_eq!(moved(&output).unwrap()[0].to, "made/c.mp3");
    let write = id_of(&output, |effect| matches!(effect, Effect::WriteMeta { .. }));
    let output = done(&mut library, write, Outcome::Finished);
    assert_eq!(job_done(&output), Some((4, false, false)));
    let error = notice(&output).unwrap().error.clone().unwrap();
    assert_eq!((error.key.as_str(), error.n), ("message.renameFailedAfter", Some(1)));
    let failure = &error.texts["failure"];
    assert_eq!(failure.params["name"], "top.mp3");
    assert_eq!(failure.texts["reason"], Text::new("rename.exists"));
    assert!(dialog(&output).is_none_or(|view| view.open), "left open");

    // A clash refuses it before anything is done.
    library.input(intent(Intent::ClearSelection));
    let output = rename_on(&mut library, &["A/a.mp3", "A/b.mp3"], "same", Direction::ToName);
    assert!(!renamed_view(&output).unwrap().runnable);
    let output = library.input(intent(Intent::RenameTracks { job: 5 }));
    assert_eq!(job_done(&output), Some((5, false, false)));
    assert!(effects(&output).is_empty());
}

#[test]
fn the_names_give_the_tags_through_a_save() {
    let mut library = library();
    shelf_root(&mut library);
    let output = rename_on(&mut library, &["top.mp3", "A/a.mp3"], "%title%", Direction::FromName);
    let view = renamed_view(&output).unwrap();
    assert!(view.plans.is_empty());
    assert_eq!(view.fields, vec!["title".to_string()]);
    assert_eq!(view.read_count, 2);
    assert_eq!(view.example.as_ref().unwrap().key, "rename.exampleRead");
    let output = library.input(intent(Intent::ReadNames { job: 6 }));
    let Effect::SaveTags { path, metadata, .. } = effects(&output)[0] else {
        panic!("a save")
    };
    assert_eq!((path.as_str(), metadata.title.as_str()), ("A/a.mp3", "a"));
}

fn playlists_patch(output: &Output) -> Option<&Vec<Playlist>> {
    output.patches.iter().find_map(|patch| match patch {
        Patch::Playlists { playlists, .. } => Some(playlists),
        _ => None,
    })
}

fn playlist_dialog(output: &Output) -> Option<&PlaylistDialogView> {
    output.patches.iter().find_map(|patch| match patch {
        Patch::PlaylistDialog(view) => Some(&**view),
        _ => None,
    })
}

/// The shelf's root with one playlist, `Mine.m3u8`: its two first tracks.
fn listed_root(library: &mut Library) {
    shelf_root(library);
    let files = ["Mine.m3u8", "A/a.mp3", "A/b.mp3", "B/c.mp3", "top.mp3"];
    let output = library.input(intent(Intent::LoadPlaylists {
        root: "r".into(),
        files: files.iter().map(|one| (*one).into()).collect(),
    }));
    let read = id_of(
        &output,
        |effect| matches!(effect, Effect::ReadPlaylists { paths, .. } if paths == &vec!["Mine.m3u8".to_string()]),
    );
    let output = done(
        library,
        read,
        Outcome::Texts {
            texts: vec![FileText {
                path: "Mine.m3u8".into(),
                text: "#EXTM3U\nA/a.mp3\nA/b.mp3\n".into(),
            }],
        },
    );
    let lists = playlists_patch(&output).unwrap();
    assert_eq!(lists[0].name, "Mine");
    assert_eq!(
        lists[0]
            .entries
            .iter()
            .map(|entry| entry.path.clone())
            .collect::<Vec<_>>(),
        vec![Some("A/a.mp3".to_string()), Some("A/b.mp3".to_string())]
    );
}

fn written_playlist(output: &Output) -> Option<(u64, String, String)> {
    output.requests.iter().find_map(|request| match &request.effect {
        Effect::WritePlaylist { path, text, .. } => Some((request.id, path.clone(), text.clone())),
        _ => None,
    })
}

#[test]
fn the_dialog_makes_a_playlist_after_its_name_is_found_free() {
    let mut library = library();
    listed_root(&mut library);
    let output = library.input(intent(Intent::OpenPlaylistDialog {
        mode: PlaylistMode::Add,
        root: None,
        tracks: vec!["top.mp3".into(), "B/c.mp3".into()],
        path: None,
        name: String::new(),
        label: "2 tracks".into(),
        sub: false,
    }));
    let view = playlist_dialog(&output).unwrap();
    assert_eq!((view.root.as_deref(), view.ready), (Some("r"), false));
    assert_eq!(view.choices[0].count, 2);
    assert_eq!(view.title, Some(Text::new("playlist.addTitle")));
    let output = library.input(intent(Intent::PlaylistName { name: "Road".into() }));
    let view = playlist_dialog(&output).unwrap();
    assert!(view.ready && view.problem.is_none());
    assert_eq!(view.hint.as_ref().unwrap().params["path"], "Playlists/Road.m3u8");

    let output = library.input(intent(Intent::SubmitPlaylist { job: 8 }));
    assert!(playlist_dialog(&output).unwrap().busy);
    let stat = id_of(
        &output,
        |effect| matches!(effect, Effect::Stat { path, .. } if path == "Playlists/Road.m3u8"),
    );
    let output = done(&mut library, stat, Outcome::Stat { found: false });
    let (write, path, text) = written_playlist(&output).unwrap();
    assert_eq!(path, "Playlists/Road.m3u8");
    assert!(text.contains("../top.mp3") && text.contains("../B/c.mp3"), "{text}");
    assert_eq!(playlists_patch(&output).unwrap().len(), 2, "shown at once");
    let output = done(&mut library, write, Outcome::Finished);
    assert_eq!(job_done(&output), Some((8, true, false)));
    assert!(!playlist_dialog(&output).unwrap().open);
    let info = notice(&output).unwrap().info.clone().unwrap();
    assert_eq!((info.key.as_str(), info.n), ("message.playlistMade", Some(2)));

    // A file the library does not list has the name: the dialog says so, nothing is made.
    library.input(intent(Intent::OpenPlaylistDialog {
        mode: PlaylistMode::Queue,
        root: Some("r".into()),
        tracks: vec![],
        path: None,
        name: String::new(),
        label: String::new(),
        sub: true,
    }));
    let output = library.input(intent(Intent::PlaylistName { name: "road".into() }));
    assert_eq!(
        playlist_dialog(&output).unwrap().problem,
        Some(Text::new("playlist.nameTaken"))
    );
    library.input(intent(Intent::PlaylistName { name: "Else".into() }));
    let output = library.input(intent(Intent::SubmitPlaylist { job: 9 }));
    let stat = id_of(&output, |effect| matches!(effect, Effect::Stat { .. }));
    let output = done(&mut library, stat, Outcome::Stat { found: true });
    assert_eq!(job_done(&output), Some((9, false, false)));
    let view = playlist_dialog(&output).unwrap();
    assert!(view.open && !view.busy);
    assert_eq!(view.error, Some(Text::new("playlist.nameTaken")));
    assert_eq!(library.root("r").unwrap().playlists.len(), 2);
}

#[test]
fn changes_are_written_one_at_a_time_and_a_like_not_written_is_taken_back() {
    let mut library = library();
    listed_root(&mut library);
    let output = library.input(intent(Intent::ToggleLike {
        job: Some(1),
        root: "r".into(),
        track: "top.mp3".into(),
    }));
    let (like, path, _) = written_playlist(&output).unwrap();
    assert_eq!(path, "Liked.m3u8");
    // Another change waits for it.
    let output = library.input(intent(Intent::MovePlaylistEntry {
        job: Some(2),
        root: "r".into(),
        path: "Mine.m3u8".into(),
        from: 0,
        to: 1,
    }));
    assert!(written_playlist(&output).is_none());
    let output = done(
        &mut library,
        like,
        Outcome::Failed {
            code: "io".into(),
            message: "read-only".into(),
        },
    );
    assert_eq!(job_done(&output), Some((1, false, false)));
    let error = notice(&output).unwrap().error.clone().unwrap();
    assert_eq!(
        (error.key.as_str(), error.params["name"].as_str()),
        ("message.playlistFailed", "Liked")
    );
    let (moving, path, text) = written_playlist(&output).unwrap();
    assert_eq!(path, "Mine.m3u8");
    assert!(text.find("A/b.mp3") < text.find("A/a.mp3"));
    let lists = &library.root("r").unwrap().playlists;
    assert!(lists.iter().all(|one| one.path != "Liked.m3u8"), "the like taken back");
    let output = done(&mut library, moving, Outcome::Finished);
    assert_eq!(job_done(&output), Some((2, true, false)));

    // Exported: a file for the person.
    let output = library.input(intent(Intent::ExportList {
        root: "r".into(),
        name: "Out".into(),
        tracks: vec!["A/a.mp3".into()],
    }));
    let Effect::Export { name, text } = effects(&output)[0] else {
        panic!("an export")
    };
    assert_eq!(name, "Out.m3u8");
    assert!(text.contains("A/a.mp3"));
}

#[test]
fn a_playlist_renamed_is_written_anew_and_the_old_file_deleted() {
    let mut library = library();
    listed_root(&mut library);
    library.input(intent(Intent::CurrentRow {
        row: Some("@pl:Mine.m3u8#0".into()),
    }));
    library.input(intent(Intent::OpenPlaylistDialog {
        mode: PlaylistMode::Rename,
        root: Some("r".into()),
        tracks: vec![],
        path: Some("Mine.m3u8".into()),
        name: "Mine".into(),
        label: String::new(),
        sub: false,
    }));
    library.input(intent(Intent::PlaylistName { name: "Ours".into() }));
    assert!(library.playlist_dialog_view().ready);
    let output = library.input(intent(Intent::SubmitPlaylist { job: 3 }));
    let stat = id_of(
        &output,
        |effect| matches!(effect, Effect::Stat { path, .. } if path == "Ours.m3u8"),
    );
    let output = done(&mut library, stat, Outcome::Stat { found: false });
    let (write, path, _) = written_playlist(&output).unwrap();
    assert_eq!(path, "Ours.m3u8");
    let output = done(&mut library, write, Outcome::Finished);
    let delete = id_of(
        &output,
        |effect| matches!(effect, Effect::DeletePlaylist { path, .. } if path == "Mine.m3u8"),
    );
    let output = done(&mut library, delete, Outcome::Finished);
    assert_eq!(job_done(&output), Some((3, true, false)));
    assert_eq!(playlists_patch(&output).unwrap()[0].path, "Ours.m3u8");
    assert_eq!(
        library.root("r").unwrap().active_row_key.as_deref(),
        Some("@pl:Ours.m3u8#0")
    );

    // Deleted.
    library.input(intent(Intent::OpenPlaylistDialog {
        mode: PlaylistMode::Delete,
        root: Some("r".into()),
        tracks: vec![],
        path: Some("Ours.m3u8".into()),
        name: "Ours".into(),
        label: String::new(),
        sub: false,
    }));
    let output = library.input(intent(Intent::SubmitPlaylist { job: 4 }));
    let delete = id_of(&output, |effect| matches!(effect, Effect::DeletePlaylist { .. }));
    let output = done(&mut library, delete, Outcome::Finished);
    assert_eq!(job_done(&output), Some((4, true, false)));
    assert!(playlists_patch(&output).unwrap().is_empty());
    assert_eq!(
        notice(&output).unwrap().info,
        Some(Text::new("message.playlistDeleted").with("name", "Ours"))
    );
}

#[test]
fn a_playlist_follows_its_tracks_renamed() {
    let mut library = library();
    listed_root(&mut library);
    rename_on(&mut library, &["A/a.mp3"], "new %filename%", Direction::ToName);
    let output = library.input(intent(Intent::RenameTracks { job: 5 }));
    let stat = id_of(&output, |effect| matches!(effect, Effect::Stat { .. }));
    let output = done(&mut library, stat, Outcome::Stat { found: false });
    let moving = id_of(&output, |effect| matches!(effect, Effect::Rename { .. }));
    let output = done(&mut library, moving, Outcome::Finished);
    let (_, path, text) = written_playlist(&output).unwrap();
    assert_eq!(path, "Mine.m3u8");
    assert!(text.contains("A/new a.mp3") && !text.contains("A/a.mp3"), "{text}");
}

fn removed_event(output: &Output) -> Option<&Vec<String>> {
    output.patches.iter().find_map(|patch| match patch {
        Patch::Removed { tracks, .. } => Some(tracks),
        _ => None,
    })
}

fn delete_on(library: &mut Library, tracks: &[&str], menu: Option<&str>) -> Output {
    library.input(intent(Intent::PickMany {
        tracks: tracks.iter().map(|one| (*one).into()).collect(),
        on: true,
    }));
    open_dialog(library, DialogTab::Danger, menu, true)
}

fn track_ids(library: &Library) -> Vec<&str> {
    library
        .tracks("r")
        .unwrap()
        .iter()
        .map(|track| track.id.as_str())
        .collect()
}

#[test]
fn a_folders_songs_go_into_its_quarantine_one_at_a_time() {
    let mut library = library();
    shelf_root(&mut library);
    let output = delete_on(&mut library, &["A/a.mp3", "B/c.mp3"], None);
    assert_eq!(dialog(&output).unwrap().way, DeleteWay::Quarantine);
    let output = library.input(intent(Intent::DeleteTracks { job: 7 }));
    let mkdir = id_of(
        &output,
        |effect| matches!(effect, Effect::Mkdir { path, .. } if path == ".jackbird-trash/2026-12-04/A"),
    );
    assert_eq!(writing(&output).map(|writing| writing.at), Some(1));
    assert!(library.busy());
    let output = done(&mut library, mkdir, Outcome::Finished);
    let moving = id_of(
        &output,
        |effect| matches!(effect, Effect::Rename { from, to, .. } if from == "A/a.mp3" && to == ".jackbird-trash/2026-12-04/A/a.mp3"),
    );
    let output = done(&mut library, moving, Outcome::Finished);
    let mkdir = id_of(
        &output,
        |effect| matches!(effect, Effect::Mkdir { path, .. } if path == ".jackbird-trash/2026-12-04/B"),
    );
    let output = done(&mut library, mkdir, Outcome::Finished);
    let moving = id_of(&output, |effect| matches!(effect, Effect::Rename { .. }));
    let output = done(&mut library, moving, Outcome::Finished);

    // Out of the root and the selection at once; the queue is told after the tracks patch.
    assert_eq!(job_done(&output), Some((7, true, false)));
    assert_eq!(track_ids(&library), vec!["A/b.mp3", "top.mp3"]);
    let (_, _, removed) = tracks_patch(&output).unwrap();
    assert_eq!(removed.len(), 2);
    assert_eq!(
        removed_event(&output).unwrap(),
        &vec!["A/a.mp3".to_string(), "B/c.mp3".into()]
    );
    let at = |pick: fn(&Patch) -> bool| output.patches.iter().position(pick).unwrap();
    assert!(at(|patch| matches!(patch, Patch::Tracks { .. })) < at(|patch| matches!(patch, Patch::Removed { .. })));
    assert!(root_view(&output).unwrap().selected.is_empty());
    assert_eq!(
        notice(&output).unwrap().info,
        Some(Text::counted("message.quarantined", 2))
    );
    assert!(!dialog(&output).unwrap().open, "closed once deleted");
    assert!(!library.busy());
}

#[test]
fn a_failure_stops_the_deleting_and_says_what_was_done() {
    let mut library = library();
    shelf_root_with(
        &mut library,
        Caps {
            family: true,
            ..Caps::default()
        },
    );
    // From a track's menu: the rest of the selection stays selected.
    let output = delete_on(&mut library, &["A/a.mp3", "A/b.mp3", "top.mp3"], Some("A/a.mp3"));
    assert_eq!(dialog(&output).unwrap().way, DeleteWay::Trash);
    library.input(intent(Intent::DialogTargets {
        targets: Some(vec!["A/a.mp3".into(), "A/b.mp3".into()]),
    }));
    let output = library.input(intent(Intent::DeleteTracks { job: 8 }));
    let trash = id_of(
        &output,
        |effect| matches!(effect, Effect::Trash { path, .. } if path == "A/a.mp3"),
    );
    let output = done(&mut library, trash, Outcome::Finished);
    let trash = id_of(
        &output,
        |effect| matches!(effect, Effect::Trash { path, .. } if path == "A/b.mp3"),
    );
    let output = done(
        &mut library,
        trash,
        Outcome::Failed {
            code: "http".into(),
            message: "refused".into(),
        },
    );
    assert_eq!(job_done(&output), Some((8, false, false)));
    assert_eq!(removed_event(&output).unwrap(), &vec!["A/a.mp3".to_string()]);
    assert_eq!(track_ids(&library), vec!["A/b.mp3", "B/c.mp3", "top.mp3"]);
    assert_eq!(
        root_view(&output).unwrap().selected,
        vec!["A/b.mp3".to_string(), "top.mp3".into()]
    );
    let error = notice(&output).unwrap().error.clone().unwrap();
    assert_eq!(error.key, "message.deleteFailedAfter");
    assert_eq!(error.texts["done"], Text::counted("message.trashed", 1));
    assert_eq!(error.texts["failure"].params["name"], "b.mp3");
    assert_eq!(error.texts["failure"].params["reason"], "refused");
    assert!(dialog(&output).is_none_or(|view| view.open), "left open");

    // Nothing to delete, or another job writing: refused.
    library.input(intent(Intent::ClearSelection));
    let output = library.input(intent(Intent::DeleteTracks { job: 9 }));
    assert_eq!(job_done(&output), Some((9, false, false)));
    assert!(effects(&output).is_empty());
}

#[test]
fn an_ipods_songs_only_leave_the_list() {
    let mut library = library();
    shelf_root_with(
        &mut library,
        Caps {
            ipod: true,
            ..Caps::default()
        },
    );
    let output = delete_on(&mut library, &["top.mp3"], None);
    assert_eq!(dialog(&output).unwrap().way, DeleteWay::List);
    let output = library.input(intent(Intent::DeleteTracks { job: 10 }));
    assert!(effects(&output).is_empty(), "no file touched");
    assert_eq!(job_done(&output), Some((10, true, false)));
    assert_eq!(removed_event(&output).unwrap(), &vec!["top.mp3".to_string()]);
    assert!(!track_ids(&library).contains(&"top.mp3"));
    assert_eq!(notice(&output).unwrap().info, Some(Text::counted("message.removed", 1)));
}

fn drop_view(output: &Output) -> Option<&DropView> {
    output.patches.iter().find_map(|patch| match patch {
        Patch::Drop(view) => Some(&**view),
        _ => None,
    })
}

fn copy_view(output: &Output) -> Option<&CopyView> {
    output.patches.iter().find_map(|patch| match patch {
        Patch::Copy(view) => Some(view),
        _ => None,
    })
}

fn dropped(handle: &str, from: &str, title: &str, album: &str) -> DroppedSong {
    DroppedSong {
        handle: handle.into(),
        name: from.rsplit('/').next().unwrap().into(),
        size: 100.0,
        from: from.into(),
        read: TrackMetadata {
            title: title.into(),
            album: album.into(),
            ..TrackMetadata::default()
        },
    }
}

#[test]
fn songs_dropped_on_a_folder_land_one_at_a_time_at_free_paths() {
    let mut library = library();
    shelf_root(&mut library);
    library.input(intent(Intent::DropPatterns {
        pattern: "%album%/%title%".into(),
        read_pattern: "%album%/%title%".into(),
        compilation_pattern: String::new(),
    }));
    let view = library.drop_view();
    assert_eq!(
        view.here.as_ref().map(|here| (here.kind, here.label.as_str())),
        Some((TargetKind::Folder, "Music"))
    );
    library.input(intent(Intent::DropStarted));
    assert!(library.drop_view().open && library.drop_view().reading);
    let output = library.input(intent(Intent::DropRead {
        songs: vec![
            dropped("h1", "x/one.mp3", "a", "A"),
            dropped("h2", "Live/two.mp3", "two", "  "),
        ],
        left_out: 1,
        error: None,
    }));
    let view = drop_view(&output).unwrap();
    assert!(!view.reading);
    assert_eq!(view.songs[0].to, "A/a.mp3");
    assert_eq!(view.songs[1].missing, vec![TextField::Album]);
    assert_eq!((view.lacking, view.left_out), (1, 1));
    assert_eq!(view.songs[1].tags.album, "", "tidied");

    // The album read from the dropped path; a tag typed.
    let output = library.input(intent(Intent::ReadDropNames));
    let view = drop_view(&output).unwrap();
    assert_eq!(view.read_note, Some(Text::counted("drop.readSome", 1)));
    assert_eq!((view.songs[1].to.as_str(), view.lacking), ("Live/two.mp3", 0));
    library.input(intent(Intent::DropTag {
        index: 1,
        tag: TextField::Title,
        value: "Two".into(),
    }));
    assert_eq!(library.drop_view().songs[1].to, "Live/Two.mp3");

    let output = library.input(intent(Intent::ConfirmDrop { job: 11 }));
    let (first, path) = effects(&output)
        .into_iter()
        .zip(&output.requests)
        .find_map(|(effect, request)| match effect {
            Effect::CopyIn { song, path, .. } if *song == SongSource::Dropped { handle: "h1".into() } => {
                Some((request.id, path.clone()))
            }
            _ => None,
        })
        .unwrap();
    assert!(path != "A/a.mp3" && path.starts_with("A/a"), "made free: {path}");
    assert!(library.drop_view().busy);
    let output = done(
        &mut library,
        first,
        Outcome::Copied {
            result: CopyResult::Added,
            why: String::new(),
        },
    );
    let second = id_of(
        &output,
        |effect| matches!(effect, Effect::CopyIn { path, tags, .. } if path == "Live/Two.mp3" && tags.title == "Two"),
    );
    let output = done(
        &mut library,
        second,
        Outcome::Copied {
            result: CopyResult::Failed,
            why: "full".into(),
        },
    );
    assert_eq!(job_done(&output), Some((11, false, false)));
    assert!(
        effects(&output)
            .iter()
            .any(|effect| matches!(effect, Effect::Walk { .. })),
        "the folder read again"
    );
    let view = drop_view(&output).unwrap();
    let report = view.report.as_ref().unwrap();
    assert_eq!((report.added, report.existing, report.left_out), (1, 0, 1));
    assert_eq!(
        report.failed,
        vec![DropFailure {
            from: "Live/two.mp3".into(),
            why: "full".into()
        }]
    );
    assert!(!view.busy && view.done == 2 && view.bytes_done == 200.0);
    library.input(intent(Intent::CloseDrop));
    assert!(!library.drop_view().open);
    library.input(intent(Intent::DropStarted));
    assert!(library.drop_view().open, "dropped again");
}

#[test]
fn songs_dropped_on_the_open_dialog_join_its_list_or_begin_anew() {
    let mut library = library();
    shelf_root(&mut library);
    library.input(intent(Intent::DropPatterns {
        pattern: "%album%/%title%".into(),
        read_pattern: "%album%/%title%".into(),
        compilation_pattern: String::new(),
    }));
    library.input(intent(Intent::DropStarted));
    library.input(intent(Intent::DropRead {
        songs: vec![dropped("h1", "x/one.mp3", "one", "")],
        left_out: 1,
        error: None,
    }));
    library.input(intent(Intent::DropTag {
        index: 0,
        tag: TextField::Album,
        value: "Typed".into(),
    }));

    // Dropped again on the list: read, then added to it, the tag typed kept.
    library.input(intent(Intent::DropStarted));
    let view = library.drop_view();
    assert!(view.open && view.reading);
    assert_eq!(view.songs.len(), 1, "kept while the new ones are read");
    // Another drop while those are read: nothing.
    library.input(intent(Intent::DropStarted));
    let output = library.input(intent(Intent::DropRead {
        songs: vec![
            dropped("h2", "y/two.mp3", "two", "B"),
            dropped("h3", "x/one.mp3", "one", ""),
        ],
        left_out: 2,
        error: None,
    }));
    let view = drop_view(&output).unwrap();
    assert!(!view.reading);
    assert_eq!(
        view.songs.iter().map(|song| song.to.as_str()).collect::<Vec<_>>(),
        vec!["Typed/one.mp3", "B/two.mp3"],
        "the same file dropped again listed once"
    );
    assert_eq!(view.left_out, 3);

    // Landed: its report; a drop on it begins anew.
    let output = library.input(intent(Intent::ConfirmDrop { job: 21 }));
    let first = id_of(&output, |effect| matches!(effect, Effect::CopyIn { .. }));
    let added = || Outcome::Copied {
        result: CopyResult::Added,
        why: String::new(),
    };
    // While they land: nothing.
    library.input(intent(Intent::DropStarted));
    assert!(library.drop_view().busy && !library.drop_view().reading);
    let output = done(&mut library, first, added());
    let second = id_of(&output, |effect| matches!(effect, Effect::CopyIn { .. }));
    let output = done(&mut library, second, added());
    assert_eq!(drop_view(&output).unwrap().report.as_ref().unwrap().added, 2);
    library.input(intent(Intent::DropStarted));
    let view = library.drop_view();
    assert!(view.open && view.reading && view.report.is_none());
    assert!(view.songs.is_empty() && view.left_out == 0, "anew");

    // "Copy to…" asking: a drop is not its.
    library.input(intent(Intent::CloseDrop));
    library.input(intent(Intent::AddRoot {
        id: Some("other".into()),
        label: "Other".into(),
        caps: Caps::default(),
        view: None,
        expanded_albums: vec![],
        active_row_key: None,
        activate: false,
    }));
    library.input(intent(Intent::AskCopy {
        root: "r".into(),
        tracks: vec!["A/a.mp3".into()],
        label: "A song".into(),
    }));
    library.input(intent(Intent::CopyTo { root: "other".into() }));
    let view = library.drop_view();
    assert!(view.open && view.copied && view.songs.len() == 1);
    library.input(intent(Intent::DropStarted));
    let view = library.drop_view();
    assert!(view.copied && !view.reading && view.songs.len() == 1);
}

#[test]
fn copy_to_offers_the_other_tabs_and_lands_on_an_ipod() {
    let mut library = library();
    shelf_root(&mut library);
    library.input(intent(Intent::AddRoot {
        id: Some("pod".into()),
        label: "iPod".into(),
        caps: Caps {
            ipod: true,
            ..Caps::default()
        },
        view: None,
        expanded_albums: vec![],
        active_row_key: None,
        activate: false,
    }));
    let output = library.input(intent(Intent::AskCopy {
        root: "r".into(),
        tracks: vec!["A/a.mp3".into(), "top.mp3".into()],
        label: "Two songs".into(),
    }));
    let view = copy_view(&output).unwrap();
    assert_eq!(view.label, Text::plain("Two songs"));
    assert_eq!(view.tabs.len(), 1);
    assert_eq!(
        (view.tabs[0].kind, view.tabs[0].why.clone()),
        (None, Some(Text::new("drop.ipodReadOnly")))
    );
    let output = library.input(intent(Intent::IpodWritable {
        root: "pod".into(),
        writable: true,
    }));
    assert_eq!(copy_view(&output).unwrap().tabs[0].kind, Some(TargetKind::Ipod));

    let output = library.input(intent(Intent::CopyTo { root: "pod".into() }));
    assert!(!copy_view(&output).unwrap().open);
    let view = drop_view(&output).unwrap();
    assert!(view.open && view.copied);
    assert_eq!(view.target.as_ref().unwrap().root, "pod");
    assert_eq!(view.songs.len(), 2);

    let output = library.input(intent(Intent::ConfirmDrop { job: 12 }));
    let first = id_of(
        &output,
        |effect| matches!(effect, Effect::CopyIn { root, song: SongSource::Track { root: from, path }, .. } if root == "pod" && from == "r" && path == "A/a.mp3"),
    );
    let added = || Outcome::Copied {
        result: CopyResult::Added,
        why: String::new(),
    };
    let output = done(&mut library, first, added());
    let second = id_of(&output, |effect| matches!(effect, Effect::CopyIn { .. }));
    let output = done(&mut library, second, added());
    let send = id_of(
        &output,
        |effect| matches!(effect, Effect::SendStaged { root, any: true } if root == "pod"),
    );
    let output = done(&mut library, send, Outcome::Sent { count: 2 });
    assert_eq!(job_done(&output), Some((12, true, false)));
    assert_eq!(drop_view(&output).unwrap().report.as_ref().unwrap().added, 2);
}

#[test]
fn where_a_drop_cannot_go_is_said() {
    let mut library = library();
    assert_eq!(library.drop_view().refusal, Some(Text::new("drop.noRoot")));
    shelf_root_with(
        &mut library,
        Caps {
            family: true,
            shared: true,
            ..Caps::default()
        },
    );
    let view = library.drop_view();
    assert_eq!((view.here, view.refusal), (None, Some(Text::new("drop.shared"))));
    library.input(intent(Intent::DropStarted));
    assert!(!library.drop_view().open, "nothing opens where it cannot go");
}

fn lookup_view(output: &Output) -> Option<&LookupView> {
    output.patches.iter().find_map(|patch| match patch {
        Patch::Lookup(view) => Some(&**view),
        _ => None,
    })
}

/// The fetches asked, by address: their ids, addresses and waits.
fn fetches(output: &Output) -> Vec<(u64, String, f64, BTreeMap<String, String>)> {
    output
        .requests
        .iter()
        .filter_map(|request| match &request.effect {
            Effect::Fetch { url, headers, delay_ms } => Some((request.id, url.clone(), *delay_ms, headers.clone())),
            _ => None,
        })
        .collect()
}

fn fetched(status: u16, json: serde_json::Value) -> Outcome {
    Outcome::Fetched {
        status,
        text: json.to_string(),
    }
}

/// A/a and A/b in the dialog, on its Rename tab.
fn looking(library: &mut Library) -> Output {
    shelf_root(library);
    library.input(intent(Intent::PickMany {
        tracks: vec!["A/a.mp3".into(), "A/b.mp3".into()],
        on: true,
    }));
    open_dialog(library, DialogTab::Rename, None, true)
}

fn musicbrainz_release() -> serde_json::Value {
    serde_json::json!({
        "id": "m1",
        "title": "Album",
        "date": "2001-02-03",
        "artist-credit": [{ "name": "Band", "artist": { "id": "art" } }],
        "release-group": { "id": "group" },
        "media": [{ "position": 1, "format": "CD", "tracks": [
            { "id": "t1", "position": 1, "title": "One", "recording": { "id": "rec1" } },
            { "id": "t2", "position": 2, "title": "Two", "recording": { "id": "rec2" } }
        ] }]
    })
}

#[test]
fn the_lookup_searches_both_sources_at_their_pace_and_merges_what_they_found() {
    let mut library = library();
    let output = looking(&mut library);
    // What the tracks share: no album tag, so their folder's name.
    let view = lookup_view(&output).unwrap();
    assert_eq!((view.album.as_str(), view.artist.as_str()), ("A", ""));
    assert_eq!(view.sources, SOURCES.to_vec());
    library.input(intent(Intent::LookupToken {
        token: " secret ".into(),
    }));
    assert!(library.lookup_view().token);

    let output = library.input(intent(Intent::SearchReleases));
    assert_eq!(library.lookup_view().busy, Some(LookupBusy::Search));
    let asked = fetches(&output);
    assert_eq!(asked.len(), 2);
    let (brainz, url, delay, headers) = asked[0].clone();
    assert!(
        url.starts_with("https://musicbrainz.org/ws/2/release/?query=release%3A%22A%22"),
        "{url}"
    );
    assert_eq!((delay, headers.len()), (0.0, 0));
    let (discogs, url, _, headers) = asked[1].clone();
    assert!(url.starts_with("https://api.discogs.com/database/search?"), "{url}");
    assert_eq!(
        headers.get("Authorization").map(String::as_str),
        Some("Discogs token=secret")
    );

    // Discogs busy: asked again, later (twice its pace).
    let output = done(&mut library, discogs, fetched(429, serde_json::json!({})));
    let again = fetches(&output);
    assert_eq!(again.len(), 1);
    assert_eq!(again[0].2, 2100.0);
    done(
        &mut library,
        again[0].0,
        fetched(
            200,
            serde_json::json!({ "results": [{ "id": 7, "type": "release", "title": "Band - A" }] }),
        ),
    );
    assert_eq!(
        library.lookup_view().busy,
        Some(LookupBusy::Search),
        "MusicBrainz still to answer"
    );
    let output = done(
        &mut library,
        brainz,
        fetched(
            200,
            serde_json::json!({ "releases": [{ "id": "m1", "title": "A", "track-count": 2, "media": [{ "format": "CD" }] }] }),
        ),
    );
    let view = lookup_view(&output).unwrap();
    assert_eq!(view.busy, None);
    assert!(view.searched && view.errors.is_empty());
    let found: Vec<(&str, u32)> = view
        .candidates
        .iter()
        .map(|candidate| (candidate.release.id.as_str(), candidate.fit))
        .collect();
    assert_eq!(found, vec![("m1", 100), ("7", 50)], "the best fit first");

    // Searched again at once: MusicBrainz waits its pace.
    let output = library.input(intent(Intent::SearchReleases));
    assert_eq!(fetches(&output)[0].2, 1100.0);
}

#[test]
fn a_release_chosen_is_planned_its_cover_fetched_and_the_fields_ticked_written() {
    let mut library = library();
    looking(&mut library);
    let output = library.input(intent(Intent::ChooseRelease {
        source: LookupSource::Musicbrainz,
        id: "m1".into(),
    }));
    let (id, url, ..) = fetches(&output)[0].clone();
    assert!(url.starts_with("https://musicbrainz.org/ws/2/release/m1?inc="), "{url}");
    let output = done(&mut library, id, fetched(200, musicbrainz_release()));
    let cover = id_of(
        &output,
        |effect| matches!(effect, Effect::FetchCover { url, max: 1000 } if url.ends_with("/release/m1/front-1200")),
    );
    let view = lookup_view(&output).unwrap();
    assert_eq!(view.cover.state, Some(CoverState::Loading));
    let chosen = view.chosen.as_ref().unwrap();
    // Paired by their order (no numbers, titles or lengths to go by).
    assert_eq!(chosen.plans[0].name, "a.mp3");
    assert_eq!(
        chosen.plans[0].track.as_ref().map(|track| track.title.as_str()),
        Some("One")
    );
    assert_eq!(
        chosen.columns,
        vec![
            LookupField::Title,
            LookupField::Artist,
            LookupField::Album,
            LookupField::AlbumArtist,
            LookupField::TrackNumber,
            LookupField::Year
        ]
    );
    assert_eq!(chosen.ids.len(), 5);
    assert_eq!(chosen.unpaired, 0);
    assert_eq!(view.fields.len(), 11, "every field that changes ticked");

    let output = done(
        &mut library,
        cover,
        Outcome::Picture {
            data_url: "data:image/jpeg;base64,AA==".into(),
        },
    );
    let view = lookup_view(&output).unwrap();
    assert_eq!(
        (view.cover.state, view.cover.on),
        (Some(CoverState::Ready), true),
        "no file has one"
    );
    library.input(intent(Intent::ToggleLookupIds { on: false }));
    library.input(intent(Intent::ToggleLookupField {
        field: LookupField::Title,
        on: false,
    }));
    let view = library.lookup_view();
    assert_eq!((view.fields.len(), view.count), (5, 2));

    let output = library.input(intent(Intent::ApplyLookup { job: 5 }));
    let Effect::SaveTags { path, metadata, .. } = effects(&output)[0] else {
        panic!("saved")
    };
    assert_eq!(path, "A/a.mp3");
    assert_eq!((metadata.title.as_str(), metadata.album.as_str()), ("A/a.mp3", "Album"));
    assert_eq!(
        (metadata.track_number.as_str(), metadata.year.as_str()),
        ("1/2", "2001")
    );
    assert_eq!(metadata.cover_data_url.as_deref(), Some("data:image/jpeg;base64,AA=="));
    assert_eq!(metadata.mb_album_id, None, "the ids unticked");

    // Back to the releases found.
    library.input(intent(Intent::LeaveRelease));
    assert!(library.lookup_view().chosen.is_none());
}

#[test]
fn a_source_that_fails_says_so_and_other_tracks_start_afresh() {
    let mut library = library();
    looking(&mut library);
    library.input(intent(Intent::ToggleLookupSource {
        source: LookupSource::Discogs,
        on: false,
    }));
    library.input(intent(Intent::ToggleLookupSource {
        source: LookupSource::Musicbrainz,
        on: false,
    }));
    assert_eq!(
        library.lookup_view().sources,
        vec![LookupSource::Musicbrainz],
        "one at least"
    );
    library.input(intent(Intent::LookupTerms {
        album: Some("Typed".into()),
        artist: None,
    }));
    let output = library.input(intent(Intent::SearchReleases));
    let (id, url, ..) = fetches(&output)[0].clone();
    assert!(url.contains("Typed"));
    // Busy three times: given up after two more tries.
    let output = done(&mut library, id, fetched(503, serde_json::json!({})));
    let id = fetches(&output)[0].0;
    let output = done(&mut library, id, fetched(503, serde_json::json!({})));
    let id = fetches(&output)[0].0;
    let output = done(&mut library, id, fetched(503, serde_json::json!({})));
    assert!(fetches(&output).is_empty());
    let view = lookup_view(&output).unwrap();
    assert_eq!(
        view.errors,
        vec![
            Text::new("lookup.failedStatus")
                .with("source", "MusicBrainz")
                .with("status", 503)
        ]
    );
    assert!(!view.searched && view.busy.is_none());

    let output = library.input(intent(Intent::SearchReleases));
    let id = fetches(&output)[0].0;
    let output = done(
        &mut library,
        id,
        Outcome::Failed {
            code: "source".into(),
            message: "offline".into(),
        },
    );
    assert_eq!(lookup_view(&output).unwrap().errors, vec![Text::plain("offline")]);

    // Another track picked: afresh, from its tags.
    let output = library.input(intent(Intent::Pick {
        track: "top.mp3".into(),
        range: false,
    }));
    let view = lookup_view(&output).unwrap();
    assert_eq!((view.album.as_str(), view.errors.len()), ("", 0));
}

fn menu(library: &mut Library, target: MenuFor, facts: MenuFacts) -> Vec<String> {
    let output = library.input(intent(Intent::OpenMenu { target, facts }));
    output
        .patches
        .iter()
        .find_map(|patch| match patch {
            Patch::Menu { items } => Some(items.iter().map(|item| item.id.clone()).collect()),
            _ => None,
        })
        .unwrap()
}

/// What the interface tells with a menu (an editor's role is the account's: with no service
/// behind the interface, everyone may do everything).
fn editor() -> MenuFacts {
    MenuFacts::default()
}

#[test]
fn a_tracks_menu_offers_what_the_person_may_do_here() {
    let mut library = library();
    shelf_root(&mut library);
    library.input(intent(Intent::ToggleFolder { folder: "A".into() }));
    let row = MenuFor::Row {
        key: "track:A/a.mp3".into(),
    };
    let all = menu(&mut library, row.clone(), editor());
    assert_eq!(
        all,
        vec![
            "next", "queue", "playlist", "album", "artist", "info", "edit", "rename", "remove"
        ]
    );
    // A listener: nothing that changes the files.
    let mut listening = signed_in_as("listener");
    shelf_root(&mut listening);
    listening.input(intent(Intent::ToggleFolder { folder: "A".into() }));
    assert_eq!(
        menu(&mut listening, row.clone(), MenuFacts::default()),
        vec!["next", "queue", "album", "artist", "info"]
    );
    // With the selection: the labels say how many; another tab to copy to; an iPod to send to.
    library.input(intent(Intent::PickMany {
        tracks: vec!["A/a.mp3".into(), "B/c.mp3".into()],
        on: true,
    }));
    library.input(Input::Intent(Intent::AddRoot {
        id: Some("o".into()),
        label: "Other".into(),
        caps: Caps::default(),
        view: None,
        expanded_albums: vec![],
        active_row_key: None,
        activate: false,
    }));
    let output = library.input(intent(Intent::OpenMenu {
        target: row,
        facts: MenuFacts {
            send_to_ipod: true,
            ..MenuFacts::default()
        },
    }));
    let Some(Patch::Menu { items }) = output.patches.iter().find(|patch| matches!(patch, Patch::Menu { .. })) else {
        panic!("its items")
    };
    assert_eq!(items[0].label, Text::counted("menu.playNext", 2));
    let ids: Vec<&str> = items.iter().map(|item| item.id.as_str()).collect();
    assert!(ids.contains(&"copyTo") && !ids.contains(&"sendToIpod"));
}

/// The one way to another tab or to an iPod, in every menu of songs (the owner, 2026-12-31).
#[test]
fn every_menu_copies_its_songs_to_an_ipod() {
    let mut library = library();
    shelf_root(&mut library);
    let facts = MenuFacts {
        send_to_ipod: true,
        ..MenuFacts::default()
    };
    let tracks = vec!["A/a.mp3".to_owned(), "B/c.mp3".into()];
    let targets = [
        MenuFor::Row { key: "folder:A".into() },
        MenuFor::Track {
            track: "A/a.mp3".into(),
        },
        MenuFor::Album {
            title: "A".into(),
            tracks: tracks.clone(),
        },
        MenuFor::List {
            kind: ListKind::Playlist,
            name: "Mine".into(),
            path: Some("Mine.m3u8".into()),
            tracks: tracks.clone(),
        },
        MenuFor::Shown { artist: None },
    ];
    for target in targets {
        // Nowhere to copy them: no other tab, no iPod.
        assert!(!menu(&mut library, target.clone(), MenuFacts::default()).contains(&"copyTo".to_owned()));
        assert!(menu(&mut library, target.clone(), facts.clone()).contains(&"copyTo".to_owned()));
        library.input(intent(Intent::ChooseMenu { id: "copyTo".into() }));
        // The dialog is answered with an iPod: the interface is handed the songs.
        let output = library.input(intent(Intent::CopyTo {
            root: "ipod:/nano".into(),
        }));
        let sent = output.patches.iter().find_map(|patch| match patch {
            Patch::MenuAct(MenuAct::SendToIpod { root, tracks }) => Some((root.clone(), tracks.clone())),
            _ => None,
        });
        let (root, sent) = sent.unwrap_or_else(|| panic!("{target:?}"));
        assert_eq!(root, "r");
        assert!(sent.contains(&"A/a.mp3".to_owned()), "{target:?}");
    }
}

/// The desktop's by what its root is; a browser's once the interface knows it can be written (B5).
#[test]
fn songs_are_taken_off_an_ipod_that_can_be_written() {
    let row = MenuFor::Row {
        key: "track:A/a.mp3".into(),
    };
    let offered = |caps: Caps, facts: MenuFacts| {
        let mut library = library();
        shelf_root_with(&mut library, caps);
        library.input(intent(Intent::ToggleFolder { folder: "A".into() }));
        menu(&mut library, row.clone(), facts).contains(&"removeFromIpod".to_owned())
    };
    let ipod = |apple: bool| Caps {
        ipod: true,
        ipod_apple: apple,
        ..Caps::default()
    };
    let writable = MenuFacts {
        remove_from_ipod: true,
        ..MenuFacts::default()
    };
    assert!(offered(ipod(true), MenuFacts::default()));
    assert!(!offered(ipod(false), MenuFacts::default()));
    assert!(offered(ipod(false), writable.clone()));
    assert!(!offered(Caps::default(), writable), "a folder is not an iPod");
}

#[test]
fn a_family_songs_menu_adds_it_to_the_shared_queue_where_one_may() {
    let family = Caps {
        family: true,
        ..Caps::default()
    };
    let row = MenuFor::Row {
        key: "track:A/a.mp3".into(),
    };
    let mut own = library();
    shelf_root(&mut own);
    own.input(intent(Intent::ToggleFolder { folder: "A".into() }));
    let mut library = library();
    shelf_root_with(&mut library, family);
    library.input(intent(Intent::ToggleFolder { folder: "A".into() }));
    // Not offered unless the interface says there is a queue the person may add to.
    assert!(!menu(&mut library, row.clone(), MenuFacts::default()).contains(&"sharedQueue".to_owned()));
    let facts = MenuFacts {
        shared_queue: true,
        ..MenuFacts::default()
    };
    let ids = menu(&mut library, row.clone(), facts.clone());
    assert_eq!(&ids[..3], ["next", "queue", "sharedQueue"], "{ids:?}");
    let output = library.input(intent(Intent::ChooseMenu {
        id: "sharedQueue".into(),
    }));
    assert!(output.patches.iter().any(|patch| matches!(
        patch,
        Patch::MenuAct(MenuAct::SharedQueue { tracks, .. }) if tracks == &vec!["A/a.mp3".to_owned()]
    )));
    // A folder of this machine has no shared queue.
    assert!(!menu(&mut own, row, facts).contains(&"sharedQueue".to_owned()));
}

#[test]
fn a_servers_folder_songs_are_added_to_ones_own_music_too() {
    let served = Caps {
        served: true,
        ..Caps::default()
    };
    let row = MenuFor::Row {
        key: "track:A/a.mp3".into(),
    };
    let mut library = library();
    shelf_root_with(&mut library, served);
    library.input(intent(Intent::ToggleFolder { folder: "A".into() }));
    let ids = menu(&mut library, row.clone(), editor());
    assert!(
        ids.contains(&"adopt".to_owned()) && ids.contains(&"playlist".to_owned()),
        "{ids:?}"
    );
    let output = library.input(intent(Intent::ChooseMenu { id: "adopt".into() }));
    assert!(output.patches.iter().any(|patch| matches!(
        patch,
        Patch::MenuAct(MenuAct::Adopt { tracks, .. }) if tracks == &vec!["A/a.mp3".to_owned()]
    )));
    let folder = menu(&mut library, MenuFor::Row { key: "folder:A".into() }, editor());
    assert!(folder.contains(&"adopt".to_owned()), "{folder:?}");
    // A listener adds nothing.
    let mut listening = signed_in_as("listener");
    shelf_root_with(&mut listening, served);
    listening.input(intent(Intent::ToggleFolder { folder: "A".into() }));
    let ids = menu(&mut listening, row, MenuFacts::default());
    assert!(!ids.contains(&"adopt".to_owned()), "{ids:?}");
}

#[test]
fn in_music_shared_with_one_songs_are_added_to_ones_own_not_to_a_list() {
    let shared = Caps {
        family: true,
        shared: true,
        ..Caps::default()
    };
    let row = MenuFor::Row {
        key: "track:A/a.mp3".into(),
    };
    let mut library = library();
    shelf_root_with(&mut library, shared);
    library.input(intent(Intent::ToggleFolder { folder: "A".into() }));
    let ids = menu(&mut library, row.clone(), editor());
    assert!(
        ids.contains(&"adopt".to_owned()) && !ids.contains(&"playlist".to_owned()),
        "{ids:?}"
    );
    let output = library.input(intent(Intent::ChooseMenu { id: "adopt".into() }));
    assert!(output.patches.iter().any(|patch| matches!(
        patch,
        Patch::MenuAct(MenuAct::Adopt { tracks, .. }) if tracks == &vec!["A/a.mp3".to_owned()]
    )));
    // A folder's menu too.
    let folder = menu(&mut library, MenuFor::Row { key: "folder:A".into() }, editor());
    assert!(
        folder.contains(&"adopt".to_owned()) && !folder.contains(&"playlist".to_owned()),
        "{folder:?}"
    );
    // A listener adds nothing.
    let mut listening = signed_in_as("listener");
    shelf_root_with(&mut listening, shared);
    listening.input(intent(Intent::ToggleFolder { folder: "A".into() }));
    let ids = menu(&mut listening, row, MenuFacts::default());
    assert!(
        !ids.contains(&"adopt".to_owned()) && !ids.contains(&"playlist".to_owned()),
        "{ids:?}"
    );
    // Each renames for themselves (their names, 2026-12-17); removing stays the owner's.
    assert!(
        ids.contains(&"rename".to_owned()) && !ids.contains(&"remove".to_owned()),
        "{ids:?}"
    );
}

#[test]
fn a_menus_item_chosen_is_done_by_the_engine_or_asked_of_the_interface() {
    let mut library = library();
    shelf_root(&mut library);
    library.input(intent(Intent::ToggleFolder { folder: "A".into() }));
    library.input(intent(Intent::PickMany {
        tracks: vec!["B/c.mp3".into(), "A/a.mp3".into()],
        on: true,
    }));
    let row = MenuFor::Row {
        key: "track:A/a.mp3".into(),
    };
    // Queued next: the selection, in the order it plays, and what to say.
    menu(&mut library, row.clone(), editor());
    let output = library.input(intent(Intent::ChooseMenu { id: "next".into() }));
    let (tracks, _) = played(&output).unwrap();
    assert_eq!(tracks, vec!["A/a.mp3".to_string(), "B/c.mp3".into()]);
    assert!(output.patches.iter().any(|patch| matches!(
        patch,
        Patch::Toast(text) if *text == Text::counted("message.playNext", 2).with_text("title", Text::counted("tracks.count", 2))
    )));
    // Chosen again without a menu open: nothing.
    let output = library.input(intent(Intent::ChooseMenu { id: "next".into() }));
    assert!(played(&output).is_none());
    // A selected track dropped on the queue: the selection, at its end (2026-12-17); a track
    // outside it, that track alone.
    let output = library.input(intent(Intent::DropOnQueue {
        target: row.clone(),
        at: None,
    }));
    let (tracks, _) = played(&output).unwrap();
    assert_eq!(tracks[tracks.len() - 2..], ["A/a.mp3".to_string(), "B/c.mp3".into()]);
    let output = library.input(intent(Intent::DropOnQueue {
        target: MenuFor::Track {
            track: "top.mp3".into(),
        },
        at: None,
    }));
    let (tracks, _) = played(&output).unwrap();
    assert_eq!(tracks.last().map(String::as_str), Some("top.mp3"));
    // Dropped at a place (2026-12-19): there, among the ones queued on purpose; before the one
    // playing, right after it.
    let output = library.input(intent(Intent::DropOnQueue {
        target: MenuFor::Track {
            track: "top.mp3".into(),
        },
        at: Some(0),
    }));
    let (tracks, index) = played(&output).unwrap();
    assert_eq!(tracks[index as usize + 1], "top.mp3");

    // Rename: the dialog on the selection.
    menu(&mut library, row.clone(), editor());
    library.input(intent(Intent::ChooseMenu { id: "rename".into() }));
    let view = library.dialog_view();
    assert!(view.open && view.tab == DialogTab::Rename);
    library.input(intent(Intent::CloseDialog));

    // A folder's: added to a playlist, its tracks named by the folder.
    menu(&mut library, MenuFor::Row { key: "folder:A".into() }, editor());
    library.input(intent(Intent::ChooseMenu { id: "playlist".into() }));
    let view = library.playlist_dialog_view();
    assert!(view.open);
    assert_eq!(view.label, Text::plain("A"));
    library.input(intent(Intent::ClosePlaylistDialog));

    // Go to the album: the interface shows Details.
    menu(&mut library, row.clone(), editor());
    let output = library.input(intent(Intent::ChooseMenu { id: "album".into() }));
    assert!(
        output
            .patches
            .contains(&Patch::MenuAct(MenuAct::Pane { pane: Pane::Details }))
    );
    assert_eq!(library.active_root().unwrap().view, LibraryView::Albums);

    // Not offered to a listener: not done.
    sign_in_as(&mut library, "listener");
    menu(&mut library, row, MenuFacts::default());
    library.input(intent(Intent::ChooseMenu { id: "rename".into() }));
    assert!(!library.dialog_view().open);
}

#[test]
fn a_lists_menu_is_off_when_it_has_no_songs_and_an_entrys_moves_it() {
    let mut library = library();
    shelf_root(&mut library);
    let list = |tracks: Vec<String>| MenuFor::List {
        kind: ListKind::Playlist,
        name: "Mine".into(),
        path: Some("Mine.m3u".into()),
        tracks,
    };
    let output = library.input(intent(Intent::OpenMenu {
        target: list(vec![]),
        facts: editor(),
    }));
    let Some(Patch::Menu { items }) = output.patches.iter().find(|patch| matches!(patch, Patch::Menu { .. })) else {
        panic!("its items")
    };
    let off: Vec<(&str, bool)> = items.iter().map(|item| (item.id.as_str(), item.disabled)).collect();
    assert_eq!(
        off,
        vec![
            ("next", true),
            ("queue", true),
            ("radio", true),
            ("renameList", false),
            ("export", true),
            ("delete", false)
        ]
    );
    library.input(intent(Intent::ChooseMenu { id: "next".into() }));
    menu(&mut library, list(vec!["A/a.mp3".into()]), editor());
    let output = library.input(intent(Intent::ChooseMenu { id: "export".into() }));
    assert!(matches!(effects(&output)[..], [Effect::Export { .. }]));
}

#[test]
fn the_menus_patches_go_as_json() {
    let patches = vec![
        Patch::Toast(Text::counted("message.queued", 2)),
        Patch::Menu {
            items: vec![MenuItem {
                id: "next".into(),
                label: Text::new("menu.playNext"),
                danger: false,
                rule: false,
                disabled: false,
            }],
        },
        Patch::MenuAct(MenuAct::Pane { pane: Pane::Details }),
        Patch::Player { act: PlayerAct::Toggle },
        Patch::Queue(Box::new(QueueView {
            queue: Some(PlaybackQueue {
                items: vec![QueueItem {
                    root_id: "r".into(),
                    track_id: "a.mp3".into(),
                    queued: Some(true),
                    mixed: None,
                    disc: None,
                }],
                source_label: String::new(),
            }),
            label: Some(Text::plain("A")),
            index: 0,
            repeat: Repeat::All,
            upcoming: vec![0],
            has_next: true,
            has_previous: true,
            cue: Some("r:a.mp3".into()),
            asking: false,
            closing: None,
            resume: Some(Resume { at: 12.5, play: true }),
            sound: Sound::default(),
        })),
    ];
    for patch in patches {
        let json = serde_json::to_value(&patch).unwrap();
        assert_eq!(serde_json::from_value::<Patch>(json).unwrap(), patch);
    }
    let json = serde_json::to_value(Patch::MenuAct(MenuAct::Pane { pane: Pane::Details })).unwrap();
    assert_eq!(
        json,
        serde_json::json!({ "part": "menuAct", "type": "pane", "pane": "details" })
    );
    let json = serde_json::to_value(Patch::Player {
        act: PlayerAct::Restart,
    })
    .unwrap();
    assert_eq!(json, serde_json::json!({ "part": "player", "act": "restart" }));
}

#[test]
fn a_play_counts_once_and_a_reload_comes_back_where_it_was() {
    let mut library = library();
    shelf_root(&mut library);
    library.input(intent(Intent::PlayTracks {
        root: "r".into(),
        tracks: vec!["A/a.mp3".into(), "A/b.mp3".into()],
        at: 0,
        label: "A".into(),
        toggle: false,
        shuffle: false,
    }));
    let progress = |library: &mut Library, key: &str, at: f64| {
        library.input(intent(Intent::TrackProgress {
            key: key.into(),
            at,
            length: 100.0,
        }))
    };
    let plays = |output: &Output| {
        output
            .patches
            .iter()
            .filter_map(|patch| match patch {
                Patch::Played { root, path } => Some(format!("{root}:{path}")),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    assert!(
        plays(&progress(&mut library, "r:A/a.mp3", 49.0)).is_empty(),
        "not yet half"
    );
    assert_eq!(plays(&progress(&mut library, "r:A/a.mp3", 50.0)), vec!["r:A/a.mp3"]);
    assert!(
        plays(&progress(&mut library, "r:A/a.mp3", 70.0)).is_empty(),
        "counted once"
    );
    // A report of another track (one the player let go) changes nothing.
    assert!(plays(&progress(&mut library, "r:A/b.mp3", 70.0)).is_empty());
    // The next track counts on its own; back to the first, it counts again.
    library.input(intent(Intent::QueueNext));
    assert_eq!(plays(&progress(&mut library, "r:A/b.mp3", 60.0)), vec!["r:A/b.mp3"]);
    library.input(intent(Intent::QueuePrevious));
    assert_eq!(plays(&progress(&mut library, "r:A/a.mp3", 60.0)), vec!["r:A/a.mp3"]);

    // After a reload: the queue as far as its roots reopened, the current track where it was.
    let mut library = self::library();
    shelf_root(&mut library);
    // As the page kept it before the engine did: its name in `sourceLabel` only.
    let saved = r#"{"queue":{"items":[{"rootId":"gone","trackId":"x.mp3"},{"rootId":"r","trackId":"A/b.mp3"}],"sourceLabel":"Mine"},"index":1,"position":42,"playing":true}"#;
    let output = library.input(intent(Intent::RestorePlayback {
        saved: Some(saved.into()),
    }));
    assert_eq!(played(&output), Some((vec!["A/b.mp3".into()], 0)));
    assert!(player_acts(&output).is_empty(), "the player plays it there itself");
    let view = library.queue_view();
    assert_eq!(view.resume, Some(Resume { at: 42.0, play: true }));
    assert_eq!(view.label, Some(Text::plain("Mine")));
    // Loaded there, it is not resumed again.
    progress(&mut library, "r:A/b.mp3", 42.0);
    assert_eq!(library.queue_view().resume, None);
}

#[test]
fn the_music_is_kept_for_a_reload_and_comes_back_as_kept() {
    let mut library = library();
    shelf_root(&mut library);
    let kept = |output: &Output| {
        output.patches.iter().find_map(|patch| match patch {
            Patch::KeepPlayback { saved } => Some(saved.clone()),
            _ => None,
        })
    };
    let output = library.input(intent(Intent::Play {
        row: Some("folder:A".into()),
        track: None,
        how: How::Play,
    }));
    let saved = kept(&output).expect("kept as it starts");
    let value: serde_json::Value = serde_json::from_str(&saved).unwrap();
    assert_eq!(value["index"], 0);
    assert_eq!(value["queue"]["sourceLabel"], "A");
    assert_eq!(value["playing"], false, "not yet playing: the player says when it does");
    library.input(intent(Intent::Playing { on: true }));
    let progress = |library: &mut Library, at: f64| {
        library.input(intent(Intent::TrackProgress {
            key: "r:A/a.mp3".into(),
            at,
            length: 100.0,
        }))
    };
    assert!(kept(&progress(&mut library, 0.4)).is_none(), "less than a second on");
    let saved = kept(&progress(&mut library, 1.2)).expect("a second on");
    // A name the interface says (not a list's own words) is kept as a text, and comes back so.
    let mut value: serde_json::Value = serde_json::from_str(&saved).unwrap();
    value["label"] = serde_json::to_value(Text::new("lists.allSongs")).unwrap();
    value["queue"]["sourceLabel"] = "".into();
    let mut other = self::library();
    shelf_root(&mut other);
    other.input(intent(Intent::RestorePlayback {
        saved: Some(value.to_string()),
    }));
    let view = other.queue_view();
    assert_eq!(view.label, Some(Text::new("lists.allSongs")));
    assert_eq!(view.resume, Some(Resume { at: 1.2, play: true }));
    let restored = other.kept_playback().unwrap();
    assert_eq!(
        (restored.position, restored.playing),
        (1.2, true),
        "kept as it comes back"
    );
    // Emptied: kept as nothing.
    assert_eq!(kept(&library.input(intent(Intent::ClearQueue))).as_deref(), Some(""));
    // Nothing kept, nothing restored.
    other.input(intent(Intent::RestorePlayback { saved: None }));
}

#[test]
fn the_sound_is_told_as_preferences_keep_it() {
    let mut library = bare_library();
    assert_eq!(library.queue_view().sound, Sound::default());
    library.input(intent(Intent::RestorePreferences {
        saved: serde_json::json!({ "transition": "crossfade", "crossfadeSeconds": "30" }),
    }));
    let sound = library.queue_view().sound;
    assert_eq!(sound.transition, crate::domain::transition::Transition::Crossfade);
    assert_eq!(sound.crossfade_seconds, 12.0, "at most twelve seconds");
    library.input(intent(Intent::Prefer(PreferencesChange {
        crossfade_seconds: Some(3.4),
        ..PreferencesChange::default()
    })));
    assert_eq!(library.queue_view().sound.crossfade_seconds, 3.0, "whole seconds");
    library.input(intent(Intent::RestorePreferences {
        saved: serde_json::json!({ "transition": "loud" }),
    }));
    assert_eq!(library.queue_view().sound, Sound::default());
}

fn preferences_sent(output: &Output) -> Option<&Preferences> {
    output.patches.iter().find_map(|patch| match patch {
        Patch::Preferences(preferences) => Some(&**preferences),
        _ => None,
    })
}

#[test]
fn the_preferences_are_sent_once_restored_and_whenever_they_change() {
    let mut library = bare_library();
    // Not restored: nothing to keep (the defaults would overwrite what the interface kept).
    let output = library.input(intent(Intent::Prefer(PreferencesChange {
        density: Some(Density::Compact),
        ..PreferencesChange::default()
    })));
    assert!(preferences_sent(&output).is_none());

    // Kept by the web page: each field leniently, the ones not understood at their default.
    let output = library.input(intent(Intent::RestorePreferences {
        saved: serde_json::json!({
            "look": "colibri",
            "tone": "dark",
            "language": "ES",
            "density": "spacious",
            "shownViews": "albums, files, nonsense",
            "songsInFolders": true,
            "spectrumLook": "sparkles",
            "peakFall": "very-slow",
            "autoMini": false,
            "output": "exclusive",
            "ownPlayer": true,
            "renamePattern": "%title%",
            "renameDirection": "fromName",
            "dropPattern": "",
            "lookupSources": ["discogs", "discogs"],
        }),
    }));
    let sent = preferences_sent(&output).expect("sent once restored").clone();
    assert_eq!(sent.look, Look::Colibri);
    assert_eq!(sent.tone, Tone::Dark);
    assert_eq!(sent.language, "es");
    assert_eq!(sent.density, Density::Spacious);
    assert_eq!(
        sent.shown_views,
        vec![LibraryView::Files, LibraryView::Albums],
        "in their order"
    );
    assert!(sent.songs_in_folders && !sent.songs_in_views);
    assert_eq!(
        sent.spectrum_look,
        SpectrumLook::Segments,
        "not understood: the default"
    );
    assert_eq!(sent.peak_fall, PeakFall::VerySlow);
    assert!(!sent.auto_mini);
    assert_eq!(sent.output, crate::domain::output::OutputKind::Exclusive);
    assert!(sent.own_player && !sent.bit_perfect, "the phone's own player, as kept");
    assert!(sent.classify_only_charging, "not kept: only while charging");
    assert_eq!(sent.rename_pattern, "%title%");
    assert_eq!(sent.rename_direction, Direction::FromName);
    assert_eq!(
        sent.drop_pattern,
        Preferences::default().drop_pattern,
        "empty: the default"
    );
    assert_eq!(sent.lookup_sources, vec![LookupSource::Discogs]);
    // The engine's parts follow them.
    assert_eq!(library.renamer.pattern, "%title%");
    assert_eq!(library.lookup.sources, vec![LookupSource::Discogs]);

    // Nothing changed: nothing sent.
    let output = library.input(intent(Intent::Prefer(PreferencesChange::default())));
    assert!(preferences_sent(&output).is_none());

    // The phone's own player, turned off.
    let output = library.input(intent(Intent::Prefer(PreferencesChange {
        own_player: Some(false),
        ..PreferencesChange::default()
    })));
    assert!(!preferences_sent(&output).expect("changed").own_player);

    // A phone classifying unplugged too, and kept so.
    let output = library.input(intent(Intent::Prefer(PreferencesChange {
        classify_only_charging: Some(false),
        ..PreferencesChange::default()
    })));
    assert!(!preferences_sent(&output).expect("changed").classify_only_charging);
    assert!(!preferences_of(&serde_json::json!({ "classifyOnlyCharging": false })).classify_only_charging);

    // Deck again; a look not understood is Deck's.
    let output = library.input(intent(Intent::Prefer(PreferencesChange {
        look: Some(Look::Deck),
        ..PreferencesChange::default()
    })));
    assert_eq!(preferences_sent(&output).expect("changed").look, Look::Deck);
    assert_eq!(preferences_of(&serde_json::json!({ "look": "neon" })).look, Look::Deck);

    // The old ways change them too; one view and one source stay.
    let output = library.input(intent(Intent::RenamePattern { pattern: String::new() }));
    assert_eq!(
        preferences_sent(&output).unwrap().rename_pattern,
        "",
        "an empty pattern, as typed"
    );
    library.input(intent(Intent::ToggleLookupSource {
        source: LookupSource::Discogs,
        on: false,
    }));
    assert_eq!(library.prefs.now.lookup_sources, vec![LookupSource::Discogs]);
    library.input(intent(Intent::Prefer(PreferencesChange {
        show_view: Some(ShowView {
            view: LibraryView::Files,
            on: false,
        }),
        ..PreferencesChange::default()
    })));
    let output = library.input(intent(Intent::Prefer(PreferencesChange {
        show_view: Some(ShowView {
            view: LibraryView::Albums,
            on: false,
        }),
        ..PreferencesChange::default()
    })));
    assert!(preferences_sent(&output).is_none(), "the last view shown stays");
    assert_eq!(library.prefs.now.shown_views, vec![LibraryView::Albums]);

    // A new interface is told them at once.
    let snapshot = library.snapshot();
    assert!(snapshot.iter().any(|patch| matches!(patch, Patch::Preferences(_))));
}

#[test]
fn details_shuffle_plays_every_track_once_in_an_order_of_chance() {
    let mut library = library();
    shelf_root(&mut library);
    let tracks: Vec<String> = ["A/a.mp3", "A/b.mp3", "B/c.mp3", "top.mp3"].map(String::from).into();
    let output = library.input(intent(Intent::PlayTracks {
        root: "r".into(),
        tracks: tracks.clone(),
        at: 2,
        label: "Mine".into(),
        toggle: false,
        shuffle: true,
    }));
    let (mut ids, index) = played(&output).expect("it plays");
    assert_eq!(index, 0, "from the first of the order");
    assert_eq!(player_acts(&output), vec![PlayerAct::Play]);
    assert_eq!(library.queue_view().label, None, "named after no list");
    ids.sort();
    assert_eq!(ids, tracks, "every track once");
}

/// The account's service requests in an output: (id, server, path, body, token).
fn services(output: &Output) -> Vec<(u64, String, String, Option<serde_json::Value>, TokenUse)> {
    output
        .requests
        .iter()
        .filter_map(|request| match &request.effect {
            Effect::Service {
                server,
                path,
                body,
                token,
                ..
            } => Some((request.id, server.clone(), path.clone(), body.clone(), *token)),
            _ => None,
        })
        .collect()
}

fn account_of(output: &Output) -> Option<AccountView> {
    output.patches.iter().rev().find_map(|patch| match patch {
        Patch::Account(view) => Some((**view).clone()),
        _ => None,
    })
}

fn act(library: &mut Library, act: AccountAct) -> Output {
    library.input(Input::Intent(Intent::Account { act, job: None }))
}

fn answered(json: serde_json::Value) -> Outcome {
    Outcome::Answered { json }
}

fn signed_in(output: &Output) -> Option<bool> {
    output.patches.iter().find_map(|patch| match patch {
        Patch::SignedIn { done } => Some(*done),
        _ => None,
    })
}

const ME: &str = r#"{"id":2,"name":"Ana","email":"ana@example.org","confirmed":true,"role":"editor","enabled":true}"#;

#[test]
fn signing_in_by_a_code_sent_by_email() {
    let mut library = library();
    // With no service behind the page, everything is allowed.
    assert!(library.can(Role::Owner));
    let output = act(&mut library, AccountAct::Start { home: String::new() });
    let asked = services(&output);
    assert_eq!(asked.len(), 1);
    assert_eq!(
        (asked[0].1.as_str(), asked[0].2.as_str(), &asked[0].3),
        ("", "auth/state", &None)
    );
    assert!(account_of(&output).is_some_and(|view| view.active && view.loading && !view.needed));
    assert!(!library.can(Role::Listener), "no one in yet");

    let state = serde_json::json!({ "signin": true, "me": null, "profiles": null, "smtp": true, "address": "https://music.example.org" });
    let output = done(&mut library, asked[0].0, answered(state));
    let view = account_of(&output).unwrap();
    assert!(view.needed && view.signin && view.smtp && !view.loading && view.me.is_none());
    assert_eq!(view.address, "https://music.example.org");

    let output = act(
        &mut library,
        AccountAct::AskCode {
            email: "ana@example.org".into(),
            lang: "es".into(),
        },
    );
    let asked = services(&output);
    assert_eq!(asked[0].2, "auth/code");
    assert_eq!(
        asked[0].3,
        Some(serde_json::json!({ "email": "ana@example.org", "lang": "es" }))
    );
    assert!(account_of(&output).unwrap().busy);
    // A refusal is said, and the step stays.
    let refused = Outcome::Failed {
        code: "smtp".into(),
        message: "Could not send".into(),
    };
    let view = account_of(&done(&mut library, asked[0].0, refused)).unwrap();
    assert!(!view.busy && view.step == SignInStep::Email);
    assert_eq!(view.error, Some(Text::plain("Could not send")));

    let asked = services(&act(
        &mut library,
        AccountAct::AskCode {
            email: "ana@example.org".into(),
            lang: "es".into(),
        },
    ));
    let view = account_of(&done(
        &mut library,
        asked[0].0,
        answered(serde_json::json!({ "attempt": "a1" })),
    ))
    .unwrap();
    assert!(view.step == SignInStep::Code && view.error.is_none() && view.email == "ana@example.org");

    let output = act(&mut library, AccountAct::CheckCode { code: "123456".into() });
    let asked = services(&output);
    assert_eq!(asked[0].2, "auth/code/check");
    assert_eq!(
        asked[0].3,
        Some(serde_json::json!({ "attempt": "a1", "code": "123456" }))
    );
    assert_eq!(asked[0].4, TokenUse::Ask, "a sign-in keeps the token answered");
    let me: serde_json::Value = serde_json::from_str(ME).unwrap();
    let output = done(
        &mut library,
        asked[0].0,
        answered(serde_json::json!({ "me": me, "token": "secret" })),
    );
    assert_eq!(signed_in(&output), Some(true));
    let view = account_of(&output).unwrap();
    assert!(!view.needed && view.step == SignInStep::Email);
    assert_eq!(
        view.me.as_ref().map(|me| (me.name.as_str(), me.role)),
        Some(("Ana", Role::Editor))
    );
    assert!(library.can(Role::Editor) && !library.can(Role::Admin));
    assert!(
        !serde_json::to_string(&view).unwrap().contains("secret"),
        "the token stays with the client"
    );
}

#[test]
fn the_account_follows_the_server_of_the_root_in_front() {
    let mut library = library();
    let output = act(
        &mut library,
        AccountAct::Start {
            home: "http://127.0.0.1:4646/".into(),
        },
    );
    let home = services(&output)[0].0;
    let me: serde_json::Value = serde_json::from_str(ME).unwrap();
    done(
        &mut library,
        home,
        answered(serde_json::json!({ "signin": true, "me": me })),
    );

    // Another server, quietly: its state read there, its sign-in asked for by the caller.
    let output = act(
        &mut library,
        AccountAct::FollowServer {
            server: Some("https://other.example".into()),
            quiet: true,
        },
    );
    let asked = services(&output);
    assert_eq!(
        (asked[0].1.as_str(), asked[0].2.as_str()),
        ("https://other.example", "auth/state")
    );
    assert!(account_of(&output).is_some_and(|view| view.me.is_none() && view.loading));
    let view = account_of(&done(
        &mut library,
        asked[0].0,
        answered(serde_json::json!({ "signin": true, "me": null })),
    ))
    .unwrap();
    assert!(!view.needed, "quiet");
    assert!(account_of(&act(&mut library, AccountAct::AskSignIn)).unwrap().needed);

    // Given up: back home (the interface follows it there).
    let output = act(&mut library, AccountAct::CancelSignIn);
    assert_eq!(signed_in(&output), Some(false));
    assert!(!account_of(&output).unwrap().needed);
    let output = act(
        &mut library,
        AccountAct::FollowServer {
            server: None,
            quiet: false,
        },
    );
    let asked = services(&output);
    assert_eq!(asked[0].1, "http://127.0.0.1:4646");
    // An answer from the server left meanwhile is dropped.
    let output = act(
        &mut library,
        AccountAct::FollowServer {
            server: Some("https://other.example".into()),
            quiet: false,
        },
    );
    assert!(
        account_of(&done(
            &mut library,
            asked[0].0,
            answered(serde_json::json!({ "me": me }))
        ))
        .is_none()
    );
    let again = services(&output)[0].0;
    assert!(
        account_of(&done(
            &mut library,
            again,
            answered(serde_json::json!({ "signin": true }))
        ))
        .unwrap()
        .needed
    );

    // The home server's own sign-in cannot be given up.
    let asked = services(&act(
        &mut library,
        AccountAct::FollowServer {
            server: None,
            quiet: false,
        },
    ));
    done(
        &mut library,
        asked[0].0,
        answered(serde_json::json!({ "signin": true })),
    );
    let output = act(&mut library, AccountAct::CancelSignIn);
    assert_eq!(signed_in(&output), None);
    assert!(account_of(&output).is_none(), "still asked");

    // Another server's refusal is not the account's; this one's asks to sign in, or starts again.
    assert!(
        account_of(&act(
            &mut library,
            AccountAct::Unauthorized {
                server: "https://x.example".into()
            }
        ))
        .is_none()
    );
    let asked = services(&act(&mut library, AccountAct::PickProfile { id: 2 }));
    assert_eq!((asked[0].2.as_str(), asked[0].4), ("auth/profile", TokenUse::Ask));
    done(&mut library, asked[0].0, answered(serde_json::json!({ "me": me })));
    let output = act(
        &mut library,
        AccountAct::Unauthorized {
            server: "http://127.0.0.1:4646".into(),
        },
    );
    assert!(output.patches.contains(&Patch::Reload));

    let output = act(&mut library, AccountAct::SignOut);
    let asked = services(&output);
    assert_eq!((asked[0].2.as_str(), asked[0].4), ("auth/signout", TokenUse::Forget));
    let refused = Outcome::Failed {
        code: "io".into(),
        message: "gone".into(),
    };
    assert!(
        done(&mut library, asked[0].0, refused).patches.contains(&Patch::Reload),
        "starts again however it went"
    );
}

/// The passkey effect in an output: (id, create, options).
fn passkey(output: &Output) -> Option<(u64, bool, serde_json::Value)> {
    output.requests.iter().find_map(|request| match &request.effect {
        Effect::Passkey { create, options } => Some((request.id, *create, options.clone())),
        _ => None,
    })
}

#[test]
fn passkeys_sign_in_and_are_added() {
    let mut library = library();
    let asked = services(&act(&mut library, AccountAct::Start { home: String::new() }));
    done(
        &mut library,
        asked[0].0,
        answered(serde_json::json!({ "signin": true })),
    );

    let asked = services(&act(&mut library, AccountAct::PasskeySignIn));
    assert_eq!(asked[0].2, "auth/passkey/options");
    let options = serde_json::json!({ "publicKey": { "challenge": "abc" } });
    let output = done(
        &mut library,
        asked[0].0,
        answered(serde_json::json!({ "options": options, "ceremony": "c1" })),
    );
    let (id, create, given) = passkey(&output).unwrap();
    assert!(!create && given == options);
    // Refused by the browser: said with the text it names.
    let refused = Outcome::Failed {
        code: "passkey".into(),
        message: "account.passkeyNotAllowed".into(),
    };
    let view = account_of(&done(&mut library, id, refused)).unwrap();
    assert!(!view.busy);
    assert_eq!(view.error, Some(Text::new("account.passkeyNotAllowed")));

    let asked = services(&act(&mut library, AccountAct::PasskeySignIn));
    let output = done(
        &mut library,
        asked[0].0,
        answered(serde_json::json!({ "options": options, "ceremony": "c2" })),
    );
    let (id, _, _) = passkey(&output).unwrap();
    let credential = serde_json::json!({ "id": "k" });
    let asked = services(&done(
        &mut library,
        id,
        Outcome::Credential {
            credential: credential.clone(),
        },
    ));
    assert_eq!(asked[0].2, "auth/passkey");
    assert_eq!(
        asked[0].3,
        Some(serde_json::json!({ "ceremony": "c2", "credential": credential }))
    );
    let me: serde_json::Value = serde_json::from_str(ME).unwrap();
    assert_eq!(
        signed_in(&done(
            &mut library,
            asked[0].0,
            answered(serde_json::json!({ "me": me }))
        )),
        Some(true)
    );

    // One added on this device, named; given up by the person, nothing said.
    let asked = services(&act(&mut library, AccountAct::AddPasskey { name: "Phone".into() }));
    assert_eq!(asked[0].2, "me/passkeys/options");
    let output = done(
        &mut library,
        asked[0].0,
        answered(serde_json::json!({ "options": options, "ceremony": "c3" })),
    );
    let (id, create, _) = passkey(&output).unwrap();
    assert!(create);
    let cancelled = Outcome::Failed {
        code: "cancelled".into(),
        message: String::new(),
    };
    let output = done(&mut library, id, cancelled);
    assert!(account_of(&output).is_some_and(|view| view.error.is_none() && !view.busy));
    assert_eq!(
        services(&output)
            .iter()
            .map(|asked| asked.2.as_str())
            .collect::<Vec<_>>(),
        ["me", "me/keys"]
    );

    let asked = services(&act(&mut library, AccountAct::AddPasskey { name: "Phone".into() }));
    let output = done(
        &mut library,
        asked[0].0,
        answered(serde_json::json!({ "options": options, "ceremony": "c4" })),
    );
    let (id, _, _) = passkey(&output).unwrap();
    let asked = services(&done(
        &mut library,
        id,
        Outcome::Credential {
            credential: credential.clone(),
        },
    ));
    assert_eq!(asked[0].2, "me/passkeys");
    assert_eq!(
        asked[0].3,
        Some(serde_json::json!({ "ceremony": "c4", "name": "Phone", "credential": credential, "aaguid": null }))
    );
}

#[test]
fn ones_own_account() {
    let mut library = library();
    let asked = services(&act(&mut library, AccountAct::Start { home: String::new() }));
    let me: serde_json::Value = serde_json::from_str(ME).unwrap();
    done(
        &mut library,
        asked[0].0,
        answered(serde_json::json!({ "signin": true, "me": me })),
    );

    let asked = services(&act(&mut library, AccountAct::LoadMine));
    let mine = serde_json::json!({
        "me": { "id": 2, "name": "Ana B", "email": null, "confirmed": false, "role": "admin", "enabled": true, "quota": 1000 },
        "sessions": [{ "id": 7, "agent": "Firefox", "created": 1.0, "seen": 2.0 }],
        "passkeys": [{ "id": 3, "name": "Laptop", "created": 1.0, "used": null }]
    });
    done(&mut library, asked[0].0, answered(mine));
    let keys = serde_json::json!([{ "id": 9, "name": "Phone app", "created": 5.0, "used": 6.0 }]);
    let view = account_of(&done(&mut library, asked[1].0, answered(keys))).unwrap();
    assert_eq!(
        view.me.as_ref().map(|me| (me.name.as_str(), me.quota)),
        Some(("Ana B", Some(1000.0)))
    );
    assert_eq!(
        (view.sessions.len(), view.passkeys[0].name.as_str(), view.keys[0].used),
        (1, "Laptop", Some(6.0))
    );

    let asked = services(&act(&mut library, AccountAct::RenameMe { name: "Ana C".into() }));
    assert_eq!(
        (asked[0].2.as_str(), &asked[0].3),
        ("me", &Some(serde_json::json!({ "name": "Ana C" })))
    );
    let output = done(
        &mut library,
        asked[0].0,
        Outcome::Answered {
            json: serde_json::Value::Null,
        },
    );
    assert_eq!(
        services(&output)
            .iter()
            .map(|asked| asked.2.as_str())
            .collect::<Vec<_>>(),
        ["me", "me/keys"],
        "read again"
    );

    // A new address: with sign-in on, a code goes to it; typed, it is one's own and all is read again.
    let asked = services(&act(
        &mut library,
        AccountAct::ChangeEmail {
            email: "ana@example.com".into(),
            lang: "es".into(),
        },
    ));
    assert_eq!(
        (asked[0].2.as_str(), &asked[0].3),
        (
            "me/email",
            &Some(serde_json::json!({ "email": "ana@example.com", "lang": "es" }))
        )
    );
    let view = account_of(&done(
        &mut library,
        asked[0].0,
        answered(serde_json::json!({ "attempt": "a1" })),
    ))
    .unwrap();
    assert_eq!(view.new_email, "ana@example.com");
    let asked = services(&act(&mut library, AccountAct::CheckEmailCode { code: "123456".into() }));
    assert_eq!(
        (asked[0].2.as_str(), &asked[0].3),
        (
            "me/email/check",
            &Some(serde_json::json!({ "attempt": "a1", "code": "123456" }))
        )
    );
    let output = done(
        &mut library,
        asked[0].0,
        Outcome::Answered {
            json: serde_json::Value::Null,
        },
    );
    assert!(account_of(&output).is_some_and(|view| view.new_email.is_empty()));
    assert_eq!(
        services(&output)
            .iter()
            .map(|asked| asked.2.as_str())
            .collect::<Vec<_>>(),
        ["me", "me/keys"]
    );
    // Given up: the code's step goes.
    let asked = services(&act(
        &mut library,
        AccountAct::ChangeEmail {
            email: "other@example.com".into(),
            lang: "en".into(),
        },
    ));
    done(
        &mut library,
        asked[0].0,
        answered(serde_json::json!({ "attempt": "a2" })),
    );
    assert!(account_of(&act(&mut library, AccountAct::KeepEmail)).is_some_and(|view| view.new_email.is_empty()));

    let asked = services(&act(&mut library, AccountAct::AddKey { name: "Phone".into() }));
    let view = account_of(&done(
        &mut library,
        asked[0].0,
        answered(serde_json::json!({ "secret": "s3cr3t" })),
    ))
    .unwrap();
    assert_eq!(view.new_key, "s3cr3t");
    let output = act(&mut library, AccountAct::RemoveKey { id: 9 });
    assert_eq!(account_of(&output).unwrap().new_key, "", "shown once");
    assert_eq!(services(&output)[0].3, Some(serde_json::json!({ "id": 9 })));
    for (act_, path) in [
        (AccountAct::EndSession { id: 7 }, "me/sessions/end"),
        (
            AccountAct::RenamePasskey {
                id: 3,
                name: "L".into(),
            },
            "me/passkeys/rename",
        ),
        (AccountAct::RemovePasskey { id: 3 }, "me/passkeys/remove"),
    ] {
        assert_eq!(services(&act(&mut library, act_))[0].2, path);
    }
}

#[test]
fn the_accounts_wire() {
    let intent: Intent =
        serde_json::from_str(r#"{"type":"account","act":{"type":"askCode","email":"a@b.c","lang":"en"}}"#).unwrap();
    assert_eq!(
        intent,
        Intent::Account {
            act: AccountAct::AskCode {
                email: "a@b.c".into(),
                lang: "en".into()
            },
            job: None
        }
    );
    let intent: Intent =
        serde_json::from_str(r#"{"type":"account","act":{"type":"followServer","server":null}}"#).unwrap();
    assert_eq!(
        intent,
        Intent::Account {
            act: AccountAct::FollowServer {
                server: None,
                quiet: false
            },
            job: None
        }
    );
    let effect = Effect::Service {
        server: String::new(),
        path: "auth/state".into(),
        body: None,
        token: TokenUse::Ask,
        delay_ms: 0.0,
    };
    assert_eq!(
        serde_json::to_value(&effect).unwrap(),
        serde_json::json!({ "type": "service", "server": "", "path": "auth/state", "body": null, "token": "ask", "delayMs": 0.0 })
    );
    let outcome: Outcome = serde_json::from_str(r#"{"type":"answered"}"#).unwrap();
    assert_eq!(
        outcome,
        Outcome::Answered {
            json: serde_json::Value::Null
        }
    );
    assert_eq!(
        serde_json::to_value(Patch::Reload).unwrap(),
        serde_json::json!({ "part": "reload" })
    );
    assert_eq!(
        serde_json::to_value(Patch::SignedIn { done: true }).unwrap(),
        serde_json::json!({ "part": "signedIn", "done": true })
    );
    let view = serde_json::to_value(Patch::Account(Box::default())).unwrap();
    assert_eq!(
        (view["part"].as_str(), view["step"].as_str(), view["newKey"].as_str()),
        (Some("account"), Some("email"), Some(""))
    );
}

#[test]
fn an_accounts_act_ends_its_job_once_answered() {
    let mut library = library();
    let job_done = |output: &Output| {
        output.patches.iter().find_map(|patch| match patch {
            Patch::JobDone { job, ok, .. } => Some((*job, *ok)),
            _ => None,
        })
    };
    let start = Intent::Account {
        act: AccountAct::Start { home: String::new() },
        job: Some(1),
    };
    let output = library.input(Input::Intent(start));
    assert_eq!(job_done(&output), None, "waits for the state");
    let asked = services(&output);
    assert_eq!(
        job_done(&done(
            &mut library,
            asked[0].0,
            answered(serde_json::json!({ "signin": true }))
        )),
        Some((1, true))
    );
    // Nothing asked: ended at once.
    let output = library.input(Input::Intent(Intent::Account {
        act: AccountAct::OtherAddress,
        job: Some(2),
    }));
    assert_eq!(job_done(&output), Some((2, true)));
    // A passkey's: through its ceremony.
    let output = library.input(Input::Intent(Intent::Account {
        act: AccountAct::PasskeySignIn,
        job: Some(3),
    }));
    let asked = services(&output);
    let options = serde_json::json!({ "publicKey": { "challenge": "abc" } });
    let output = done(
        &mut library,
        asked[0].0,
        answered(serde_json::json!({ "options": options, "ceremony": "c" })),
    );
    assert_eq!(job_done(&output), None);
    let (id, _, _) = passkey(&output).unwrap();
    let refused = Outcome::Failed {
        code: "passkey".into(),
        message: "account.passkeyNotAllowed".into(),
    };
    assert_eq!(job_done(&done(&mut library, id, refused)), Some((3, false)));
}

fn people_act(library: &mut Library, act: PeopleAct) -> Output {
    library.input(Input::Intent(Intent::People { act, job: None }))
}

fn people_of(output: &Output) -> Option<PeopleView> {
    output.patches.iter().rev().find_map(|patch| match patch {
        Patch::People(view) => Some((**view).clone()),
        _ => None,
    })
}

/// A library whose account is signed in on the home server as `role`.
fn signed_in_as(role: &str) -> Library {
    let mut library = library();
    sign_in_as(&mut library, role);
    library
}

/// The account started on the home server, signed in as `role`.
fn sign_in_as(library: &mut Library, role: &str) {
    let asked = services(&act(library, AccountAct::Start { home: String::new() }));
    let me = serde_json::json!({ "id": 1, "name": "Olga", "role": role });
    done(
        library,
        asked[0].0,
        answered(serde_json::json!({ "signin": true, "me": me })),
    );
}

#[test]
fn the_people_panel_reads_and_changes_the_people() {
    let mut library = signed_in_as("owner");
    let output = people_act(&mut library, PeopleAct::Show);
    let asked = services(&output);
    assert_eq!(
        asked.iter().map(|asked| asked.2.as_str()).collect::<Vec<_>>(),
        ["people", "smtp", "settings"]
    );
    assert!(people_of(&output).unwrap().open);
    let list = serde_json::json!([{ "id": 1, "name": "Olga", "role": "owner" }, { "id": 2, "name": "Luis", "email": "l@x.es", "role": "editor" }]);
    done(&mut library, asked[0].0, answered(list));
    done(&mut library, asked[1].0, answered(serde_json::Value::Null));
    let settings =
        serde_json::json!({ "signin": true, "address": "https://m.example", "network": false, "proxies": [] });
    let view = people_of(&done(&mut library, asked[2].0, answered(settings))).unwrap();
    assert_eq!(view.list.len(), 2);
    assert!(view.smtp.is_none());
    assert_eq!(
        view.settings.as_ref().map(|settings| settings.address.as_str()),
        Some("https://m.example")
    );

    // Added and invited: said, the people read again; the one person's token kept, if any.
    let output = people_act(
        &mut library,
        PeopleAct::AddPerson {
            name: "Ana".into(),
            email: "".into(),
            role: Role::Listener,
            lang: "es".into(),
        },
    );
    let asked = services(&output);
    assert_eq!(
        asked[0].3,
        Some(serde_json::json!({ "name": "Ana", "email": null, "role": "listener", "lang": "es" }))
    );
    assert_eq!(asked[0].4, TokenUse::Keep);
    assert!(people_of(&output).unwrap().busy);
    let output = done(
        &mut library,
        asked[0].0,
        answered(serde_json::json!({ "person": {}, "invited": true })),
    );
    let view = people_of(&output).unwrap();
    assert!(!view.busy);
    assert_eq!(view.notice, Some(Text::new("people.invited")));
    assert_eq!(services(&output)[0].2, "people");

    // Only what changed is sent; a quota given as none is sent as null.
    let update: Intent = serde_json::from_str(
        r#"{"type":"people","act":{"type":"updatePerson","id":2,"name":"Luis","quota":null,"lang":"en"}}"#,
    )
    .unwrap();
    let asked = services(&library.input(Input::Intent(update)));
    assert_eq!(asked[0].2, "people/update");
    assert_eq!(
        asked[0].3,
        Some(serde_json::json!({ "id": 2, "name": "Luis", "quota": null, "lang": "en" }))
    );
    let refused = Outcome::Failed {
        code: "forbidden".into(),
        message: "Not yours".into(),
    };
    let output = done(&mut library, asked[0].0, refused);
    assert_eq!(people_of(&output).unwrap().error, Some(Text::plain("Not yours")));
    assert_eq!(services(&output)[0].2, "people", "read again however it went");

    let asked = services(&people_act(&mut library, PeopleAct::RemovePerson { id: 2 }));
    assert_eq!(
        (asked[0].2.as_str(), &asked[0].3),
        ("people/remove", &Some(serde_json::json!({ "id": 2 })))
    );

    // An admin's panel has no settings.
    let mut library = signed_in_as("admin");
    let asked = services(&people_act(&mut library, PeopleAct::Show));
    assert_eq!(
        asked.iter().map(|asked| asked.2.as_str()).collect::<Vec<_>>(),
        ["people", "smtp"]
    );
}

#[test]
fn email_and_turning_sign_in_on() {
    let mut library = signed_in_as("owner");
    let smtp = PeopleAct::SaveSmtp {
        host: "mail.x".into(),
        port: 587,
        security: "starttls".into(),
        username: "u".into(),
        password: "".into(),
        from: "m@x".into(),
    };
    let asked = services(&people_act(&mut library, smtp));
    assert_eq!(
        asked[0].3.as_ref().unwrap().get("password"),
        None,
        "an empty password keeps the one there is"
    );
    let shown = serde_json::json!({ "host": "mail.x", "port": 587, "security": "starttls", "username": "u", "from": "m@x", "password": true });
    let view = people_of(&done(&mut library, asked[0].0, answered(shown))).unwrap();
    assert!(view.smtp.is_some_and(|smtp| smtp.password));
    assert_eq!(view.notice, Some(Text::new("smtp.saved")));
    let asked = services(&people_act(&mut library, PeopleAct::TestSmtp { to: "o@x".into() }));
    let view = people_of(&done(&mut library, asked[0].0, answered(serde_json::Value::Null))).unwrap();
    assert_eq!(view.notice, Some(Text::new("smtp.sent")));

    let asked = services(&people_act(
        &mut library,
        PeopleAct::SaveSettings {
            address: None,
            network: Some(true),
        },
    ));
    assert_eq!(asked[0].3, Some(serde_json::json!({ "network": true })));

    let asked = services(&people_act(
        &mut library,
        PeopleAct::SendSetupCode {
            email: "o@x".into(),
            lang: "en".into(),
        },
    ));
    let view = people_of(&done(
        &mut library,
        asked[0].0,
        answered(serde_json::json!({ "attempt": "s1" })),
    ))
    .unwrap();
    assert!(view.setup_asked && view.setup_email == "o@x");
    let asked = services(&people_act(
        &mut library,
        PeopleAct::ConfirmSetupCode {
            code: "654321".into(),
            lang: "en".into(),
        },
    ));
    assert_eq!(
        asked[0].3,
        Some(serde_json::json!({ "attempt": "s1", "code": "654321", "lang": "en" }))
    );
    let refused = Outcome::Failed {
        code: "code".into(),
        message: "Wrong code".into(),
    };
    assert!(!done(&mut library, asked[0].0, refused).patches.contains(&Patch::Reload));
    let asked = services(&people_act(
        &mut library,
        PeopleAct::ConfirmSetupCode {
            code: "123456".into(),
            lang: "en".into(),
        },
    ));
    assert!(
        done(&mut library, asked[0].0, answered(serde_json::json!({})))
            .patches
            .contains(&Patch::Reload)
    );

    let view = people_of(&people_act(&mut library, PeopleAct::CancelSetup)).unwrap();
    assert!(!view.setup_asked && view.setup_email.is_empty());
    let asked = services(&people_act(&mut library, PeopleAct::SigninOff));
    assert_eq!(asked[0].3, Some(serde_json::json!({ "on": false })));
}

#[test]
fn the_trash_and_the_backups() {
    let mut library = signed_in_as("owner");
    people_act(&mut library, PeopleAct::Show);
    let asked = services(&people_act(&mut library, PeopleAct::LoadTrash));
    let trash = serde_json::json!([{ "id": 4, "path": "A/b.mp3", "by": "Luis", "at": 1.0 }]);
    assert_eq!(
        people_of(&done(&mut library, asked[0].0, answered(trash)))
            .unwrap()
            .trash
            .len(),
        1
    );
    let asked = services(&people_act(&mut library, PeopleAct::RestoreSong { id: 4 }));
    let output = done(&mut library, asked[0].0, answered(serde_json::Value::Null));
    assert_eq!(people_of(&output).unwrap().notice, Some(Text::new("trash.restored")));
    assert_eq!(services(&output)[0].2, "library/trash", "read again");

    // The scrub: followed while it runs, at the engine's pace, then no more.
    let asked = services(&people_act(&mut library, PeopleAct::StartScrub));
    assert_eq!(asked[0].2, "library/backups/scrub");
    let output = done(&mut library, asked[0].0, answered(serde_json::Value::Null));
    let follow = |output: &Output| {
        output.requests.iter().find_map(|request| match &request.effect {
            Effect::Service { path, delay_ms, .. } if path == "library/backups" => Some((request.id, *delay_ms)),
            _ => None,
        })
    };
    let (id, delay) = follow(&output).unwrap();
    assert_eq!(delay, people::FOLLOW_MS);
    let running = serde_json::json!({ "folder": "/b", "snapshots": ["s1"], "scrub": { "running": true, "done": 3, "total": 9 }, "export": {} });
    let output = done(&mut library, id, answered(running));
    let view = people_of(&output).unwrap();
    let scrub = &view.backups.as_ref().unwrap().scrub;
    assert!(scrub.running && scrub.done == 3 && scrub.total == 9);
    let (id, _) = follow(&output).unwrap();
    // Asked by hand meanwhile: still one asked again.
    assert!(follow(&people_act(&mut library, PeopleAct::LoadBackups)).is_some_and(|(_, delay)| delay == 0.0));
    let ended = serde_json::json!({ "scrub": { "running": false, "at": 5.0, "result": [{ "path": "x" }, { "path": "y" }] },
        "export": { "at": 6.0, "result": { "written": 7, "failed": [{}] } } });
    let output = done(&mut library, id, answered(ended));
    assert!(follow(&output).is_none(), "no longer followed");
    let backups = people_of(&output).unwrap().backups.unwrap();
    assert_eq!(
        (backups.scrub.problems, backups.export.written, backups.export.problems),
        (2, 7, 1)
    );
    // The view read back as it was sent.
    let again: Backups = serde_json::from_value(serde_json::to_value(&backups).unwrap()).unwrap();
    assert_eq!(again, backups);

    // Hidden: a job running is no longer followed.
    let asked = services(&people_act(
        &mut library,
        PeopleAct::ExportLibrary { path: "/out".into() },
    ));
    let (id, _) = follow(&done(&mut library, asked[0].0, answered(serde_json::Value::Null))).unwrap();
    people_act(&mut library, PeopleAct::Hide);
    let running = serde_json::json!({ "export": { "running": true } });
    assert!(follow(&done(&mut library, id, answered(running))).is_none());
}

fn server_act(library: &mut Library, act: ServerAct) -> Output {
    library.input(Input::Intent(Intent::Server { act }))
}

fn server_of(output: &Output) -> Option<ServerView> {
    output.patches.iter().rev().find_map(|patch| match patch {
        Patch::Server(view) => Some((**view).clone()),
        _ => None,
    })
}

#[test]
fn sharing_ones_music_is_saved_at_once_and_put_back_if_refused() {
    let mut library = signed_in_as("editor");
    let asked = services(&server_act(&mut library, ServerAct::LoadSharing));
    assert_eq!(asked[0].2, "library/shares");
    let shares = serde_json::json!({ "everyone": false, "people": [3], "candidates": [{ "id": 3, "name": "Ana" }, { "id": 4, "name": "Luis" }] });
    let view = server_of(&done(&mut library, asked[0].0, answered(shares))).unwrap();
    assert!(view.sharing.loaded && view.sharing.people == [3] && view.sharing.candidates.len() == 2);

    let output = server_act(&mut library, ServerAct::ShareWith { person: 4, on: true });
    let view = server_of(&output).unwrap();
    assert!(view.sharing.busy && view.sharing.people == [3, 4], "shown at once");
    let asked = services(&output);
    assert_eq!(
        asked[0].3,
        Some(serde_json::json!({ "everyone": false, "people": [3, 4] }))
    );
    done(&mut library, asked[0].0, answered(serde_json::Value::Null));

    let output = server_act(&mut library, ServerAct::ShareWithEveryone { on: true });
    assert!(server_of(&output).unwrap().sharing.everyone);
    let refused = Outcome::Failed {
        code: "io".into(),
        message: "No".into(),
    };
    let view = server_of(&done(&mut library, services(&output)[0].0, refused)).unwrap();
    assert!(
        !view.sharing.everyone && !view.sharing.busy && view.sharing.people == [3, 4],
        "put back"
    );
    assert_eq!(view.sharing.error, Some(Text::plain("No")));
}

#[test]
fn ones_usage_on_a_server() {
    let mut library = signed_in_as("owner");
    let asked = services(&server_act(&mut library, ServerAct::LoadUsage { server: None }));
    assert_eq!((asked[0].1.as_str(), asked[0].2.as_str()), ("", "library/usage"));
    let usage =
        serde_json::json!({ "songs": 12, "bytes": 3e8, "quota": null, "disk": { "total": 1e12, "free": 4e11 } });
    let view = server_of(&done(&mut library, asked[0].0, answered(usage))).unwrap();
    assert!(view.usage.loaded && view.usage.songs == 12 && view.usage.quota.is_none());
    assert_eq!(view.usage.disk.map(|disk| disk.free), Some(4e11));
    // Another server's (a root's foot): asked there, and taken though the account is elsewhere.
    let asked = services(&server_act(
        &mut library,
        ServerAct::LoadUsage {
            server: Some("https://b.example/".into()),
        },
    ));
    assert_eq!(asked[0].1, "https://b.example");
    let usage = serde_json::json!({ "songs": 1, "bytes": 5.0, "quota": 10.0, "disk": null });
    let view = server_of(&done(&mut library, asked[0].0, answered(usage))).unwrap();
    assert_eq!((view.usage.songs, view.usage.quota), (1, Some(10.0)));
    let refused = Outcome::Failed {
        code: "io".into(),
        message: "gone".into(),
    };
    let asked = services(&server_act(&mut library, ServerAct::LoadUsage { server: None }));
    assert!(
        !server_of(&done(&mut library, asked[0].0, refused))
            .unwrap()
            .usage
            .loaded
    );
}

#[test]
fn updating_the_server_waits_for_its_new_version() {
    let clock = Arc::new(Mutex::new(NOW));
    let mut library = Library::new(Box::new(Fixed(clock.clone())), Box::new(Plain));
    let asked = services(&act(&mut library, AccountAct::Start { home: String::new() }));
    done(
        &mut library,
        asked[0].0,
        answered(serde_json::json!({ "signin": false, "me": { "id": 1, "name": "O", "role": "owner" } })),
    );

    let asked = services(&server_act(&mut library, ServerAct::LoadUpdate));
    let state = serde_json::json!({ "version": "1.2.0", "latest": "1.3.0", "newer": true, "can": "yes" });
    let view = server_of(&done(&mut library, asked[0].0, answered(state))).unwrap();
    assert!(view.update.loaded && view.update.newer && view.update.can == Some(UpdateWay::Yes));
    let asked = services(&server_act(&mut library, ServerAct::LoadUpdate));
    let state = serde_json::json!({ "version": "1.2.0", "latest": null, "newer": false, "can": "readonly" });
    let view = server_of(&done(&mut library, asked[0].0, answered(state))).unwrap();
    assert!(view.update.latest.is_empty() && view.update.can == Some(UpdateWay::Readonly));

    let output = server_act(&mut library, ServerAct::Update);
    assert!(server_of(&output).unwrap().update.busy);
    let asked = services(&output);
    assert_eq!(asked[0].2, "update");
    let ask_again = |output: &Output| {
        output.requests.iter().find_map(|request| match &request.effect {
            Effect::Service { path, delay_ms, .. } if path == "update" => Some((request.id, *delay_ms)),
            _ => None,
        })
    };
    let output = done(
        &mut library,
        asked[0].0,
        answered(serde_json::json!({ "version": "1.3.0" })),
    );
    let (id, delay) = ask_again(&output).unwrap();
    assert_eq!(delay, 2000.0);
    // Restarting: no answer, then the old version, then the new one.
    let gone = Outcome::Failed {
        code: "io".into(),
        message: "refused".into(),
    };
    let (id, _) = ask_again(&done(&mut library, id, gone)).unwrap();
    let (id, _) = ask_again(&done(
        &mut library,
        id,
        answered(serde_json::json!({ "version": "1.2.0" })),
    ))
    .unwrap();
    let output = done(
        &mut library,
        id,
        answered(serde_json::json!({ "name": "jackbird-service", "version": "1.3.0" })),
    );
    assert!(ask_again(&output).is_none());
    let update = server_of(&output).unwrap().update;
    assert!(!update.busy && !update.newer && update.version == "1.3.0" && update.done == "1.3.0");

    // Not back within three minutes: said so.
    let asked = services(&server_act(&mut library, ServerAct::Update));
    let output = done(
        &mut library,
        asked[0].0,
        answered(serde_json::json!({ "version": "1.4.0" })),
    );
    let (id, _) = ask_again(&output).unwrap();
    *clock.lock().unwrap() = NOW + 181_000.0;
    let output = done(&mut library, id, answered(serde_json::json!({ "version": "1.3.0" })));
    assert!(ask_again(&output).is_none());
    assert_eq!(
        server_of(&output).unwrap().update.error,
        Some(Text::new("server.updateLate"))
    );

    // Its helper at it (Linux, with the system): waited for as long as it says so, and told how it
    // ended. A page loaded meanwhile waits too.
    let job = |phase: &str, busy: bool| {
        serde_json::json!({ "version": "1.3.0", "latest": "1.4.0", "newer": true, "can": "yes",
            "job": { "target": "1.4.0", "phase": phase, "busy": busy, "error": "no answer" } })
    };
    let asked = services(&server_act(&mut library, ServerAct::LoadUpdate));
    let output = done(&mut library, asked[0].0, answered(job("downloading", true)));
    assert!(server_of(&output).unwrap().update.busy);
    let (id, _) = ask_again(&output).unwrap();
    *clock.lock().unwrap() = NOW + 400_000.0;
    let output = done(&mut library, id, answered(job("installing", true)));
    let (id, _) = ask_again(&output).unwrap();
    let output = done(&mut library, id, answered(job("rolledBack", false)));
    assert!(ask_again(&output).is_none());
    let update = server_of(&output).unwrap().update;
    let problem = Text::new("server.updateRolledBack")
        .with("version", "1.4.0")
        .with("why", "no answer");
    assert!(!update.busy && update.error == Some(problem.clone()));
    let asked = services(&server_act(&mut library, ServerAct::LoadUpdate));
    let output = done(&mut library, asked[0].0, answered(job("rolledBack", false)));
    assert_eq!(server_of(&output).unwrap().update.error, Some(problem));
}

// ─── One's own (P5, step 4) ──────────────────────────────────────────────────

fn mine_act(library: &mut Library, act: MineAct) -> Output {
    library.input(Input::Intent(Intent::Mine { act, job: None }))
}

fn mine_of(output: &Output) -> Option<MineView> {
    output.patches.iter().rev().find_map(|patch| match patch {
        Patch::Mine(view) => Some((**view).clone()),
        _ => None,
    })
}

const FAVOURITES_M3U: &str = "#EXTM3U\n../A/a.mp3\n";

/// One's own music on the home server, signed in as an editor: "A/a.mp3" a favourite.
fn own_music() -> Library {
    let mut library = signed_in_as("editor");
    let meta = meta_text(&[
        ("A/a.mp3", record("s1", 10.0, 5.0, "One")),
        ("A/b.mp3", record("s2", 10.0, 5.0, "Two")),
    ]);
    let caps = Caps {
        family: true,
        ..Caps::default()
    };
    let output = opened(&mut library, caps, Some(meta));
    library.input(intent(Intent::RootOnServer {
        root: "r".into(),
        server: String::new(),
        shelf: None,
    }));
    done(&mut library, missing_id(&output), Outcome::Missing { names: vec![] });
    let output = done(&mut library, walk_id(&output), Outcome::Walked { files: own_files() });
    let lists = id_of(&output, |effect| matches!(effect, Effect::ReadPlaylists { .. }));
    let texts = vec![FileText {
        path: mine::FAVOURITES.into(),
        text: FAVOURITES_M3U.into(),
    }];
    done(&mut library, lists, Outcome::Texts { texts });
    library
}

fn own_files() -> Vec<WalkedFile> {
    vec![
        file("A/a.mp3", 10.0, 5.0),
        file("A/b.mp3", 10.0, 5.0),
        file(mine::FAVOURITES, 1.0, 1.0),
    ]
}

fn favourite_label(library: &mut Library, track: &str) -> Option<Text> {
    let target = MenuFor::Track { track: track.into() };
    let output = library.input(intent(Intent::OpenMenu {
        target,
        facts: editor(),
    }));
    output.patches.iter().find_map(|patch| match patch {
        Patch::Menu { items } => items
            .iter()
            .find(|item| item.id == "favourite")
            .map(|item| item.label.clone()),
        _ => None,
    })
}

#[test]
fn ones_favourites_are_read_from_the_roots_own_playlist_and_toggled_there() {
    let mut library = own_music();
    assert_eq!(
        favourite_label(&mut library, "A/a.mp3"),
        Some(Text::new("menu.unfavourite"))
    );
    assert_eq!(
        favourite_label(&mut library, "A/b.mp3"),
        Some(Text::new("menu.favourite"))
    );
    let output = library.input(intent(Intent::ChooseMenu { id: "favourite".into() }));
    let asked = services(&output);
    assert_eq!(asked[0].2, "library/favourite");
    assert_eq!(
        asked[0].3,
        Some(serde_json::json!({ "path": "A/b.mp3", "on": true, "shelf": null }))
    );
    // Saved: the playlists read again, though no file came or went.
    let output = done(&mut library, asked[0].0, answered(serde_json::Value::Null));
    let output = done(&mut library, walk_id(&output), Outcome::Walked { files: own_files() });
    let lists = id_of(&output, |effect| matches!(effect, Effect::ReadPlaylists { .. }));
    let texts = vec![FileText {
        path: mine::FAVOURITES.into(),
        text: format!("{FAVOURITES_M3U}../A/b.mp3\n"),
    }];
    done(&mut library, lists, Outcome::Texts { texts });
    assert_eq!(
        favourite_label(&mut library, "A/b.mp3"),
        Some(Text::new("menu.unfavourite"))
    );
}

#[test]
fn a_folder_on_no_server_offers_no_favourite_and_counts_no_play() {
    let mut library = library();
    settled(&mut library);
    assert_eq!(favourite_label(&mut library, "A/a.mp3"), None);
    let mut requests = Vec::new();
    library.note_played("r", "A/a.mp3", &mut requests);
    assert!(requests.is_empty());
}

#[test]
fn a_play_is_counted_on_the_roots_own_server_in_its_music() {
    let mut library = own_music();
    library.input(intent(Intent::RootOnServer {
        root: "r".into(),
        server: "https://far.example/".into(),
        shelf: Some(7),
    }));
    let mut requests = Vec::new();
    library.note_played("r", "A/a.mp3", &mut requests);
    let Effect::Service { server, path, body, .. } = &requests[0].effect else {
        panic!("a request to the server")
    };
    assert_eq!(
        (server.as_str(), path.as_str()),
        ("https://far.example", "library/played")
    );
    assert_eq!(body, &Some(serde_json::json!({ "path": "A/a.mp3", "shelf": 7 })));
}

#[test]
fn a_songs_layers_are_read_and_its_family_version_brought_back() {
    let mut library = own_music();
    let path = || Some("A/a.mp3".to_string());
    let asked = services(&mine_act(&mut library, MineAct::LoadLayers { path: path() }));
    assert_eq!(asked[0].2, "library/layers?path=A%2Fa.mp3");
    // The same song again asks nothing.
    assert!(services(&mine_act(&mut library, MineAct::LoadLayers { path: path() })).is_empty());
    let layers = serde_json::json!({
        "file": { "title": "One" },
        "family": {},
        "mine": { "cover": { "kind": "remove" }, "title": "Uno", "artist": null },
        "suggestions": [{ "id": 4, "fields": { "title": "Un", "artist": "X", "album": "Y" }, "by": "Ana", "at": 5 }],
        "favourite": true
    });
    let view = mine_of(&done(&mut library, asked[0].0, answered(layers))).unwrap();
    let layers = view.layers.unwrap();
    assert_eq!(layers.own_fields, ["title", "cover"]);
    assert_eq!(layers.suggestions[0].id, 4);
    assert_eq!(layers.suggestions[0].by, "Ana");
    assert!(layers.favourite);

    let asked = services(&mine_act(
        &mut library,
        MineAct::BackToFamily { path: "A/a.mp3".into() },
    ));
    assert_eq!(asked[0].2, "library/mine/forget");
    let output = done(&mut library, asked[0].0, answered(serde_json::Value::Null));
    let again = services(&output);
    assert_eq!(again[0].2, "library/layers?path=A%2Fa.mp3", "read again");
    assert!(
        effects(&output)
            .iter()
            .any(|effect| matches!(effect, Effect::Walk { .. }))
    );

    let asked = services(&mine_act(
        &mut library,
        MineAct::ApplySuggestion {
            path: "A/a.mp3".into(),
            id: 4,
        },
    ));
    assert_eq!(
        asked[0].3,
        Some(serde_json::json!({ "path": "A/a.mp3", "id": 4, "shelf": null }))
    );
    let failed = Outcome::Failed {
        code: "forbidden".into(),
        message: "No".into(),
    };
    assert_eq!(
        mine_of(&done(&mut library, asked[0].0, failed)).unwrap().error,
        Some(Text::plain("No"))
    );
}

#[test]
fn ones_settings_are_read_kept_and_the_version_chosen_starts_the_page_again() {
    let mut library = own_music();
    let asked = services(&mine_act(&mut library, MineAct::Start));
    assert_eq!(asked[0].2, "me");
    let me = serde_json::json!({ "id": 1, "settings": { "theme": "dark", "language": "es", "mine": false } });
    let view = mine_of(&done(&mut library, asked[0].0, answered(me))).unwrap();
    let settings = view.settings.unwrap();
    assert_eq!(
        (settings.theme.as_deref(), settings.language.as_deref()),
        (Some("dark"), Some("es"))
    );
    assert!(!view.own_version);

    let save = MineAct::SaveSettings {
        theme: None,
        language: Some("en".into()),
    };
    let asked = services(&mine_act(&mut library, save));
    assert_eq!(asked[0].3, Some(serde_json::json!({ "theme": null, "language": "en" })));

    let asked = services(&mine_act(&mut library, MineAct::ShowOwnVersion { on: true }));
    assert_eq!(asked[0].3, Some(serde_json::json!({ "mine": true })));
    let output = done(&mut library, asked[0].0, answered(serde_json::json!({ "mine": true })));
    assert!(output.patches.contains(&Patch::Reload));
    assert!(mine_of(&output).unwrap().own_version);

    let asked = services(&mine_act(&mut library, MineAct::ClearHistory));
    assert_eq!(asked[0].2, "library/history/clear");
    let output = done(&mut library, asked[0].0, answered(serde_json::Value::Null));
    assert!(
        effects(&output)
            .iter()
            .any(|effect| matches!(effect, Effect::Walk { .. }))
    );
}

#[test]
fn the_old_default_drop_pattern_kept_is_taken_for_the_album_artists_but_typed_is_kept() {
    const OLD: &str = "%artist%/%year% - %album%/%track% %title%";
    let mut library = library();
    let output = library.input(intent(Intent::RestorePreferences {
        saved: serde_json::json!({ "dropPattern": OLD }),
    }));
    let sent = preferences_sent(&output).expect("sent once restored").clone();
    assert_eq!(sent.drop_pattern, "%album_artist%/%year% - %album%/%track% %title%");
    assert_eq!(library.drops.pattern, sent.drop_pattern);
    library.input(intent(Intent::DropPatterns {
        pattern: OLD.into(),
        read_pattern: "%album%/%title%".into(),
        compilation_pattern: String::new(),
    }));
    assert_eq!(library.drops.pattern, OLD, "typed in the dialog: kept");
}

#[test]
fn an_albums_songs_in_two_folders_are_one_album_by_its_album_artist() {
    use crate::domain::views::{Expanded, ViewLabels, album_key, album_key_in, album_keys, build_view_rows};
    let song = |path: &str, title: &str, artist: &str, album_artist: &str, album: &str| Track {
        id: path.into(),
        name: path.rsplit('/').next().unwrap_or_default().into(),
        relative_path: path.into(),
        metadata: TrackMetadata {
            title: title.into(),
            artist: artist.into(),
            album_artist: album_artist.into(),
            album: album.into(),
            track_number: path.rsplit('/').next().unwrap_or_default()[..2].into(),
            ..TrackMetadata::default()
        },
        ..Track::default()
    };
    let tracks = vec![
        song(
            "JAY Z/2024 - Papercuts/03 Numb.mp3",
            "Numb / Encore",
            "JAY Z",
            "Linkin Park",
            "Papercuts",
        ),
        song(
            "Linkin Park/2024 - Papercuts/01 Crawling.mp3",
            "Crawling",
            "Linkin Park",
            "",
            "Papercuts",
        ),
        song(
            "Linkin Park/2024 - Papercuts/02 Faint.mp3",
            "Faint",
            "Linkin Park",
            "",
            "Papercuts",
        ),
        // Another's album of the same title, and two untitled folders by no one: each its own.
        song("Other/Papercuts/01 Cut.mp3", "Cut", "Other", "", "Papercuts"),
        song("Loose/01 x.mp3", "", "", "", ""),
        song("Odd/01 y.mp3", "", "", "", ""),
    ];
    let keys = album_keys(&tracks);
    let jay = album_key_in(&keys, &tracks[0]);
    assert_eq!(jay, album_key_in(&keys, &tracks[1]), "the guest's song: the album's");
    assert_eq!(jay, album_key(&tracks[0]), "the first folder's key");
    assert_ne!(album_key_in(&keys, &tracks[3]), jay, "another artist's: its own");
    assert_ne!(album_key_in(&keys, &tracks[4]), album_key_in(&keys, &tracks[5]));

    let labels = ViewLabels {
        unknown_artist: "Unknown".into(),
        unknown_album: "No album".into(),
        various_artists: "Various".into(),
        locale: "en".into(),
        ..ViewLabels::default()
    };
    let rows = |view| {
        build_view_rows(
            view,
            &tracks,
            &Expanded::Every("all".into()),
            &labels,
            &[],
            &HashMap::new(),
            false,
            &Plain,
        )
    };
    let albums = rows(LibraryView::Albums);
    let papercuts: Vec<&TreeRow> = albums.iter().filter(|row| row.label == "Papercuts").collect();
    assert_eq!(papercuts.len(), 2, "Linkin Park's and Other's");
    let ids = |row: &TreeRow| row.track_ids.clone().unwrap_or_default();
    assert_eq!(
        ids(papercuts[0]),
        vec![
            "Linkin Park/2024 - Papercuts/01 Crawling.mp3",
            "Linkin Park/2024 - Papercuts/02 Faint.mp3",
            "JAY Z/2024 - Papercuts/03 Numb.mp3",
        ],
        "in their order"
    );
    let by_artist = rows(LibraryView::AlbumsByArtist);
    let artists: Vec<&str> = by_artist
        .iter()
        .filter(|row| row.depth == 0)
        .map(|row| row.label.as_str())
        .collect();
    assert_eq!(artists, vec!["Linkin Park", "Other", "Unknown"], "no JAY Z of one song");
    let linkin_albums = by_artist
        .iter()
        .filter(|row| row.depth == 1 && row.parent_key.as_deref() == Some("@artist:linkin park"))
        .count();
    assert_eq!(linkin_albums, 1);
}

#[test]
fn artists_are_named_with_the_last_until_turned_off() {
    use crate::domain::views::{Expanded, ViewLabels, build_view_rows};
    let song = |path: &str, artist: &str, album_artist: &str| Track {
        id: path.into(),
        name: path.into(),
        relative_path: path.into(),
        metadata: TrackMetadata {
            title: path.into(),
            artist: artist.into(),
            album_artist: album_artist.into(),
            album: "Album".into(),
            ..TrackMetadata::default()
        },
        ..Track::default()
    };
    let tracks = vec![
        song("a/1.mp3", "The Beatles", ""),
        song("b/1.mp3", "Blur", ""),
        song("c/1.mp3", "Television", ""),
        song("d/1.mp3", "Someone", "The Who"),
    ];
    let labels = ViewLabels {
        locale: "en".into(),
        ..ViewLabels::default()
    };
    let artists = |view, articles_last| -> Vec<(String, String)> {
        build_view_rows(
            view,
            &tracks,
            &Expanded::Keys(vec![]),
            &labels,
            &[],
            &HashMap::new(),
            articles_last,
            &Plain,
        )
        .into_iter()
        .filter(|row| row.depth == 0)
        .map(|row| (row.label, row.key))
        .collect()
    };
    let named = |rows: Vec<(String, String)>| rows.into_iter().map(|(label, _)| label).collect::<Vec<_>>();
    assert_eq!(
        named(artists(LibraryView::AlbumsByArtist, false)),
        vec!["Blur", "Television", "The Beatles", "The Who"]
    );
    assert_eq!(
        artists(LibraryView::AlbumsByArtist, true),
        vec![
            ("Beatles, The".into(), "@artist:the beatles".into()),
            ("Blur".into(), "@artist:blur".into()),
            ("Television".into(), "@artist:television".into()),
            ("Who, The".into(), "@artist:the who".into()),
        ],
        "by album artist; the keys as they were"
    );

    // The preference: on by default, and a saved set without it on.
    let mut library = library();
    assert!(library.prefs.now.articles_last);
    library.input(intent(Intent::RestorePreferences {
        saved: serde_json::json!({ "articlesLast": false }),
    }));
    assert!(!library.prefs.now.articles_last);
    library.input(intent(Intent::RestorePreferences {
        saved: serde_json::json!({}),
    }));
    assert!(library.prefs.now.articles_last);
}
fn classify_of(output: &Output) -> Option<(u64, Vec<ToClassify>)> {
    output.requests.iter().find_map(|request| match &request.effect {
        Effect::Classify { songs, .. } => Some((request.id, songs.clone())),
        _ => None,
    })
}

/// The root in front, ready and past its checksums (the verifier's first pause over): what that
/// gives.
fn classifying(library: &mut Library, caps: Caps) -> Output {
    let output = ready_root(library, caps);
    let (wait, _) = wait_of(&output).expect("the verifier's pause");
    done(library, wait, Outcome::Finished)
}

#[test]
fn a_folders_songs_are_classified_once_past_their_checksums() {
    let mut library = library();
    let caps = Caps {
        sums: true,
        ..Caps::default()
    };
    let output = ready_root(&mut library, caps);
    assert!(classify_of(&output).is_none(), "not before the checksums are settled");
    let (wait, _) = wait_of(&output).unwrap();
    let output = done(&mut library, wait, Outcome::Finished);
    let (id, songs) = classify_of(&output).expect("asked once past them");
    assert_eq!(songs.len(), 4);
    assert_eq!(songs[0].path, "A/a.mp3");
    assert_eq!(songs[0].audio_checksum, "aA/a.mp3");
    let progress = |library: &Library| library.root("r").unwrap().classifying;
    assert_eq!(progress(&library), Some(Progress { done: 0, total: 4 }));

    // A batch: its classifications on their tracks.
    let classification = Classification {
        bpm: Some(120.5),
        key: Some("Am".into()),
        camelot: Some("8A".into()),
        ..Classification::default()
    };
    let output = done(
        &mut library,
        id,
        Outcome::Classified {
            done: false,
            songs: vec![ClassifiedFound {
                path: "A/a.mp3".into(),
                classification: classification.clone(),
                tagged: None,
            }],
            unread: vec![],
        },
    );
    let (_, put, _) = tracks_patch(&output).expect("the track put");
    assert_eq!(put, vec!["A/a.mp3".to_string()]);
    // How far, shown with the root.
    let shown = output.patches.iter().find_map(|patch| match patch {
        Patch::Roots { roots } => roots[0].classifying,
        _ => None,
    });
    assert_eq!(shown, Some(Progress { done: 1, total: 4 }));
    let track = |library: &Library, path: &str| {
        library
            .tracks("r")
            .unwrap()
            .iter()
            .find(|track| track.id == path)
            .cloned()
            .unwrap()
    };
    assert_eq!(track(&library, "A/a.mp3").classification, Some(classification.clone()));

    // The last: a song whose tags were written, recorded as read again, and `.meta/` written.
    let tagged = Inspection {
        size: 12.0,
        last_modified: Some(9.0),
        full_checksum: "after".into(),
        audio_checksum: "aA/b.mp3".into(),
        metadata: Some(TrackMetadata {
            title: "A/b.mp3".into(),
            bpm: "121".into(),
            ..TrackMetadata::default()
        }),
        audio: None,
    };
    let output = done(
        &mut library,
        id,
        Outcome::Classified {
            done: true,
            songs: vec![ClassifiedFound {
                path: "A/b.mp3".into(),
                classification: Classification {
                    bpm: Some(121.0),
                    ..Classification::default()
                },
                tagged: Some(tagged),
            }],
            unread: vec![],
        },
    );
    let b = track(&library, "A/b.mp3");
    assert_eq!(b.metadata.bpm, "121");
    assert_eq!(b.full_checksum.as_deref(), Some("after"));
    assert_eq!(b.size, 12.0);
    assert_eq!(b.classification.and_then(|found| found.bpm), Some(121.0));
    assert!(
        effects(&output)
            .iter()
            .any(|effect| matches!(effect, Effect::WriteMeta { .. }))
    );
    assert_eq!(progress(&library), None, "over");
    // The first keeps its own.
    assert_eq!(track(&library, "A/a.mp3").classification, Some(classification));

    // Once a session: not asked again as the root comes in front again.
    library.input(intent(Intent::ActivateRoot { root: None }));
    let output = library.input(intent(Intent::ActivateRoot { root: Some("r".into()) }));
    assert!(classify_of(&output).is_none());
    let (wait, _) = wait_of(&output).unwrap();
    assert!(classify_of(&done(&mut library, wait, Outcome::Finished)).is_none());
}

#[test]
fn only_a_folder_written_to_is_classified() {
    for caps in [
        Caps::default(),
        Caps {
            sums: true,
            read_only: true,
            ..Caps::default()
        },
        Caps {
            sums: true,
            family: true,
            ..Caps::default()
        },
    ] {
        let mut library = library();
        assert!(classify_of(&classifying(&mut library, caps)).is_none(), "{caps:?}");
    }
}

#[test]
fn a_hosts_failure_ends_the_run_and_a_closed_roots_is_dropped() {
    let caps = Caps {
        sums: true,
        ..Caps::default()
    };
    let mut library = library();
    let (id, _) = classify_of(&classifying(&mut library, caps)).unwrap();
    let output = done(
        &mut library,
        id,
        Outcome::Failed {
            code: "io".into(),
            message: "no".into(),
        },
    );
    assert!(tracks_patch(&output).is_none());
    assert!(library.classifier.is_none());

    let mut library = self::library();
    classify_of(&classifying(&mut library, caps)).unwrap();
    library.input(intent(Intent::CloseRoot {
        root: "r".into(),
        sure: true,
    }));
    assert!(library.classifier.is_none());
}

/// Runs a renaming's job to its end, every name free and every move made; gives the moves asked
/// for, in order, and the last output.
fn run_renaming(library: &mut Library, mut output: Output) -> (Vec<(String, String)>, Output) {
    let mut asked = Vec::new();
    loop {
        let next = output.requests.iter().find_map(|request| match &request.effect {
            Effect::Stat { .. } => Some((request.id, Outcome::Stat { found: false })),
            Effect::Rename { from, to, .. } => {
                asked.push((from.clone(), to.clone()));
                Some((request.id, Outcome::Finished))
            }
            Effect::Mkdir { .. } | Effect::WriteMeta { .. } => Some((request.id, Outcome::Finished)),
            _ => None,
        });
        let Some((id, outcome)) = next else {
            return (asked, output);
        };
        output = done(library, id, outcome);
    }
}

#[test]
fn the_last_renaming_is_undone() {
    let mut library = library();
    shelf_root(&mut library);
    rename_on(&mut library, &["A/a.mp3", "A/b.mp3"], "x %filename%", Direction::ToName);
    let output = library.input(intent(Intent::RenameTracks { job: 7 }));
    let (asked, output) = run_renaming(&mut library, output);
    assert_eq!(asked.len(), 2);
    assert_eq!(job_done(&output), Some((7, true, false)));
    assert_eq!(renamed_view(&output).unwrap().undo, 2, "told with the dialog closed");

    let output = library.input(intent(Intent::UndoRename { job: 8 }));
    assert_eq!(renamed_view(&output).unwrap().undo, 0, "once: gone as it starts");
    let (asked, output) = run_renaming(&mut library, output);
    let mut asked = asked;
    asked.sort();
    assert_eq!(
        asked,
        vec![
            ("A/x a.mp3".to_string(), "A/a.mp3".to_string()),
            ("A/x b.mp3".into(), "A/b.mp3".into())
        ]
    );
    assert_eq!(job_done(&output), Some((8, true, false)));
    assert_eq!(
        notice(&output).unwrap().info,
        Some(Text::counted("message.renameUndone", 2))
    );
    let ids: Vec<&str> = library
        .tracks("r")
        .unwrap()
        .iter()
        .map(|track| track.id.as_str())
        .collect();
    assert!(ids.contains(&"A/a.mp3") && ids.contains(&"A/b.mp3"));

    // Nothing left to undo: refused.
    let output = library.input(intent(Intent::UndoRename { job: 9 }));
    assert_eq!(job_done(&output), Some((9, false, false)));
    assert!(effects(&output).is_empty());
}

/// A root of songs (path, genre, artist), titled by their paths.
fn genred_root(library: &mut Library, songs: &[(&str, &str, &str)]) {
    genred_root_as(library, "r", songs);
}

/// As [`genred_root`], a root of id `id` (opened and shown).
fn genred_root_as(library: &mut Library, id: &str, songs: &[(&str, &str, &str)]) {
    let records: Vec<(&str, MetaRecord)> = songs
        .iter()
        .map(|(path, genre, artist)| {
            let mut one = record(path, 10.0, 5.0, path);
            one.metadata.genre = (*genre).into();
            one.metadata.artist = (*artist).into();
            (*path, one)
        })
        .collect();
    let output = library.input(Input::Intent(Intent::AddRoot {
        id: Some(id.into()),
        label: id.into(),
        caps: Caps::default(),
        view: None,
        expanded_albums: vec![],
        active_row_key: None,
        activate: true,
    }));
    let meta = id_of(&output, |effect| matches!(effect, Effect::ReadMeta { .. }));
    let output = done(
        library,
        meta,
        Outcome::Meta {
            text: Some(meta_text(&records)),
            older: false,
        },
    );
    done(library, missing_id(&output), Outcome::Missing { names: vec![] });
    let output = done(
        library,
        walk_id(&output),
        Outcome::Walked {
            files: songs.iter().map(|(path, ..)| file(path, 10.0, 5.0)).collect(),
        },
    );
    let lists = id_of(&output, |effect| matches!(effect, Effect::ReadPlaylists { .. }));
    done(library, lists, Outcome::Texts { texts: vec![] });
}

#[test]
fn more_like_this_lists_a_songs_nearest_in_playlists_and_details() {
    let mut library = library();
    genred_root(
        &mut library,
        &[
            ("A/a.mp3", "House", "One"),
            ("A/b.mp3", "Deep House; House", "Two"),
            ("B/c.mp3", "Rock", "Three"),
            ("top.mp3", "", "Four"),
        ],
    );

    // Offered for a song with genres (or a classification), not for one with neither.
    let song = |track: &str| MenuFor::Track { track: track.into() };
    assert!(menu(&mut library, song("A/a.mp3"), editor()).contains(&"alike".to_owned()));
    assert!(!menu(&mut library, song("top.mp3"), editor()).contains(&"alike".to_owned()));

    // Chosen: a list in Playlists' view, the current row, shown in Details.
    menu(&mut library, song("A/a.mp3"), editor());
    let output = library.input(intent(Intent::ChooseMenu { id: "alike".into() }));
    assert!(
        output
            .patches
            .contains(&Patch::MenuAct(MenuAct::Pane { pane: Pane::Details }))
    );
    let root = library.active_root().unwrap();
    assert_eq!(root.view, LibraryView::Playlists);
    assert_eq!(root.active_row_key.as_deref(), Some("@auto:like:A/a.mp3"));
    // Details: its card alone.
    let cards = shelf(&output).and_then(|shelf| shelf.lists.clone()).expect("the cards");
    assert_eq!(
        cards.iter().map(|card| card.key.as_str()).collect::<Vec<_>>(),
        ["@auto:like:A/a.mp3"]
    );
    assert_eq!(cards[0].track_ids[0], "A/a.mp3");
    let rows = shelf(&output).and_then(|shelf| shelf.rows.clone()).expect("the rows");
    let list = rows
        .iter()
        .find(|row| row.key == "@auto:like:A/a.mp3")
        .expect("the list");
    assert_eq!(list.label, "≈ A/a.mp3");
    let ids = list.track_ids.clone().unwrap();
    // The seed first, then the house song, the rock song and the one with no genre after it.
    assert_eq!(ids[..2], ["A/a.mp3".to_string(), "A/b.mp3".into()]);
    assert_eq!(ids.len(), 4);
    // Opened, its songs under it, keyed by the list.
    let output = library.input(intent(Intent::ToggleFolder {
        folder: "@auto:like:A/a.mp3".into(),
    }));
    let rows = shelf(&output).and_then(|shelf| shelf.rows.clone()).expect("the rows");
    assert!(keys(&rows).contains(&"@auto:like:A/a.mp3#A/b.mp3"));

    // The list's menu starts a radio from its songs, in their order (2c).
    let like = MenuFor::Row {
        key: "@auto:like:A/a.mp3".into(),
    };
    assert!(menu(&mut library, like, editor()).contains(&"radio".to_owned()));
    library.input(intent(Intent::ChooseMenu { id: "radio".into() }));
    let view = library.queue_view();
    assert_eq!(view.label.map(|label| label.key).as_deref(), Some("radio.label"));
    let items: Vec<String> = view
        .queue
        .unwrap()
        .items
        .into_iter()
        .map(|item| item.track_id)
        .collect();
    assert_eq!(items, ids, "the list's songs, the root's all");

    // A folder's does not, nor an album's (the owner, 2026-12-20).
    library.input(intent(Intent::SetView {
        view: LibraryView::Files,
    }));
    let folder = MenuFor::Row { key: "folder:A".into() };
    assert!(!menu(&mut library, folder, editor()).contains(&"radio".to_owned()));
}

#[test]
fn a_radio_goes_on_by_itself_and_ends_when_something_else_plays() {
    let mut library = library();
    let paths: Vec<String> = (0..80).map(|n| format!("s{n:02}.mp3")).collect();
    let songs: Vec<(&str, &str, &str)> = paths
        .iter()
        .enumerate()
        .map(|(n, path)| {
            let genre = if n % 3 == 0 { "Rock" } else { "House" };
            let artist = ["A", "B", "C", "D", "E", "F"][n % 6];
            (path.as_str(), genre, artist)
        })
        .collect();
    genred_root(&mut library, &songs);
    let queue = |library: &Library| {
        let view = library.queue_view();
        let items: Vec<String> = view
            .queue
            .map(|queue| queue.items.into_iter().map(|item| item.track_id).collect())
            .unwrap_or_default();
        (items, view.index, view.label)
    };

    // Started from a song: it, then ten chosen, named after it.
    menu(
        &mut library,
        MenuFor::Track {
            track: "s01.mp3".into(),
        },
        editor(),
    );
    library.input(intent(Intent::ChooseMenu { id: "radio".into() }));
    let (items, index, label) = queue(&library);
    assert_eq!(items.len(), 11, "{items:?}");
    assert_eq!((items[0].as_str(), index), ("s01.mp3", 0));
    assert_eq!(label.unwrap().key, "radio.label");
    let unique: HashSet<&String> = items.iter().collect();
    assert_eq!(unique.len(), items.len(), "no song twice: {items:?}");

    // Near the end, ten more.
    library.input(intent(Intent::QueueAt { at: 7 }));
    let (items, ..) = queue(&library);
    assert_eq!(items.len(), 21, "{items:?}");

    // Skipped (Next early): never chosen again in this radio.
    let current = items[7].clone();
    library.input(intent(Intent::TrackProgress {
        key: format!("r:{current}"),
        at: 5.0,
        length: 100.0,
    }));
    library.input(intent(Intent::QueueNext));
    library.input(intent(Intent::QueueAt { at: 18 }));
    let (items, ..) = queue(&library);
    assert!(items.len() > 21);
    assert_eq!(items.iter().filter(|id| **id == current).count(), 1, "{items:?}");

    // Kept across a reload: it goes on in the tab that restores it, its skips kept.
    let kept = library.kept_playback().unwrap();
    assert!(
        kept.radio
            .as_ref()
            .is_some_and(|radio| radio.skipped == [format!("r:{current}")])
    );
    let mut other = self::library();
    genred_root(&mut other, &songs);
    other.input(intent(Intent::RestorePlayback {
        saved: Some(serde_json::to_string(&kept).unwrap()),
    }));
    let (before, ..) = queue(&other);
    other.input(intent(Intent::QueueAt {
        at: before.len() as u32 - 1,
    }));
    assert!(queue(&other).0.len() > before.len());

    // Something else played: no longer a radio, the queue stays as it is.
    menu(
        &mut library,
        MenuFor::Track {
            track: "s02.mp3".into(),
        },
        editor(),
    );
    library.input(intent(Intent::ChooseMenu { id: "next".into() }));
    library.input(intent(Intent::PlayTracks {
        root: "r".into(),
        tracks: vec!["s03.mp3".into(), "s04.mp3".into()],
        at: 0,
        label: String::new(),
        toggle: false,
        shuffle: false,
    }));
    library.input(intent(Intent::AnswerReplace {
        choice: Some(Replace::Replace),
    }));
    let (items, ..) = queue(&library);
    assert_eq!(items, ["s03.mp3", "s04.mp3"]);
    library.input(intent(Intent::QueueAt { at: 1 }));
    assert_eq!(queue(&library).0.len(), 2);
}

#[test]
fn a_search_is_kept_as_a_smart_list_shown_in_lists_and_forgotten() {
    let mut library = library();
    library.input(intent(Intent::RestorePreferences {
        saved: serde_json::json!({ "smartLists": [{ "name": "Rock", "query": "genre:rock" }, { "name": "", "query": "x" }] }),
    }));
    genred_root(
        &mut library,
        &[
            ("A/a.mp3", "House", "One"),
            ("A/b.mp3", "Rock", "Two"),
            ("B/c.mp3", "Rock", "Three"),
        ],
    );
    let kept = |output: &Output| {
        output.patches.iter().find_map(|patch| match patch {
            Patch::Preferences(preferences) => Some(preferences.smart_lists.clone()),
            _ => None,
        })
    };
    // The one kept is read back (the one with no name is not), and shown in Lists with its songs.
    let output = library.input(intent(Intent::SetView {
        view: LibraryView::Playlists,
    }));
    let rows = shelf(&output).and_then(|shelf| shelf.rows.clone()).expect("the rows");
    let list = rows
        .iter()
        .find(|row| row.key == "@smart:Rock")
        .expect("the smart list");
    assert_eq!(
        list.track_ids.as_deref(),
        Some(&["A/b.mp3".to_string(), "B/c.mp3".into()][..])
    );
    let cards = shelf(&output).and_then(|shelf| shelf.lists.clone()).expect("the cards");
    assert!(
        cards
            .iter()
            .any(|card| card.key == "@smart:Rock" && card.kind == ListKind::Smart)
    );

    // A search with a filter can be kept; then it is, said and sent with the preferences.
    let output = search(&mut library, "genre:house");
    assert!(searched(&output).unwrap().can_save);
    let output = library.input(intent(Intent::SaveSmartList));
    assert!(
        output
            .patches
            .iter()
            .any(|patch| matches!(patch, Patch::Toast(text) if text.key == "smart.saved"))
    );
    let lists = kept(&output).expect("kept");
    assert_eq!(
        lists.iter().map(|list| list.query.as_str()).collect::<Vec<_>>(),
        ["genre:rock", "genre:house"]
    );
    assert!(!searched(&output).expect("the search again").can_save, "kept already");
    let output = search(&mut library, "two");
    assert!(
        !searched(&output).unwrap().can_save,
        "words alone are a search, not a list"
    );

    // Forgotten from its card's menu.
    menu(
        &mut library,
        MenuFor::List {
            kind: ListKind::Smart,
            name: "Rock".into(),
            path: None,
            tracks: vec![],
        },
        editor(),
    );
    let output = library.input(intent(Intent::ChooseMenu {
        id: "deleteSmart".into(),
    }));
    let lists = kept(&output).expect("kept");
    assert_eq!(
        lists.iter().map(|list| list.name.as_str()).collect::<Vec<_>>(),
        ["genre:house"]
    );
}

#[test]
fn a_radio_of_a_servers_music_chooses_from_its_other_music_open_unless_turned_off() {
    let mut library = library();
    let songs = |prefix: &str| -> Vec<String> { (0..30).map(|n| format!("{prefix}{n:02}.mp3")).collect() };
    let (mine, theirs) = (songs("m"), songs("t"));
    let artists = ["A", "B", "C", "D", "E", "F"];
    let of = |paths: &[String], from: usize| -> Vec<(String, &str)> {
        paths
            .iter()
            .enumerate()
            .map(|(n, path)| (path.clone(), artists[(n + from) % 6]))
            .collect()
    };
    for (id, paths, from) in [("own", &mine, 0), ("shared", &theirs, 3)] {
        let list = of(paths, from);
        let songs: Vec<(&str, &str, &str)> = list
            .iter()
            .map(|(path, artist)| (path.as_str(), "House", *artist))
            .collect();
        genred_root_as(&mut library, id, &songs);
        library.input(intent(Intent::RootOnServer {
            root: id.into(),
            server: "https://music.example".into(),
            shelf: (id == "shared").then_some(7),
        }));
    }
    let roots = |library: &mut Library| -> HashSet<String> {
        library.input(intent(Intent::SelectRoot { root: "own".into() }));
        menu(
            library,
            MenuFor::Track {
                track: "m00.mp3".into(),
            },
            editor(),
        );
        library.input(intent(Intent::ChooseMenu { id: "radio".into() }));
        let view = library.queue_view();
        view.queue.unwrap().items.into_iter().map(|item| item.root_id).collect()
    };
    // On (by default): ten chosen from both tabs' music.
    assert_eq!(
        roots(&mut library),
        HashSet::from(["own".to_owned(), "shared".to_owned()])
    );
    // Off: only from its own tab.
    library.input(intent(Intent::Prefer(PreferencesChange {
        suggest_shared: Some(false),
        ..PreferencesChange::default()
    })));
    assert_eq!(roots(&mut library), HashSet::from(["own".to_owned()]));
}

#[test]
fn smart_lists_go_with_one_kept_on_the_service_signed_in() {
    let mut library = own_music();
    library.input(intent(Intent::RestorePreferences {
        saved: serde_json::json!({ "smartLists": [{ "name": "Rock", "query": "genre:rock" }] }),
    }));
    let lists = |library: &Library| library.preferences_view().map(|now| now.smart_lists.clone()).unwrap();
    let rock = SmartList {
        name: "Rock".into(),
        query: "genre:rock".into(),
    };
    // None kept there yet: the device's are kept there.
    let asked = services(&mine_act(&mut library, MineAct::Start));
    let me = serde_json::json!({ "id": 1, "settings": { "mine": true } });
    let asked = services(&done(&mut library, asked[0].0, answered(me)));
    assert_eq!(asked[0].2, "me/settings");
    assert_eq!(
        asked[0].3,
        Some(serde_json::json!({ "smartLists": [{ "name": "Rock", "query": "genre:rock" }] }))
    );
    assert_eq!(lists(&library), vec![rock.clone()]);
    // Kept there (another device's): they are the ones.
    let asked = services(&mine_act(&mut library, MineAct::Start));
    let me = serde_json::json!({ "id": 1, "settings": { "smartLists": [{ "name": "Calm", "query": "energy:low" }] } });
    let output = done(&mut library, asked[0].0, answered(me));
    assert!(services(&output).is_empty(), "nothing to send back");
    let calm = SmartList {
        name: "Calm".into(),
        query: "energy:low".into(),
    };
    assert_eq!(lists(&library), vec![calm.clone()]);
    // A preferences' restore after it does not bring the device's back.
    library.input(intent(Intent::RestorePreferences {
        saved: serde_json::json!({ "smartLists": [{ "name": "Rock", "query": "genre:rock" }] }),
    }));
    assert_eq!(lists(&library), vec![calm.clone()]);
    // One kept, then forgotten: the whole list sent each time.
    library.input(intent(Intent::Search {
        query: "year:1999".into(),
    }));
    let asked = services(&library.input(intent(Intent::SaveSmartList)));
    assert_eq!(
        asked[0].3,
        Some(serde_json::json!({ "smartLists": [
            { "name": "Calm", "query": "energy:low" },
            { "name": "year:1999", "query": "year:1999" },
        ] }))
    );
    library.delete_smart_list("Calm", &mut Vec::new());
    let mut requests = Vec::new();
    library.delete_smart_list("year:1999", &mut requests);
    assert_eq!(requests.len(), 1);
    assert!(lists(&library).is_empty());
}

#[test]
fn a_disc_played_whole_has_its_songs_next_and_another_replaces_it_unasked() {
    let mut library = library();
    shelf_root(&mut library);
    let parts = |library: &Library| -> Vec<(String, bool)> {
        let queue = library.queue_view().queue.unwrap();
        queue
            .items
            .into_iter()
            .map(|item| (item.track_id, item.queued == Some(true)))
            .collect()
    };
    let play = |library: &mut Library, tracks: &[&str], toggle: bool| {
        library.input(intent(Intent::PlayTracks {
            root: "r".into(),
            tracks: tracks.iter().map(|id| id.to_string()).collect(),
            at: 0,
            label: "Album".into(),
            toggle,
            shuffle: false,
        }));
    };
    // An album played: its songs after the first are next.
    play(&mut library, &["A/a.mp3", "A/b.mp3", "B/c.mp3"], false);
    assert_eq!(
        parts(&library),
        vec![
            ("A/a.mp3".into(), false),
            ("A/b.mp3".into(), true),
            ("B/c.mp3".into(), true)
        ]
    );
    // Another played: it replaces it, nobody asked (they were not queued by hand).
    play(&mut library, &["top.mp3", "A/b.mp3"], false);
    let view = library.queue_view();
    assert!(!view.asking);
    assert_eq!(
        parts(&library),
        vec![("top.mp3".into(), false), ("A/b.mp3".into(), true)]
    );
    // A song of it played: the others suggested.
    play(&mut library, &["A/a.mp3", "A/b.mp3"], true);
    assert_eq!(
        parts(&library),
        vec![("A/a.mp3".into(), false), ("A/b.mp3".into(), false)]
    );
    // Its row in the tree (an album, a folder): next too.
    library.input(intent(Intent::Play {
        row: Some("folder:A".into()),
        track: None,
        how: How::Play,
    }));
    assert_eq!(
        parts(&library),
        vec![("A/a.mp3".into(), false), ("A/b.mp3".into(), true)]
    );
}

/// A root `r` of songs, each `(path, artist, album)`.
fn album_root(library: &mut Library, songs: &[(&str, &str, &str)]) {
    let records: Vec<(&str, MetaRecord)> = songs
        .iter()
        .map(|(path, artist, album)| {
            let mut one = record(path, 10.0, 5.0, path);
            one.metadata.artist = (*artist).into();
            one.metadata.album = (*album).into();
            (*path, one)
        })
        .collect();
    let output = opened(library, Caps::default(), Some(meta_text(&records)));
    done(library, missing_id(&output), Outcome::Missing { names: vec![] });
    let output = done(
        library,
        walk_id(&output),
        Outcome::Walked {
            files: songs.iter().map(|(path, ..)| file(path, 10.0, 5.0)).collect(),
        },
    );
    let lists = id_of(&output, |effect| matches!(effect, Effect::ReadPlaylists { .. }));
    done(library, lists, Outcome::Texts { texts: vec![] });
}

#[test]
fn the_current_row_goes_with_the_view_as_the_same_thing_or_nothing_lit() {
    let mut library = library();
    album_root(
        &mut library,
        &[
            ("One/X/1.mp3", "One", "X"),
            ("One/X/2.mp3", "One", "X"),
            ("One/Y/3.mp3", "One", "Y"),
            ("Two/Z/4.mp3", "Two", "Z"),
        ],
    );
    let view = |library: &mut Library, view: LibraryView| {
        library.input(intent(Intent::SetView { view }));
    };
    let current = |library: &Library| library.root("r").unwrap().active_row_key.clone();
    let details = |library: &Library| {
        let shelf = library.shelf_of();
        let mut ids = shelf.scope.track_ids.clone();
        ids.sort();
        (shelf.scope.label.clone(), ids)
    };
    let shown = |library: &Library| library.row_keys();
    let album_x = ("X".to_string(), vec!["One/X/1.mp3".to_string(), "One/X/2.mp3".into()]);

    // An album chosen in Albums by artist: in Albums, it is the current row there.
    view(&mut library, LibraryView::AlbumsByArtist);
    library.input(intent(Intent::FollowRow {
        row: "@artist:one".into(),
    }));
    let aba = shown(&library)
        .into_iter()
        .find(|key| key.starts_with("@aba:") && key.ends_with("::x"))
        .expect("X under One");
    library.input(intent(Intent::CurrentRow { row: Some(aba.clone()) }));
    assert_eq!(details(&library), album_x);
    view(&mut library, LibraryView::Albums);
    let album = current(&library).unwrap();
    assert!(album.starts_with("@album:") && album.ends_with("::x"), "{album}");
    assert!(shown(&library).contains(&album));
    assert_eq!(details(&library), album_x);

    // Back in Albums by artist: its artist open, the album the current row in it.
    library.input(intent(Intent::FollowRow {
        row: "@artist:one".into(),
    }));
    library.input(intent(Intent::CurrentRow {
        row: Some(album.clone()),
    }));
    let root = library.root("r").unwrap();
    let mut closed = root.expanded_albums.clone();
    closed.retain(|key| key != "@artist:one");
    library.root_mut("r").unwrap().expanded_albums = closed;
    view(&mut library, LibraryView::AlbumsByArtist);
    assert_eq!(current(&library), Some(aba.clone()));
    assert!(
        library
            .root("r")
            .unwrap()
            .expanded_albums
            .contains(&"@artist:one".to_string())
    );
    assert!(shown(&library).contains(&aba));
    assert_eq!(details(&library), album_x);

    // An artist: in Albums, no album lit nor the whole view, Details still the artist's.
    library.input(intent(Intent::CurrentRow {
        row: Some("@artist:two".into()),
    }));
    let artist = details(&library);
    assert_eq!(artist.1, ["Two/Z/4.mp3"]);
    view(&mut library, LibraryView::Albums);
    assert_eq!(current(&library).as_deref(), Some("@artist:two"));
    assert!(!shown(&library).contains(&"@artist:two".to_string()));
    assert_eq!(details(&library), artist);
    // Back: the artist again.
    view(&mut library, LibraryView::AlbumsByArtist);
    assert_eq!(current(&library).as_deref(), Some("@artist:two"));
    assert_eq!(details(&library), artist);

    // A song: the same row, the rows above it open.
    library.input(intent(Intent::CurrentRow {
        row: Some("track:One/Y/3.mp3".into()),
    }));
    view(&mut library, LibraryView::Albums);
    assert_eq!(current(&library).as_deref(), Some("track:One/Y/3.mp3"));
    assert!(shown(&library).contains(&"track:One/Y/3.mp3".to_string()));

    // Into Files and out of it: nothing lit there, Details as it was.
    library.input(intent(Intent::CurrentRow {
        row: Some(album.clone()),
    }));
    view(&mut library, LibraryView::Files);
    assert_eq!(current(&library), Some(album.clone()));
    assert!(!shown(&library).contains(&album));
    assert_eq!(details(&library), album_x);
    view(&mut library, LibraryView::AlbumsByArtist);
    assert_eq!(current(&library), Some(aba));

    // The whole view: the whole view.
    library.input(intent(Intent::CurrentRow { row: None }));
    view(&mut library, LibraryView::Albums);
    assert_eq!(current(&library), None);
    assert!(library.shelf_of().scope.whole);
}
