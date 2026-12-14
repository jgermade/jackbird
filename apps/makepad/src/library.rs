//! The library's engine in the app (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, M2 step 1): the desktop
//! app's and the Flutter app's own host (`LibraryHost`), a folder's effects run over `jackbird-core` (a phone's
//! through its document provider), and what it gives kept here as the engine types it: no mirror, no bridge.
//!
//! What the person does goes to the engine on a thread of its own, so the interface's thread never waits for a
//! layout. What the engine gives (its answers, and its native effects' outputs from its workers) comes back through
//! a channel, and `wake` tells the interface there is some: [`Library::take`] applies it on the interface's thread,
//! in the order the engine numbered it (`seq`), as the Flutter app's bridge does.

use jackbird_core::Root;
use jackbird_ui_engine::domain::levels::Levels;
use jackbird_ui_engine::domain::scope::Crumb;
use jackbird_ui_engine::domain::types::{Track, TreeRow};
use jackbird_ui_engine::library::{
    AlbumView, Caps, Done, Effect, Input, Intent, KeptRoot, Notice, Outcome, Patch, RootView, ScopeView, SearchView,
};
use jackbird_ui_engine_host::keeping::Keeping;
use jackbird_ui_engine_host::library::{LibraryHost, Sent};
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;

/// The engine's view models, as last sent.
#[derive(Default)]
pub struct Model {
    /// The roots, in their tabs' order.
    pub roots: Vec<RootView>,
    /// Each root's tracks, by id.
    pub tracks: HashMap<String, HashMap<String, Track>>,
    /// The root the shelf is of.
    pub shelf_root: Option<String>,
    /// The tree's visible rows, in order (a computer's).
    pub rows: Vec<TreeRow>,
    /// The same rows as a phone's levels.
    pub levels: Levels,
    /// What Details shows.
    pub scope: Option<ScopeView>,
    /// Where it comes from, as a breadcrumb.
    pub crumbs: Vec<Crumb>,
    /// Its tracks as albums and discs.
    pub albums: Vec<AlbumView>,
    /// What the search finds.
    pub found: Option<SearchView>,
    /// What the library says.
    pub notice: Notice,
    /// How many times the rows were sent: the measure waits for a new one.
    pub rows_sent: u64,
}

impl Model {
    /// The root in front.
    pub fn active(&self) -> Option<&RootView> {
        self.roots.iter().find(|root| root.active)
    }

    /// A track of the root in front, by id.
    pub fn track(&self, id: &str) -> Option<&Track> {
        self.tracks.get(&self.active()?.id)?.get(id)
    }

    /// Whether the root in front is read whole: its tags all read, and all its tracks here.
    pub fn read_whole(&self) -> bool {
        self.active().is_some_and(|root| {
            !root.loading
                && root.loaded > 0
                && self.tracks.get(&root.id).map_or(0, HashMap::len) == root.loaded as usize
        })
    }

    /// Puts what the engine sent in the model; whether the interface shows something of it.
    fn apply(&mut self, patch: Patch) -> bool {
        match patch {
            Patch::Roots { roots } => {
                self.tracks.retain(|id, _| roots.iter().any(|root| &root.id == id));
                self.roots = roots;
            }
            Patch::Tracks {
                root,
                reset,
                put,
                removed,
            } => {
                let held = self.tracks.entry(root).or_default();
                if reset {
                    held.clear();
                }
                for id in removed {
                    held.remove(&id);
                }
                held.extend(put.into_iter().map(|track| (track.id.clone(), track)));
            }
            Patch::Notice(notice) => self.notice = notice,
            Patch::Search(found) => self.found = Some(found),
            Patch::Shelf(shelf) => {
                self.shelf_root = shelf.root;
                if let Some(rows) = shelf.rows {
                    self.rows = rows;
                    self.rows_sent += 1;
                }
                if let Some(levels) = shelf.levels {
                    self.levels = levels;
                }
                if let Some(scope) = shelf.scope {
                    self.scope = Some(scope);
                }
                if let Some(crumbs) = shelf.crumbs {
                    self.crumbs = crumbs;
                }
                if let Some(albums) = shelf.albums {
                    self.albums = albums;
                }
            }
            // The player, the dialogs, the account and the rest: M2's next steps.
            _ => return false,
        }
        true
    }
}

/// A new root's id, unique across runs: a restored root keeps its id, a new one must not take it.
fn made_id() -> String {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_millis());
    format!("makepad-{now}-{}", NEXT.fetch_add(1, Ordering::Relaxed))
}

/// The library's engine, running, and what it gave.
pub struct Library {
    host: LibraryHost,
    inputs: Sender<Input>,
    outputs: Receiver<Sent>,
    /// The engine's view models.
    pub model: Model,
    /// The next output to apply, and those that came before their turn.
    next: u64,
    waiting: BTreeMap<u64, Sent>,
    /// The session's file, once restored.
    keeping: Option<Keeping>,
    /// Each open root's folder: its path, or a phone's `content://` address.
    folders: HashMap<String, String>,
}

impl Library {
    /// Starts the engine; `wake` is told, on any thread, whenever it gave something for [`Library::take`].
    pub fn start(wake: impl Fn() + Send + Sync + 'static) -> Library {
        let wake = Arc::new(wake);
        let (sink, outputs) = channel::<Sent>();
        let published = sink.clone();
        let woken = Arc::clone(&wake);
        let host = LibraryHost::start(move |sent| {
            let _ = published.send(sent);
            woken();
        });
        let (inputs, queue) = channel::<Input>();
        let engine = host.clone();
        thread::spawn(move || {
            for input in queue {
                let _ = sink.send(engine.input(input));
                wake();
            }
        });
        Library {
            host,
            inputs,
            outputs,
            model: Model::default(),
            next: 1,
            waiting: BTreeMap::new(),
            keeping: None,
            folders: HashMap::new(),
        }
    }

    /// Something the person did, sent to the engine.
    pub fn send(&self, intent: Intent) {
        let _ = self.inputs.send(Input::Intent(intent));
    }

    /// A folder opened as a root (`folder` names it across restarts: its path, or its address), in front or behind
    /// as a session restores: its id. Its effects run here, over `jackbird-core`.
    pub fn open(&mut self, folder: &str, root: Root, kept: Option<KeptRoot>, activate: bool) -> String {
        let id = kept.as_ref().map_or_else(made_id, |kept| kept.id.clone());
        let label = kept.as_ref().map_or_else(|| root.name(), |kept| kept.label.clone());
        self.host.native(id.clone(), root);
        self.folders.insert(id.clone(), folder.to_owned());
        self.send(Intent::AddRoot {
            id: Some(id.clone()),
            label,
            caps: Caps {
                bulk: true,
                sums: true,
                ..Caps::default()
            },
            view: kept.as_ref().map(|kept| kept.view),
            expanded_albums: kept.as_ref().map_or_else(Vec::new, |kept| kept.expanded_albums.clone()),
            active_row_key: kept.and_then(|kept| kept.active_row_key),
            activate,
        });
        id
    }

    /// The session kept in `file` from now on; what it holds opened again first (each folder `open_folder` can still
    /// reach), and the one kept in front put back there. How many were opened again.
    pub fn restore(&mut self, file: PathBuf, open_folder: impl Fn(&str) -> Result<Root, String>) -> usize {
        let keeping = Keeping::new(file);
        let kept = keeping.read();
        let mut opened = 0;
        for folder in kept.roots {
            // A folder gone, or no longer granted, is not opened again: the next keep forgets it.
            if let Ok(root) = open_folder(&folder.path) {
                self.open(&folder.path, root, Some(folder.root), false);
                opened += 1;
            }
        }
        self.keeping = Some(keeping);
        self.send(Intent::Restored {
            active: kept.active_root_id,
        });
        opened
    }

    /// What the engine gave since the last call, applied in its order, and the effects it handed to the interface
    /// answered: whether the interface shows something new.
    pub fn take(&mut self) -> bool {
        while let Ok(sent) = self.outputs.try_recv() {
            self.waiting.insert(sent.seq, sent);
        }
        let mut changed = false;
        while let Some(sent) = self.waiting.remove(&self.next) {
            self.next += 1;
            for patch in sent.patches {
                changed |= self.model.apply(patch);
            }
            for request in sent.requests {
                if let Some(outcome) = self.answer(&request.effect) {
                    let _ = self.inputs.send(Input::Done(Done {
                        id: request.id,
                        outcome,
                    }));
                }
            }
        }
        changed
    }

    /// An effect the host hands to an interface, answered; none when no outcome is waited for.
    fn answer(&mut self, effect: &Effect) -> Option<Outcome> {
        match effect {
            Effect::Keep { session } => {
                if let Some(keeping) = &self.keeping {
                    // Not kept this time: the last one stays, and the next change tries again.
                    let _ = keeping.keep(session, |id| self.folders.get(id).cloned());
                }
                None
            }
            Effect::Release { root } => {
                self.folders.remove(root);
                None
            }
            // A list exported, for the person to save: M2's next steps.
            Effect::Export { .. } => None,
            _ => Some(Outcome::Failed {
                code: "unsupported".into(),
                message: "only a folder of this device can be opened here".into(),
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jackbird_ui_engine::domain::types::TreeRowKind;
    use std::sync::mpsc::RecvTimeoutError;
    use std::time::{Duration, Instant};

    /// The library, and a channel told whenever it gave something.
    fn started() -> (Library, Receiver<()>) {
        let (woken, wakes) = channel();
        let woken = std::sync::Mutex::new(woken);
        let library = Library::start(move || {
            let _ = woken.lock().map(|woken| woken.send(()));
        });
        (library, wakes)
    }

    /// Takes what the engine gives until `done` says so, or a minute.
    fn until(library: &mut Library, wakes: &Receiver<()>, done: impl Fn(&Model) -> bool) {
        let end = Instant::now() + Duration::from_secs(60);
        while !done(&library.model) {
            match wakes.recv_timeout(end.saturating_duration_since(Instant::now())) {
                Ok(()) | Err(RecvTimeoutError::Disconnected) => {
                    library.take();
                }
                Err(RecvTimeoutError::Timeout) => panic!("the engine did not get there in a minute"),
            }
        }
    }

    /// A copy of `fixtures/tags`, for a test that writes its `.meta/`.
    fn fixtures(name: &str) -> PathBuf {
        let from = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/tags");
        let to = std::env::temp_dir().join(format!("jackbird-makepad-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&to);
        std::fs::create_dir_all(&to).unwrap();
        for entry in std::fs::read_dir(&from).unwrap() {
            let entry = entry.unwrap();
            if entry.file_type().unwrap().is_file() {
                std::fs::copy(entry.path(), to.join(entry.file_name())).unwrap();
            }
        }
        to
    }

    #[test]
    fn a_folder_is_read_by_the_engine_and_kept_for_the_next_start() {
        let folder = fixtures("read");
        let session = folder.join("data/session.json");
        let (mut library, wakes) = started();
        assert_eq!(library.restore(session.clone(), |_| Err("none".into())), 0);
        let path = folder.to_string_lossy().into_owned();
        let id = library.open(&path, Root::open(&folder).unwrap(), None, true);
        until(&mut library, &wakes, Model::read_whole);
        let model = &library.model;
        assert_eq!(model.active().map(|root| root.id.as_str()), Some(id.as_str()));
        assert_eq!(model.tracks[&id].len(), 40, "the fixtures' songs");
        assert!(!model.rows.is_empty(), "the tree's rows");
        assert!(model.scope.is_some(), "Details' scope");

        // Kept as the engine says, and opened again by the next start, under the same id.
        until(&mut library, &wakes, |_| session.is_file());
        let (mut again, wakes) = started();
        let opened = again.restore(session.clone(), |path| {
            Root::open(path).map_err(|error| error.to_string())
        });
        assert_eq!(opened, 1);
        until(&mut again, &wakes, Model::read_whole);
        assert_eq!(again.model.active().map(|root| root.id.as_str()), Some(id.as_str()));
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_folder_opens_and_the_search_finds() {
        let folder = fixtures("search");
        let (mut library, wakes) = started();
        let path = folder.to_string_lossy().into_owned();
        library.open(&path, Root::open(&folder).unwrap(), None, true);
        until(&mut library, &wakes, Model::read_whole);
        // A group opened: its albums show (the songs are Details' in this view).
        let rows = library.model.rows_sent;
        let closed = library
            .model
            .rows
            .iter()
            .find(|row| row.kind == Some(TreeRowKind::Album) && row.expanded != Some(true))
            .map(|row| row.album.clone())
            .expect("a closed group");
        library.send(Intent::ToggleFolder { folder: closed });
        until(&mut library, &wakes, |model| model.rows_sent > rows);
        assert!(library.model.rows.iter().any(|row| row.depth == 1), "its albums");
        // The songs are Details' (the tree holds none, as the preferences start): each album's songs are tracks here.
        let albums = &library.model.albums;
        assert!(!albums.is_empty(), "Details' albums");
        let songs: Vec<&str> = albums
            .iter()
            .flat_map(|album| album.discs.iter().flat_map(|disc| disc.track_ids.iter()))
            .map(String::as_str)
            .collect();
        assert!(!songs.is_empty() && songs.iter().all(|id| library.model.track(id).is_some()));
        library.send(Intent::Search { query: "Before".into() });
        until(&mut library, &wakes, |model| {
            model.found.as_ref().is_some_and(|found| found.query == "Before")
        });
        assert!(library.model.found.as_ref().is_some_and(|found| found.total > 0));
        std::fs::remove_dir_all(folder).unwrap();
    }
}
