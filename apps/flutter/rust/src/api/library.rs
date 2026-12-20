//! The library as the Flutter app reaches it (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md,
//! P2 step 8): the desktop app's own engine (`jackbird_ui_engine_host::library::LibraryHost`), a
//! folder read, summed and its `.meta/` written natively, and its view models sent to Dart typed
//! (`library_wire.rs`). Flutter draws them (F1) and sends what the person does.
//!
//! Two types are the bridge's own, made from the engine's by an exhaustive conversion (a variant
//! the engine gains or changes fails to compile here):
//! - `LibraryPatch`: the engine's patches, as Dart reads them.
//! - `LibraryIntent`: what an interface sends, the dialogs' included (P6 step 4). Opening a folder
//!   is `open_library_folder`; what only a host sends (`record`, `saving`, the session's
//!   `restored`) is not offered.
//!
//! The effects the host hands to an interface are answered here: the session kept in a file
//! (`restore_library` names it and reopens what it holds, P6 step 1), a list exported
//! handed to the app (an `Export` patch: it asks where to save it, P7 step 2). A folder's playlists are read and written natively (P3's step 4),
//! and so are a server's API requests (P5's step 5: the account signs in; the tokens its answers
//! bring come as `SessionToken` patches, for the app to keep, and go back with `library_token`) and
//! the album lookup's (the shared host's, P6 step 4). A song lands natively (`CopyIn`,
//! `landing.rs`): from a file dropped on the app (`library_drop` reads them for the drop's dialog)
//! or from another open folder ("Copy to…"). A passkey is the browser's: refused here.
//!
//! A server's music opens as a root (`open_server_library`, P6 step 5): its effects are asked
//! there by the shared host (`server_root.rs`), the session keeps it by its address, and a song of
//! it is downloaded into the data folder's `songs/` before the player opens it (`File::Coming`
//! until it is here).

use crate::frb_generated::StreamSink;
use crate::landing::{LandsIn, Source};
use crate::served::Served;
use flutter_rust_bridge::frb;
use jackbird_api::{CoverJson, cover_name, cover_ref};
use jackbird_playing::{File, Files, Playing, Tell};
use jackbird_ui_engine::Text;
use jackbird_ui_engine::domain::cover::{WireCover, cover_mime, cover_to_data_url, ref_name};
use jackbird_ui_engine::domain::lookup::{LookupField, LookupSource};
use jackbird_ui_engine::domain::metadata::field_name;
use jackbird_ui_engine::domain::rename::{ReadStatus, RenamePlan};
use jackbird_ui_engine::domain::roles::Role;
use jackbird_ui_engine::domain::types::TextField;
use jackbird_ui_engine::domain::types::{LibraryView, Playlist, Track, TrackMetadata};
use jackbird_ui_engine::library::{
    AccountAct, AccountView, Caps, CopyView, DeleteWay, DialogTab, Done, DropView, DuplicatesView, Effect, Group, How,
    Input, Intent, KeptRoot, LookupView, MenuAct, MenuFacts, MenuFor, MenuItem, MineAct, MineView, Moved, Notice,
    Outcome, Patch, PeopleAct, PeopleView, PlayerAct, PlaylistDialogView, Preferences, PreferencesChange, QueueView,
    Replace, RootView, Scope, SearchView, ServerAct, ServerView, Settings, ShelfPatch, Writing,
};
use jackbird_ui_engine::library::{CopyResult, SongSource};
use jackbird_ui_engine::library::{Direction, PlaylistMode};
use jackbird_ui_engine_host::keeping::Keeping;
use jackbird_ui_engine_host::library::{LibraryHost, Sent};
use jackbird_ui_engine_host::scan::COVERS_DIR;
use std::collections::{BTreeMap, HashMap, HashSet};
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
    /// A root's duplicates, while they are asked for (`Duplicates`).
    Duplicates(DuplicatesView),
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
    /// The preferences, for the app to apply its parts and keep in `preferences.json` (`saved`,
    /// their JSON, which `RestorePreferences` reads back): once restored, and whenever they change.
    Preferences {
        /// The preferences.
        preferences: Preferences,
        /// Them as JSON.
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
    /// A file for the person to keep (a list exported as `.m3u8`): the app asks where.
    Export {
        /// Its name.
        name: String,
        /// What it holds.
        text: String,
    },
    /// The tabs closed lately, newest first (P7 step 5): "Open" offers them again.
    Recent {
        /// Each one.
        closed: Vec<ClosedRoot>,
    },
}

/// A tab closed lately: its name, and where it was (as the session keeps it).
pub struct ClosedRoot {
    /// Its tab's name.
    pub label: String,
    /// Where it was: a folder's path (a phone's `content://` tree), or a server's music by its mark.
    pub saved: String,
}

impl From<crate::recent::Closed> for ClosedRoot {
    fn from(closed: crate::recent::Closed) -> ClosedRoot {
        ClosedRoot {
            label: closed.label,
            saved: closed.saved,
        }
    }
}

/// A song "Add music" left out, and why.
pub struct AddLeftOut {
    /// Its name.
    pub name: String,
    /// What went wrong.
    pub why: String,
    /// The server refused it: over the person's quota there (said in their language).
    pub over_quota: bool,
}

/// What became of the songs "Add music" added.
pub struct AddReport {
    /// Copied in (uploaded, imported).
    pub added: u32,
    /// A file of that name was there: left as it was (on a server: the same song).
    pub existing: u32,
    /// On a server: the same song with other tags, kept as a suggestion beside it.
    pub suggested: u32,
    /// Not copied.
    pub left_out: Vec<AddLeftOut>,
}

/// How far "Add music" is: songs and bytes done, the one going; at the end, its report.
pub struct AddProgress {
    /// Songs done.
    pub done: u32,
    /// Songs in all.
    pub total: u32,
    /// Their bytes done.
    pub bytes_done: u64,
    /// Their bytes in all (0: not known).
    pub bytes_total: u64,
    /// The song going.
    pub current: String,
    /// At the end, what became of them.
    pub report: Option<AddReport>,
    /// A folder of the server's machine imported: why it stopped, if it failed.
    pub error: Option<String>,
}

impl From<crate::adding::Copying> for AddProgress {
    fn from(progress: crate::adding::Copying) -> AddProgress {
        AddProgress {
            done: progress.done,
            total: progress.total,
            bytes_done: progress.bytes_done,
            bytes_total: progress.bytes_total,
            current: progress.current,
            report: progress.report.map(|report| AddReport {
                added: report.added,
                existing: report.existing,
                suggested: report.suggested,
                left_out: report
                    .left_out
                    .into_iter()
                    .map(|left| AddLeftOut {
                        name: left.name,
                        why: left.why,
                        over_quota: left.over_quota,
                    })
                    .collect(),
            }),
            error: progress.error,
        }
    }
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
            } => LibraryPatch::Tracks {
                root,
                reset,
                put,
                removed,
            },
            Patch::Playlists { root, playlists } => LibraryPatch::Playlists { root, playlists },
            Patch::Notice(notice) => LibraryPatch::Notice(notice),
            Patch::Search(found) => LibraryPatch::Search(found),
            Patch::Duplicates(found) => LibraryPatch::Duplicates(*found),
            Patch::Shelf(shelf) => LibraryPatch::Shelf(*shelf),
            Patch::Queue(view) => LibraryPatch::Queue(*view),
            Patch::Player { act } => LibraryPatch::Player { act },
            Patch::Played { root, path } => LibraryPatch::Played { root, path },
            Patch::KeepPlayback { saved } => LibraryPatch::KeepPlayback { saved },
            Patch::Preferences(preferences) => LibraryPatch::Preferences {
                saved: serde_json::to_string(&preferences).unwrap_or_default(),
                preferences: *preferences,
            },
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
    /// A tab closed (unless `sure`, asked first when its songs are in the queue).
    CloseRoot {
        /// The root.
        root: String,
        /// Closed whatever its songs in the queue.
        sure: bool,
    },
    /// The answer about the tab asked about: closed, or left open.
    AnswerClose {
        /// Close it.
        close: bool,
    },
    /// A root's `.meta/` written now.
    FlushMeta {
        /// The root.
        root: String,
    },
    /// An artist's picture set (a cover's reference: `keep_picture`) or taken away; `FlushMeta`
    /// after it keeps it in the folder.
    ArtistPicture {
        /// The root.
        root: String,
        /// The artist, as named.
        artist: String,
        /// The picture, or none.
        picture: Option<String>,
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
    /// A root's duplicates asked for (the dialog open), or no longer (none).
    Duplicates {
        /// The root.
        root: Option<String>,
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
    /// The preferences the app kept (`preferences.json`'s text, as a `Preferences` patch wrote
    /// it), handed over once at start: from then on they are sent. Read leniently.
    RestorePreferences {
        /// The text kept ("" for none).
        saved: String,
    },
    /// Some preferences changed: the fields given.
    Prefer(PreferencesChange),
    /// The search kept as a smart list (2d), named as it is written.
    SaveSmartList,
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
    /// A track liked, or no longer (the root's liked songs, made on the first).
    ToggleLike {
        /// Its number, to wait for.
        job: Option<u64>,
        /// The root.
        root: String,
        /// The track.
        track: String,
    },
    /// A playlist's entry moved.
    MovePlaylistEntry {
        /// Its number, to wait for.
        job: Option<u64>,
        /// The root.
        root: String,
        /// The playlist.
        path: String,
        /// From where.
        from: i64,
        /// To where.
        to: i64,
    },
    /// A playlist's entry taken out (its file stays).
    RemovePlaylistEntry {
        /// Its number, to wait for.
        job: Option<u64>,
        /// The root.
        root: String,
        /// The playlist.
        path: String,
        /// Which.
        index: i64,
    },
    /// A list exported as a `.m3u8` file (an `Export` patch asks where).
    ExportList {
        /// The root.
        root: String,
        /// The file's name, without its extension.
        name: String,
        /// The tracks, in order.
        tracks: Vec<String>,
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
    /// The people of the server the account speaks to (owners and admins, P6 step 5).
    People {
        /// What is done.
        act: PeopleIntent,
        /// A job waited on: a `JobDone` patch ends it.
        job: Option<u64>,
    },
    /// The server's parts: sharing one's music, one's usage, its update.
    Server {
        /// What is done.
        act: ServerAct,
    },
    /// One's own in the family library: favourites, one's version, one's history.
    Mine {
        /// What is done.
        act: MineAct,
        /// A job waited on: a `JobDone` patch ends it.
        job: Option<u64>,
    },
    // The dialogs (P6 step 4). A job's number is the app's: its `JobDone` patch ends it.
    /// The selection's dialog opened on a tab, for a track (a menu's) or the selection.
    OpenDialog {
        /// The tab.
        tab: DialogTab,
        /// The track; none: the selection.
        track: Option<String>,
    },
    /// The dialog closed.
    CloseDialog,
    /// Another of its tabs.
    DialogTab {
        /// The tab.
        tab: DialogTab,
    },
    /// A field of its form typed.
    EditField {
        /// The field (`title`, `trackNumber`…).
        field: String,
        /// What it holds now.
        value: String,
    },
    /// A varied field's "Override" box.
    ConfirmField {
        /// The field.
        field: String,
        /// Ticked.
        on: bool,
    },
    /// The "Compilation" box.
    SetCompilation {
        /// Ticked.
        on: bool,
    },
    /// The form's cover (a data URL), or none: removed.
    SetCover {
        /// The picture.
        cover: Option<String>,
    },
    /// Whose tags a save changes, in the family library: one's own version, or everyone's.
    SetScope {
        /// Whose.
        scope: Scope,
    },
    /// The BPMs of several tracks to be worked out afresh (before "Calculate" measures them).
    ClearBpms,
    /// A track's BPM, measured (`measure_bpm`): one track's goes into the form, several tracks'
    /// are kept, each its own, for the save.
    BpmFound {
        /// The track.
        track: String,
        /// Its BPM.
        bpm: String,
    },
    /// The form saved.
    SaveDialog {
        /// The job.
        job: u64,
    },
    /// The Rename tab's pattern.
    RenamePattern {
        /// The pattern.
        pattern: String,
    },
    /// The Rename tab's way.
    RenameDirection {
        /// Which.
        direction: Direction,
    },
    /// The files renamed as the pattern says.
    RenameTracks {
        /// The job.
        job: u64,
    },
    /// The tags read from the names as the pattern says.
    ReadNames {
        /// The job.
        job: u64,
    },
    /// The dialog's tracks deleted (its Delete tab).
    DeleteTracks {
        /// The job.
        job: u64,
    },
    /// The playlist dialog opened.
    OpenPlaylistDialog {
        /// What it asks.
        mode: PlaylistMode,
        /// The root it is for.
        root: Option<String>,
        /// The tracks added.
        tracks: Vec<String>,
        /// The playlist renamed or deleted.
        path: Option<String>,
        /// Its name.
        name: String,
        /// What the tracks are (a menu's words).
        label: String,
        /// Over the queue's dialog.
        sub: bool,
    },
    /// The playlist dialog closed.
    ClosePlaylistDialog,
    /// The name typed in it.
    PlaylistName {
        /// The name.
        name: String,
    },
    /// The root the queue is saved to.
    PlaylistRoot {
        /// The root.
        root: String,
    },
    /// Its main key.
    SubmitPlaylist {
        /// The job.
        job: u64,
    },
    /// The tracks added to one of the root's playlists.
    AddToChosenPlaylist {
        /// The job.
        job: u64,
        /// The playlist.
        path: String,
    },
    /// "Copy to…" asked for songs.
    AskCopy {
        /// Their root.
        root: String,
        /// The songs.
        tracks: Vec<String>,
        /// What they are called.
        label: String,
    },
    /// "Copy to…" closed.
    CloseCopy,
    /// The songs copied to another tab.
    CopyTo {
        /// The tab.
        root: String,
    },
    /// The patterns a drop's songs land by.
    DropPatterns {
        /// A song's path.
        pattern: String,
        /// What its dropped path gives.
        read_pattern: String,
        /// A compilation's path.
        compilation_pattern: String,
    },
    /// A tag typed for a dropped song.
    DropTag {
        /// Its place in the dialog.
        index: u32,
        /// The tag.
        tag: TextField,
        /// What it holds now.
        value: String,
    },
    /// The tags the dropped songs lack read from their paths.
    ReadDropNames,
    /// The drop's dialog closed.
    CloseDrop,
    /// The dropped songs landed.
    ConfirmDrop {
        /// The job.
        job: u64,
    },
    /// Discogs' token ("" for none).
    LookupToken {
        /// The token.
        token: String,
    },
    /// A source of the lookup ticked or not.
    ToggleLookupSource {
        /// The source.
        source: LookupSource,
        /// Ticked.
        on: bool,
    },
    /// What the lookup looks for.
    LookupTerms {
        /// The album.
        album: Option<String>,
        /// Its artist.
        artist: Option<String>,
    },
    /// The releases looked for.
    SearchReleases,
    /// A release chosen.
    ChooseRelease {
        /// Its source.
        source: LookupSource,
        /// Its id there.
        id: String,
    },
    /// Back to the releases found.
    LeaveRelease,
    /// A tag the release gives ticked or not.
    ToggleLookupField {
        /// The tag.
        field: LookupField,
        /// Ticked.
        on: bool,
    },
    /// The ids ticked or not.
    ToggleLookupIds {
        /// Ticked.
        on: bool,
    },
    /// The release's cover ticked or not.
    ToggleLookupCover {
        /// Ticked.
        on: bool,
    },
    /// The tags ticked written.
    ApplyLookup {
        /// The job.
        job: u64,
    },
}

impl From<LibraryIntent> for Intent {
    fn from(intent: LibraryIntent) -> Self {
        match intent {
            LibraryIntent::SelectRoot { root } => Intent::SelectRoot { root },
            LibraryIntent::RefreshRoot { root } => Intent::RefreshRoot { root },
            LibraryIntent::RescanRoot { root } => Intent::RescanRoot { root },
            LibraryIntent::CloseRoot { root, sure } => Intent::CloseRoot { root, sure },
            LibraryIntent::AnswerClose { close } => Intent::AnswerClose { close },
            LibraryIntent::FlushMeta { root } => Intent::FlushMeta { root },
            LibraryIntent::ArtistPicture { root, artist, picture } => Intent::ArtistPicture { root, artist, picture },
            LibraryIntent::ShowTrack { root, track, details } => Intent::ShowTrack { root, track, details },
            LibraryIntent::Settings(settings) => Intent::Settings(settings),
            LibraryIntent::Pick { track, range } => Intent::Pick { track, range },
            LibraryIntent::PickMany { tracks, on } => Intent::PickMany { tracks, on },
            LibraryIntent::ClearSelection => Intent::ClearSelection,
            LibraryIntent::CurrentRow { row } => Intent::CurrentRow { row },
            LibraryIntent::ToggleFolder { folder } => Intent::ToggleFolder { folder },
            LibraryIntent::FollowRow { row } => Intent::FollowRow { row },
            LibraryIntent::EnterLevel { row } => Intent::EnterLevel { row },
            LibraryIntent::LeaveLevel { row } => Intent::LeaveLevel { row, keep: false },
            LibraryIntent::SetView { view } => Intent::SetView { view },
            LibraryIntent::GoToGroup { track, group } => Intent::GoToGroup { track, group },
            LibraryIntent::Search { query } => Intent::Search { query },
            LibraryIntent::Duplicates { root } => Intent::Duplicates { root },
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
            LibraryIntent::RestorePreferences { saved } => Intent::RestorePreferences {
                saved: serde_json::from_str(&saved).unwrap_or_default(),
            },
            LibraryIntent::Prefer(change) => Intent::Prefer(change),
            LibraryIntent::SaveSmartList => Intent::SaveSmartList,
            LibraryIntent::AnswerReplace { choice } => Intent::AnswerReplace { choice },
            LibraryIntent::RemoveFromQueue { at } => Intent::RemoveFromQueue { at },
            LibraryIntent::MoveInQueue { from, to, queued } => Intent::MoveInQueue { from, to, queued },
            LibraryIntent::ToggleLike { job, root, track } => Intent::ToggleLike { job, root, track },
            LibraryIntent::MovePlaylistEntry {
                job,
                root,
                path,
                from,
                to,
            } => Intent::MovePlaylistEntry {
                job,
                root,
                path,
                from,
                to,
            },
            LibraryIntent::RemovePlaylistEntry { job, root, path, index } => {
                Intent::RemovePlaylistEntry { job, root, path, index }
            }
            LibraryIntent::ExportList { root, name, tracks } => Intent::ExportList { root, name, tracks },
            LibraryIntent::ClearUpcoming => Intent::ClearUpcoming,
            LibraryIntent::ClearPlayed => Intent::ClearPlayed,
            LibraryIntent::ClearQueue => Intent::ClearQueue,
            LibraryIntent::OpenMenu { target, facts } => Intent::OpenMenu { target, facts },
            LibraryIntent::ChooseMenu { id } => Intent::ChooseMenu { id },
            LibraryIntent::Account { act, job } => Intent::Account { act, job },
            LibraryIntent::People { act, job } => Intent::People { act: act.into(), job },
            LibraryIntent::Server { act } => Intent::Server { act },
            LibraryIntent::Mine { act, job } => Intent::Mine { act, job },
            LibraryIntent::OpenDialog { tab, track } => Intent::OpenDialog { tab, track },
            LibraryIntent::CloseDialog => Intent::CloseDialog,
            LibraryIntent::DialogTab { tab } => Intent::DialogTab { tab },
            LibraryIntent::EditField { field, value } => Intent::EditField { field, value },
            LibraryIntent::ConfirmField { field, on } => Intent::ConfirmField { field, on },
            LibraryIntent::SetCompilation { on } => Intent::SetCompilation { on },
            LibraryIntent::SetCover { cover } => Intent::SetCover { cover },
            LibraryIntent::SetScope { scope } => Intent::SetScope { scope },
            LibraryIntent::ClearBpms => Intent::ClearBpms,
            LibraryIntent::BpmFound { track, bpm } => Intent::BpmFound { track, bpm },
            LibraryIntent::SaveDialog { job } => Intent::SaveDialog { job },
            LibraryIntent::RenamePattern { pattern } => Intent::RenamePattern { pattern },
            LibraryIntent::RenameDirection { direction } => Intent::RenameDirection { direction },
            LibraryIntent::RenameTracks { job } => Intent::RenameTracks { job },
            LibraryIntent::ReadNames { job } => Intent::ReadNames { job },
            LibraryIntent::DeleteTracks { job } => Intent::DeleteTracks { job },
            LibraryIntent::OpenPlaylistDialog {
                mode,
                root,
                tracks,
                path,
                name,
                label,
                sub,
            } => Intent::OpenPlaylistDialog {
                mode,
                root,
                tracks,
                path,
                name,
                label,
                sub,
            },
            LibraryIntent::ClosePlaylistDialog => Intent::ClosePlaylistDialog,
            LibraryIntent::PlaylistName { name } => Intent::PlaylistName { name },
            LibraryIntent::PlaylistRoot { root } => Intent::PlaylistRoot { root },
            LibraryIntent::SubmitPlaylist { job } => Intent::SubmitPlaylist { job },
            LibraryIntent::AddToChosenPlaylist { job, path } => Intent::AddToChosenPlaylist { job, path },
            LibraryIntent::AskCopy { root, tracks, label } => Intent::AskCopy { root, tracks, label },
            LibraryIntent::CloseCopy => Intent::CloseCopy,
            LibraryIntent::CopyTo { root } => Intent::CopyTo { root },
            LibraryIntent::DropPatterns {
                pattern,
                read_pattern,
                compilation_pattern,
            } => Intent::DropPatterns {
                pattern,
                read_pattern,
                compilation_pattern,
            },
            LibraryIntent::DropTag { index, tag, value } => Intent::DropTag { index, tag, value },
            LibraryIntent::ReadDropNames => Intent::ReadDropNames,
            LibraryIntent::CloseDrop => Intent::CloseDrop,
            LibraryIntent::ConfirmDrop { job } => Intent::ConfirmDrop { job },
            LibraryIntent::LookupToken { token } => Intent::LookupToken { token },
            LibraryIntent::ToggleLookupSource { source, on } => Intent::ToggleLookupSource { source, on },
            LibraryIntent::LookupTerms { album, artist } => Intent::LookupTerms { album, artist },
            LibraryIntent::SearchReleases => Intent::SearchReleases,
            LibraryIntent::ChooseRelease { source, id } => Intent::ChooseRelease { source, id },
            LibraryIntent::LeaveRelease => Intent::LeaveRelease,
            LibraryIntent::ToggleLookupField { field, on } => Intent::ToggleLookupField { field, on },
            LibraryIntent::ToggleLookupIds { on } => Intent::ToggleLookupIds { on },
            LibraryIntent::ToggleLookupCover { on } => Intent::ToggleLookupCover { on },
            LibraryIntent::ApplyLookup { job } => Intent::ApplyLookup { job },
        }
    }
}

/// What the people panel does here (P6 step 5, P7 step 6), as the engine's `PeopleAct`: the
/// people read, added, changed or removed; email set up and tested; the instance's address and
/// home network; sign-in turned on (by a code to one's own address) or off; the log, the trash and
/// the backups. The library's export, which chooses a folder of the server's machine, comes with
/// that folder's dialog.
pub enum PeopleIntent {
    /// Shown: the people (and, owners, the settings) read.
    Show,
    /// No longer shown.
    Hide,
    /// The people read again.
    LoadPeople,
    /// The log read.
    LoadLog,
    /// The trash read.
    LoadTrash,
    /// The backups read.
    LoadBackups,
    /// Someone added: a profile with sign-in off, an invitation by email (in `lang`) with it on.
    AddPerson {
        name: String,
        email: String,
        role: Role,
        lang: String,
    },
    /// Someone changed: only what is given. Their quota (bytes) when `set_quota`, none for no
    /// limit.
    UpdatePerson {
        id: u64,
        name: Option<String>,
        email: Option<String>,
        role: Option<Role>,
        set_quota: bool,
        quota: Option<f64>,
        lang: String,
    },
    /// Someone removed.
    RemovePerson { id: u64 },
    /// Email saved (an empty password keeps the one there is).
    SaveSmtp {
        host: String,
        port: u32,
        security: String,
        username: String,
        password: String,
        from: String,
    },
    /// A test mail sent.
    TestSmtp { to: String },
    /// The instance's address, or whether the home network reaches it, saved.
    SaveSettings {
        address: Option<String>,
        network: Option<bool>,
    },
    /// Turning sign-in on, first: a code to the owner's own address.
    SendSetupCode { email: String, lang: String },
    /// Then the code typed back (sessions end: the app starts again).
    ConfirmSetupCode { code: String, lang: String },
    /// Turning sign-in on given up.
    CancelSetup,
    /// Sign-in off: people are profiles again (the app starts again).
    SigninOff,
    /// A song put back from the trash.
    RestoreSong { id: u64 },
    /// The trash emptied.
    EmptyTrash,
    /// A snapshot taken now.
    TakeSnapshot,
    /// The library checked for damage.
    StartScrub,
    /// The library written to a folder of the server's machine (`path`), with the family's tags.
    ExportLibrary { path: String },
}

impl From<PeopleIntent> for PeopleAct {
    fn from(intent: PeopleIntent) -> Self {
        match intent {
            PeopleIntent::Show => PeopleAct::Show,
            PeopleIntent::Hide => PeopleAct::Hide,
            PeopleIntent::LoadPeople => PeopleAct::LoadPeople,
            PeopleIntent::LoadLog => PeopleAct::LoadLog,
            PeopleIntent::LoadTrash => PeopleAct::LoadTrash,
            PeopleIntent::LoadBackups => PeopleAct::LoadBackups,
            PeopleIntent::AddPerson {
                name,
                email,
                role,
                lang,
            } => PeopleAct::AddPerson {
                name,
                email,
                role,
                lang,
            },
            PeopleIntent::UpdatePerson {
                id,
                name,
                email,
                role,
                set_quota,
                quota,
                lang,
            } => PeopleAct::UpdatePerson {
                id,
                name,
                email,
                role,
                quota: set_quota.then_some(quota),
                lang,
            },
            PeopleIntent::RemovePerson { id } => PeopleAct::RemovePerson { id },
            PeopleIntent::SaveSmtp {
                host,
                port,
                security,
                username,
                password,
                from,
            } => PeopleAct::SaveSmtp {
                host,
                port,
                security,
                username,
                password,
                from,
            },
            PeopleIntent::TestSmtp { to } => PeopleAct::TestSmtp { to },
            PeopleIntent::SaveSettings { address, network } => PeopleAct::SaveSettings { address, network },
            PeopleIntent::SendSetupCode { email, lang } => PeopleAct::SendSetupCode { email, lang },
            PeopleIntent::ConfirmSetupCode { code, lang } => PeopleAct::ConfirmSetupCode { code, lang },
            PeopleIntent::CancelSetup => PeopleAct::CancelSetup,
            PeopleIntent::SigninOff => PeopleAct::SigninOff,
            PeopleIntent::RestoreSong { id } => PeopleAct::RestoreSong { id },
            PeopleIntent::EmptyTrash => PeopleAct::EmptyTrash,
            PeopleIntent::TakeSnapshot => PeopleAct::TakeSnapshot,
            PeopleIntent::StartScrub => PeopleAct::StartScrub,
            PeopleIntent::ExportLibrary { path } => PeopleAct::ExportLibrary { path },
        }
    }
}

/// The outputs in the order the engine gave them (its native effects finish on threads of their own).
struct Order {
    next: u64,
    waiting: BTreeMap<u64, Sent>,
}

pub(crate) struct Bridge {
    pub(crate) host: LibraryHost,
    patches: StreamSink<Vec<LibraryPatch>>,
    order: Mutex<Order>,
    /// Where the session is kept, once the app named it (`restore_library`).
    keeping: Mutex<Option<Keeping>>,
    /// Each open folder's path (a phone's: its `content://` address), by root.
    paths: Mutex<HashMap<String, String>>,
    /// Each open folder, by root.
    pub(crate) folders: Mutex<HashMap<String, jackbird_core::Root>>,
    /// Where the covers a folder could not keep are kept (beside the session).
    covers: Mutex<Option<PathBuf>>,
    /// The app's player, following the queue (P6 step 3).
    pub(crate) playing: Arc<Playing>,
    /// Where the music is kept across a restart (beside the session).
    playback: Mutex<Option<PathBuf>>,
    /// The files dropped from the system, by the handle the engine knows them by.
    dropped: Mutex<HashMap<String, PathBuf>>,
    /// The roots whose music is on a server (its library, or a folder of its machine), by root.
    servers: Mutex<HashMap<String, Served>>,
    /// Where a server's songs are downloaded to be played (beside the session; emptied at start).
    songs: Mutex<Option<PathBuf>>,
    /// The songs being downloaded (or, on a phone, their address asked for), by their queue key.
    fetching: Mutex<HashSet<String>>,
    /// Where a server's song can be played from before it is kept, and since when: its file as it
    /// downloads, or its address with the media token.
    ready: Mutex<HashMap<String, (PathBuf, std::time::Instant)>>,
    /// The tabs closed lately, kept beside the session (P7 step 5).
    recent: Mutex<Option<crate::recent::Recent>>,
    /// Each root's tab's name, as the engine last said it: remembered when the tab closes.
    labels: Mutex<HashMap<String, String>>,
    /// The iPods open as tabs (a computer's), by root: their drives' mount points.
    pub(crate) ipods: Mutex<HashMap<String, PathBuf>>,
    /// Where the library last shown of each iPod is kept (beside the session, P7 step 7c).
    pub(crate) ipod_libraries: Mutex<Option<PathBuf>>,
    /// The iPods' tabs that show their Rockbox library, not Apple's.
    pub(crate) ipod_rockbox: Mutex<HashSet<String>>,
    /// The songs dropped or copied on an iPod, staged until they are sent to it (P7 step 7d): by
    /// its root, their paths in its staging folder.
    staged: Mutex<HashMap<String, Vec<String>>>,
}

/// A lock, even if a thread that held it panicked.
pub(crate) fn held<T>(lock: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

static BRIDGE: OnceLock<Arc<Bridge>> = OnceLock::new();

/// How much of a server's song is downloaded before it plays (the rest read as it comes).
const FIRST_BYTES: u64 = 256 << 10;

/// How long a server's song's address is played at: its media token lasts 12 hours.
const READY_KEPT: std::time::Duration = std::time::Duration::from_secs(11 * 3600);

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
                        // The output Preferences chose, the player told (P7 step 8d), and on the
                        // phone whether bit-perfect to a USB DAC (P7 step 9c) and whether through
                        // jackbird's own player (M0), once the first is told.
                        Patch::Preferences(preferences) => {
                            self.playing.configure(preferences.output, &preferences.output_device);
                            self.playing.bit_perfect(preferences.bit_perfect);
                            self.playing.own_player(preferences.own_player);
                        }
                        Patch::Player { act } => told.extend(self.playing.act(*act)),
                        Patch::KeepPlayback { saved } => self.keep_playback(saved),
                        // "Add to my collection": the service does it, asked from here.
                        Patch::MenuAct(MenuAct::Adopt { root, tracks }) => self.adopt(root, tracks),
                        Patch::Roots { roots } => {
                            let mut labels = held(&self.labels);
                            labels.extend(roots.iter().map(|root| (root.id.clone(), root.label.clone())));
                        }
                        _ => {}
                    }
                }
                // A list exported: the app asks where to save it.
                let exports: Vec<LibraryPatch> = one
                    .requests
                    .iter()
                    .filter_map(|request| match &request.effect {
                        Effect::Export { name, text } => Some(LibraryPatch::Export {
                            name: name.clone(),
                            text: text.clone(),
                        }),
                        _ => None,
                    })
                    .collect();
                // A session kept first: what follows may need it.
                let patches: Vec<LibraryPatch> = tokens
                    .chain(one.patches.into_iter().map(LibraryPatch::from))
                    .chain(exports)
                    .collect();
                if !patches.is_empty() {
                    let _ = self.patches.add(patches);
                }
                answers.extend(one.requests.into_iter().filter_map(|request| {
                    self.answer(request.id, &request.effect).map(|outcome| Done {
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

    /// Songs of a server's tab added to one's own music on that server, on a thread of their own
    /// (as the page's `adopting.ts`): someone's music shared with one as the same stored files
    /// (`library/adopt`), a folder of its machine copied in by the server one by one
    /// (`library/copy-in`, at the same place, its tags as the file holds them). Said by a word; one's
    /// own music there read again.
    fn adopt(&self, root: &str, tracks: &[String]) {
        let Some(served) = held(&self.servers).get(root).cloned() else {
            return;
        };
        let (server, how) = match served {
            Served::Library {
                server,
                shelf: Some(shelf),
            } => (server, Adopting::Shelf(shelf)),
            Served::Folder { server, path } => (server, Adopting::Folder(path)),
            Served::Library { shelf: None, .. } => return,
        };
        let own = held(&self.servers)
            .iter()
            .find(|(_, one)| matches!(one, Served::Library { server: there, shelf: None } if *there == server))
            .map(|(id, _)| id.clone());
        let (root, wanted) = (root.to_string(), tracks.iter().cloned().collect::<HashSet<String>>());
        std::thread::spawn(move || {
            let Ok(bridge) = bridge() else { return };
            let paths = bridge
                .host
                .read_tracks(&root, |held| {
                    held.iter()
                        .filter(|track| wanted.contains(&track.id))
                        .map(|track| track.relative_path.clone())
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            if paths.is_empty() {
                return;
            }
            let said = match adopted(&bridge.host, &server, &how, &paths) {
                Ok(0) => Text::new("adopt.there"),
                Ok(added) => Text::counted("adopt.added", added),
                Err(reason) => Text::new("adopt.failed").with("reason", reason),
            };
            let _ = bridge.patches.add(vec![LibraryPatch::Toast(said)]);
            if let Some(own) = own {
                bridge.tell(Intent::RescanRoot { root: own });
            }
        });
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
    fn answer(&self, id: u64, effect: &Effect) -> Option<Outcome> {
        match effect {
            Effect::Keep { session } => {
                if let Some(keeping) = held(&self.keeping).as_ref() {
                    let paths = held(&self.paths);
                    let servers = held(&self.servers);
                    // A root on a server is kept by its address (and shelf, or folder), reopened as it was.
                    let path_of = |id: &str| paths.get(id).cloned().or_else(|| servers.get(id).map(Served::mark));
                    // Not kept this time: the last one stays, and the next change tries again.
                    let _ = keeping.keep(session, path_of);
                }
                None
            }
            Effect::Release { root } => {
                // An iPod is not among the folders closed lately: it is opened again from "Open"'s iPod tab.
                held(&self.ipods).remove(root);
                held(&self.ipod_rockbox).remove(root);
                let path = held(&self.paths).remove(root);
                held(&self.folders).remove(root);
                let server = held(&self.servers).remove(root);
                let label = held(&self.labels).remove(root);
                // Remembered as closed lately, where it was as the session keeps it.
                let saved = path.or_else(|| server.map(|served| served.mark()));
                if let (Some(saved), Some(label)) = (saved, label) {
                    self.remember_closed(label, saved);
                }
                None
            }
            // Sent to the app as an `Export` patch.
            Effect::Export { .. } => None,
            Effect::CopyIn { root, song, path, tags } => {
                self.land(id, root, song, path, tags);
                None
            }
            #[cfg(not(target_os = "android"))]
            Effect::SendStaged { root, any } => {
                self.send_staged(id, root, *any);
                None
            }
            _ => Some(Outcome::Failed {
                code: "unsupported".into(),
                message: "only a folder of this device can be opened here".into(),
            }),
        }
    }

    /// A song written into a folder, on a thread of its own: its outcome given when it is.
    fn land(&self, id: u64, root: &str, song: &SongSource, path: &str, tags: &TrackMetadata) {
        let paths = held(&self.paths);
        let folders = held(&self.folders);
        let source = match song {
            SongSource::Dropped { handle } => held(&self.dropped).get(handle).cloned().map(Source::Path),
            SongSource::Track { root, path } => {
                folders.get(root).map(|folder| Source::In(folder.clone(), path.clone()))
            }
        };
        let target = folders.get(root).cloned();
        drop(folders);
        // A cover held by reference: in the folder it comes from, the one it lands in, or the app's.
        let mut covers: Vec<PathBuf> = match song {
            SongSource::Track { root, .. } => paths.get(root).map(|folder| Path::new(folder).join(COVERS_DIR)),
            SongSource::Dropped { .. } => None,
        }
        .into_iter()
        .collect();
        covers.extend(paths.get(root).map(|folder| Path::new(folder).join(COVERS_DIR)));
        covers.extend(held(&self.covers).clone());
        drop(paths);
        // A song of a server's tab: its file where the player keeps it, downloaded first.
        let from_server = match song {
            SongSource::Track { root: from, path } if source.is_none() && held(&self.servers).contains_key(from) => {
                Some((from.clone(), path.clone()))
            }
            _ => None,
        };
        // A server's tab: uploaded to one's own music, or written into the server's folder. An
        // iPod's: staged on this computer, sent to it once all are (`send_staged`).
        let target = match target {
            Some(folder) => Some(LandsIn::Folder(folder)),
            None if held(&self.ipods).contains_key(root) => {
                let staging = self.staging_of(root);
                std::fs::create_dir_all(&staging)
                    .map_err(|error| error.to_string())
                    .and_then(|()| jackbird_core::Root::open(&staging).map_err(|error| error.to_string()))
                    .ok()
                    .map(|folder| LandsIn::Ipod(root.to_string(), folder))
            }
            None => match held(&self.servers).get(root).cloned() {
                Some(Served::Library { server, shelf: None }) => Some(LandsIn::Library(server)),
                Some(Served::Folder { .. }) => Some(LandsIn::ServerFolder(root.to_string())),
                _ => None,
            },
        };
        // A song of a folder a server has open, into one's own music on that same server: the
        // server copies it (`library/copy-in`), the song never downloaded here.
        let on_server = match (song, &target) {
            (SongSource::Track { root: from, path: song }, Some(LandsIn::Library(server))) => {
                match held(&self.servers).get(from) {
                    Some(Served::Folder {
                        server: there,
                        path: folder,
                    }) if there == server => crate::landing::copy_in_body(folder, song, path, tags, &covers)
                        .map(|body| (server.clone(), body)),
                    _ => None,
                }
            }
            _ => None,
        };
        let from_server = from_server.filter(|_| on_server.is_none());
        let aside = self.songs_folder().join(format!("landing-{id}"));
        let (path, tags) = (path.to_string(), tags.clone());
        std::thread::spawn(move || {
            let Ok(bridge) = bridge() else { return };
            if let Some((server, body)) = on_server {
                let outcome = match bridge.host.send_server(&server, "library/copy-in", body) {
                    Ok(answer) => crate::landing::copied_in(&answer),
                    Err(why) => crate::landing::copied(CopyResult::Failed, why),
                };
                let sent = bridge.host.input(Input::Done(Done { id, outcome }));
                bridge.deliver(sent);
                return;
            }
            let source = match (source, from_server) {
                (Some(source), _) => Ok(Some(source)),
                (None, Some((from, song))) => bridge.server_file(&from, &song).map(|file| Some(Source::Path(file))),
                (None, None) => Ok(None),
            };
            let host = &bridge.host;
            let outcome = match (source, target) {
                (Err(why), _) => crate::landing::copied(CopyResult::Failed, why),
                (Ok(Some(source)), Some(LandsIn::Folder(target))) => {
                    crate::landing::land(&source, &target, &path, &tags, &covers)
                }
                (Ok(Some(source)), Some(LandsIn::Library(server))) => {
                    crate::landing::land_aside(&source, &aside, &path, &tags, &covers, |file| {
                        uploaded_landing(host, &server, &path, file)
                    })
                }
                (Ok(Some(source)), Some(LandsIn::ServerFolder(root))) => {
                    crate::landing::land_aside(&source, &aside, &path, &tags, &covers, |file| {
                        put_landing(host, &root, &path, file)
                    })
                }
                (Ok(Some(source)), Some(LandsIn::Ipod(root, staging))) => {
                    let outcome = crate::landing::land(&source, &staging, &path, &tags, &covers);
                    if matches!(
                        outcome,
                        Outcome::Copied {
                            result: CopyResult::Added,
                            ..
                        }
                    ) {
                        held(&bridge.staged).entry(root).or_default().push(path.clone());
                    }
                    outcome
                }
                _ => crate::landing::copied(CopyResult::Failed, "its folder is not open"),
            };
            let _ = std::fs::remove_dir_all(&aside);
            let sent = bridge.host.input(Input::Done(Done { id, outcome }));
            bridge.deliver(sent);
        });
    }

    /// Files dropped from the system: the drop's dialog opens at once, and their songs are read for it
    /// on a thread of their own.
    fn drop_files(&self, paths: Vec<String>) {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        self.tell(Intent::DropStarted);
        std::thread::spawn(move || {
            let first = NEXT.fetch_add(1 << 20, Ordering::Relaxed);
            let (handles, songs, left_out) = crate::landing::read_dropped(&paths, first);
            let Ok(bridge) = bridge() else { return };
            {
                let mut dropped = held(&bridge.dropped);
                dropped.clear();
                dropped.extend(handles);
            }
            bridge.tell(Intent::DropRead {
                songs,
                left_out,
                error: None,
            });
        });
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

    /// A queue's track as a file of this device: a folder's, at once; a server's, once it can be
    /// played (on a thread of its own; the player hears when it is here): kept already, or as it
    /// downloads (a computer), or at its address (a phone: Media3 streams it, as the page's player).
    fn file_of(&self, root: &str, track: &str) -> File {
        // An iPod's song: its file on its drive, where its database says it is.
        if let Some(drive) = held(&self.ipods).get(root) {
            return match jackbird_core::Root::open(drive).and_then(|drive| drive.resolve(track)) {
                Ok(at) if at.is_file() => File::Here(at),
                _ => File::Missing,
            };
        }
        let folder = held(&self.folders).get(root).cloned();
        if let Some(folder) = folder {
            // A phone's folder's file is played at its `content://` address.
            return match folder.media(track) {
                Ok(at) => File::Here(PathBuf::from(at)),
                Err(_) => File::Missing,
            };
        }
        if !held(&self.servers).contains_key(root) {
            return File::Missing;
        }
        let to = self.song_file(root, track);
        if to.is_file() {
            return File::Here(to);
        }
        // Media3, on Android, streams it from its address; else (the desktop's player, and
        // jackbird's own on Android, M0) it is downloaded and played from its file as it comes.
        let streams = cfg!(target_os = "android") && self.playing.streams();
        let key = format!("{root}:{track}");
        let ready = held(&self.ready)
            .get(&key)
            .filter(|(at, since)| since.elapsed() < READY_KEPT && (streams || !is_address(at)))
            .map(|(at, _)| at.clone());
        if let Some(at) = ready {
            return File::Here(at);
        }
        let (root, track) = (root.to_string(), track.to_string());
        if streams {
            if held(&self.fetching).insert(key.clone()) {
                std::thread::spawn(move || {
                    let Ok(bridge) = bridge() else { return };
                    let got = bridge.host.server_song_url(&root, &track);
                    held(&bridge.fetching).remove(&key);
                    match got {
                        Some(Ok(url)) => {
                            held(&bridge.ready).insert(key.clone(), (PathBuf::from(url), std::time::Instant::now()));
                            bridge.playing.arrived(&key);
                        }
                        Some(Err(why)) => bridge.playing.lost(&key, why),
                        None => bridge.playing.lost(&key, "its server's music is closed".into()),
                    }
                });
            }
        } else if !held(&self.fetching).contains(&key) {
            std::thread::spawn(move || {
                if let Ok(bridge) = bridge() {
                    bridge.download(&root, &track);
                }
            });
        }
        File::Coming
    }

    /// A server's song downloaded where the player keeps it, played from its file as it comes:
    /// the player hears it is here once its first bytes are, and `jackbird-audio` reads the rest
    /// as it comes, and why, if it never does. None when it is downloading already.
    fn download(&self, root: &str, track: &str) -> Option<Result<PathBuf, String>> {
        use jackbird_ui_engine_host::server_root::Downloading;
        let key = format!("{root}:{track}");
        if !held(&self.fetching).insert(key.clone()) {
            return None;
        }
        let to = self.song_file(root, track);
        let mut arrival: Option<jackbird_audio::Arrival> = None;
        let mut told = false;
        let got = self.host.server_song(root, track, &to, &mut |going| match going {
            Downloading::Started { file, length } => {
                arrival = Some(jackbird_audio::coming(file, length).going_to(&to));
                held(&self.ready).insert(key.clone(), (file.to_path_buf(), std::time::Instant::now()));
            }
            Downloading::Wrote(written) => {
                if let Some(arrival) = &arrival {
                    arrival.wrote(written);
                }
                if !told && written >= FIRST_BYTES {
                    told = true;
                    self.playing.arrived(&key);
                }
            }
        });
        held(&self.ready).remove(&key);
        held(&self.fetching).remove(&key);
        let got = got.unwrap_or_else(|| Err("its server's music is closed".into()));
        match &got {
            Ok(_) => {
                if let Some(arrival) = arrival {
                    arrival.ended(Ok(()));
                }
                if !told {
                    self.playing.arrived(&key);
                }
            }
            Err(why) => {
                // A song playing as it came fails as it reads on.
                if let Some(arrival) = arrival {
                    arrival.ended(Err(why.clone()));
                }
                if !told {
                    self.playing.lost(&key, why.clone());
                }
            }
        }
        Some(got)
    }

    /// A server's song, its file where the player keeps it: downloaded first if it is not there,
    /// or once the download going (to play it) is done, not twice.
    fn server_file(&self, root: &str, path: &str) -> Result<PathBuf, String> {
        let to = self.song_file(root, path);
        loop {
            if to.is_file() {
                return Ok(to);
            }
            if let Some(got) = self.download(root, path) {
                return got;
            }
            std::thread::sleep(std::time::Duration::from_millis(200));
        }
    }

    /// Where a server's songs are downloaded (and songs landing on one are written aside).
    fn songs_folder(&self) -> PathBuf {
        held(&self.songs)
            .clone()
            .unwrap_or_else(|| std::env::temp_dir().join("jackbird-songs"))
    }

    /// Where songs dropped or copied on an iPod's tab are staged before they are sent to it.
    fn staging_of(&self, root: &str) -> PathBuf {
        self.songs_folder().join(format!("ipod-staged-{root}"))
    }

    /// The songs staged for an iPod sent to its Apple library (the page's `sendStaged`: its drop
    /// always goes there), on a thread of its own; its staging let go, its tab read again when it
    /// shows that library. How many, in [`Outcome::Sent`].
    #[cfg(not(target_os = "android"))]
    fn send_staged(&self, id: u64, root: &str, any: bool) {
        let staged = held(&self.staged).remove(root).unwrap_or_default();
        let staging = self.staging_of(root);
        let drive = held(&self.ipods).get(root).cloned();
        std::thread::spawn(move || {
            let Ok(bridge) = bridge() else { return };
            let outcome = match drive {
                _ if !any || staged.is_empty() => Outcome::Sent { count: 0 },
                None => Outcome::Failed {
                    code: "gone".into(),
                    message: "the iPod's tab is closed".into(),
                },
                Some(drive) => {
                    let files: Vec<PathBuf> = staged.iter().map(|path| staging.join(path)).collect();
                    match crate::api::ipod::send_staged(&drive, &files) {
                        Ok(count) => Outcome::Sent { count },
                        Err(message) => Outcome::Failed {
                            code: "ipod".into(),
                            message,
                        },
                    }
                }
            };
            let _ = std::fs::remove_dir_all(&staging);
            let sent = bridge.host.input(Input::Done(Done { id, outcome }));
            bridge.deliver(sent);
        });
    }

    /// Where a server's song is downloaded: a name of its own (its root and path hashed), its
    /// extension kept (the player knows a file by it).
    fn song_file(&self, root: &str, track: &str) -> PathBuf {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        (root, track).hash(&mut hasher);
        let extension = Path::new(track)
            .extension()
            .map(|extension| extension.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        self.songs_folder()
            .join(format!("{:016x}.{extension}", hasher.finish()))
    }

    /// A tab closed: remembered first among the closed lately, and the list sent to the app.
    fn remember_closed(&self, label: String, saved: String) {
        let list = held(&self.recent)
            .as_ref()
            .and_then(|recent| recent.remember(crate::recent::Closed { label, saved }).ok());
        if let Some(list) = list {
            self.send_recent(list);
        }
    }

    /// A folder opened (or one that could not be): no longer among the closed lately.
    fn forget_closed(&self, saved: &str) {
        let list = held(&self.recent)
            .as_ref()
            .and_then(|recent| recent.forget(saved).ok().flatten());
        if let Some(list) = list {
            self.send_recent(list);
        }
    }

    fn send_recent(&self, list: Vec<crate::recent::Closed>) {
        let _ = self.patches.add(vec![LibraryPatch::Recent {
            closed: list.into_iter().map(ClosedRoot::from).collect(),
        }]);
    }

    /// Adds the music on a server as a root (in front, or behind as a session restores): its
    /// library (one's own, or someone's shared with one), or a folder of its machine. Its effects
    /// are asked there by the host.
    fn add_served(&self, served: Served, label: String, kept: Option<KeptRoot>, activate: bool) -> String {
        // Open already (a session restored it, the person opened it before): that tab.
        if kept.is_none() {
            let open = held(&self.servers)
                .iter()
                .find(|(_, one)| **one == served)
                .map(|(id, _)| id.clone());
            if let Some(id) = open {
                if activate {
                    self.tell(Intent::SelectRoot { root: id.clone() });
                }
                return id;
            }
        }
        let id = kept.as_ref().map_or_else(made_id, |kept| kept.id.clone());
        let label = kept.as_ref().map_or(label, |kept| kept.label.clone());
        let caps = match &served {
            Served::Library { server, shelf } => {
                self.host.on_server(id.clone(), server, *shelf);
                Caps {
                    listed: true,
                    family: true,
                    shared: shelf.is_some(),
                    ..Caps::default()
                }
            }
            // Read as a folder of this device is, one song at a time.
            // Its songs can be added to one's own music there (the server copies them).
            Served::Folder { server, path } => {
                self.host.on_server_folder(id.clone(), server, path);
                Caps {
                    served: true,
                    ..Caps::default()
                }
            }
        };
        held(&self.servers).insert(id.clone(), served.clone());
        self.forget_closed(&served.mark());
        let sent = self.host.input(Input::Intent(Intent::AddRoot {
            id: Some(id.clone()),
            label,
            caps,
            view: kept.as_ref().map(|kept| kept.view),
            expanded_albums: kept.as_ref().map_or_else(Vec::new, |kept| kept.expanded_albums.clone()),
            active_row_key: kept.and_then(|kept| kept.active_row_key),
            activate,
        }));
        self.deliver(sent);
        // A library's plays are counted there, and one's own acts on its songs asked there.
        if let Served::Library { server, shelf } = served {
            self.tell(Intent::RootOnServer {
                root: id.clone(),
                server,
                shelf,
            });
        }
        id
    }

    /// Opens a folder natively and adds it as a root (in front, or behind as a session restores).
    fn add_folder(&self, path: &str, kept: Option<KeptRoot>, activate: bool) -> Result<String, String> {
        // A folder from Android's picker is a `content://` tree, reached through the app's plugin.
        let root = if path.starts_with("content://") {
            crate::tree::PhoneTree::open(path)
                .map(|tree| jackbird_core::Root::tree(Arc::new(tree)))
                .map_err(|error| error.to_string())?
        } else {
            jackbird_core::Root::open(path).map_err(|error| error.to_string())?
        };
        let id = kept.as_ref().map_or_else(made_id, |kept| kept.id.clone());
        let label = kept.as_ref().map_or_else(|| root.name(), |kept| kept.label.clone());
        self.host.native(id.clone(), root.clone());
        held(&self.paths).insert(id.clone(), path.to_string());
        self.forget_closed(path);
        held(&self.folders).insert(id.clone(), root);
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

impl Bridge {
    /// Adds an iPod as a tab in front, or shows its tab when it is open: its root's id. Its Apple
    /// library (answered from its database by the host), or its Rockbox library (`rockbox`: its
    /// drive's music files, read as a folder's).
    #[cfg(not(target_os = "android"))]
    pub(crate) fn add_ipod(&self, drive: &Path, label: String, rockbox: bool) -> Result<String, String> {
        let open = held(&self.ipods)
            .iter()
            .find(|(_, at)| at.as_path() == drive)
            .map(|(id, _)| id.clone());
        if let Some(id) = open {
            self.tell(Intent::SelectRoot { root: id.clone() });
            return Ok(id);
        }
        let id = made_id();
        self.ipod_library(&id, drive, label, rockbox)?;
        Ok(id)
    }

    /// The tab `id` shows the iPod at `drive`'s Apple library, or its Rockbox library (the foot's
    /// switch, P7 step 7c): its source told to the host, then the tab read again from it, its view
    /// and its name kept.
    #[cfg(not(target_os = "android"))]
    pub(crate) fn ipod_library(&self, id: &str, drive: &Path, label: String, rockbox: bool) -> Result<(), String> {
        if rockbox {
            self.host.on_rockbox(id.to_owned(), drive, label.clone())?;
        } else {
            self.host.on_ipod(id.to_owned(), drive);
        }
        held(&self.ipods).insert(id.to_owned(), drive.to_path_buf());
        if rockbox {
            held(&self.ipod_rockbox).insert(id.to_owned());
        } else {
            held(&self.ipod_rockbox).remove(id);
        }
        let sent = self.host.input(Input::Intent(Intent::AddRoot {
            id: Some(id.to_owned()),
            label,
            caps: Caps {
                bulk: true,
                read_only: true,
                ipod: true,
                ipod_apple: !rockbox,
                all_tracks: !rockbox,
                ..Caps::default()
            },
            view: None,
            expanded_albums: Vec::new(),
            active_row_key: None,
            activate: true,
        }));
        self.deliver(sent);
        Ok(())
    }

    /// A root's tab's name, as the engine last said it.
    pub(crate) fn label_of(&self, root: &str) -> Option<String> {
        held(&self.labels).get(root).cloned()
    }
}

/// A new root's id, unique across runs: a restored root keeps its id, a new one must not take it.
fn made_id() -> String {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_millis());
    format!("flutter-{now}-{}", NEXT.fetch_add(1, Ordering::Relaxed))
}

/// Whether a song's place is an address (a server's, for Media3 to stream), not a file.
fn is_address(at: &Path) -> bool {
    at.to_str()
        .is_some_and(|at| at.starts_with("http://") || at.starts_with("https://"))
}

pub(crate) fn bridge() -> Result<&'static Arc<Bridge>, String> {
    BRIDGE.get().ok_or_else(|| "the library is not started".into())
}

/// The formats the USB DAC takes bit-perfect, as the player sounding was told last ("": none, or
/// the library not started).
pub(crate) fn dac_offers() -> String {
    bridge().map(|bridge| bridge.playing.dac_offers()).unwrap_or_default()
}

/// Starts the library (once): every change to its view models goes to `patches`. Its first batch
/// is empty and says the library answers from now on: each call runs on a thread of the bridge's
/// pool, so one Dart makes after this one may run before it, and would find no library (Dart waits
/// for that batch, `LibraryModel.started`). Started again, the new stream gets that batch alone.
pub fn start_library(patches: StreamSink<Vec<LibraryPatch>>) {
    let mut fresh = Some(patches);
    let bridge = BRIDGE.get_or_init(|| {
        let patches = fresh.take().expect("taken once");
        let started: Arc<OnceLock<Arc<Bridge>>> = Arc::new(OnceLock::new());
        let later = Arc::clone(&started);
        let host = LibraryHost::start(move |sent| {
            if let Some(bridge) = later.get() {
                bridge.deliver(sent);
            }
        });
        // Whether the phone charges, if Dart said it before the library started.
        host.charging(*CHARGING.lock().unwrap_or_else(|poisoned| poisoned.into_inner()));
        let files: Files = Box::new(|root, track| match bridge() {
            Ok(bridge) => bridge.file_of(root, track),
            Err(_) => File::Missing,
        });
        let tell: Tell = Box::new(|intent| {
            if let Ok(bridge) = bridge() {
                bridge.tell(intent);
            }
        });
        // The phone's player when Dart hands it calls (Android); else the desktop's.
        #[cfg(not(target_os = "android"))]
        let playing = if crate::api::phone::listened() {
            Playing::with(crate::api::phone::sound, files, tell)
        } else {
            Playing::start(crate::api::player::outputs(), files, tell)
        };
        #[cfg(target_os = "android")]
        let playing = Playing::with(crate::api::phone::switched, files, tell);
        let bridge = Arc::new(Bridge {
            host,
            patches,
            order: Mutex::new(Order {
                next: 1,
                waiting: BTreeMap::new(),
            }),
            keeping: Mutex::new(None),
            paths: Mutex::new(HashMap::new()),
            folders: Mutex::new(HashMap::new()),
            covers: Mutex::new(None),
            playing,
            playback: Mutex::new(None),
            dropped: Mutex::new(HashMap::new()),
            servers: Mutex::new(HashMap::new()),
            songs: Mutex::new(None),
            fetching: Mutex::new(HashSet::new()),
            ready: Mutex::new(HashMap::new()),
            recent: Mutex::new(None),
            labels: Mutex::new(HashMap::new()),
            ipods: Mutex::new(HashMap::new()),
            ipod_libraries: Mutex::new(None),
            ipod_rockbox: Mutex::new(HashSet::new()),
            staged: Mutex::new(HashMap::new()),
        });
        let _ = started.set(Arc::clone(&bridge));
        bridge
    });
    let _ = match fresh {
        Some(again) => again.add(Vec::new()),
        None => bridge.patches.add(Vec::new()),
    };
}

/// Opens a folder of this device as a tab in front, read natively: its root's id.
pub fn open_library_folder(path: String) -> Result<String, String> {
    bridge()?.add_folder(&path, None, true)
}

/// Opens the music on a server as a tab in front: one's own (`shelf` none), or someone's shared
/// with one; named `label`. Its id.
pub fn open_server_library(server: String, shelf: Option<u64>, label: String) -> Result<String, String> {
    Ok(bridge()?.add_served(Served::Library { server, shelf }, label, None, true))
}

/// A folder of a server's machine (by its path there), opened there (an owner's choice: the
/// service keeps it open for everyone) and as a tab in front, named as the server names it: its
/// root's id.
pub fn open_server_folder(server: String, path: String) -> Result<String, String> {
    let bridge = bridge()?;
    let opened = bridge
        .host
        .send_server(&server, "roots", serde_json::json!({ "path": path }))?;
    let path = opened["path"].as_str().unwrap_or(&path).to_string();
    let label = opened["name"].as_str().unwrap_or_default().to_string();
    Ok(bridge.add_served(Served::Folder { server, path }, label, None, true))
}

/// A folder a server has open already, as a tab named `label` (in front when `activate`): its
/// root's id.
pub fn show_server_folder(server: String, path: String, label: String, activate: bool) -> Result<String, String> {
    Ok(bridge()?.add_served(Served::Folder { server, path }, label, None, activate))
}

/// A folder of a server's machine, by its path there, and its name.
pub struct ServerFolder {
    pub path: String,
    pub name: String,
}

/// The folders a server has open (its owners opened them for everyone), with the session kept
/// for it.
pub fn server_folders(server: String) -> Result<Vec<ServerFolder>, String> {
    let answer = bridge()?.host.ask_server(&server, "roots")?;
    Ok(folders_in(&answer))
}

fn folders_in(answer: &serde_json::Value) -> Vec<ServerFolder> {
    answer
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|folder| {
            Some(ServerFolder {
                path: folder["path"].as_str()?.to_string(),
                name: folder["name"].as_str().unwrap_or_default().to_string(),
            })
        })
        .collect()
}

/// A folder of a server's machine, as its dialog shows it: its path, its parent (none at the
/// top), its folders.
pub struct MachineFolder {
    pub path: String,
    pub parent: Option<String>,
    pub folders: Vec<ServerFolder>,
}

/// The folders in a folder of a server's machine (its owners'), the person's home there when no
/// path is given (`folders`).
pub fn machine_folder(server: String, path: Option<String>) -> Result<MachineFolder, String> {
    let asked = match &path {
        Some(path) => format!("folders?path={}", jackbird_ui_engine_host::server_root::encode(path)),
        None => "folders".to_string(),
    };
    let answer = bridge()?.host.ask_server(&server, &asked)?;
    Ok(MachineFolder {
        path: answer["path"].as_str().unwrap_or_default().to_string(),
        parent: answer["parent"].as_str().map(str::to_string),
        folders: folders_in(&answer["folders"]),
    })
}

/// A tab closed lately opened again, as a restart would (`saved` as `Recent` gave it), named
/// `label`: its root's id. One that cannot be (moved, its permission gone) is no longer offered.
pub fn reopen_recent(saved: String, label: String) -> Result<String, String> {
    let bridge = bridge()?;
    if let Some(served) = Served::of_mark(&saved) {
        return Ok(bridge.add_served(served, label, None, true));
    }
    bridge
        .add_folder(&saved, None, true)
        .inspect_err(|_| bridge.forget_closed(&saved))
}

/// "Add music" (P7 steps 5 and 6d): the songs among the files and folders picked (`paths`) added
/// to the tab `root`, each where it was in what was picked: copied into a folder of this device or
/// of a server's machine (a file of that name there left as it is), or uploaded to one's own music
/// on a server. How far it is told to `progress` as it goes, its report last; the tab is read
/// again after.
pub fn add_music(root: String, paths: Vec<String>, progress: StreamSink<AddProgress>) -> Result<(), String> {
    use crate::adding::{Destination, ToLibrary, ToServerFolder};
    let bridge = bridge()?;
    let folder = held(&bridge.folders).get(&root).cloned();
    let served = held(&bridge.servers).get(&root).cloned();
    let mut into: Box<dyn Destination + Send> = match (folder, served) {
        (Some(folder), _) => Box::new(folder),
        (None, Some(Served::Library { server, shelf: None })) => Box::new(ToLibrary {
            host: bridge.host.clone(),
            server,
        }),
        (None, Some(Served::Folder { .. })) => Box::new(ToServerFolder {
            host: bridge.host.clone(),
            root: root.clone(),
        }),
        _ => return Err("its folder is not open".into()),
    };
    std::thread::spawn(move || {
        let songs = crate::adding::songs_picked(&paths);
        crate::adding::add_songs(&mut *into, &songs, &mut |now| {
            let _ = progress.add(AddProgress::from(now));
        });
        if let Ok(bridge) = self::bridge() {
            bridge.tell(Intent::RefreshRoot { root });
        }
    });
    Ok(())
}

/// How often a folder imported is asked how far it is (the page's).
const IMPORT_ASKED_EVERY: std::time::Duration = std::time::Duration::from_millis(400);

/// A folder of the server's machine (`path` there) imported into one's own music, the tab `root`
/// (its owners, as the page's `importMachineFolder`): started, then asked how far it is every 400
/// ms until it ends, each told to `progress`; last its report, or why it stopped. The tab is read
/// again after.
pub fn import_server_folder(root: String, path: String, progress: StreamSink<AddProgress>) -> Result<(), String> {
    let bridge = bridge()?;
    let served = held(&bridge.servers).get(&root).cloned();
    let Some(Served::Library { server, shelf: None }) = served else {
        return Err("its music is not open".into());
    };
    let host = bridge.host.clone();
    let mut state = host.send_server(&server, "library/import", serde_json::json!({ "path": path }))?;
    std::thread::spawn(move || {
        loop {
            let now = AddProgress::from(crate::adding::importing(&state));
            let ended = !state["running"].as_bool().unwrap_or(false);
            let _ = progress.add(now);
            if ended {
                break;
            }
            std::thread::sleep(IMPORT_ASKED_EVERY);
            match host.ask_server(&server, "library/import") {
                Ok(next) => state = next,
                Err(why) => {
                    let ended = crate::adding::Copying {
                        error: Some(why),
                        ..crate::adding::Copying::default()
                    };
                    let _ = progress.add(AddProgress::from(ended));
                    break;
                }
            }
        }
        if let Ok(bridge) = self::bridge() {
            bridge.tell(Intent::RefreshRoot { root });
        }
    });
    Ok(())
}

/// Where songs added to one's own music come from: someone's music shared with one (their id),
/// or a folder of the server's machine (its path there).
enum Adopting {
    Shelf(u64),
    Folder(String),
}

/// Songs at `paths` added to one's own music on `server`: how many were added (none: all there
/// already), or why not.
fn adopted(host: &LibraryHost, server: &str, how: &Adopting, paths: &[String]) -> Result<u32, String> {
    match how {
        Adopting::Shelf(shelf) => {
            let answer = host.send_server(
                server,
                "library/adopt",
                serde_json::json!({ "shelf": shelf, "paths": paths }),
            )?;
            Ok(answer["added"].as_u64().unwrap_or(0) as u32)
        }
        Adopting::Folder(folder) => {
            let mut added = 0;
            for path in paths {
                let body = serde_json::json!({ "root": folder, "path": path, "to": path });
                let answer = host.send_server(server, "library/copy-in", body)?;
                match answer["result"].as_str() {
                    Some("added" | "suggested") => added += 1,
                    Some("existing") => {}
                    _ => return Err(answer["why"].as_str().unwrap_or_default().to_string()),
                }
            }
            Ok(added)
        }
    }
}

/// A song landed aside, uploaded to one's own music on `server` as `path`: added (or kept as a
/// suggestion beside the same song with other tags), there already, or why not.
fn uploaded_landing(host: &LibraryHost, server: &str, path: &str, file: &Path) -> Outcome {
    use crate::adding::Became;
    use crate::landing::copied;
    match host.upload_song(server, path, file, &mut |_| {}) {
        Ok(answer) => match crate::adding::uploaded(&answer) {
            Ok(Became::Existing) => copied(CopyResult::Existing, ""),
            Ok(Became::Added | Became::Suggested) => copied(CopyResult::Added, ""),
            Err(left) => copied(CopyResult::Failed, left.why),
        },
        Err(refused) => copied(CopyResult::Failed, refused.message),
    }
}

/// A song landed aside, written into the folder of a server's machine that is the tab `root`, at
/// `path` (made free already).
fn put_landing(host: &LibraryHost, root: &str, path: &str, file: &Path) -> Outcome {
    use crate::landing::copied;
    let bytes = match std::fs::read(file) {
        Ok(bytes) => bytes,
        Err(error) => return copied(CopyResult::Failed, error.to_string()),
    };
    match host.put_on_server(root, path, bytes, false) {
        Some(Ok(_)) => copied(CopyResult::Added, ""),
        Some(Err(refused)) => copied(CopyResult::Failed, refused.message),
        None => copied(CopyResult::Failed, "its folder is not open"),
    }
}

/// Someone's music shared with one on a server: whose (their id, the shelf) and their name.
pub struct SharedShelf {
    pub shelf: u64,
    pub name: String,
}

/// The music shared with one on a server (with the session kept for it).
pub fn library_shelves(server: String) -> Result<Vec<SharedShelf>, String> {
    let answer = bridge()?.host.ask_server(&server, "library/shelves")?;
    Ok(answer
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|shelf| {
            Some(SharedShelf {
                shelf: shelf["shelf"].as_u64()?,
                name: shelf["name"].as_str().unwrap_or_default().to_string(),
            })
        })
        .collect())
}

/// The server machine's load and temperatures as the page shows them to its owners
/// (`server-details.html`): the CPU's, each GPU's, the sensors worth showing.
pub struct MachineShown {
    /// The CPU's load, 0 to 100.
    pub cpu_percent: f64,
    /// It, written in the person's language ("23 %").
    pub cpu_text: String,
    pub cpu_cores: u32,
    /// Its name (empty when not told).
    pub cpu_name: String,
    /// Busy: its bar in the accent.
    pub cpu_hot: bool,
    pub gpus: Vec<GpuShown>,
    pub sensors: Vec<SensorShown>,
}

/// A GPU: its load (none when not told) and temperature, written.
pub struct GpuShown {
    pub name: String,
    pub percent: Option<f64>,
    pub percent_text: String,
    pub celsius_text: String,
    /// Busy or hot.
    pub hot: bool,
}

/// A temperature sensor, written.
pub struct SensorShown {
    pub label: String,
    pub celsius_text: String,
    /// Hot.
    pub hot: bool,
}

/// The server machine's reading (`GET /api/machine`, owners), in `language`; none when the answer
/// is not one (an older service's).
pub fn server_machine(server: String, language: String) -> Result<Option<MachineShown>, String> {
    let answer = bridge()?.host.ask_server(&server, "machine")?;
    Ok(crate::machine::shown(&answer, &language))
}

/// The session is kept in `file` from now on; what it holds is reopened first (each folder still
/// there, behind the others) and the one kept in front put back there: the ids reopened.
pub fn restore_library(file: String) -> Result<Vec<String>, String> {
    let bridge = bridge()?;
    let keeping = Keeping::new(&file);
    let kept = keeping.read();
    // The tabs closed lately, beside it: sent at once, for "Open".
    let recent = crate::recent::Recent::new(Path::new(&file).with_file_name("recent.json"));
    let closed = recent.read();
    *held(&bridge.recent) = Some(recent);
    bridge.send_recent(closed);
    *held(&bridge.ipod_libraries) = Some(Path::new(&file).with_file_name("ipod-libraries.json"));
    let mut reopened = Vec::new();
    let data = Path::new(&file).parent().map(Path::to_path_buf);
    *held(&bridge.covers) = data.as_ref().map(|folder| folder.join("covers"));
    bridge.host.covers_at(data.as_ref().map(|folder| folder.join("covers")));
    // A server's songs are downloaded afresh each run (one may have changed there since).
    if let Some(songs) = data.as_ref().map(|folder| folder.join("songs")) {
        let _ = std::fs::remove_dir_all(&songs);
        *held(&bridge.songs) = Some(songs);
    }
    for folder in kept.roots {
        // Music on a server: reopened as it was (asked there once someone is in).
        if let Some(served) = Served::of_mark(&folder.path) {
            reopened.push(bridge.add_served(served, String::new(), Some(folder.root), false));
            continue;
        }
        // A folder gone (unplugged, deleted) is not reopened: the next keep forgets it.
        if let Ok(id) = bridge.add_folder(&folder.path, Some(folder.root), false) {
            reopened.push(id);
        }
    }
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

/// The tempo of the song at `path` in the root `root` (P7 step 3: the edit dialog's "Calculate"),
/// worked out natively as the page works it out in the browser (`crate::bpm`): a whole number as
/// text, "" when no beat could be told. A folder's song is read where it is (a phone's through its
/// document provider); a server's is downloaded first, where the player would put it. Fails when
/// the file cannot be read or decoded. Runs on a thread of the bridge's, one song a call: the app
/// goes through them in turn, says how far it is, and can stop between two.
pub fn measure_bpm(root: String, path: String) -> Result<String, String> {
    let bridge = bridge()?;
    let extension = Path::new(&path)
        .extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_owned);
    let folder = held(&bridge.folders).get(&root).cloned();
    let file = if let Some(folder) = folder {
        folder.open_read(&path).map_err(|error| error.to_string())?
    } else if held(&bridge.servers).contains_key(&root) {
        let file = bridge.server_file(&root, &path)?;
        std::fs::File::open(&file).map_err(|error| error.to_string())?
    } else {
        return Err("its folder is not open".into());
    };
    crate::bpm::tempo(file, extension.as_deref())
}

/// A picture the app's crop drew (P7 step 3: a cover, an artist's picture), its pixels as RGBA
/// (the alpha left out), written as a JPEG at the quality of the page canvas's.
pub fn jpeg_of(rgba: Vec<u8>, width: u32, height: u32) -> Result<Vec<u8>, String> {
    jackbird_ui_engine_host::fetch::jpeg_of_rgba(&rgba, width, height).ok_or_else(|| "not a picture".into())
}

/// An artist's picture (a JPEG: `jpeg_of`) kept as a cover is (P7 step 3), under the name the
/// library gives a cover: in the folder's `.meta/covers/` where it can be written there (and
/// `.meta/` may be: `library_may_write`), else among the app's own covers (a server's music, a
/// folder only read). Its reference (`jackbird-cover:<name>`), for `ArtistPicture`.
pub fn keep_picture(root: String, jpeg: Vec<u8>) -> Result<String, String> {
    let bridge = bridge()?;
    let cover = jackbird_tags::Cover {
        data: jpeg,
        mime: "image/jpeg".into(),
    };
    let name = cover_name(&cover);
    let folder = held(&bridge.folders).get(&root).cloned();
    let at = format!("{COVERS_DIR}/{name}");
    if let Some(folder) = folder
        && (matches!(folder.stat(&at), Ok(Some(_)))
            || (bridge.host.writes_meta() && folder.write(&at, &cover.data).is_ok()))
    {
        return Ok(cover_ref(&name));
    }
    let kept = held(&bridge.covers).clone().ok_or("the app keeps no covers")?;
    std::fs::create_dir_all(&kept).map_err(|error| error.to_string())?;
    let file = kept.join(&name);
    if !file.is_file() {
        std::fs::write(&file, &cover.data).map_err(|error| error.to_string())?;
    }
    Ok(cover_ref(&name))
}

/// Files (or folders) dropped on the app from the system, by their paths: the drop's dialog opens
/// on the tab in front, and their songs' tags are read for it.
pub fn library_drop(paths: Vec<String>) -> Result<(), String> {
    bridge()?.drop_files(paths);
    Ok(())
}

/// Whether the folders' `.meta/` may be written.
pub fn library_may_write(may: bool) -> Result<(), String> {
    bridge()?.host.may_write(may);
    Ok(())
}

/// Whether the phone charges, as Dart last said (it may say so before the library starts).
static CHARGING: Mutex<Option<bool>> = Mutex::new(None);

/// Whether the phone charges (Android's battery, `jackbird/player/events`; none: not known): a phone
/// classifies its folders' songs only while it charges, unless the person says otherwise.
pub fn library_charging(charging: Option<bool>) {
    *CHARGING.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = charging;
    if let Ok(bridge) = bridge() {
        bridge.host.charging(charging);
    }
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

/// A song of the queue (`root:track`) as the phone's notification and lock screen show it (P7
/// step 9c), as the page sends it (`src/lib/player.ts`'s `songOf`): its track's title, artist and
/// album, and its cover as a data URL; none for a track of no open tab.
pub(crate) fn describe_song(key: &str) -> Option<crate::phone::Described> {
    let (root, track) = key.split_once(':')?;
    let bridge = bridge().ok()?;
    let tags = bridge
        .host
        .read_tracks(root, |tracks| {
            tracks
                .iter()
                .find(|held| held.id == track)
                .map(|held| held.metadata.clone())
        })
        .flatten()?;
    Some(crate::phone::Described {
        cover: tags
            .cover_data_url
            .as_deref()
            .and_then(|cover| cover_data_url(bridge, root, cover)),
        title: tags.title,
        artist: tags.artist,
        album: tags.album,
    })
}

/// A track's cover as a data URL: one already as it is; one held by reference (`jackbird-cover:`),
/// its picture read where `cover_file` finds it, else in a phone's folder's `.meta/covers/`.
fn cover_data_url(bridge: &Bridge, root: &str, cover: &str) -> Option<String> {
    if cover.starts_with("data:") {
        return Some(cover.to_owned());
    }
    let name = ref_name(Some(cover))?;
    let data = match cover_file(root.to_owned(), cover.to_owned()) {
        Some(file) => std::fs::read(file).ok()?,
        None => held(&bridge.folders)
            .get(root)?
            .read(&format!("{COVERS_DIR}/{name}"))
            .ok()?,
    };
    Some(cover_to_data_url(&WireCover {
        mime: cover_mime(name).to_owned(),
        data,
    }))
}
