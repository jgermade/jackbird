//! jackbird's UI engine run natively (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, D2): the
//! same host for the desktop app, Tauri's phones and the Flutter app, which only draw.
//!
//! The engine lives on a thread of its own and owns the state; [`Host::dispatch`] hands it what the
//! person did, and every change to the view models goes to the shell's `publish` (Tauri's event, a
//! flutter_rust_bridge stream). Its effects run on a few workers over `jackbird-core`, and their
//! outcomes go back to the engine. What only the shell can do (the system's folder dialog) is the
//! [`Platform`]'s.

pub mod fetch;
pub mod keeping;
pub mod library;
pub mod scan;
pub mod server_root;
pub mod service;

use jackbird_core::Root;
use jackbird_ui_engine::{
    Audio, Done, Effect, Engine, Input, Intent, Metadata, Outcome, Patch, ReadTrack, Request, Unread, WalkedFile,
};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread;

/// How many effects run at once.
pub const WORKERS: usize = 4;

/// What only the shell can do.
pub trait Platform: Send + Sync + 'static {
    /// Asks the person for a folder: its path, or none when they closed the dialog. Called on a
    /// thread of its own, never the engine's.
    fn pick_folder(&self) -> Result<Option<PathBuf>, String>;
}

/// What the engine's thread is given.
enum Message {
    Input(Input),
    Snapshot(Sender<Vec<Patch>>),
}

/// The engine, running.
#[derive(Clone)]
pub struct Host {
    messages: Sender<Message>,
}

/// The folders open, by the names the engine knows them by (their paths).
type Roots = Arc<Mutex<HashMap<String, Root>>>;

impl Host {
    /// Starts the engine and its workers. `publish` gets the view models that changed, on the
    /// engine's thread, after each input.
    pub fn start(platform: Arc<dyn Platform>, publish: impl Fn(Vec<Patch>) + Send + 'static) -> Host {
        let (messages, inbox) = channel::<Message>();
        let (jobs, queue) = channel::<Request>();
        let queue = Arc::new(Mutex::new(queue));
        let roots: Roots = Arc::default();
        for _ in 0..WORKERS {
            let queue = Arc::clone(&queue);
            let back = messages.clone();
            let roots = Arc::clone(&roots);
            let platform = Arc::clone(&platform);
            thread::spawn(move || {
                loop {
                    let next = queue
                        .lock()
                        .map_err(|_| ())
                        .and_then(|queue| queue.recv().map_err(|_| ()));
                    let Ok(request) = next else { return };
                    run(request, &roots, &platform, &back);
                }
            });
        }
        thread::spawn(move || engine_loop(inbox, jobs, publish));
        Host { messages }
    }

    /// Something the person did.
    pub fn dispatch(&self, intent: Intent) {
        let _ = self.messages.send(Message::Input(Input::Intent(intent)));
    }

    /// Every view model as it is, for an interface that starts or starts again.
    pub fn snapshot(&self) -> Vec<Patch> {
        let (answer, wait) = channel();
        if self.messages.send(Message::Snapshot(answer)).is_err() {
            return Vec::new();
        }
        wait.recv().unwrap_or_default()
    }
}

fn engine_loop(inbox: Receiver<Message>, jobs: Sender<Request>, publish: impl Fn(Vec<Patch>)) {
    let mut engine = Engine::new();
    while let Ok(message) = inbox.recv() {
        match message {
            Message::Input(input) => {
                let output = engine.input(input);
                for request in output.requests {
                    let _ = jobs.send(request);
                }
                if !output.patches.is_empty() {
                    publish(output.patches);
                }
            }
            Message::Snapshot(answer) => {
                let _ = answer.send(engine.snapshot());
            }
        }
    }
}

/// Runs one effect, and gives its outcome back to the engine.
fn run(request: Request, roots: &Roots, platform: &Arc<dyn Platform>, back: &Sender<Message>) {
    let outcome = match request.effect {
        // The dialog may stay open for long: on a thread of its own, so the workers go on.
        Effect::PickFolder => {
            let roots = Arc::clone(roots);
            let platform = Arc::clone(platform);
            let back = back.clone();
            thread::spawn(move || {
                let outcome = pick(&roots, &platform);
                let _ = back.send(Message::Input(Input::Done(Done {
                    id: request.id,
                    outcome,
                })));
            });
            return;
        }
        Effect::Walk { handle } => match with_root(roots, &handle, |root| root.walk()) {
            Ok(entries) => Outcome::Walked {
                files: entries
                    .into_iter()
                    .filter(|entry| !entry.stat.folder)
                    .map(|entry| WalkedFile {
                        path: entry.path,
                        size: entry.stat.size,
                        modified: entry.stat.mtime,
                    })
                    .collect(),
            },
            Err(failed) => failed,
        },
        Effect::ReadTags { handle, paths } => {
            let root = roots.lock().ok().and_then(|roots| roots.get(&handle).cloned());
            match root {
                Some(root) => read_tags(&root, paths),
                None => gone(&handle),
            }
        }
        Effect::Release { handle } => {
            if let Ok(mut roots) = roots.lock() {
                roots.remove(&handle);
            }
            Outcome::Finished
        }
    };
    let _ = back.send(Message::Input(Input::Done(Done {
        id: request.id,
        outcome,
    })));
}

fn pick(roots: &Roots, platform: &Arc<dyn Platform>) -> Outcome {
    let path = match platform.pick_folder() {
        Ok(Some(path)) => path,
        Ok(None) => return Outcome::Cancelled,
        Err(message) => {
            return Outcome::Failed {
                code: "dialog".into(),
                message,
            };
        }
    };
    match Root::open(&path) {
        Ok(root) => {
            let handle = root.path().display().to_string();
            let name = root.name();
            if let Ok(mut roots) = roots.lock() {
                roots.insert(handle.clone(), root);
            }
            Outcome::Picked { handle, name }
        }
        Err(error) => Outcome::Failed {
            code: error.code().into(),
            message: error.to_string(),
        },
    }
}

fn gone(handle: &str) -> Outcome {
    Outcome::Failed {
        code: "not-open".into(),
        message: format!("{handle} is not open"),
    }
}

fn with_root<T>(
    roots: &Roots,
    handle: &str,
    work: impl FnOnce(&Root) -> Result<T, jackbird_core::Error>,
) -> Result<T, Outcome> {
    let root = roots.lock().ok().and_then(|roots| roots.get(handle).cloned());
    let root = root.ok_or_else(|| gone(handle))?;
    work(&root).map_err(|error| Outcome::Failed {
        code: error.code().into(),
        message: error.to_string(),
    })
}

/// A batch's tags, file by file: the ones read, and the ones that could not be.
pub fn read_tags(root: &Root, paths: Vec<String>) -> Outcome {
    let mut tracks = Vec::with_capacity(paths.len());
    let mut unread = Vec::new();
    for path in paths {
        match jackbird_core::read_tags(root, &path) {
            Ok(tagged) => {
                let fields = tagged.tags.0;
                tracks.push(ReadTrack {
                    path,
                    metadata: Metadata {
                        title: fields.title,
                        artist: fields.artist,
                        album: fields.album,
                        album_artist: fields.album_artist,
                        year: fields.year,
                        genre: fields.genre,
                        track_number: fields.track,
                        disc_number: fields.disc,
                    },
                    audio: tagged.audio.map(|audio| Audio {
                        duration_ms: audio.duration_ms,
                        bitrate: audio.bitrate,
                        sample_rate: audio.sample_rate,
                        bits: audio.bits,
                    }),
                });
            }
            Err(error) => unread.push(Unread {
                path,
                message: error.to_string(),
            }),
        }
    }
    Outcome::Tags { tracks, unread }
}

#[cfg(test)]
mod tests;
