//! The library as the Flutter app reaches it (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md,
//! P2 step 8): the desktop app's own engine (`jackbird_ui_engine_host::library::LibraryHost`), a
//! folder read, summed and its `.meta/` written natively, and its view models sent to Dart typed
//! (`library_wire.rs`). Flutter draws them (F1) and sends what the person does.
//!
//! Two types are the bridge's own, made from the engine's by an exhaustive conversion (a variant
//! the engine gains or changes fails to compile here):
//! - `LibraryPatch`: the engine's patches without the records `.meta/` holds (the host writes it;
//!   an interface draws the tracks).
//! - `LibraryIntent`: what an interface sends. Opening a folder is `open_library_folder`; what the
//!   modules P3–P5 move (`record`, `saving`, the session's `restored`) is not offered yet.
//!
//! The effects the host hands to an interface are answered here: the session kept in a file
//! (`restore_library` names it and reopens what it holds, P6 step 1), a list exported nowhere yet (F2 saves it), a server's library not listed. A folder's playlists
//! are read and written natively (P3's step 4), and so are a server's API requests (P5's step 5:
//! the account signs in; the tokens its answers bring come as `SessionToken` patches, for the app
//! to keep, and go back with `library_token`). A passkey is the browser's: refused here.

use crate::frb_generated::StreamSink;
use crate::playing::{Files, Playing, Tell};
use flutter_rust_bridge::frb;
use jackbird_api::CoverJson;
use jackbird_ui_engine::Text;
use jackbird_ui_engine::domain::metadata::field_name;
use jackbird_ui_engine::domain::rename::{ReadStatus, RenamePlan};
use jackbird_ui_engine::domain::transition::Transition;
use jackbird_ui_engine::domain::types::{LibraryView, Playlist, Track, TrackMetadata};
use jackbird_ui_engine::library::{
    AccountAct, AccountView, Caps, CopyView, DeleteWay, DialogTab, Done, DropView, Effect, Group, How, Input, Intent,
    KeptRoot, LookupView, MenuAct, MenuFacts, MenuFor, MenuItem, MineView, Moved, Notice, Outcome, Patch, PeopleView,
    PlayerAct, PlaylistDialogView, QueueView, Replace, RootView, Scope, SearchView, ServerView, Settings, ShelfPatch,
    Writing,
};
use jackbird_ui_engine_host::keeping::Keeping;
use jackbird_ui_engine_host::library::{LibraryHost, Sent};
use jackbird_ui_engine_host::scan::COVERS_DIR;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

/// What changed, for the interface. Made, sent and dropped: its variants' sizes do not matter.
#[allow(clippy::large_enum_variant)]
pub enum LibraryPatch {
    /// The roots, in their tabs' order.
    Roots {
        /// Each root.
        roots: Vec<RootView>,
    },
    /// A root's tracks: all of them again (`reset`), or those put (new or changed) and removed.
    Tracks {
        /// The root.
        root: String,
        /// Its tracks replaced by `put`.
        reset: bool,
        /// Tracks new or changed.
        put: Vec<Track>,
        /// Tracks gone, by id.
        removed: Vec<String>,
    },
    /// A root's playlists.
    Playlists {
        /// The root.
        root: String,
        /// Its playlists.
        playlists: Vec<Playlist>,
    },
    /// What the library says.
    Notice(Notice),
    /// What the search finds in the active root.
    Search(SearchView),
    /// The active root as the tree and Details show it: what changed.
    Shelf(ShelfPatch),
    /// The queue, as it changed: the app's player loads its current track.
    Queue(QueueView),
    /// What the app's player is asked to do with the track it holds.
    Player {
        /// Play, pause or resume, or again from the start.
        act: PlayerAct,
    },
    /// The music to keep across a restart, as JSON ("" for none): given back by `RestorePlayback`.
    KeepPlayback {
        /// What to keep.
        saved: String,
    },
    /// A track played (past half of it, or four minutes): counted where its root counts plays.
    Played {
        /// Its root.
        root: String,
        /// Its path.
        path: String,
    },
    /// Which file is being written (a save's).
    Writing(Writing),
    /// The selection's dialog (F2 draws it).
    Dialog {
        /// Shown.
        open: bool,
        /// The tab shown.
        tab: DialogTab,
        /// The tracks a track's menu opened it on; none: the selection.
        targets: Option<Vec<String>>,
        /// The varied fields emptied on every track.
        confirmed: Vec<String>,
        /// Whose tags a save changes, in the family library.
        scope: Scope,
        /// The BPM found for each of several tracks, by id.
        bpms: HashMap<String, String>,
        /// The fields its tracks differ in.
        varied: Vec<String>,
        /// How its Delete tab deletes them.
        way: DeleteWay,
    },
    /// The dialog's form, as the engine changed it.
    DialogForm(TrackMetadata),
    /// The dialog's Rename tab, while it shows (F2 draws it).
    Rename {
        /// What renaming each track would do.
        plans: Vec<RenamePlan>,
        /// What reading each track's name would set.
        reads: Vec<LibraryRead>,
        /// The fields the pattern reads, once each.
        fields: Vec<String>,
        /// The renaming can run.
        runnable: bool,
        /// How many files it renames.
        count: u32,
        /// How many tracks reading their names changes.
        read_count: u32,
        /// Examples from the first track.
        example: Option<Text>,
    },
    /// Files of a root renamed (the queue and the playlists follow: P4 and step 4).
    Renamed {
        /// The root.
        root: String,
        /// Each file's path before and after.
        moved: Vec<Moved>,
    },
    /// Tracks of a root deleted, after the tracks patch without them (no queue follows yet: P4).
    Removed {
        /// The root.
        root: String,
        /// Their ids.
        tracks: Vec<String>,
    },
    /// The playlist dialog (F2 draws it).
    PlaylistDialog(PlaylistDialogView),
    /// The drop's placeholder and dialog (F2 draws them; nothing is dropped here yet).
    Drop(DropView),
    /// "Copy to…" (F2 draws it).
    Copy(CopyView),
    /// The album lookup (F2 draws it; its requests are not made here yet).
    Lookup(LookupView),
    /// A root's artists' pictures, as they changed (by artist's name; no picture is drawn here yet).
    Artists {
        /// The root.
        root: String,
        /// Its pictures, by artist.
        artists: Option<HashMap<String, String>>,
    },
    /// A short word that comes and goes by itself: tracks queued.
    Toast(Text),
    /// The items of the menu open.
    Menu {
        /// Its items, in order.
        items: Vec<MenuItem>,
    },
    /// What a menu's item asks of the interface (its panes, the iPod's and the picture's dialogs).
    MenuAct(MenuAct),
    /// A job ended (none is started from here yet: F2's dialogs).
    JobDone {
        /// Its number.
        job: u64,
        /// Everything done.
        ok: bool,
        /// A song someone else saved meanwhile was read again.
        stale: bool,
    },
    /// Who is using the service (none here yet: the app speaks to no server before P5's end).
    Account(AccountView),
    /// The people panel (none here yet, as the account).
    People(PeopleView),
    /// Sharing, usage and the server's update (none here yet, as the account).
    Server(ServerView),
    /// One's own in the family library (none here yet, as the account).
    Mine(MineView),
    /// Someone signed in, or signing in was given up.
    SignedIn {
        /// Signed in.
        done: bool,
    },
    /// The app starts again (signed out, or the session ended).
    Reload,
    /// A server's answer brought a session's token (or ended it): the app keeps it, and gives it
    /// back with `library_token` when it starts again.
    SessionToken {
        /// The server's address.
        server: String,
        /// The token; none, forgotten.
        token: Option<String>,
    },
}

/// What reading a track's name would set (the engine's `ReadPlan`, its tags by field name).
pub struct LibraryRead {
    /// The track.
    pub track_id: String,
    /// The part of the path the pattern was matched against.
    pub from: String,
    /// The tags read, by field (`title`, `trackNumber`…).
    pub tags: HashMap<String, String>,
    /// What it would do.
    pub status: ReadStatus,
}

impl From<Patch> for LibraryPatch {
    fn from(patch: Patch) -> Self {
        match patch {
            Patch::Roots { roots } => LibraryPatch::Roots { roots },
            Patch::Tracks {
                root,
                reset,
                put,
                removed,
                meta: _,
                records: _,
            } => LibraryPatch::Tracks {
                root,
                reset,
                put,
                removed,
            },
            Patch::Playlists { root, playlists } => LibraryPatch::Playlists { root, playlists },
            Patch::Notice(notice) => LibraryPatch::Notice(notice),
            Patch::Search(found) => LibraryPatch::Search(found),
            Patch::Shelf(shelf) => LibraryPatch::Shelf(*shelf),
            Patch::Queue(view) => LibraryPatch::Queue(*view),
            Patch::Player { act } => LibraryPatch::Player { act },
            Patch::Played { root, path } => LibraryPatch::Played { root, path },
            Patch::KeepPlayback { saved } => LibraryPatch::KeepPlayback { saved },
            Patch::Writing(writing) => LibraryPatch::Writing(writing),
            Patch::Dialog(view) => LibraryPatch::Dialog {
                open: view.open,
                tab: view.tab,
                targets: view.targets,
                confirmed: view.confirmed,
                scope: view.scope,
                bpms: view.bpms.into_iter().collect(),
                varied: view.varied,
                way: view.way,
            },
            Patch::DialogForm(form) => LibraryPatch::DialogForm(*form),
            Patch::Rename(view) => LibraryPatch::Rename {
                plans: view.plans,
                reads: view
                    .reads
                    .into_iter()
                    .map(|read| LibraryRead {
                        track_id: read.track_id,
                        from: read.from,
                        tags: read
                            .tags
                            .into_iter()
                            .map(|(field, value)| (field_name(field), value))
                            .collect(),
                        status: read.status,
                    })
                    .collect(),
                fields: view.fields,
                runnable: view.runnable,
                count: view.count,
                read_count: view.read_count,
                example: view.example,
            },
            Patch::Renamed { root, moved } => LibraryPatch::Renamed { root, moved },
            Patch::Removed { root, tracks } => LibraryPatch::Removed { root, tracks },
            Patch::PlaylistDialog(view) => LibraryPatch::PlaylistDialog(*view),
            Patch::Drop(view) => LibraryPatch::Drop(*view),
            Patch::Copy(view) => LibraryPatch::Copy(view),
            Patch::Lookup(view) => LibraryPatch::Lookup(*view),
            Patch::Artists { root, artists } => LibraryPatch::Artists {
                root,
                artists: artists.map(|artists| artists.into_iter().collect()),
            },
            Patch::Toast(text) => LibraryPatch::Toast(text),
            Patch::Menu { items } => LibraryPatch::Menu { items },
            Patch::MenuAct(act) => LibraryPatch::MenuAct(act),
            Patch::JobDone { job, ok, stale } => LibraryPatch::JobDone { job, ok, stale },
            Patch::Account(view) => LibraryPatch::Account(*view),
            Patch::People(view) => LibraryPatch::People(*view),
            Patch::Server(view) => LibraryPatch::Server(*view),
            Patch::Mine(view) => LibraryPatch::Mine(*view),
            Patch::SignedIn { done } => LibraryPatch::SignedIn { done },
            Patch::Reload => LibraryPatch::Reload,
        }
    }
}

/// What the person did, as an interface reports it (the engine's `Intent`, but for what P3–P5 move).
pub enum LibraryIntent {
    /// A tab chosen.
    SelectRoot {
        /// The root.
        root: String,
    },
    /// A root read again.
    RefreshRoot {
        /// The root.
        root: String,
    },
    /// A root's every file read again.
    RescanRoot {
        /// The root.
        root: String,
    },
    /// A tab closed.
    CloseRoot {
        /// The root.
        root: String,
    },
    /// A root's `.meta/` written now.
    FlushMeta {
        /// The root.
        root: String,
    },
    /// A track shown in the tree (and in Details, with `details`).
    ShowTrack {
        /// The root.
        root: String,
        /// The track.
        track: String,
        /// Its group shown in Details.
        details: bool,
    },
    /// The interface's words and preferences.
    Settings(Settings),
    /// A track picked (`range`: from the anchor).
    Pick {
        /// The track.
        track: String,
        /// A range.
        range: bool,
    },
    /// Tracks picked or not, together.
    PickMany {
        /// The tracks.
        tracks: Vec<String>,
        /// Picked.
        on: bool,
    },
    /// Nothing picked.
    ClearSelection,
    /// The current row.
    CurrentRow {
        /// Its key; none.
        row: Option<String>,
    },
    /// A folder opened or closed.
    ToggleFolder {
        /// Its path (`TreeRow::album`).
        folder: String,
    },
    /// A row clicked on a computer: current, a folder opened.
    FollowRow {
        /// Its key.
        row: String,
    },
    /// A phone's level entered.
    EnterLevel {
        /// Its row's key.
        row: String,
    },
    /// A phone's level left.
    LeaveLevel {
        /// Its row's key.
        row: String,
    },
    /// How the active root is listed.
    SetView {
        /// The view.
        view: LibraryView,
    },
    /// A track's album or artist shown.
    GoToGroup {
        /// The track.
        track: String,
        /// Which.
        group: Group,
    },
    /// What is searched.
    Search {
        /// The query.
        query: String,
    },
    /// A key in the tree.
    TreeKey {
        /// Its name (`ArrowDown`, `Enter`, ` `…).
        key: String,
        /// With Shift.
        shift: bool,
        /// On a phone's levels.
        levels: bool,
    },
    /// A row's or a track's tracks played, queued or listed.
    Play {
        /// The row.
        row: Option<String>,
        /// The track.
        track: Option<String>,
        /// What to do.
        how: How,
    },
    /// Tracks of a root played from the `at`-th (an album or a list), or in an order of chance.
    PlayTracks {
        /// Their root.
        root: String,
        /// The tracks, in the order they play.
        tracks: Vec<String>,
        /// The one to start from.
        at: u32,
        /// The queue's name ("" for none).
        label: String,
        /// The one playing pauses or resumes.
        toggle: bool,
        /// In an order of chance, named after no list.
        shuffle: bool,
    },
    /// The shuffle key: what is left mixed.
    ShuffleQueue,
    /// A track of the queue chosen: it plays (the current one pauses or resumes).
    QueueAt {
        /// Its place.
        at: u32,
    },
    /// The next key.
    QueueNext,
    /// The previous key.
    QueuePrevious,
    /// The current track ended.
    TrackEnded,
    /// Whether the music plays, as the app's player says.
    Playing {
        /// It plays.
        on: bool,
    },
    /// Where the app's player is in the track it holds (`root:track`), and its length (0 while
    /// unknown): what counts a play.
    TrackProgress {
        /// The track.
        key: String,
        /// Seconds into it.
        at: f64,
        /// Its length.
        length: f64,
    },
    /// The repeat key.
    TurnRepeat,
    /// The music kept before a restart (a `KeepPlayback` patch's text): it plays again from there.
    RestorePlayback {
        /// The text kept.
        saved: Option<String>,
    },
    /// How one song follows another.
    Sound {
        /// The way.
        transition: Transition,
        /// The crossfade's length, in seconds.
        crossfade_seconds: f64,
    },
    /// The answer about a disc waiting to replace the queue (none: nothing changes).
    AnswerReplace {
        /// Keep, save first, or replace.
        choice: Option<Replace>,
    },
    /// A track of the queue out (not the current one).
    RemoveFromQueue {
        /// Its place.
        at: u32,
    },
    /// A track of the queue moved; `queued`, when given: queued on purpose there, or suggested.
    MoveInQueue {
        /// Its place.
        from: u32,
        /// Where to.
        to: u32,
        /// Queued on purpose there.
        queued: Option<bool>,
    },
    /// Every track after the current one out.
    ClearUpcoming,
    /// Every track before the current one out.
    ClearPlayed,
    /// The queue emptied.
    ClearQueue,
    /// A menu opened: its items come as a `Menu` patch.
    OpenMenu {
        /// What it is for.
        target: MenuFor,
        /// What only the interface knows yet.
        facts: MenuFacts,
    },
    /// An item of the menu open chosen.
    ChooseMenu {
        /// Its id.
        id: String,
    },
    /// The account: signing in to a server, who is in (P5 step 5; its requests are asked natively).
    Account {
        /// What is done.
        act: AccountAct,
        /// A job waited on: a `JobDone` patch ends it.
        job: Option<u64>,
    },
}

impl From<LibraryIntent> for Intent {
    fn from(intent: LibraryIntent) -> Self {
        match intent {
            LibraryIntent::SelectRoot { root } => Intent::SelectRoot { root },
            LibraryIntent::RefreshRoot { root } => Intent::RefreshRoot { root },
            LibraryIntent::RescanRoot { root } => Intent::RescanRoot { root },
            LibraryIntent::CloseRoot { root } => Intent::CloseRoot { root },
            LibraryIntent::FlushMeta { root } => Intent::FlushMeta { root },
            LibraryIntent::ShowTrack { root, track, details } => Intent::ShowTrack { root, track, details },
            LibraryIntent::Settings(settings) => Intent::Settings(settings),
            LibraryIntent::Pick { track, range } => Intent::Pick { track, range },
            LibraryIntent::PickMany { tracks, on } => Intent::PickMany { tracks, on },
            LibraryIntent::ClearSelection => Intent::ClearSelection,
            LibraryIntent::CurrentRow { row } => Intent::CurrentRow { row },
            LibraryIntent::ToggleFolder { folder } => Intent::ToggleFolder { folder },
            LibraryIntent::FollowRow { row } => Intent::FollowRow { row },
            LibraryIntent::EnterLevel { row } => Intent::EnterLevel { row },
            LibraryIntent::LeaveLevel { row } => Intent::LeaveLevel { row },
            LibraryIntent::SetView { view } => Intent::SetView { view },
            LibraryIntent::GoToGroup { track, group } => Intent::GoToGroup { track, group },
            LibraryIntent::Search { query } => Intent::Search { query },
            LibraryIntent::TreeKey { key, shift, levels } => Intent::TreeKey { key, shift, levels },
            LibraryIntent::Play { row, track, how } => Intent::Play { row, track, how },
            LibraryIntent::PlayTracks {
                root,
                tracks,
                at,
                label,
                toggle,
                shuffle,
            } => Intent::PlayTracks {
                root,
                tracks,
                at,
                label,
                toggle,
                shuffle,
            },
            LibraryIntent::ShuffleQueue => Intent::ShuffleQueue,
            LibraryIntent::QueueAt { at } => Intent::QueueAt { at },
            LibraryIntent::QueueNext => Intent::QueueNext,
            LibraryIntent::QueuePrevious => Intent::QueuePrevious,
            LibraryIntent::TrackEnded => Intent::TrackEnded,
            LibraryIntent::Playing { on } => Intent::Playing { on },
            LibraryIntent::TrackProgress { key, at, length } => Intent::TrackProgress { key, at, length },
            LibraryIntent::TurnRepeat => Intent::TurnRepeat,
            LibraryIntent::RestorePlayback { saved } => Intent::RestorePlayback { saved },
            LibraryIntent::Sound {
                transition,
                crossfade_seconds,
            } => Intent::Sound {
                transition: serde_json::to_value(transition).unwrap_or_default(),
                crossfade_seconds: crossfade_seconds.into(),
            },
            LibraryIntent::AnswerReplace { choice } => Intent::AnswerReplace { choice },
            LibraryIntent::RemoveFromQueue { at } => Intent::RemoveFromQueue { at },
            LibraryIntent::MoveInQueue { from, to, queued } => Intent::MoveInQueue { from, to, queued },
            LibraryIntent::ClearUpcoming => Intent::ClearUpcoming,
            LibraryIntent::ClearPlayed => Intent::ClearPlayed,
            LibraryIntent::ClearQueue => Intent::ClearQueue,
            LibraryIntent::OpenMenu { target, facts } => Intent::OpenMenu { target, facts },
            LibraryIntent::ChooseMenu { id } => Intent::ChooseMenu { id },
            LibraryIntent::Account { act, job } => Intent::Account { act, job },
        }
    }
}

/// The outputs in the order the engine gave them (its native effects finish on threads of their own).
struct Order {
    next: u64,
    waiting: BTreeMap<u64, Sent>,
}

pub(crate) struct Bridge {
    host: LibraryHost,
    patches: StreamSink<Vec<LibraryPatch>>,
    order: Mutex<Order>,
    /// Where the session is kept, once the app named it (`restore_library`).
    keeping: Mutex<Option<Keeping>>,
    /// Each open folder's path, by root.
    paths: Mutex<HashMap<String, String>>,
    /// Where the covers a folder could not keep are kept (beside the session).
    covers: Mutex<Option<PathBuf>>,
    /// The app's player, following the queue (P6 step 3).
    pub(crate) playing: Arc<Playing>,
    /// Where the music is kept across a restart (beside the session).
    playback: Mutex<Option<PathBuf>>,
}

/// A lock, even if a thread that held it panicked.
fn held<T>(lock: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

static BRIDGE: OnceLock<Arc<Bridge>> = OnceLock::new();

impl Bridge {
    /// Sends what the engine gave, in order, and answers the effects it handed to the interface.
    fn deliver(&self, sent: Sent) {
        let mut answers = Vec::new();
        let mut told = Vec::new();
        {
            let mut order = self.order.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            let seq = sent.seq;
            order.waiting.insert(seq, sent);
            loop {
                let next = order.next;
                let Some(one) = order.waiting.remove(&next) else { break };
                order.next += 1;
                self.keep_covers(&one.covers);
                let tokens = one.tokens.into_iter().map(|kept| LibraryPatch::SessionToken {
                    server: kept.server,
                    token: kept.token,
                });
                // The player follows the queue, in the order the engine sent it, before the app draws it.
                for patch in &one.patches {
                    match patch {
                        Patch::Queue(view) => told.extend(self.playing.follow((**view).clone())),
                        Patch::Player { act } => told.extend(self.playing.act(*act)),
                        Patch::KeepPlayback { saved } => self.keep_playback(saved),
                        _ => {}
                    }
                }
                // A session kept first: what follows may need it.
                let patches: Vec<LibraryPatch> =
                    tokens.chain(one.patches.into_iter().map(LibraryPatch::from)).collect();
                if !patches.is_empty() {
                    let _ = self.patches.add(patches);
                }
                answers.extend(one.requests.into_iter().filter_map(|request| {
                    self.answer(&request.effect).map(|outcome| Done {
                        id: request.id,
                        outcome,
                    })
                }));
            }
        }
        for done in answers {
            let next = self.host.input(Input::Done(done));
            self.deliver(next);
        }
        for intent in told {
            self.tell(intent);
        }
    }

    /// Sends the engine something (what the player said), and delivers what it gives.
    pub(crate) fn tell(&self, intent: Intent) {
        let sent = self.host.input(Input::Intent(intent));
        self.deliver(sent);
    }

    /// The music to keep across a restart, written beside the session ("" for none: removed).
    fn keep_playback(&self, saved: &str) {
        let Some(file) = held(&self.playback).clone() else {
            return;
        };
        let _ = if saved.is_empty() {
            std::fs::remove_file(&file)
        } else {
            std::fs::write(&file, saved)
        };
    }

    /// An effect the host handed to the interface, answered; none when no outcome is waited for.
    fn answer(&self, effect: &Effect) -> Option<Outcome> {
        match effect {
            Effect::Keep { session } => {
                if let Some(keeping) = held(&self.keeping).as_ref() {
                    let paths = held(&self.paths);
                    // Not kept this time: the last one stays, and the next change tries again.
                    let _ = keeping.keep(session, |id| paths.get(id).cloned());
                }
                None
            }
            Effect::Release { root } => {
                held(&self.paths).remove(root);
                None
            }
            Effect::Export { .. } => None,
            _ => Some(Outcome::Failed {
                code: "unsupported".into(),
                message: "only a folder of this device can be opened here".into(),
            }),
        }
    }

    /// Covers a folder could not keep (it may not be written): kept in the app's folder, by name.
    fn keep_covers(&self, covers: &[CoverJson]) {
        let Some(folder) = held(&self.covers).clone() else {
            return;
        };
        for cover in covers {
            let at = folder.join(&cover.name);
            if at.exists() || cover.name.contains(['/', '\\']) {
                continue;
            }
            if let Some(bytes) = jackbird_core::base64_decode(&cover.data) {
                let _ = std::fs::create_dir_all(&folder).and_then(|()| std::fs::write(&at, bytes));
            }
        }
    }

    /// Opens a folder natively and adds it as a root (in front, or behind as a session restores).
    fn add_folder(&self, path: &str, kept: Option<KeptRoot>, activate: bool) -> Result<String, String> {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let root = jackbird_core::Root::open(path).map_err(|error| error.to_string())?;
        // Unique across runs: a restored root keeps its id, a new one must not take it.
        let made = || {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |since| since.as_millis());
            format!("flutter-{now}-{}", NEXT.fetch_add(1, Ordering::Relaxed))
        };
        let id = kept.as_ref().map_or_else(made, |kept| kept.id.clone());
        let label = kept.as_ref().map_or_else(
            || {
                Path::new(path)
                    .file_name()
                    .map_or_else(|| path.to_string(), |name| name.to_string_lossy().into_owned())
            },
            |kept| kept.label.clone(),
        );
        self.host.native(id.clone(), root);
        held(&self.paths).insert(id.clone(), path.to_string());
        let sent = self.host.input(Input::Intent(Intent::AddRoot {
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
        }));
        self.deliver(sent);
        Ok(id)
    }
}

pub(crate) fn bridge() -> Result<&'static Arc<Bridge>, String> {
    BRIDGE.get().ok_or_else(|| "the library is not started".into())
}

/// Starts the library (once): every change to its view models goes to `patches`.
pub fn start_library(patches: StreamSink<Vec<LibraryPatch>>) {
    BRIDGE.get_or_init(|| {
        let started: Arc<OnceLock<Arc<Bridge>>> = Arc::new(OnceLock::new());
        let later = Arc::clone(&started);
        let host = LibraryHost::start(move |sent| {
            if let Some(bridge) = later.get() {
                bridge.deliver(sent);
            }
        });
        let files: Files = Box::new(|root, track| {
            let folder = held(&bridge().ok()?.paths).get(root).cloned()?;
            jackbird_core::Root::open(&folder).ok()?.resolve(track).ok()
        });
        let tell: Tell = Box::new(|intent| {
            if let Ok(bridge) = bridge() {
                bridge.tell(intent);
            }
        });
        let playing = Playing::start(crate::api::player::outputs(), files, tell);
        let bridge = Arc::new(Bridge {
            host,
            patches,
            order: Mutex::new(Order {
                next: 1,
                waiting: BTreeMap::new(),
            }),
            keeping: Mutex::new(None),
            paths: Mutex::new(HashMap::new()),
            covers: Mutex::new(None),
            playing,
            playback: Mutex::new(None),
        });
        let _ = started.set(Arc::clone(&bridge));
        bridge
    });
}

/// Opens a folder of this device as a tab in front, read natively: its root's id.
pub fn open_library_folder(path: String) -> Result<String, String> {
    bridge()?.add_folder(&path, None, true)
}

/// The session is kept in `file` from now on; what it holds is reopened first (each folder still
/// there, behind the others) and the one kept in front put back there: the ids reopened.
pub fn restore_library(file: String) -> Result<Vec<String>, String> {
    let bridge = bridge()?;
    let keeping = Keeping::new(&file);
    let kept = keeping.read();
    let mut reopened = Vec::new();
    for folder in kept.roots {
        // A folder gone (unplugged, deleted) is not reopened: the next keep forgets it.
        if let Ok(id) = bridge.add_folder(&folder.path, Some(folder.root), false) {
            reopened.push(id);
        }
    }
    *held(&bridge.covers) = Path::new(&file).parent().map(|folder| folder.join("covers"));
    *held(&bridge.keeping) = Some(keeping);
    let sent = bridge.host.input(Input::Intent(Intent::Restored {
        active: kept.active_root_id,
    }));
    bridge.deliver(sent);
    // The music kept before the app closed, once its folders are open again: the same queue and
    // track, at the same second, playing if it was.
    let playback = Path::new(&file).with_file_name("playback.json");
    let saved = std::fs::read_to_string(&playback).ok();
    *held(&bridge.playback) = Some(playback);
    if saved.is_some() {
        bridge.tell(Intent::RestorePlayback { saved });
    }
    Ok(reopened)
}

/// Something the person did.
pub fn library_intent(intent: LibraryIntent) -> Result<(), String> {
    let bridge = bridge()?;
    let sent = bridge.host.input(Input::Intent(intent.into()));
    bridge.deliver(sent);
    Ok(())
}

/// Whether the folders' `.meta/` may be written.
pub fn library_may_write(may: bool) -> Result<(), String> {
    bridge()?.host.may_write(may);
    Ok(())
}

/// The session's token the app keeps for a server (none: no session there): the engine's requests
/// to that server send it.
pub fn library_token(server: String, token: Option<String>) -> Result<(), String> {
    bridge()?.host.token(&server, token);
    Ok(())
}

/// The file of a cover as the library holds it (`jackbird-cover:<name>`): in its folder's
/// `.meta/covers/`, else among those the app keeps; none for another (a data URL is drawn as it is).
#[frb(sync)]
pub fn cover_file(root: String, cover: String) -> Option<String> {
    let name = cover.strip_prefix("jackbird-cover:")?;
    if name.contains(['/', '\\']) || name.starts_with('.') {
        return None;
    }
    let bridge = bridge().ok()?;
    let in_folder = held(&bridge.paths)
        .get(&root)
        .map(|path| Path::new(path).join(COVERS_DIR).join(name));
    let kept = held(&bridge.covers).as_ref().map(|folder| folder.join(name));
    in_folder
        .into_iter()
        .chain(kept)
        .find(|at| at.is_file())
        .map(|at| at.to_string_lossy().into_owned())
}
