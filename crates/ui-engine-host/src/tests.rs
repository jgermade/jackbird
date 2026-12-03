//! The host over the shared fixtures: a folder opened through a dialog that answers at once.

use super::*;
use jackbird_ui_engine::Tab;
use std::sync::mpsc::RecvTimeoutError;
use std::time::Duration;

struct Dialog(Option<PathBuf>);

impl Platform for Dialog {
    fn pick_folder(&self) -> Result<Option<PathBuf>, String> {
        Ok(self.0.clone())
    }
}

fn fixtures() -> PathBuf {
    PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/tags"))
}

fn audio_files() -> usize {
    std::fs::read_dir(fixtures())
        .unwrap()
        .filter_map(Result::ok)
        .filter(|entry| {
            let name = entry.file_name().to_string_lossy().to_lowercase();
            [".mp3", ".flac", ".m4a"]
                .iter()
                .any(|extension| name.ends_with(extension))
        })
        .count()
}

/// A host over this dialog, and the patches it publishes.
fn start(dialog: Option<PathBuf>) -> (Host, Receiver<Vec<Patch>>) {
    let (sink, patches) = channel();
    let host = Host::start(Arc::new(Dialog(dialog)), move |changed| {
        let _ = sink.send(changed);
    });
    (host, patches)
}

/// The tabs as they are once `done` says so, or a panic after a few seconds.
fn tabs_until(patches: &Receiver<Vec<Patch>>, done: impl Fn(&[Tab]) -> bool) -> Vec<Tab> {
    loop {
        let changed = match patches.recv_timeout(Duration::from_secs(10)) {
            Ok(changed) => changed,
            Err(RecvTimeoutError::Timeout) => panic!("the host stopped publishing"),
            Err(RecvTimeoutError::Disconnected) => panic!("the host stopped"),
        };
        for patch in changed {
            if let Patch::Tabs(tabs) = patch
                && done(&tabs)
            {
                return tabs;
            }
        }
    }
}

#[test]
fn a_folder_opens_and_its_tags_are_read() {
    let (host, patches) = start(Some(fixtures()));
    host.dispatch(Intent::OpenFolder);
    let tabs = tabs_until(&patches, |tabs| tabs.first().is_some_and(|tab| !tab.loading));
    assert_eq!(tabs[0].label, "tags");
    assert_eq!(tabs[0].total as usize, audio_files());
    assert_eq!(tabs[0].loaded, tabs[0].total);

    host.dispatch(Intent::PickTrack {
        track: "mp3-v24-padded.mp3".into(),
    });
    let details = loop {
        let changed = patches.recv_timeout(Duration::from_secs(10)).unwrap();
        if let Some(details) = changed.into_iter().find_map(|patch| match patch {
            Patch::Details(details) => details,
            _ => None,
        }) {
            break details;
        }
    };
    assert_eq!(details.format, "MP3");
    assert!(!details.metadata.unwrap().title.is_empty());

    // A snapshot gives every view model, as an interface that starts again needs.
    let snapshot = host.snapshot();
    assert_eq!(snapshot.len(), 4);
}

#[test]
fn a_dialog_closed_opens_nothing() {
    let (host, patches) = start(None);
    host.dispatch(Intent::OpenFolder);
    // The first input publishes every view model, as they start; the dialog's answer, nothing.
    assert_eq!(patches.recv_timeout(Duration::from_secs(5)).unwrap().len(), 4);
    assert!(patches.recv_timeout(Duration::from_millis(300)).is_err());
    assert!(host.snapshot().contains(&Patch::Tabs(Vec::new())));
}

#[test]
fn a_file_that_cannot_be_read_is_said_so() {
    let root = Root::open(fixtures()).unwrap();
    let Outcome::Tags { tracks, unread } = read_tags(&root, vec!["missing.mp3".into(), "mp3-v24-padded.mp3".into()])
    else {
        panic!()
    };
    assert_eq!(tracks.len(), 1);
    assert_eq!(unread[0].path, "missing.mp3");
}
