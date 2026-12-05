//! jackbird's interface as logic and state, drawing nothing (RECORD/2026-12-03.
//! jackbird-rust-ui-engine.WIP.md). The same engine runs natively in the desktop app, Tauri's
//! phones and the Flutter app (`crates/ui-engine-host`), and as WebAssembly in the browser's page
//! (`crates/ui-engine-wasm`).
//!
//! It does no I/O, as the tag crates do none: an [`Input`] comes in (something the person did, or
//! an effect finished), and the [`Output`] says which effects a host must run (choose a folder,
//! list it, read tags…) and which view models changed. Every interface draws those view models and
//! reports what the person does; none keeps state of its own. A test is a list of inputs, and the
//! requests and patches expected.
//!
//! P0's slice: open folders as tabs, read their tags in batches, the tree of Files (opened and
//! closed, a window of it on screen), and a track picked and its details.

pub mod domain;
pub mod library;
mod tag_first;
pub mod text;
pub mod tree;
pub mod wire;

use std::collections::{BTreeMap, BTreeSet, HashMap};
use text::Collator;
use tree::Entry;
pub use wire::*;

/// How many files one `ReadTags` asks for.
pub const BATCH: usize = 64;
/// How many `ReadTags` may run at once, per folder.
pub const READING: usize = 4;
/// The rows shown before the interface says how many fit.
const FIRST_WINDOW: u32 = 60;

/// A file of an open folder.
#[derive(Clone, Debug)]
struct Track {
    size: u64,
    metadata: Option<Metadata>,
    audio: Option<Audio>,
}

/// An open folder.
struct Root {
    id: String,
    handle: String,
    label: String,
    tracks: BTreeMap<String, Track>,
    /// Files whose tags are still to be asked for.
    unasked: Vec<String>,
    /// `ReadTags` under way.
    reading: usize,
    /// Files whose tags could not be read.
    unread: u32,
    walked: bool,
    expanded: BTreeSet<String>,
    picked: Option<String>,
    /// The tree's order, made again when its files or its open folders change.
    order: Option<Vec<Entry>>,
}

impl Root {
    fn loaded(&self) -> u32 {
        self.tracks.values().filter(|track| track.metadata.is_some()).count() as u32
    }

    fn loading(&self) -> bool {
        !self.walked || self.reading > 0 || !self.unasked.is_empty()
    }

    fn order(&mut self, collator: &dyn Collator) -> &[Entry] {
        let tracks = &self.tracks;
        let expanded = &self.expanded;
        self.order
            .get_or_insert_with(|| tree::order(tracks.keys().map(String::as_str), expanded, collator))
    }
}

/// What an effect under way was for.
enum Waiting {
    Pick,
    Walk(String),
    Tags(String),
    Release,
}

/// The view models as they were last sent.
#[derive(Default)]
struct Sent {
    tabs: Option<Vec<Tab>>,
    rows: Option<RowsView>,
    details: Option<Option<Details>>,
    notice: Option<Option<Text>>,
}

/// The engine: the state, and what it asked for.
pub struct Engine {
    roots: Vec<Root>,
    active: Option<usize>,
    next_request: u64,
    next_root: u32,
    waiting: HashMap<u64, Waiting>,
    window: (u32, u32),
    notice: Option<Text>,
    sent: Sent,
    collator: Box<dyn Collator>,
}

#[cfg(feature = "icu")]
impl Default for Engine {
    fn default() -> Self {
        Self::new()
    }
}

impl Engine {
    /// An engine with nothing open, sorting text with ICU4X's collation (the native hosts).
    #[cfg(feature = "icu")]
    pub fn new() -> Self {
        Self::with_collator(Box::new(text::Icu::new()))
    }

    /// An engine with nothing open, sorting text with this collator (the browser's: its page's).
    pub fn with_collator(collator: Box<dyn Collator>) -> Self {
        Engine {
            roots: Vec::new(),
            active: None,
            next_request: 1,
            next_root: 1,
            waiting: HashMap::new(),
            window: (0, FIRST_WINDOW),
            notice: None,
            sent: Sent::default(),
            collator,
        }
    }

    /// Every view model as it is, for an interface that starts (or starts again).
    pub fn snapshot(&mut self) -> Vec<Patch> {
        self.sent = Sent::default();
        self.patches()
    }

    /// Takes one input: the effects to run, and the view models it changed.
    pub fn input(&mut self, input: Input) -> Output {
        let mut requests = Vec::new();
        match input {
            Input::Intent(intent) => self.intent(intent, &mut requests),
            Input::Done(done) => self.done(done, &mut requests),
        }
        Output {
            requests,
            patches: self.patches(),
        }
    }

    fn request(&mut self, effect: Effect, waiting: Option<Waiting>, requests: &mut Vec<Request>) {
        let id = self.next_request;
        self.next_request += 1;
        if let Some(waiting) = waiting {
            self.waiting.insert(id, waiting);
        }
        requests.push(Request { id, effect });
    }

    fn root_index(&self, id: &str) -> Option<usize> {
        self.roots.iter().position(|root| root.id == id)
    }

    fn intent(&mut self, intent: Intent, requests: &mut Vec<Request>) {
        match intent {
            Intent::OpenFolder => {
                self.notice = None;
                self.request(Effect::PickFolder, Some(Waiting::Pick), requests);
            }
            Intent::SelectRoot { root } => {
                if let Some(index) = self.root_index(&root) {
                    self.active = Some(index);
                    self.window.0 = 0;
                }
            }
            Intent::CloseRoot { root } => {
                if let Some(index) = self.root_index(&root) {
                    let closed = self.roots.remove(index);
                    self.active = match self.active {
                        _ if self.roots.is_empty() => None,
                        Some(active) if active > index => Some(active - 1),
                        Some(active) if active == index => Some(index.min(self.roots.len() - 1)),
                        other => other,
                    };
                    self.request(
                        Effect::Release { handle: closed.handle },
                        Some(Waiting::Release),
                        requests,
                    );
                }
            }
            Intent::ToggleFolder { path } => {
                if let Some(root) = self.active.map(|index| &mut self.roots[index]) {
                    if !root.expanded.remove(&path) {
                        root.expanded.insert(path);
                    }
                    root.order = None;
                }
            }
            Intent::ShowRows { start, count } => self.window = (start, count),
            Intent::PickTrack { track } => {
                if let Some(root) = self.active.map(|index| &mut self.roots[index])
                    && root.tracks.contains_key(&track)
                {
                    root.picked = Some(track);
                }
            }
        }
    }

    fn done(&mut self, done: Done, requests: &mut Vec<Request>) {
        let Some(waiting) = self.waiting.remove(&done.id) else {
            return;
        };
        match (waiting, done.outcome) {
            (Waiting::Pick, Outcome::Picked { handle, name }) => {
                let id = format!("r{}", self.next_root);
                self.next_root += 1;
                self.roots.push(Root {
                    id: id.clone(),
                    handle: handle.clone(),
                    label: name,
                    tracks: BTreeMap::new(),
                    unasked: Vec::new(),
                    reading: 0,
                    unread: 0,
                    walked: false,
                    expanded: BTreeSet::new(),
                    picked: None,
                    order: None,
                });
                self.active = Some(self.roots.len() - 1);
                self.window.0 = 0;
                self.request(Effect::Walk { handle }, Some(Waiting::Walk(id)), requests);
            }
            (Waiting::Walk(id), Outcome::Walked { files }) => {
                let Some(index) = self.root_index(&id) else { return };
                let root = &mut self.roots[index];
                for file in files.into_iter().filter(|file| tree::is_audio(&file.path)) {
                    root.tracks.insert(
                        file.path,
                        Track {
                            size: file.size,
                            metadata: None,
                            audio: None,
                        },
                    );
                }
                // Read in the order the tree shows them with every folder open, so what is on
                // screen fills first; kept reversed, taken from its end.
                let folders: BTreeSet<String> = root
                    .tracks
                    .keys()
                    .flat_map(|path| {
                        path.match_indices('/')
                            .map(|(at, _)| path[..at].to_string())
                            .collect::<Vec<_>>()
                    })
                    .collect();
                root.unasked = tree::order(root.tracks.keys().map(String::as_str), &folders, &*self.collator)
                    .into_iter()
                    .filter_map(|entry| match entry {
                        Entry::Track { path, .. } => Some(path),
                        Entry::Folder { .. } => None,
                    })
                    .rev()
                    .collect();
                root.walked = true;
                root.order = None;
                self.ask_tags(index, requests);
            }
            (Waiting::Tags(id), Outcome::Tags { tracks, unread }) => {
                let Some(index) = self.root_index(&id) else { return };
                let root = &mut self.roots[index];
                root.reading -= 1;
                for read in tracks {
                    if let Some(track) = root.tracks.get_mut(&read.path) {
                        track.metadata = Some(read.metadata);
                        track.audio = read.audio;
                    }
                }
                for file in &unread {
                    if let Some(track) = root.tracks.get_mut(&file.path) {
                        track.metadata = Some(Metadata::default());
                    }
                }
                if !unread.is_empty() {
                    root.unread += unread.len() as u32;
                    self.notice = Some(Text::counted("message.readFailed", root.unread).with("name", &root.label));
                }
                self.ask_tags(index, requests);
            }
            (Waiting::Tags(id), Outcome::Failed { message, .. }) => {
                if let Some(index) = self.root_index(&id) {
                    let root = &mut self.roots[index];
                    root.reading -= 1;
                    let text = Text::new("message.tagsFailed").with("name", &root.label);
                    self.notice = Some(text.with("reason", message));
                    self.ask_tags(index, requests);
                }
            }
            // The app's own words for it, which give no reason.
            (Waiting::Walk(id), Outcome::Failed { .. }) => {
                if let Some(index) = self.root_index(&id) {
                    self.roots[index].walked = true;
                }
                self.notice = Some(Text::new("message.scanFailed"));
            }
            (Waiting::Pick, Outcome::Failed { message, .. }) => {
                self.notice = Some(Text::new("message.openFailed").with("reason", message));
            }
            // A dialog closed, a folder released, an outcome for another effect: nothing changes.
            _ => {}
        }
    }

    /// Asks for the next batches of a folder's tags, up to [`READING`] at once.
    fn ask_tags(&mut self, index: usize, requests: &mut Vec<Request>) {
        loop {
            let root = &mut self.roots[index];
            if root.reading >= READING || root.unasked.is_empty() {
                return;
            }
            let take = root.unasked.len().min(BATCH);
            let start = root.unasked.len() - take;
            let mut paths = root.unasked.split_off(start);
            paths.reverse();
            root.reading += 1;
            let (handle, id) = (root.handle.clone(), root.id.clone());
            self.request(Effect::ReadTags { handle, paths }, Some(Waiting::Tags(id)), requests);
        }
    }

    fn tabs(&self) -> Vec<Tab> {
        self.roots
            .iter()
            .enumerate()
            .map(|(index, root)| Tab {
                id: root.id.clone(),
                label: root.label.clone(),
                active: self.active == Some(index),
                loading: root.loading(),
                loaded: root.loaded(),
                total: root.tracks.len() as u32,
            })
            .collect()
    }

    fn rows(&mut self) -> RowsView {
        let (start, count) = self.window;
        let Some(index) = self.active else {
            return RowsView::default();
        };
        let root = &mut self.roots[index];
        let picked = root.picked.clone();
        let total = root.order(&*self.collator).len() as u32;
        let start = start.min(total);
        let end = start.saturating_add(count).min(total);
        let order = root.order.as_deref().unwrap_or_default();
        let rows = order[start as usize..end as usize]
            .iter()
            .map(|entry| match entry {
                Entry::Folder { path, depth, expanded } => Row {
                    key: format!("folder:{path}"),
                    kind: RowKind::Folder,
                    depth: *depth,
                    label: tree::name_of(path).to_string(),
                    folder: Some(path.clone()),
                    expanded: *expanded,
                    track: None,
                    track_number: String::new(),
                    artist: String::new(),
                    format: String::new(),
                    pending: false,
                    picked: false,
                },
                Entry::Track { path, depth } => {
                    let track = &root.tracks[path];
                    let metadata = track.metadata.as_ref();
                    Row {
                        key: format!("track:{path}"),
                        kind: RowKind::Track,
                        depth: *depth,
                        label: tree::name_of(path).to_string(),
                        folder: None,
                        expanded: false,
                        track: Some(path.clone()),
                        track_number: metadata.map(|tags| tags.track_number.clone()).unwrap_or_default(),
                        artist: metadata.map(|tags| tags.artist.clone()).unwrap_or_default(),
                        format: tree::codec(path, track.audio.as_ref()),
                        pending: metadata.is_none(),
                        picked: picked.as_deref() == Some(path.as_str()),
                    }
                }
            })
            .collect();
        RowsView {
            count: total,
            start,
            rows,
        }
    }

    fn details(&self) -> Option<Details> {
        let root = &self.roots[self.active?];
        let path = root.picked.as_ref()?;
        let track = root.tracks.get(path)?;
        Some(Details {
            track: path.clone(),
            path: path.clone(),
            format: tree::codec(path, track.audio.as_ref()),
            size: track.size,
            metadata: track.metadata.clone(),
            audio: track.audio,
        })
    }

    /// The view models that differ from what was last sent.
    fn patches(&mut self) -> Vec<Patch> {
        let mut patches = Vec::new();
        let tabs = self.tabs();
        if self.sent.tabs.as_ref() != Some(&tabs) {
            self.sent.tabs = Some(tabs.clone());
            patches.push(Patch::Tabs(tabs));
        }
        let rows = self.rows();
        if self.sent.rows.as_ref() != Some(&rows) {
            self.sent.rows = Some(rows.clone());
            patches.push(Patch::Rows(rows));
        }
        let details = self.details();
        if self.sent.details.as_ref() != Some(&details) {
            self.sent.details = Some(details.clone());
            patches.push(Patch::Details(details));
        }
        if self.sent.notice.as_ref() != Some(&self.notice) {
            self.sent.notice = Some(self.notice.clone());
            patches.push(Patch::Notice(self.notice.clone()));
        }
        patches
    }
}

#[cfg(all(test, feature = "icu"))]
mod tests;
