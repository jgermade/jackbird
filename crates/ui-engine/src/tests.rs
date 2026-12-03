//! The engine through its inputs alone: what it asks for, and what it shows.

use super::*;

fn intent(engine: &mut Engine, intent: Intent) -> Output {
    engine.input(Input::Intent(intent))
}

fn done(engine: &mut Engine, id: u64, outcome: Outcome) -> Output {
    engine.input(Input::Done(Done { id, outcome }))
}

fn file(path: &str) -> WalkedFile {
    WalkedFile {
        path: path.into(),
        size: 1000,
        modified: 0,
    }
}

fn tags(paths: &[String]) -> Outcome {
    Outcome::Tags {
        tracks: paths
            .iter()
            .map(|path| ReadTrack {
                path: path.clone(),
                metadata: Metadata {
                    title: format!("title of {path}"),
                    artist: "Artist".into(),
                    track_number: "1".into(),
                    ..Metadata::default()
                },
                audio: None,
            })
            .collect(),
        unread: Vec::new(),
    }
}

fn rows(output: &Output) -> Option<&RowsView> {
    output.patches.iter().find_map(|patch| match patch {
        Patch::Rows(rows) => Some(rows),
        _ => None,
    })
}

fn tabs(output: &Output) -> Option<&Vec<Tab>> {
    output.patches.iter().find_map(|patch| match patch {
        Patch::Tabs(tabs) => Some(tabs),
        _ => None,
    })
}

/// Opens a folder with these files: the engine, and the `ReadTags` it asked for.
fn opened(files: &[&str]) -> (Engine, Vec<Request>) {
    let mut engine = Engine::new();
    let ask = intent(&mut engine, Intent::OpenFolder);
    assert_eq!(
        ask.requests,
        vec![Request {
            id: 1,
            effect: Effect::PickFolder
        }]
    );
    let picked = done(
        &mut engine,
        1,
        Outcome::Picked {
            handle: "/music".into(),
            name: "music".into(),
        },
    );
    assert_eq!(
        picked.requests,
        vec![Request {
            id: 2,
            effect: Effect::Walk {
                handle: "/music".into()
            }
        }]
    );
    let walked = done(
        &mut engine,
        2,
        Outcome::Walked {
            files: files.iter().map(|path| file(path)).collect(),
        },
    );
    (engine, walked.requests)
}

#[test]
fn a_folder_opens_lists_and_reads_its_tags() {
    let (mut engine, reads) = opened(&["B/2.mp3", "B/1.flac", "a.mp3", "cover.jpg"]);
    // One batch, in the tree's order (by path), the picture left out.
    assert_eq!(
        reads,
        vec![Request {
            id: 3,
            effect: Effect::ReadTags {
                handle: "/music".into(),
                paths: vec!["B/1.flac".into(), "B/2.mp3".into(), "a.mp3".into()],
            }
        }]
    );
    let shown = engine.snapshot();
    let Patch::Tabs(tabs) = &shown[0] else { panic!() };
    assert_eq!(
        tabs[0],
        Tab {
            id: "r1".into(),
            label: "music".into(),
            active: true,
            loading: true,
            loaded: 0,
            total: 3
        }
    );
    let Patch::Rows(view) = &shown[1] else { panic!() };
    assert_eq!(view.count, 2);
    assert_eq!(view.rows[0].label, "B");
    assert!(view.rows[1].pending);

    let Effect::ReadTags { paths, .. } = &reads[0].effect else {
        panic!()
    };
    let read = done(&mut engine, 3, tags(paths));
    let tab = &tabs_of(&read)[0];
    assert!(!tab.loading);
    assert_eq!(tab.loaded, 3);
    let row = &rows(&read).unwrap().rows[1];
    assert!(!row.pending);
    assert_eq!(row.artist, "Artist");
    assert!(read.requests.is_empty());
}

fn tabs_of(output: &Output) -> &Vec<Tab> {
    tabs(output).expect("the tabs changed")
}

#[test]
fn folders_open_and_a_picked_track_shows_its_details() {
    let (mut engine, _) = opened(&["B/2.mp3", "B/1.flac", "a.mp3"]);
    let open = intent(&mut engine, Intent::ToggleFolder { path: "B".into() });
    let view = rows(&open).unwrap();
    assert_eq!(view.count, 4);
    assert_eq!(view.rows[1].track.as_deref(), Some("B/1.flac"));
    assert_eq!(view.rows[1].depth, 1);
    assert_eq!(view.rows[1].format, "FLAC");

    let picked = intent(
        &mut engine,
        Intent::PickTrack {
            track: "B/1.flac".into(),
        },
    );
    assert!(rows(&picked).unwrap().rows[1].picked);
    let details = picked.patches.iter().find_map(|patch| match patch {
        Patch::Details(details) => details.clone(),
        _ => None,
    });
    let details = details.expect("details shown");
    assert_eq!(details.path, "B/1.flac");
    assert_eq!(details.metadata, None);

    // A track that is not there changes nothing.
    let nothing = intent(&mut engine, Intent::PickTrack { track: "zzz".into() });
    assert!(nothing.patches.is_empty());

    let closed = intent(&mut engine, Intent::ToggleFolder { path: "B".into() });
    assert_eq!(rows(&closed).unwrap().count, 2);
}

#[test]
fn only_the_window_on_screen_is_sent() {
    let files: Vec<String> = (0..500).map(|n| format!("{n:04}.mp3")).collect();
    let refs: Vec<&str> = files.iter().map(String::as_str).collect();
    let (mut engine, reads) = opened(&refs);
    // Four batches at once, the rest asked for as they come back.
    assert_eq!(reads.len(), READING);
    let shown = intent(&mut engine, Intent::ShowRows { start: 100, count: 20 });
    let view = rows(&shown).unwrap();
    assert_eq!((view.count, view.start, view.rows.len()), (500, 100, 20));
    assert_eq!(view.rows[0].label, "0100.mp3");

    // Tags for rows off screen change the tab's count, not the rows.
    let Effect::ReadTags { paths, .. } = &reads[0].effect else {
        panic!()
    };
    assert_eq!(paths[0], "0000.mp3");
    let read = done(&mut engine, reads[0].id, tags(paths));
    assert!(rows(&read).is_none());
    assert_eq!(tabs_of(&read)[0].loaded, BATCH as u32);
    assert_eq!(read.requests.len(), 1, "the next batch is asked for");

    // A window past the end is cut to it.
    let past = intent(&mut engine, Intent::ShowRows { start: 490, count: 50 });
    assert_eq!(rows(&past).unwrap().rows.len(), 10);
}

#[test]
fn tabs_select_and_close() {
    let (mut engine, _) = opened(&["a.mp3"]);
    intent(&mut engine, Intent::OpenFolder);
    let second = done(
        &mut engine,
        4,
        Outcome::Picked {
            handle: "/other".into(),
            name: "other".into(),
        },
    );
    let ids: Vec<bool> = tabs_of(&second).iter().map(|tab| tab.active).collect();
    assert_eq!(ids, vec![false, true]);

    let back = intent(&mut engine, Intent::SelectRoot { root: "r1".into() });
    assert!(tabs_of(&back)[0].active);
    assert_eq!(rows(&back).unwrap().count, 1);

    let closed = intent(&mut engine, Intent::CloseRoot { root: "r1".into() });
    assert_eq!(
        closed.requests[0].effect,
        Effect::Release {
            handle: "/music".into()
        }
    );
    let left = tabs_of(&closed);
    assert_eq!(left.len(), 1);
    assert!(left[0].active);

    let none = intent(&mut engine, Intent::CloseRoot { root: "r2".into() });
    assert!(tabs_of(&none).is_empty());
    // The folder left had no files listed yet: its rows were already none.
    assert!(rows(&none).is_none());
}

#[test]
fn failures_and_unread_files_say_so() {
    let mut engine = Engine::new();
    intent(&mut engine, Intent::OpenFolder);
    let failed = done(
        &mut engine,
        1,
        Outcome::Failed {
            code: "io".into(),
            message: "denied".into(),
        },
    );
    assert_eq!(
        failed.patches,
        vec![Patch::Notice(Some(
            Text::new("library.openFailed").with("message", "denied")
        ))]
    );
    // An outcome nobody waits for is dropped.
    assert_eq!(done(&mut engine, 99, Outcome::Cancelled), Output::default());

    let (mut engine, reads) = opened(&["a.mp3", "b.mp3"]);
    let read = done(
        &mut engine,
        reads[0].id,
        Outcome::Tags {
            tracks: Vec::new(),
            unread: vec![Unread {
                path: "a.mp3".into(),
                message: "broken".into(),
            }],
        },
    );
    assert!(read.patches.contains(&Patch::Notice(Some(Text {
        key: "library.unread".into(),
        n: Some(1),
        params: BTreeMap::new(),
    }))));
}

#[test]
fn the_wire_reads_as_the_interfaces_write_it() {
    let input: Input = serde_json::from_str(r#"{"intent":{"type":"showRows","start":3,"count":9}}"#).unwrap();
    assert_eq!(input, Input::Intent(Intent::ShowRows { start: 3, count: 9 }));
    let input: Input = serde_json::from_str(
        r#"{"done":{"id":4,"outcome":{"type":"tags","tracks":[{"path":"a.mp3","metadata":{"title":"T","trackNumber":"2"},"audio":null}],"unread":[]}}}"#,
    )
    .unwrap();
    let Input::Done(Done {
        outcome: Outcome::Tags { tracks, .. },
        ..
    }) = input
    else {
        panic!()
    };
    assert_eq!(tracks[0].metadata.track_number, "2");
    let patch = serde_json::to_string(&Patch::Notice(None)).unwrap();
    assert_eq!(patch, r#"{"part":"notice","value":null}"#);
}

/// The TypeScript in `src/lib/ui-engine/wire.ts` is the wire's as it is now; `UPDATE_WIRE=1`
/// writes it again.
#[test]
fn the_typescript_is_up_to_date() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../src/lib/ui-engine/wire.ts");
    let wanted = wire::typescript();
    if std::env::var_os("UPDATE_WIRE").is_some() {
        std::fs::create_dir_all(std::path::Path::new(path).parent().unwrap()).unwrap();
        std::fs::write(path, &wanted).unwrap();
    }
    let found = std::fs::read_to_string(path).unwrap_or_default();
    assert!(
        found == wanted,
        "src/lib/ui-engine/wire.ts is stale: `UPDATE_WIRE=1 cargo test -p jackbird-ui-engine`"
    );
}
