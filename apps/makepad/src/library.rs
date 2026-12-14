//! The library's engine in the app (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, M2 steps 1 to 3): the
//! desktop app's and the Flutter app's own host (`LibraryHost`), a folder's effects run over `jackbird-core` (a
//! phone's through its document provider), what it gives kept here as the engine types it (no mirror, no bridge),
//! and the player that follows its queue (`jackbird-playing`).
//!
//! What the person does goes to the engine on a thread of its own, so the interface's thread never waits for a
//! layout. What the engine gives (its answers, and its native effects' outputs from its workers) is put in the order
//! the engine numbered it (`seq`) on another thread, which also has the player follow the queue and answers the
//! effects handed to the interface, as the Flutter app's bridge does. So the music goes on whether the interface draws
//! or not (the screen off, or the app swiped away). The patches then reach the interface's thread, and `wake` says
//! there are some: [`Library::take`] puts them in the model.

use jackbird_core::Root;
use jackbird_playing::{File, Files, Playing, Tell};
use jackbird_ui_engine::domain::cover::{data_url_to_cover, ref_name};
use jackbird_ui_engine::domain::levels::Levels;
use jackbird_ui_engine::domain::scope::Crumb;
use jackbird_ui_engine::domain::types::{Track, TrackMetadata, TreeRow};
use jackbird_ui_engine::library::{
    AlbumView, Caps, DialogView, Done, Effect, Input, Intent, KeptRoot, Notice, Outcome, Patch, Preferences, QueueView,
    RootView, ScopeView, SearchView,
};
use jackbird_ui_engine_host::keeping::Keeping;
use jackbird_ui_engine_host::library::{LibraryHost, Sent};
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::thread;

/// Where a phone's folder keeps its songs' covers, by name.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
const COVERS: &str = ".meta/covers";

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
    /// The queue.
    pub queue: Option<QueueView>,
    /// The person's preferences, once the engine sent them.
    pub preferences: Option<Preferences>,
    /// The edit dialog, as the engine holds it.
    pub dialog: DialogView,
    /// Its form, as the engine last changed it (what is typed is the interface's, and not sent back).
    pub form: TrackMetadata,
    /// How many times the form was sent: the fields are filled again when it is.
    pub forms_sent: u64,
    /// The jobs that ended since the interface last looked (`job`, `ok`), in order.
    pub jobs_done: Vec<(u64, bool)>,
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

    /// A track of any root, by its key in the queue (`root:track`).
    pub fn track_of(&self, key: &str) -> Option<&Track> {
        let (root, track) = key.split_once(':')?;
        self.tracks.get(root)?.get(track)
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
            Patch::Queue(queue) => self.queue = Some(*queue),
            Patch::Preferences(preferences) => self.preferences = Some(*preferences),
            Patch::Dialog(dialog) => self.dialog = dialog,
            Patch::DialogForm(form) => {
                self.form = *form;
                self.forms_sent += 1;
            }
            Patch::JobDone { job, ok, .. } => self.jobs_done.push((job, ok)),
            // The other dialogs, the account and the rest: M2's next steps.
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

fn held<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// What the thread that puts the engine's outputs in order shares with the interface's.
#[derive(Default)]
struct Shared {
    /// The session's file, once restored.
    keeping: Mutex<Option<Keeping>>,
    /// Each open root's folder: its path, or a phone's `content://` address (as the session keeps it), and the
    /// folder itself (where the player finds a song, and a cover).
    folders: Mutex<HashMap<String, (String, Root)>>,
    /// Where the preferences and the music playing are kept (beside the session), once restored.
    kept: Mutex<Option<(PathBuf, PathBuf)>>,
    /// The player, once the app gave it its sound.
    playing: OnceLock<Arc<Playing>>,
}

impl Shared {
    /// What the player does of a patch, in the engine's order; what the engine is to be told goes in `told`.
    fn follow(&self, patch: &Patch, told: &mut Vec<Intent>) {
        match patch {
            Patch::Queue(view) => {
                if let Some(playing) = self.playing.get() {
                    told.extend(playing.follow((**view).clone()));
                }
            }
            Patch::Player { act } => {
                if let Some(playing) = self.playing.get() {
                    told.extend(playing.act(*act));
                }
            }
            Patch::Preferences(preferences) => {
                if let Some(playing) = self.playing.get() {
                    playing.bit_perfect(preferences.bit_perfect);
                }
                // Kept for the next start, as the engine sends them.
                if let Some((file, _)) = held(&self.kept).as_ref()
                    && let Ok(text) = serde_json::to_string(preferences)
                {
                    let _ = std::fs::write(file, text);
                }
            }
            Patch::KeepPlayback { saved } => {
                if let Some((_, file)) = held(&self.kept).as_ref() {
                    let _ = if saved.is_empty() {
                        std::fs::remove_file(file)
                    } else {
                        std::fs::write(file, saved)
                    };
                }
            }
            _ => {}
        }
    }

    /// An effect the host hands to an interface, answered; none when no outcome is waited for.
    fn answer(&self, effect: &Effect) -> Option<Outcome> {
        match effect {
            Effect::Keep { session } => {
                if let Some(keeping) = held(&self.keeping).as_ref() {
                    let folders = held(&self.folders);
                    // Not kept this time: the last one stays, and the next change tries again.
                    let _ = keeping.keep(session, |id| folders.get(id).map(|(folder, _)| folder.clone()));
                }
                None
            }
            Effect::Release { root } => {
                held(&self.folders).remove(root);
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

/// The library's engine, running, and what it gave.
pub struct Library {
    host: LibraryHost,
    inputs: Sender<Input>,
    /// The engine's patches, in its order.
    patches: Receiver<Vec<Patch>>,
    /// The engine's view models.
    pub model: Model,
    shared: Arc<Shared>,
}

impl Library {
    /// Starts the engine; `wake` is told, on any thread, whenever it gave something for [`Library::take`].
    pub fn start(wake: impl Fn() + Send + Sync + 'static) -> Library {
        let (sink, outputs) = channel::<Sent>();
        let published = sink.clone();
        let host = LibraryHost::start(move |sent| {
            let _ = published.send(sent);
        });
        let (inputs, queue) = channel::<Input>();
        let engine = host.clone();
        thread::Builder::new()
            .name("jackbird-engine".into())
            .spawn(move || {
                for input in queue {
                    let _ = sink.send(engine.input(input));
                }
            })
            .expect("a thread for the engine");
        let shared = Arc::new(Shared::default());
        let (ordered, patches) = channel::<Vec<Patch>>();
        let (answers, ordering) = (inputs.clone(), Arc::clone(&shared));
        thread::Builder::new()
            .name("jackbird-order".into())
            .spawn(move || {
                let mut next = 1;
                let mut waiting = BTreeMap::new();
                for sent in outputs {
                    waiting.insert(sent.seq, sent);
                    while let Some(sent) = waiting.remove(&next) {
                        next += 1;
                        // The player follows the queue in the engine's order, before the interface draws it.
                        let mut told = Vec::new();
                        for patch in &sent.patches {
                            ordering.follow(patch, &mut told);
                        }
                        for request in &sent.requests {
                            if let Some(outcome) = ordering.answer(&request.effect) {
                                let _ = answers.send(Input::Done(Done {
                                    id: request.id,
                                    outcome,
                                }));
                            }
                        }
                        if !sent.patches.is_empty() {
                            let _ = ordered.send(sent.patches);
                            wake();
                        }
                        for intent in told {
                            let _ = answers.send(Input::Intent(intent));
                        }
                    }
                }
            })
            .expect("a thread for the engine's order");
        Library {
            host,
            inputs,
            patches,
            model: Model::default(),
            shared,
        }
    }

    /// Something the person did, sent to the engine.
    pub fn send(&self, intent: Intent) {
        let _ = self.inputs.send(Input::Intent(intent));
    }

    /// The player, following the queue from now on: the one `start` makes, given where the queue's songs are and
    /// what to tell the engine.
    pub fn play_with(&self, start: impl FnOnce(Files, Tell) -> Arc<Playing>) {
        let shared = Arc::downgrade(&self.shared);
        let files: Files = Box::new(move |root, track| {
            let Some(shared) = shared.upgrade() else {
                return File::Missing;
            };
            let folders = held(&shared.folders);
            match folders.get(root).map(|(_, folder)| folder.media(track)) {
                Some(Ok(at)) => File::Here(PathBuf::from(at)),
                _ => File::Missing,
            }
        });
        let inputs = self.inputs.clone();
        let tell: Tell = Box::new(move |intent| {
            let _ = inputs.send(Input::Intent(intent));
        });
        let _ = self.shared.playing.set(start(files, tell));
    }

    /// The player, once given.
    pub fn playing(&self) -> Option<&Arc<Playing>> {
        self.shared.playing.get()
    }

    /// The player and the engine, for another thread.
    pub fn remote(&self) -> Remote {
        Remote {
            host: self.host.clone(),
            inputs: self.inputs.clone(),
            shared: Arc::clone(&self.shared),
        }
    }

    /// A folder opened as a root (`folder` names it across restarts: its path, or its address), in front or behind
    /// as a session restores: its id. Its effects run here, over `jackbird-core`.
    pub fn open(&mut self, folder: &str, root: Root, kept: Option<KeptRoot>, activate: bool) -> String {
        let id = kept.as_ref().map_or_else(made_id, |kept| kept.id.clone());
        let label = kept.as_ref().map_or_else(|| root.name(), |kept| kept.label.clone());
        self.host.native(id.clone(), root.clone());
        held(&self.shared.folders).insert(id.clone(), (folder.to_owned(), root));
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

    /// The session kept in `file` from now on, and beside it the preferences (`preferences.json`) and the music
    /// playing (`playback.json`), as the Flutter app keeps them. The preferences handed back first; then what the
    /// session holds opened again (each folder `open_folder` can still reach), the one kept in front put back there;
    /// then the music, which plays again as far as its folders opened. How many folders were opened again.
    pub fn restore(&mut self, file: PathBuf, open_folder: impl Fn(&str) -> Result<Root, String>) -> usize {
        let (preferences, playback) = (
            file.with_file_name("preferences.json"),
            file.with_file_name("playback.json"),
        );
        let saved = std::fs::read_to_string(&preferences)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok());
        let music = std::fs::read_to_string(&playback).ok();
        *held(&self.shared.kept) = Some((preferences, playback));
        if let Some(saved) = saved {
            self.send(Intent::RestorePreferences { saved });
        }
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
        *held(&self.shared.keeping) = Some(keeping);
        self.send(Intent::Restored {
            active: kept.active_root_id,
        });
        if music.is_some() {
            self.send(Intent::RestorePlayback { saved: music });
        }
        opened
    }

    /// The engine's patches since the last call, put in the model in its order: whether the interface shows
    /// something new.
    pub fn take(&mut self) -> bool {
        let mut changed = false;
        while let Ok(patches) = self.patches.try_recv() {
            for patch in patches {
                changed |= self.model.apply(patch);
            }
        }
        changed
    }
}

/// A song as the player's session shows it.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub struct Song {
    pub title: String,
    pub artist: String,
    pub album: String,
    /// Its cover's bytes.
    pub cover: Option<Vec<u8>>,
}

/// The player and the engine, reached from a thread of its own (the session's keys, the session's refresh), whether
/// the interface draws or not.
#[derive(Clone)]
pub struct Remote {
    host: LibraryHost,
    inputs: Sender<Input>,
    shared: Arc<Shared>,
}

impl Remote {
    /// The player, once given.
    pub fn playing(&self) -> Option<&Arc<Playing>> {
        self.shared.playing.get()
    }

    /// Something sent to the engine.
    pub fn send(&self, intent: Intent) {
        let _ = self.inputs.send(Input::Intent(intent));
    }

    /// What the player's keys have the engine told.
    pub fn tell(&self, intents: Vec<Intent>) {
        for intent in intents {
            self.send(intent);
        }
    }

    /// The song `key` (`root:track`) as the engine holds it: its title (its file's name without one), artist and
    /// album, and its cover (one held in the track, or one its folder keeps in `.meta/covers/`).
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    pub fn describe(&self, key: &str) -> Option<Song> {
        let (root, track) = key.split_once(':')?;
        let (name, tags) = self
            .host
            .read_tracks(root, |tracks| {
                tracks
                    .iter()
                    .find(|held| held.id == track)
                    .map(|held| (held.name.clone(), held.metadata.clone()))
            })
            .flatten()?;
        let cover = tags.cover_data_url.as_deref().and_then(|cover| {
            if cover.starts_with("data:") {
                return data_url_to_cover(cover).map(|cover| cover.data);
            }
            let name = ref_name(Some(cover))?;
            let folders = held(&self.shared.folders);
            folders.get(root)?.1.read(&format!("{COVERS}/{name}")).ok()
        });
        Some(Song {
            title: if tags.title.is_empty() { name } else { tags.title },
            artist: tags.artist,
            album: tags.album,
            cover,
        })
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

    /// A copy of `fixtures/<from>`, for a test that writes its `.meta/`.
    /// A test's folder removed. The engine's threads may still be writing its `.meta/` (a run failed once with the
    /// folder not empty), so it is tried a few times, and what is left stays in the temporary folder.
    fn remove(folder: &std::path::Path) {
        for _ in 0..10 {
            if std::fs::remove_dir_all(folder).is_ok() || !folder.exists() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }

    fn fixtures(from: &str, name: &str) -> PathBuf {
        let from = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures")
            .join(from);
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
        let folder = fixtures("tags", "read");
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
        remove(&folder);
    }

    #[test]
    fn a_folder_opens_and_the_search_finds() {
        let folder = fixtures("tags", "search");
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
        remove(&folder);
    }

    /// Waits for the player to be as `done` says, or half a minute.
    #[cfg(not(target_os = "android"))]
    fn heard(playing: &Playing, done: impl Fn(&jackbird_playing::Now) -> bool) -> jackbird_playing::Now {
        let end = Instant::now() + Duration::from_secs(30);
        loop {
            let now = playing.now();
            if done(&now) {
                return now;
            }
            assert!(Instant::now() < end, "the player did not get there: {now:?}");
            thread::sleep(Duration::from_millis(20));
        }
    }

    // A computer's player (a phone's plays through AAudio, which the emulator's check hears).
    #[cfg(not(target_os = "android"))]
    #[test]
    fn a_song_of_details_plays_and_is_kept_for_the_next_start() {
        use crate::player::{Event, answer};
        use jackbird_audio::{Capture, CaptureOutput, Output, Settings};
        use jackbird_ui_engine::library::How;
        let folder = fixtures("audio", "play");
        let session = folder.join("data/session.json");
        let playback = folder.join("data/playback.json");
        let (mut library, wakes) = started();
        // What a computer with no sound plays: a capture, at the songs' own pace.
        let capture = Arc::new(Mutex::new(Capture::default()));
        library.play_with(|files, tell| {
            let outputs: jackbird_audio::Outputs = Box::new(move |_: &Settings| {
                Box::new(CaptureOutput::new(Arc::clone(&capture), None, 1)) as Box<dyn Output>
            });
            Playing::start(outputs, files, tell)
        });
        library.restore(session.clone(), |_| Err("none".into()));
        let path = folder.to_string_lossy().into_owned();
        let id = library.open(&path, Root::open(&folder).unwrap(), None, true);
        until(&mut library, &wakes, |model| {
            model.read_whole() && !model.albums.is_empty()
        });
        // The fixtures' longest song, which a pause finds still playing.
        let long = "silence-20s.flac";
        let held = library.model.albums.iter().flat_map(|album| &album.discs);
        assert!(
            held.flat_map(|disc| &disc.track_ids).any(|id| id == long),
            "Details holds {long}"
        );
        let key = format!("{id}:{long}");

        // Played from Details: the queue holds it, and the player plays it.
        library.send(Intent::Play {
            row: None,
            track: Some(long.into()),
            how: How::Play,
        });
        let playing = Arc::clone(library.playing().expect("the player"));
        let now = heard(&playing, |now| now.playing && now.position > 0.0);
        assert_eq!(now.key.as_deref(), Some(key.as_str()));
        until(&mut library, &wakes, |model| {
            model.queue.as_ref().is_some_and(|queue| queue.queue.is_some())
        });

        // Paused as the session's key pauses it, from another thread: the player stops where it was, and the music
        // playing is kept for the next start.
        let remote = library.remote();
        thread::spawn(move || answer(&remote, &Event::Pause)).join().unwrap();
        heard(&playing, |now| !now.playing);
        let kept = |_: &Model| -> Option<(String, bool)> {
            let kept: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&playback).ok()?).ok()?;
            let index = kept["index"].as_u64()? as usize;
            let track = kept["queue"]["items"][index]["trackId"].as_str()?.to_owned();
            Some((track, kept["playing"].as_bool()?))
        };
        until(&mut library, &wakes, |model| {
            kept(model).is_some_and(|(_, playing)| !playing)
        });
        assert_eq!(kept(&library.model), Some((long.to_owned(), false)));
        remove(&folder);
    }

    #[test]
    fn a_song_edited_in_its_dialog_is_written_to_its_file() {
        // A song with no tags, alone in its folder: written beside and put in its place (no room for tags in it).
        let folder = std::env::temp_dir().join(format!("jackbird-makepad-edit-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/audio");
        std::fs::copy(fixtures.join("silence-20s.flac"), folder.join("silence.flac")).unwrap();
        let (mut library, wakes) = started();
        let id = library.open(&folder.to_string_lossy(), Root::open(&folder).unwrap(), None, true);
        until(&mut library, &wakes, Model::read_whole);
        let track = library.model.tracks[&id].values().next().unwrap().id.clone();

        library.send(Intent::OpenDialog {
            tab: jackbird_ui_engine::library::DialogTab::Edit,
            track: Some(track.clone()),
        });
        until(&mut library, &wakes, |model| model.dialog.open && model.forms_sent > 0);
        assert_eq!(library.model.dialog.targets, Some(vec![track.clone()]));
        assert_eq!(library.model.form.title, "", "the song has no title");
        library.send(Intent::EditField {
            field: "title".into(),
            value: "Silencio editado".into(),
        });
        library.send(Intent::EditField {
            field: "year".into(),
            value: "2026".into(),
        });
        library.send(Intent::SaveDialog { job: 7 });
        until(&mut library, &wakes, |model| !model.jobs_done.is_empty());
        assert_eq!(library.model.jobs_done, vec![(7, true)], "{:?}", library.model.notice);
        until(&mut library, &wakes, |model| !model.dialog.open);
        let tags = &library.model.track(&track).unwrap().metadata;
        assert_eq!((tags.title.as_str(), tags.year.as_str()), ("Silencio editado", "2026"));

        // The file has them, read again from the disk.
        let read = jackbird_core::read_tags(&Root::open(&folder).unwrap(), "silence.flac").unwrap();
        assert_eq!(read.tags.0.title, "Silencio editado");
        assert_eq!(read.tags.0.year, "2026");
        remove(&folder);
    }
}
