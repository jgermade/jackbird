//! The library: the open folders ("roots"), their tracks and their `.meta/`, and how a root is
//! opened, read, kept up to date and closed. From `src/lib/roots.ts` and `src/lib/meta.ts`
//! (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, P2, step 1).
//!
//! Sans-IO, as the rest of the engine: an [`Input`] in, the [`Effect`]s for a host to run and the
//! [`Patch`]es for the interfaces out. A root is named in every effect by its id; the host keeps
//! what reaches it (a directory handle, a path, a server's client, an iPod) under that id. What
//! the host does around an effect stays the host's: the covers' bytes and their cache
//! (`lib/covers.ts`), whether this person may write the folder, the queue's tracks dropped when a
//! root is closed.

mod account;
mod classify;
mod delete;
mod dialog;
mod drops;
mod duplicates;
mod find;
mod lookup;
mod menus;
mod mine;
mod people;
mod player;
mod playlist;
mod preferences;
mod rename;
mod save;
mod server;
mod session;
mod shelf;
#[cfg(test)]
mod tests;
mod verify;

pub use account::{AccountAct, AccountView, KeyInfo, Me, Profile, SessionInfo, SignInStep, TokenUse};
pub use classify::{ClassifiedFound, ToClassify};
pub use delete::DeleteWay;
pub use dialog::{DialogTab, DialogView};
pub use drops::{
    CopyResult, CopyTab, CopyView, DropFailure, DropReport, DropSongView, DropTarget, DropView, DroppedSong,
    SongSource, TargetKind,
};
pub use duplicates::{DuplicateCopy, DuplicateSet, DuplicatesView};
pub use find::{GROUP_LIMIT, GroupKind, SEARCH_LIMIT, SearchGroup, SearchResult, SearchView};
pub use lookup::{
    COVER_MAX, Candidate, ChosenView, CoverState, LookupBusy, LookupCover, LookupView, PlanView, SOURCES,
};
pub use menus::{MenuAct, MenuFacts, MenuFor, MenuItem, Pane};
pub use mine::{LayerSuggestion, MineAct, MineView, MySettings, SongLayers};
pub use people::{Backups, Change, InstanceSettings, JobState, PeopleAct, PeopleView, SmtpShown, TrashedSong};
pub use player::{AHEAD, Closing, KeptPlayback, PlayerAct, QueueView, Replace, Resume, Sound, key_of};
pub use playlist::{PlaylistChoice, PlaylistDialogView, PlaylistMode};
pub use preferences::{
    Density, Look, PeakFall, Preferences, PreferencesChange, ShowView, SpectrumLook, Tone, preferences_of,
};
pub use rename::{Direction, Moved, RenameView};
pub use save::{SaveItem, Scope, Writing};
pub use server::{Disk, ServerAct, ServerView, ShareCandidate, SharingView, UpdateView, UpdateWay, UsageView};
pub use session::{Kept, KeptRoot};
pub use shelf::{AlbumView, DiscView, Group, How, ScopeView, Settings, ShelfPatch, ToPlay};
pub use verify::SumFound;

use crate::domain::cover::ref_name;
use crate::domain::formats::is_audio_file;
use crate::domain::js;
use crate::domain::lookup::{LookupField, LookupSource};
use crate::domain::m3u::{parse_m3u, playlist_name};
use crate::domain::metadata::reads_every_field;
use crate::domain::order::Repeat;
use crate::domain::quarantine::{QUARANTINE_DAYS, expired_in_quarantine, in_quarantine};
use crate::domain::queue::PlaybackQueue;
use crate::domain::rename::inferred_metadata;
use crate::domain::snapshot::{
    Covered, ScanResult, apply_covers_to, apply_scan_results_to, checksum_of, empty_snapshot, omit_records,
    parse_meta_snapshot, serialize_meta_snapshot,
};
use crate::domain::tracks::same_track_files;
use crate::domain::types::{
    AudioProps, Classification, LibraryView, MetaRecord, MetaSnapshot, Ordered, Playlist, TextField, Track,
    TrackMetadata,
};
use crate::text::Collator;
use crate::wire::Text;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};

/// How many files are inspected at once, where a source reads them one by one.
pub const READ_CONCURRENCY: usize = 6;

/// The time and chance, which the engine cannot read itself: `Date.now()` and
/// `crypto.getRandomValues` in the browser, the system's clock and random numbers natively.
pub trait Clock: Send {
    /// Milliseconds since 1970.
    fn now(&self) -> f64;
    /// Random bytes (a new track id's).
    fn random(&self, bytes: &mut [u8; 16]);
}

/// What a root's source can do, as the host tells it when the root is added.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct Caps {
    /// Tags in bulk, in batches (`scanTags`: the desktop app's, an iPod's): no file inspected alone.
    pub bulk: bool,
    /// A server's library: every song listed at once (`tracks`), none inspected alone.
    pub listed: bool,
    /// Read only (an iPod, Safari's and Firefox's picked folders): its quarantine is not purged.
    /// Whether `.meta/` can be written is the host's to find (the write fails, or is not tried).
    pub read_only: bool,
    /// Checksums worked out in bulk (`scanSums`: the desktop app's), for the verifier.
    pub sums: bool,
    /// An iPod: its quarantine is not purged.
    pub ipod: bool,
    /// An iPod's Apple library, in the desktop app: its songs can be taken off it.
    pub ipod_apple: bool,
    /// Every file walked is a track, whatever its name (an iPod's database's songs).
    pub all_tracks: bool,
    /// The family library (F3): each saves their own version of a song, and a save names the
    /// version it read (one changed since is refused).
    pub family: bool,
    /// Someone's music shared with one (SH-D6): one saves one's own version there.
    pub shared: bool,
    /// A folder of a server's machine, its songs to add to one's own music on that server (the
    /// service copies them: `adopt`, the owner, 2026-12-20).
    pub served: bool,
}

/// What the person did, or the host on their behalf.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(remote = "Self", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Intent {
    /// A root's source picked (or restored): its tracks shown from `.meta/`, then read. With the
    /// id of a root open already, that root is read again from its new source, keeping its view.
    AddRoot {
        /// Its id; none, the engine makes one.
        #[serde(default)]
        id: Option<String>,
        /// Its tab's name.
        label: String,
        /// What its source can do.
        #[serde(default)]
        caps: Caps,
        /// How it is listed; none, by album artist (a new source's).
        #[serde(default)]
        view: Option<LibraryView>,
        /// A restored root's open folders.
        #[serde(default)]
        expanded_albums: Vec<String>,
        /// A restored root's current row.
        #[serde(default)]
        active_row_key: Option<String>,
        /// Made the active root (true unless restoring a tab behind another).
        #[serde(default = "yes")]
        activate: bool,
    },
    /// A tab chosen: it is read again if its files changed.
    SelectRoot {
        /// The root.
        root: String,
    },
    /// A root put in front, or none, with nothing read again (the interface chose it otherwise:
    /// a session restored, a song shown).
    ActivateRoot {
        /// The root.
        root: Option<String>,
    },
    /// A root read again if its files changed (songs added from elsewhere).
    RefreshRoot {
        /// The root.
        root: String,
    },
    /// A root read again whatever changed (the library's rescan key); nothing while it is read.
    RescanRoot {
        /// The root.
        root: String,
    },
    /// A tab closed: its neighbour becomes active. Its songs in the queue leave it: unless `sure`,
    /// with some there, it is not closed but asked about first (`QueueView::closing`; the owner,
    /// 2026-12-20: "habría que advertir si quiere cerrar una pestaña que tiene alguna canción en la
    /// cola").
    CloseRoot {
        /// The root.
        root: String,
        /// Closed whatever its songs in the queue (the person said so, or nobody asked: a device
        /// gone).
        #[serde(default)]
        sure: bool,
    },
    /// The answer about the tab asked about (`QueueView::closing`): closed, or left open.
    AnswerClose {
        /// Close it.
        close: bool,
    },
    /// An artist's picture set (a cover's reference, as the page keeps the picture) or taken away.
    /// The interface writes `.meta/` after it ([`Intent::FlushMeta`]).
    ArtistPicture {
        /// The root.
        root: String,
        /// The artist, as named.
        artist: String,
        /// The picture, or none.
        #[serde(default)]
        picture: Option<String>,
    },
    /// Songs gone from a root behind the library's back (taken off an iPod): out of the list, the
    /// selection and the queue.
    TracksGone {
        /// The root.
        root: String,
        /// Their ids.
        tracks: Vec<String>,
    },
    /// Write a root's `.meta/` as it is now (after any write under way).
    FlushMeta {
        /// The root.
        root: String,
    },
    /// A track shown in its root: the root active, its folders open, the track the current row.
    ShowTrack {
        /// The root.
        root: String,
        /// The track.
        track: String,
        /// Shown in Details: the view's other folders or groups close.
        #[serde(default)]
        details: bool,
    },
    /// The interface's words and preferences the shelf is laid out with.
    Settings(Settings),
    /// A click on a track's box (Shift: `range`, from the anchor to it).
    Pick {
        /// The track.
        track: String,
        /// From the anchor to it.
        #[serde(default)]
        range: bool,
    },
    /// Tracks selected all (`on`) or none (a disc's box).
    PickMany {
        /// The tracks.
        tracks: Vec<String>,
        /// Selected, or not.
        on: bool,
    },
    /// Nothing selected.
    ClearSelection,
    /// A tree row made the current one (none: the whole root in Details).
    CurrentRow {
        /// Its key.
        row: Option<String>,
    },
    /// A folder's caret.
    ToggleFolder {
        /// The folder's path, or a group's key.
        folder: String,
    },
    /// A click on a row on a computer (`followRow`).
    FollowRow {
        /// Its key.
        row: String,
    },
    /// A tap on a folder's row on a phone.
    EnterLevel {
        /// Its key.
        row: String,
    },
    /// A tap on an open level's row on a phone.
    LeaveLevel {
        /// Its key.
        row: String,
        /// The current row stays as it is (the list going back a level, the sheet still on what was
        /// chosen), rather than the level holding it becoming current.
        #[serde(default)]
        keep: bool,
    },
    /// The active root listed another way.
    SetView {
        /// How.
        view: LibraryView,
    },
    /// A track's album or artist shown.
    GoToGroup {
        /// The track.
        track: String,
        /// Which.
        group: Group,
    },
    /// Whether a save is under way (the editor's): the verifier records nothing meanwhile.
    Saving {
        /// Under way.
        on: bool,
    },
    /// What the search looks for in the active root (empty: nothing).
    Search {
        /// What was typed.
        query: String,
    },
    /// A root's duplicates asked for (its dialog open), or no longer (none): while asked for,
    /// [`Patch::Duplicates`] says them, again whenever its tracks change.
    Duplicates {
        /// The root.
        #[serde(default)]
        root: Option<String>,
    },
    /// A key on the tree.
    TreeKey {
        /// The key, as the browser names it.
        key: String,
        /// With Shift.
        #[serde(default)]
        shift: bool,
        /// On a phone's levels.
        #[serde(default)]
        levels: bool,
    },
    /// The last session restored (its roots added): the one saved in front, put back there.
    /// From now on the engine says what to keep (`keep`).
    Restored {
        /// The root that was active.
        #[serde(default)]
        active: Option<String>,
    },
    /// Tags written into a root's files (`saveMetadata`): a job, which ends with
    /// [`Patch::JobDone`] under `job`.
    SaveTags {
        /// The page's number for it.
        job: u64,
        /// The root.
        root: String,
        /// Each track and the tags it is to have, in the order they are written.
        items: Vec<SaveItem>,
        /// In the family library: whose tags.
        #[serde(default)]
        scope: Scope,
    },
    /// The selection's dialog opened on a tab: on a track's menu's `track` when it is not
    /// selected, else on the selection; its form filled with what the tracks share.
    OpenDialog {
        /// The tab.
        tab: DialogTab,
        /// The track whose menu opened it.
        #[serde(default)]
        track: Option<String>,
    },
    /// The dialog closed.
    CloseDialog,
    /// Another of its tabs.
    DialogTab {
        /// The tab.
        tab: DialogTab,
    },
    /// The tracks it works on, given anew (renamed, or gone: none, the selection).
    DialogTargets {
        /// Their ids.
        targets: Option<Vec<String>>,
    },
    /// A field of the form typed into.
    EditField {
        /// Its name (`title`, `albumArtist`…).
        field: String,
        /// What it holds now.
        value: String,
    },
    /// A varied field's "Override" box.
    ConfirmField {
        /// Its name.
        field: String,
        /// Ticked.
        on: bool,
    },
    /// The "Compilation" box.
    SetCompilation {
        /// Ticked.
        on: bool,
    },
    /// The cover chosen (a data URL or a reference), or removed.
    SetCover {
        /// The picture.
        cover: Option<String>,
    },
    /// Whose tags a save changes, in the family library.
    SetScope {
        /// Whose.
        scope: Scope,
    },
    /// The BPMs to be worked out afresh.
    ClearBpms,
    /// A track's BPM worked out (by the audio: the host's).
    BpmFound {
        /// The track.
        track: String,
        /// Its BPM.
        bpm: String,
    },
    /// The Rename tab's pattern, as typed (the interface keeps it, and is not sent it back).
    RenamePattern {
        /// The pattern.
        pattern: String,
    },
    /// Which way the Rename tab works.
    RenameDirection {
        /// The way.
        direction: Direction,
    },
    /// Renames the dialog's tracks by the pattern: a job, ended by [`Patch::JobDone`].
    RenameTracks {
        /// Its number.
        job: u64,
    },
    /// Puts back the files the last renaming moved (`RenameView::undo`): a job, ended by
    /// [`Patch::JobDone`].
    UndoRename {
        /// Its number.
        job: u64,
    },
    /// Whether an iPod's root can be written (the interface finds it): songs can be dropped on it.
    IpodWritable {
        /// The root.
        root: String,
        /// It can.
        writable: bool,
    },
    /// The drop's patterns, as kept (sent when they load and as they are typed; not sent back).
    DropPatterns {
        /// Everyone's.
        pattern: String,
        /// The one the dropped names are read by.
        read_pattern: String,
        /// A compilation's.
        compilation_pattern: String,
    },
    /// Files dropped on the active root: the dialog opens while the interface reads them.
    DropStarted,
    /// The songs dropped, read.
    DropRead {
        /// Each song.
        songs: Vec<DroppedSong>,
        /// Files that are not songs (or could not be read).
        left_out: u32,
        /// Why they could not be read at all.
        #[serde(default)]
        error: Option<String>,
    },
    /// A tag typed for a song of the drop's dialog.
    DropTag {
        /// The song, by its place.
        index: u32,
        /// The tag.
        tag: TextField,
        /// What was typed.
        value: String,
    },
    /// The tags the songs lack, read from their dropped paths by the read pattern.
    ReadDropNames,
    /// The drop's dialog closed (not while its songs land).
    CloseDrop,
    /// Every song of the drop's dialog lands: a job, ended by [`Patch::JobDone`].
    ConfirmDrop {
        /// Its number.
        job: u64,
    },
    /// "Copy to…" asked for tracks of a root.
    AskCopy {
        /// The root.
        root: String,
        /// The tracks.
        tracks: Vec<String>,
        /// What they are called.
        label: String,
    },
    /// "Copy to…" closed.
    CloseCopy,
    /// "Copy to…": the tab chosen; the drop's dialog opens on it with the songs.
    CopyTo {
        /// The root.
        root: String,
    },
    /// Discogs' personal token, as kept (sent when it loads and changes; "": none).
    LookupToken {
        /// The token.
        token: String,
    },
    /// The lookup looks in a source or not (one at least stays).
    ToggleLookupSource {
        /// The source.
        source: LookupSource,
        /// Looked in.
        on: bool,
    },
    /// The album or the artist to look for, typed.
    LookupTerms {
        /// The album.
        #[serde(default)]
        album: Option<String>,
        /// The artist.
        #[serde(default)]
        artist: Option<String>,
    },
    /// Looks the album up.
    SearchReleases,
    /// A release found chosen: read whole and planned for the dialog's tracks.
    ChooseRelease {
        /// Its source.
        source: LookupSource,
        /// Its id there.
        id: String,
    },
    /// Back to the releases found.
    LeaveRelease,
    /// A field to write ticked or not.
    ToggleLookupField {
        /// The field.
        field: LookupField,
        /// Ticked.
        on: bool,
    },
    /// The ids to write ticked or not, all together.
    ToggleLookupIds {
        /// Ticked.
        on: bool,
    },
    /// The release's cover to write ticked or not.
    ToggleLookupCover {
        /// Ticked.
        on: bool,
    },
    /// Writes the fields ticked (step 1's save, under `job`).
    ApplyLookup {
        /// Its number.
        job: u64,
    },
    /// A row's menu (the ⋮ key) opened: [`Patch::Menu`] says its items.
    OpenMenu {
        /// What it is for.
        target: MenuFor,
        /// What only the interface knows yet.
        #[serde(default)]
        facts: MenuFacts,
    },
    /// An item of the menu open chosen.
    ChooseMenu {
        /// Its id.
        id: String,
    },
    /// What a row, a track, an album or a list stands for, dropped on the queue (the owner,
    /// 2026-12-17: "haz que se puedan arrastrar pistas desde biblioteca/detalles"): added at its
    /// end, as its menu's "Add to queue" (a selected track: the selection); with `at`, where it was
    /// let go (the owner, 2026-12-19: "al arrastrar una canción a la cola, se puede elegir dónde
    /// va?"): before the queue's `at`-th item, among the ones queued on purpose.
    DropOnQueue {
        /// What was dragged.
        target: MenuFor,
        /// Where in the queue, as a place among its items; none: its end.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        at: Option<i64>,
    },
    /// Deletes the dialog's tracks as their root does ([`DeleteWay`]): a job, ended by
    /// [`Patch::JobDone`].
    DeleteTracks {
        /// Its number.
        job: u64,
    },
    /// Writes the tags the dialog's tracks' names give (step 1's save, under `job`).
    ReadNames {
        /// Its number.
        job: u64,
    },
    /// A root's playlists read again among these files (a module's walk).
    LoadPlaylists {
        /// The root.
        root: String,
        /// Every file walked.
        files: Vec<String>,
    },
    /// A playlist made in a root from its tracks, in this order (none: refused when the name is
    /// empty or taken).
    CreatePlaylist {
        /// Its number, to wait for.
        job: Option<u64>,
        /// The root.
        root: String,
        /// Its name.
        name: String,
        /// The tracks it holds.
        tracks: Vec<String>,
    },
    /// Tracks added at the end of a playlist.
    AddToPlaylist {
        /// Its number, to wait for.
        job: Option<u64>,
        /// The root.
        root: String,
        /// The playlist.
        path: String,
        /// The tracks.
        tracks: Vec<String>,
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
    /// A track liked, or no longer: at the end of the root's liked songs (made on the first), or
    /// out of them.
    ToggleLike {
        /// Its number, to wait for.
        job: Option<u64>,
        /// The root.
        root: String,
        /// The track.
        track: String,
    },
    /// A list exported as a `.m3u8` file for the person.
    ExportList {
        /// The root.
        root: String,
        /// The file's name, without its extension.
        name: String,
        /// The tracks, in order.
        tracks: Vec<String>,
    },
    /// The playlist dialog opened.
    OpenPlaylistDialog {
        /// What it asks.
        mode: PlaylistMode,
        /// The root (saving the queue: the one offered; none: the active one).
        #[serde(default)]
        root: Option<String>,
        /// Adding: the tracks.
        #[serde(default)]
        tracks: Vec<String>,
        /// Renaming or deleting: the playlist.
        #[serde(default)]
        path: Option<String>,
        /// Its name.
        #[serde(default)]
        name: String,
        /// What the tracks are.
        #[serde(default)]
        label: String,
        /// In the queue's dialog.
        #[serde(default)]
        sub: bool,
    },
    /// The playlist dialog closed.
    ClosePlaylistDialog,
    /// The name typed in it (not sent back).
    PlaylistName {
        /// The name.
        name: String,
    },
    /// Saving the queue: the root chosen.
    PlaylistRoot {
        /// The root.
        root: String,
    },
    /// Its main key: a job; it closes when it went.
    SubmitPlaylist {
        /// Its number.
        job: u64,
    },
    /// Adding: one of the root's playlists chosen.
    AddToChosenPlaylist {
        /// Its number.
        job: u64,
        /// The playlist.
        path: String,
    },
    /// The form saved to the dialog's tracks: a job, as [`Intent::SaveTags`].
    SaveDialog {
        /// The page's number for it.
        job: u64,
    },
    /// Something played or queued: a tree row's, or what Details shows (from `track`).
    Play {
        /// The row.
        #[serde(default)]
        row: Option<String>,
        /// Details' track to start from.
        #[serde(default)]
        track: Option<String>,
        /// What to do with it.
        how: How,
    },
    /// The account's: who is using the service, signing in, one's own account (library/account.rs).
    Account {
        /// What is done.
        act: AccountAct,
        /// A job the interface waits on: ended once the act's requests are answered.
        #[serde(default)]
        job: Option<u64>,
    },
    /// The server's parts: sharing one's music, one's usage, updating the server
    /// (library/server.rs).
    Server {
        /// What is done.
        act: ServerAct,
    },
    /// One's own in the family library: favourites, a song's layers, one's history and settings
    /// (library/mine.rs).
    Mine {
        /// What is done.
        act: MineAct,
        /// A job the interface waits on: ended once the act's request is answered.
        #[serde(default)]
        job: Option<u64>,
    },
    /// A root's music is on a server (sent after `AddRoot` for a server's library): its plays are
    /// counted there, and one's own acts on its songs asked there.
    RootOnServer {
        /// The root.
        root: String,
        /// The server's address.
        server: String,
        /// Someone's music shared with one (their id); none, one's own.
        #[serde(default)]
        shelf: Option<u64>,
    },
    /// The people panel's: the people, email, sign-in's setup, the log, the trash and the
    /// backups (library/people.rs).
    People {
        /// What is done.
        act: PeopleAct,
        /// A job the interface waits on: ended once the act's request is answered.
        #[serde(default)]
        job: Option<u64>,
    },
    /// Tracks of a root played from the `at`-th, in place of the queue (an album or a list of
    /// Details, or them mixed): with `toggle`, the one playing pauses or resumes instead.
    PlayTracks {
        /// Their root.
        root: String,
        /// The tracks, in the order they play.
        tracks: Vec<String>,
        /// The one to start from.
        #[serde(default)]
        at: u32,
        /// The queue's name ("" for none).
        #[serde(default)]
        label: String,
        /// The one playing pauses or resumes.
        #[serde(default)]
        toggle: bool,
        /// In an order of chance, the queue named after no list (`at` and `label` unused).
        #[serde(default)]
        shuffle: bool,
    },
    /// A track of the queue chosen: it plays (the current one pauses or resumes).
    QueueAt {
        /// Its place.
        at: u32,
    },
    /// The next track began by itself (the player had it ahead): its place is current.
    QueueAdvanced {
        /// Its place.
        at: u32,
    },
    /// The next key.
    QueueNext,
    /// The previous key.
    QueuePrevious,
    /// The current track ended.
    TrackEnded,
    /// The repeat key: off, this track, the whole queue.
    TurnRepeat,
    /// The shuffle key: what is left mixed, all of it queued.
    ShuffleQueue,
    /// A track taken out of the queue (not the current one).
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
        #[serde(default)]
        queued: Option<bool>,
    },
    /// A track after the current one queued on purpose, or suggested, where it is.
    MarkInQueue {
        /// Its place.
        at: u32,
        /// Queued on purpose.
        queued: bool,
    },
    /// Every track after the current one out.
    ClearUpcoming,
    /// Every track before the current one out.
    ClearPlayed,
    /// The queue emptied: the music stops.
    ClearQueue,
    /// The answer about the disc waiting (none: nothing changes).
    AnswerReplace {
        /// Keep, save first, or replace.
        #[serde(default)]
        choice: Option<Replace>,
    },
    /// Whether the music plays, as the interface's player says.
    Playing {
        /// It plays.
        on: bool,
    },
    /// Play the loaded track (or the one loading, once in): no paused start is left.
    ResumeQueue,
    /// The current track loads paused.
    CueCurrent,
    /// The queue as another frame plays it.
    SetQueue {
        /// The queue (its name in `sourceLabel`).
        #[serde(default)]
        queue: Option<PlaybackQueue>,
        /// Its current track.
        #[serde(default)]
        index: u32,
        /// Repeat.
        #[serde(default)]
        repeat: Repeat,
    },
    /// The music the tab kept before a reload (the text a `keepPlayback` patch gave): it plays
    /// again, as far as its roots reopened, from where it was.
    RestorePlayback {
        /// The text kept (none: nothing).
        #[serde(default)]
        saved: Option<String>,
    },
    /// The preferences the interface kept, handed over once at start (`preferences_of` reads them):
    /// from then on they are sent (`preferences`) for it to keep.
    RestorePreferences {
        /// An object of the fields, as `preferences` sends them.
        #[serde(default)]
        saved: serde_json::Value,
    },
    /// Some preferences changed: the fields given.
    Prefer(PreferencesChange),
    /// The search kept as a smart list (2d), named as it is written.
    SaveSmartList,
    /// Where the player is in the track it holds (`root:track`), and the track's length (0 while
    /// unknown): what counts a play, and where the music is.
    TrackProgress {
        /// The track.
        key: String,
        /// Seconds into it.
        at: f64,
        /// Its length.
        length: f64,
    },
}
crate::tag_first::tag_first!(Intent);

fn yes() -> bool {
    true
}

/// An effect for the host, and the id its outcome comes back with.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Request {
    /// The id of its outcome ([`Done::id`]).
    pub id: u64,
    /// What to do.
    pub effect: Effect,
}

/// What the engine asks a host to do with a root's source.
/// Made, sent and dropped: its variants' sizes do not matter.
#[allow(clippy::large_enum_variant)]
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Effect {
    /// Read `.meta/mp3-manager.json`: [`Outcome::Meta`]. The host takes its covers by reference
    /// as it reads it (`internSnapshot`), and says whether it had to.
    ReadMeta {
        /// The root.
        root: String,
    },
    /// Every file under the root, with its size and date: [`Outcome::Walked`].
    Walk {
        /// The root.
        root: String,
    },
    /// Which of these covers are missing from `.meta/covers/`: [`Outcome::Missing`].
    MissingCovers {
        /// The root.
        root: String,
        /// The covers' names.
        names: Vec<String>,
    },
    /// A server's whole library: [`Outcome::Listed`].
    ListTracks {
        /// The root.
        root: String,
    },
    /// One file's checksums, size and date, and its tags unless its full checksum is still
    /// `known`: [`Outcome::Inspected`].
    Inspect {
        /// The root.
        root: String,
        /// The file.
        path: String,
        /// The full checksum the library has for it, when its record is whole.
        known: Option<String>,
    },
    /// These files' tags in bulk: [`Outcome::Tags`] in batches, the last one `done`.
    ScanTags {
        /// The root.
        root: String,
        /// The files.
        paths: Vec<String>,
    },
    /// Write `.meta/mp3-manager.json` (its covers first): [`Outcome::Finished`].
    WriteMeta {
        /// The root.
        root: String,
        /// The snapshot, as the file holds it.
        text: String,
    },
    /// Delete these files for good (the quarantine's expired songs). No outcome is waited for.
    Delete {
        /// The root.
        root: String,
        /// The files.
        paths: Vec<String>,
    },
    /// Read these playlist files as text: [`Outcome::Texts`], those that could not be read left
    /// out.
    ReadPlaylists {
        /// The root.
        root: String,
        /// The playlists' files.
        paths: Vec<String>,
    },
    /// Write a playlist's file (UTF-8 text): [`Outcome::Finished`].
    WritePlaylist {
        /// The root.
        root: String,
        /// The file.
        path: String,
        /// What it holds.
        text: String,
    },
    /// Delete a playlist's file: [`Outcome::Finished`].
    DeletePlaylist {
        /// The root.
        root: String,
        /// The file.
        path: String,
    },
    /// A file for the person to keep (an exported list). No outcome is waited for.
    Export {
        /// Its name.
        name: String,
        /// What it holds.
        text: String,
    },
    /// Wait this long: [`Outcome::Finished`] (the verifier's pauses).
    Wait {
        /// The root.
        root: String,
        /// How long, in milliseconds.
        ms: f64,
    },
    /// These files' checksums in bulk: [`Outcome::Sums`] in batches, the last one `done`.
    Sums {
        /// The root.
        root: String,
        /// The files.
        paths: Vec<String>,
    },
    /// These songs classified (RECORD/2026-12-15.song-classification.WIP.md, 1d): analysed where
    /// `.meta/analysis/` has no analysis of their audio, the tags they lack filled.
    /// [`Outcome::Classified`] in batches, the last one `done`.
    Classify {
        /// The root.
        root: String,
        /// The songs, with their audio's checksum.
        songs: Vec<ToClassify>,
    },
    /// The root is closed: nothing under it can be reached any more. No outcome is waited for.
    Release {
        /// The root.
        root: String,
    },
    /// Keep the session (each root's handle and grouping beside it), for a reload to reopen. No
    /// outcome is waited for.
    Keep {
        /// What to keep.
        session: Kept,
    },
    /// Write new tags into a file: [`Outcome::Saved`], the file as it is after, or
    /// [`Outcome::Failed`] with the tag engine's code.
    SaveTags {
        /// The root.
        root: String,
        /// The file.
        path: String,
        /// Its tags as the library holds them (only what changed is written).
        previous: TrackMetadata,
        /// Its tags as they are to be.
        metadata: TrackMetadata,
        /// In the family library: whose tags.
        scope: Scope,
        /// In the family library: the full checksum of the version read (a song changed since is
        /// refused, `stale`).
        expected: Option<String>,
    },
    /// Whether a file is there: [`Outcome::Stat`].
    Stat {
        /// The root.
        root: String,
        /// The file.
        path: String,
    },
    /// Make a folder (and those above it), where the source can: [`Outcome::Finished`].
    Mkdir {
        /// The root.
        root: String,
        /// The folder.
        path: String,
    },
    /// Move a file to a new path: [`Outcome::Finished`].
    Rename {
        /// The root.
        root: String,
        /// Its path.
        from: String,
        /// Its new path.
        to: String,
    },
    /// A song lands: its bytes with these tags, at `path` (a server's: where it asks; a folder's and
    /// a staging folder's: free). [`Outcome::Copied`].
    CopyIn {
        /// The root it lands on.
        root: String,
        /// Where its bytes are.
        song: SongSource,
        /// Where it lands.
        path: String,
        /// Its tags (and cover) as they will be.
        tags: TrackMetadata,
    },
    /// An iPod's songs staged sent to it (and the iPod read again), the staging let go:
    /// [`Outcome::Sent`]. With none staged, only let go.
    SendStaged {
        /// The iPod's root.
        root: String,
        /// Any was staged.
        any: bool,
    },
    /// Ask a database for JSON, after waiting `delay_ms` (its pace): [`Outcome::Fetched`].
    Fetch {
        /// The address.
        url: String,
        /// Its headers.
        headers: BTreeMap<String, String>,
        /// How long to wait first.
        delay_ms: f64,
    },
    /// A picture, scaled down to `max` pixels on its longer side at most:
    /// [`Outcome::Picture`].
    FetchCover {
        /// The address.
        url: String,
        /// The longer side's largest.
        max: u32,
    },
    /// A request to a server's API (the account's, people's), after `delay_ms`: `body` sent as JSON (a POST), or
    /// none (a GET), through the interface's client of the server at `server` (empty: the page's own
    /// origin), which holds the session: [`Outcome::Answered`] with the JSON answered (null: none),
    /// or [`Outcome::Failed`] with the service's code and message.
    Service {
        /// The server's address.
        server: String,
        /// The API's path (`auth/state`).
        path: String,
        /// The JSON sent.
        body: Option<serde_json::Value>,
        /// What happens with the session's token.
        token: TokenUse,
        /// How long to wait first (a job's progress, asked again).
        #[serde(default)]
        delay_ms: f64,
    },
    /// A passkey's ceremony, the browser's: one made (`create`) or one used to sign in, from the
    /// service's options: [`Outcome::Credential`], or [`Outcome::Failed`] with `passkey` (and the
    /// text's key that says why) or `cancelled`.
    Passkey {
        /// One made.
        create: bool,
        /// The service's options (webauthn's JSON).
        options: serde_json::Value,
    },
    /// Move a song to the server's trash (a family library's): [`Outcome::Finished`].
    Trash {
        /// The root.
        root: String,
        /// The file.
        path: String,
    },
}

/// An effect finished (a bulk scan's: one batch of it).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Done {
    /// The request's id.
    pub id: u64,
    /// How it went.
    pub outcome: Outcome,
}

/// A file walked.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct WalkedFile {
    /// Its path in the root.
    pub path: String,
    /// Its size.
    pub size: f64,
    /// When it was last changed, in milliseconds.
    pub modified: f64,
}

/// A file as a source inspected it (`Inspection`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Inspection {
    /// Its size.
    pub size: f64,
    /// Its date.
    #[serde(default)]
    pub last_modified: Option<f64>,
    /// Its whole file's checksum.
    pub full_checksum: String,
    /// Its audio's.
    pub audio_checksum: String,
    /// Its tags; none when it still has the checksum given as known.
    #[serde(default)]
    pub metadata: Option<TrackMetadata>,
    /// Its audio, when it can be told.
    #[serde(default)]
    pub audio: Option<AudioProps>,
}

/// A song as a server's library lists it (`ListedTrack`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Listed {
    /// Its path in the root.
    pub path: String,
    /// What an inspection would say of it.
    #[serde(flatten)]
    pub inspection: Inspection,
    /// How the service classified it (its tags and its analysis), when it has
    /// (RECORD/2026-12-15.song-classification.WIP.md, 2e).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub classification: Option<Classification>,
}

/// A file's tags read in bulk (`TagsBatch`'s tracks).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Scanned {
    /// Its path in the root.
    pub path: String,
    /// Its size.
    pub size: f64,
    /// Its date.
    pub last_modified: f64,
    /// Its tags.
    pub metadata: TrackMetadata,
    /// Its audio, when it can be told.
    #[serde(default)]
    pub audio: Option<AudioProps>,
}

/// A file a bulk read could not read, and why.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Unread {
    /// Its path in the root.
    pub path: String,
    /// Why, in English.
    pub message: String,
}

/// How an effect went. Made, read and dropped: its variants' sizes do not matter.
#[allow(clippy::large_enum_variant)]
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(remote = "Self", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Outcome {
    /// `.meta/mp3-manager.json`'s text (none when there is none), and whether it held covers whole
    /// (an older one: written again with them by reference).
    Meta {
        /// The file's text.
        text: Option<String>,
        /// Covers taken by reference as it was read.
        older: bool,
    },
    /// Every file under the root.
    Walked {
        /// The files.
        files: Vec<WalkedFile>,
    },
    /// The covers missing.
    Missing {
        /// Their names.
        names: Vec<String>,
    },
    /// A server's library; none when it could not be listed (each song is inspected instead).
    Listed {
        /// Its songs.
        tracks: Option<Vec<Listed>>,
    },
    /// A file inspected.
    Inspected {
        /// What was found.
        inspection: Inspection,
    },
    /// A batch of a bulk scan.
    Tags {
        /// The last batch.
        done: bool,
        /// The files read.
        tracks: Vec<Scanned>,
        /// The second pass's covers by reference.
        #[serde(default)]
        covered: Vec<Covered>,
        /// The files that could not be read.
        #[serde(default)]
        unread: Vec<Unread>,
    },
    /// A batch of the checksums in bulk.
    Sums {
        /// The last batch.
        done: bool,
        /// The files summed.
        sums: Vec<SumFound>,
        /// The files that could not be read (tried again one at a time).
        #[serde(default)]
        unread: Vec<Unread>,
    },
    /// A batch of the songs classified.
    Classified {
        /// The last batch.
        done: bool,
        /// The songs classified.
        songs: Vec<ClassifiedFound>,
        /// The songs that could not be (not read, not analysed, not written), and why.
        #[serde(default)]
        unread: Vec<Unread>,
    },
    /// Files read as text.
    Texts {
        /// Each one read.
        texts: Vec<FileText>,
    },
    /// A file's tags written: the file as it is now.
    Saved {
        /// What it is now (its tags are those asked for).
        inspection: Inspection,
    },
    /// Whether a file is there.
    Stat {
        /// It is.
        found: bool,
    },
    /// What became of a song landing.
    Copied {
        /// Landed, there already, or not.
        result: CopyResult,
        /// Why not.
        #[serde(default)]
        why: String,
    },
    /// Songs sent to an iPod.
    Sent {
        /// How many.
        count: u32,
    },
    /// What a server answered.
    Fetched {
        /// Its status.
        status: u16,
        /// Its body.
        text: String,
    },
    /// What a service answered.
    Answered {
        /// Its JSON (null: nothing).
        #[serde(default)]
        json: serde_json::Value,
    },
    /// A passkey's credential, as JSON.
    Credential {
        /// The credential.
        credential: serde_json::Value,
    },
    /// A picture, as a data URL.
    Picture {
        /// The picture.
        data_url: String,
    },
    /// The effect failed.
    Failed {
        /// A stable code.
        code: String,
        /// What happened, in English.
        message: String,
    },
    /// Nothing to say.
    Finished,
}
crate::tag_first::tag_first!(Outcome);

/// A file read as text.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FileText {
    /// Its path in the root.
    pub path: String,
    /// What it holds.
    pub text: String,
}

/// One input.
#[allow(clippy::large_enum_variant)]
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Input {
    /// Something the person did.
    Intent(Intent),
    /// An effect finished.
    Done(Done),
}

/// A root as its tab and the library around it show it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RootView {
    /// Its id.
    pub id: String,
    /// Its tab's name.
    pub label: String,
    /// The tab in front.
    pub active: bool,
    /// What its source can do.
    pub caps: Caps,
    /// Its tags still being read.
    pub loading: bool,
    /// How many of its tracks are read.
    pub loaded: u32,
    /// While loading, how many tracks its walk found.
    pub total: Option<u32>,
    /// How it is listed.
    pub view: LibraryView,
    /// Its open folders.
    pub expanded_albums: Vec<String>,
    /// Its current row.
    pub active_row_key: Option<String>,
    /// Its tracks selected, in the order they were.
    pub selected: Vec<String>,
    /// The track a range extends from.
    pub anchor: Option<String>,
    /// Its songs being classified: how many of how many (library/classify.rs).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub classifying: Option<Progress>,
}

/// How far a long work has gone: `done` of `total`.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    /// How many are done.
    pub done: u32,
    /// Of how many.
    pub total: u32,
}

/// What the library says to the person: an error, and a word.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Notice {
    /// Something went wrong.
    pub error: Option<Text>,
    /// Something to know.
    pub info: Option<Text>,
}

/// What changed, for the interfaces.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "part", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Patch {
    /// The roots, in their tabs' order.
    Roots {
        /// Each root.
        roots: Vec<RootView>,
    },
    /// A root's tracks: all of them again (`reset`), or those put (new or changed, by id) and
    /// removed since the last patch. New ones go last, as the root holds them. (`.meta/` is the
    /// engine's: written from its own snapshot, not sent.)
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
    /// A root's artists' pictures: as `.meta/` held them when the root came whole, then as they
    /// changed.
    Artists {
        /// The root.
        root: String,
        /// Its pictures, by artist.
        artists: Option<Ordered<String>>,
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
    /// A root's duplicates, while they are asked for ([`Intent::Duplicates`]).
    Duplicates(Box<DuplicatesView>),
    /// The active root as the tree and Details show it: what changed.
    Shelf(Box<ShelfPatch>),
    /// The queue, as it changed (sent at once: the interface's player loads its current track).
    Queue(Box<QueueView>),
    /// What the interface's player is asked to do with the track it holds.
    Player {
        /// Play, pause or resume, or again from the start.
        act: PlayerAct,
    },
    /// Which file is being written (a save's).
    Writing(Writing),
    /// The selection's dialog.
    Dialog(DialogView),
    /// Its form, as the engine changed it (what is typed is not sent back).
    DialogForm(Box<TrackMetadata>),
    /// The selection dialog's Rename tab, while it shows.
    Rename(RenameView),
    /// Files of a root renamed, sent before the tracks patch that has them under their new ids
    /// (an interface renames its tracks in place first): the queue and the player follow (P4
    /// moves them).
    Renamed {
        /// The root.
        root: String,
        /// Each file's path before and after.
        moved: Vec<Moved>,
    },
    /// Tracks of a root deleted (or taken out of its list), sent after the tracks patch without
    /// them: the queue follows (P4 moves it).
    Removed {
        /// The root.
        root: String,
        /// Their ids.
        tracks: Vec<String>,
    },
    /// The playlist dialog.
    PlaylistDialog(Box<PlaylistDialogView>),
    /// The drop's placeholder and dialog.
    Drop(Box<DropView>),
    /// "Copy to…".
    Copy(CopyView),
    /// The album lookup.
    Lookup(Box<LookupView>),
    /// A short word that comes and goes by itself (a toast): tracks queued.
    Toast(Text),
    /// The music as the tab keeps it across a reload (`sessionStorage`), as JSON: sent when the
    /// queue, its track or whether it plays changed, or the position moved a second; "" with no
    /// queue.
    KeepPlayback {
        /// What to keep.
        saved: String,
    },
    /// The preferences, for the interface to apply its parts and keep: sent once they are
    /// restored (`restorePreferences`), and whenever they change.
    Preferences(Box<Preferences>),
    /// The account (library/account.rs).
    Account(Box<AccountView>),
    /// The people panel (library/people.rs).
    People(Box<PeopleView>),
    /// Sharing, usage and the server's update (library/server.rs).
    Server(Box<ServerView>),
    /// One's own in the family library (library/mine.rs).
    Mine(Box<MineView>),
    /// Someone signed in (`done`), or signing in was given up: whoever waited for it hears.
    SignedIn {
        /// Signed in.
        done: bool,
    },
    /// The page starts again (signed out, or the session ended).
    Reload,
    /// A track played (past half of it, or four minutes): counted where its root counts plays (F3).
    Played {
        /// Its root.
        root: String,
        /// Its path.
        path: String,
    },
    /// The items of the menu open.
    Menu {
        /// Its items, in order.
        items: Vec<MenuItem>,
    },
    /// What a menu's item asks of the interface, where it is still its own.
    MenuAct(MenuAct),
    /// A job the page started ended.
    JobDone {
        /// Its number.
        job: u64,
        /// Everything done.
        ok: bool,
        /// A song someone else saved meanwhile was read again (its tags as they are now).
        stale: bool,
    },
}

/// What the library gives back for one input.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Output {
    /// Effects for the host.
    pub requests: Vec<Request>,
    /// What changed.
    pub patches: Vec<Patch>,
}

/// Where a root's reading is.
#[derive(Default)]
struct Hydration {
    /// Whether to delete the quarantine's expired songs.
    purge: bool,
    /// `.meta/` held covers whole.
    older: bool,
    /// The records kept before some fields came.
    incomplete: HashSet<String>,
    walked: Option<Vec<WalkedFile>>,
    missing: Option<HashSet<String>>,
    /// A server's songs by path; `Some(None)` when listing failed; none until it comes, or when
    /// the source lists none.
    listed: Option<Option<HashMap<String, Listed>>>,
    /// Each file's date as walked.
    walked_dates: HashMap<String, f64>,
    /// Files to read, in order.
    queue: VecDeque<String>,
    /// Files new to the library.
    adding: HashSet<String>,
    reading: usize,
    total: u32,
    failed: u32,
    dirty: bool,
    /// A bulk scan: the checksum each file had when it was asked for.
    read_from: HashMap<String, String>,
}

struct Root {
    id: String,
    label: String,
    caps: Caps,
    tracks: Vec<Track>,
    snapshot: MetaSnapshot,
    view: LibraryView,
    expanded_albums: Vec<String>,
    active_row_key: Option<String>,
    loading: bool,
    loaded: u32,
    total: Option<u32>,
    /// Bumped at each reading: outcomes of an older one are dropped.
    generation: u32,
    hydration: Option<Hydration>,
    /// A write of `.meta/` under way, and whether another is due after it.
    writing: bool,
    write_again: bool,
    /// A check for changed files under way.
    resyncing: bool,
    /// What the next patch says of its tracks.
    reset: bool,
    put: BTreeSet<String>,
    removed: Vec<String>,
    playlists_changed: bool,
    playlists: Vec<Playlist>,
    /// Its playlists read again at the next resync, whatever its files (one's favourites changed).
    relist: bool,
    /// The server its music is on, if any.
    served: Option<mine::Served>,
    /// Its tracks selected, and the one a range extends from.
    selected: Vec<String>,
    anchor: Option<String>,
    /// The folders a click opened (not their caret): they close as the current row leaves them.
    auto_opened: Vec<String>,
    /// The folders that were open when the list went back up past the current row, keeping it
    /// (`Intent::LeaveLevel` with `keep`): Details still finds it in them, closed as they are.
    held_open: Vec<String>,
    /// Its songs being classified, how far.
    classifying: Option<Progress>,
    /// The view the current row was chosen in, while the one shown has no row of it (an artist
    /// with Albums shown, an album with Files): Details still shows it from there, nothing lit
    /// in the list (the owner, 2026-12-20: "para que no cambie la vista de detalle sólo por
    /// cambiar de modo"). Set by a change of view; not kept by the session.
    kept_from: Option<LibraryView>,
    /// "More like this" (RECORD/2026-12-15.song-classification.WIP.md, 2b), as made when asked.
    like: Option<Like>,
}

/// A "More like this" list: its seed, its name, its songs' ids (the seed's first), as made when it
/// was asked for; never written. Shown in Playlists' view after the automatic lists.
#[derive(Clone, Debug, PartialEq)]
struct Like {
    seed: String,
    label: String,
    tracks: Vec<String>,
}

impl Root {
    fn is_track(&self, path: &str) -> bool {
        self.caps.all_tracks || is_audio_file(path)
    }

    fn view(&self, active: bool) -> RootView {
        RootView {
            id: self.id.clone(),
            label: self.label.clone(),
            active,
            caps: self.caps,
            loading: self.loading,
            loaded: self.loaded,
            total: self.total,
            view: self.view,
            expanded_albums: self.expanded_albums.clone(),
            active_row_key: self.active_row_key.clone(),
            selected: self.selected.clone(),
            anchor: self.anchor.clone(),
            classifying: self.classifying,
        }
    }

    /// Its tracks replaced: every one marked put.
    fn replace_tracks(&mut self, tracks: Vec<Track>) {
        self.tracks = tracks;
        self.reset = true;
        self.put.clear();
        self.removed.clear();
    }

    /// Tracks changed by id: marked put.
    fn touch<'a>(&mut self, ids: impl IntoIterator<Item = &'a String>) {
        if !self.reset {
            self.put.extend(ids.into_iter().cloned());
        }
    }

    fn checksum_now(&self, id: &str) -> String {
        self.tracks
            .iter()
            .find(|track| track.id == id)
            .map(|track| checksum_of(track).to_string())
            .unwrap_or_default()
    }
}

/// Why a request is waited for.
#[derive(Clone)]
enum Kind {
    Meta,
    Walk,
    Missing,
    Listed,
    Inspect {
        path: String,
        read_from: String,
    },
    Scan,
    Write,
    /// The root's playlists read, the audio files walked beside them.
    Playlists {
        audio: Vec<String>,
    },
    /// A step of a change to the playlists.
    List(playlist::Step),
    Resync,
    /// A save's file written.
    Save,
    /// A save's song read again.
    Reread,
    /// A step of a file's renaming.
    Rename(rename::Step),
    /// A deletion's, for its file.
    Delete(delete::Step),
    /// A song landing.
    Land,
    /// An iPod sent what was staged.
    Sent,
    /// A request of the album lookup, and how many times it was asked again.
    Lookup(lookup::Step, u32),
    /// The verifier's, for its run.
    Verify {
        run: u64,
        step: verify::Step,
    },
    /// The classifier's, for its run.
    Classify {
        run: u64,
    },
    /// The account's, its server's address the wait's root.
    Account(account::Step, Option<u64>),
    /// The people panel's, its server's address the wait's root.
    People(people::Step, Option<u64>),
    /// The server's parts', its server's address the wait's root.
    Server(server::Step),
    /// One's own's, its server's address the wait's root.
    Mine(mine::Step, Option<u64>),
}

struct Wait {
    root: String,
    generation: u32,
    kind: Kind,
}

#[derive(Default, PartialEq)]
struct Sent {
    roots: Option<Vec<RootView>>,
    notice: Option<Notice>,
    writing: Option<Writing>,
    dialog: Option<DialogView>,
    rename: Option<RenameView>,
    playlist: Option<PlaylistDialogView>,
    drop: Option<DropView>,
    copy: Option<CopyView>,
    lookup: Option<LookupView>,
    queue: Option<QueueView>,
    account: Option<AccountView>,
    people: Option<PeopleView>,
    server: Option<ServerView>,
    mine: Option<MineView>,
    /// The music kept last (`None`: nothing kept yet).
    kept: Option<Option<KeptPlayback>>,
    preferences: Option<Preferences>,
}

/// The open roots and their reading.
pub struct Library {
    roots: Vec<Root>,
    active: Option<String>,
    next_request: u64,
    next_root: u64,
    waiting: HashMap<u64, Wait>,
    notice: Notice,
    sent: Sent,
    clock: Box<dyn Clock>,
    collator: Box<dyn Collator>,
    settings: Settings,
    /// The person's preferences.
    prefs: preferences::Prefs,
    /// The shelf to lay out again, at once (after an intent) or at a reading's pace.
    shelf_dirty: bool,
    shelf_urgent: bool,
    /// When the last layout ended, and how long it took (ms).
    shelf_at: f64,
    shelf_cost: f64,
    shelf_sent: Option<shelf::Shelf>,
    /// Counts the changes to any root's tracks (those its patches send): what the shelf's albums
    /// were grouped from.
    tracks_rev: u64,
    /// Patches an intent sent (what plays), before the views'.
    events: Vec<Patch>,
    /// What the search looks for, each root's songs folded for it, and what it last sent.
    query: String,
    indexes: HashMap<String, find::Index>,
    search_sent: Option<SearchView>,
    /// Whose duplicates are asked for.
    duplicates: duplicates::Asked,
    /// The verifier's run on the root in front, the last run's id, and whether a save is under way.
    verifier: Option<verify::Run>,
    /// The classifier's run, and the roots it has classified (by id and generation).
    classifier: Option<classify::Run>,
    classified: HashSet<(String, u32)>,
    next_run: u64,
    saving: bool,
    /// The save under way, and which of its files is being written.
    save: Option<save::Job>,
    writing: Writing,
    /// The selection's dialog.
    dialog: dialog::Dialog,
    /// The Rename tab, and a renaming under way.
    renamer: rename::Renamer,
    deleter: Option<delete::Job>,
    drops: drops::Drops,
    lookup: lookup::Lookup,
    menu: menus::Menu,
    /// The playlists' changes, one at a time, and the playlist dialog.
    lists: playlist::Lists,
    /// The queue and what plays next.
    player: player::Player,
    /// Who is using the service.
    account: account::Account,
    /// The people panel.
    people: people::People,
    /// Sharing, usage, the server's update.
    server_parts: server::Server,
    /// One's own in the family library.
    mine: mine::Mine,
    /// Whether the session is kept (once restored), what was kept last, and whether it is kept
    /// again whatever changed (a root read from a new source).
    keeping: bool,
    kept: Option<Kept>,
    keep_again: bool,
    /// Where songs dropped on the queue go (`Intent::DropOnQueue`'s `at`), while they are queued.
    drop_at: Option<i64>,
}

impl Library {
    /// An empty library, its time from `clock`, its text sorted by `collator`.
    pub fn new(clock: Box<dyn Clock>, collator: Box<dyn Collator>) -> Self {
        let mut library = Library {
            roots: Vec::new(),
            active: None,
            next_request: 1,
            next_root: 1,
            waiting: HashMap::new(),
            notice: Notice::default(),
            sent: Sent::default(),
            clock,
            collator,
            settings: Settings::default(),
            prefs: preferences::Prefs::default(),
            shelf_dirty: false,
            shelf_urgent: false,
            shelf_at: f64::NEG_INFINITY,
            shelf_cost: 0.0,
            shelf_sent: None,
            tracks_rev: 0,
            events: Vec::new(),
            query: String::new(),
            indexes: HashMap::new(),
            search_sent: None,
            duplicates: duplicates::Asked::default(),
            verifier: None,
            classifier: None,
            classified: HashSet::new(),
            next_run: 0,
            saving: false,
            save: None,
            writing: Writing::default(),
            dialog: dialog::Dialog::default(),
            renamer: rename::Renamer::default(),
            deleter: None,
            drops: drops::Drops::default(),
            lookup: lookup::Lookup::default(),
            menu: menus::Menu::default(),
            lists: playlist::Lists::default(),
            player: player::Player::default(),
            account: account::Account::default(),
            people: people::People::default(),
            server_parts: server::Server::default(),
            mine: mine::Mine::default(),
            keeping: false,
            kept: None,
            keep_again: false,
            drop_at: None,
        };
        // Its parts start from the default preferences.
        library.apply_preferences();
        library
    }

    /// Every view model as it is, as for an interface that just started.
    pub fn snapshot(&mut self) -> Vec<Patch> {
        self.sent = Sent::default();
        self.dialog.form_changed = true;
        self.shelf_sent = None;
        self.search_sent = None;
        self.shelf_dirty = true;
        self.shelf_urgent = true;
        for root in &mut self.roots {
            root.reset = true;
            root.playlists_changed = true;
        }
        self.patches()
    }

    /// One input, and what it gives.
    pub fn input(&mut self, input: Input) -> Output {
        let mut requests = Vec::new();
        match input {
            Input::Intent(intent) => {
                self.shelf_dirty = true;
                self.shelf_urgent = true;
                self.intent(intent, &mut requests)
            }
            Input::Done(done) => self.done(done, &mut requests),
        }
        self.check_verifier(&mut requests);
        self.check_classifier(&mut requests);
        self.keep(&mut requests);
        Output {
            requests,
            patches: self.patches(),
        }
    }

    /// A root's tracks, as the library holds them.
    pub fn tracks(&self, root: &str) -> Option<&[Track]> {
        self.root(root).map(|root| root.tracks.as_slice())
    }

    /// A root's snapshot, as `.meta/` will be written.
    pub fn meta_snapshot(&self, root: &str) -> Option<&MetaSnapshot> {
        self.root(root).map(|root| &root.snapshot)
    }

    fn root(&self, id: &str) -> Option<&Root> {
        self.roots.iter().find(|root| root.id == id)
    }

    fn root_mut(&mut self, id: &str) -> Option<&mut Root> {
        self.roots.iter_mut().find(|root| root.id == id)
    }

    fn now(&self) -> f64 {
        self.clock.now()
    }

    fn now_iso(&self) -> String {
        js::iso_of(self.now() as i64)
    }

    fn request(&mut self, effect: Effect, wait: Option<Wait>, requests: &mut Vec<Request>) {
        let id = self.next_request;
        self.next_request += 1;
        if let Some(wait) = wait {
            self.waiting.insert(id, wait);
        }
        requests.push(Request { id, effect });
    }

    /// Asks for an effect on a root, its outcome waited for under the root's reading now.
    fn ask(&mut self, root: &str, kind: Kind, effect: Effect, requests: &mut Vec<Request>) {
        let generation = self.root(root).map_or(0, |root| root.generation);
        let wait = Wait {
            root: root.into(),
            generation,
            kind,
        };
        self.request(effect, Some(wait), requests);
    }

    /// A root closed: its songs out of the queue, its jobs ended, its neighbour active.
    fn close_root(&mut self, root: String, requests: &mut Vec<Request>) {
        let Some(index) = self.roots.iter().position(|item| item.id == root) else {
            return;
        };
        if self.player.closing.as_ref() == Some(&root) {
            self.player.closing = None;
        }
        self.drop_from_queue(|item| item.root_id == root);
        self.roots.remove(index);
        self.indexes.remove(&root);
        self.waiting.retain(|_, wait| wait.root != root);
        if self.active.as_deref() == Some(root.as_str()) {
            self.active = self
                .roots
                .get(index)
                .or_else(|| index.checked_sub(1).and_then(|before| self.roots.get(before)))
                .map(|next| next.id.clone());
        }
        if self.save.as_ref().is_some_and(|job| job.root == root) {
            self.save_closed();
        }
        if self.renamer.job.as_ref().is_some_and(|job| job.root == root) {
            self.rename_closed();
        }
        if self.renamer.last.as_ref().is_some_and(|last| last.root == root) {
            self.renamer.last = None;
        }
        if self.deleter.as_ref().is_some_and(|job| job.root == root) {
            self.delete_closed();
        }
        if self.drops.job.as_ref().is_some_and(|job| job.root == root) {
            self.drop_closed();
        }
        self.lists_closed(&root);
        self.request(Effect::Release { root }, None, requests);
    }

    fn intent(&mut self, intent: Intent, requests: &mut Vec<Request>) {
        match intent {
            Intent::AddRoot {
                id,
                label,
                caps,
                view,
                expanded_albums,
                active_row_key,
                activate,
            } => {
                let id = id.unwrap_or_else(|| {
                    let made = format!("{}-{}", self.now() as i64, self.next_root);
                    self.next_root += 1;
                    made
                });
                match self.root_mut(&id) {
                    Some(root) => {
                        root.label = label;
                        root.caps = caps;
                        // Its new source says again whether it is on a server.
                        root.served = None;
                        self.keep_again = true;
                    }
                    None => self.roots.push(Root {
                        id: id.clone(),
                        label,
                        caps,
                        tracks: Vec::new(),
                        snapshot: empty_snapshot(),
                        // A new source on "Albums by artist", a server's too (the owner, 2026-11-23).
                        view: view.unwrap_or(LibraryView::AlbumsByArtist),
                        expanded_albums,
                        active_row_key,
                        loading: true,
                        loaded: 0,
                        total: None,
                        generation: 0,
                        hydration: None,
                        writing: false,
                        write_again: false,
                        resyncing: false,
                        reset: true,
                        put: BTreeSet::new(),
                        removed: Vec::new(),
                        playlists_changed: false,
                        relist: false,
                        served: None,
                        playlists: Vec::new(),
                        selected: Vec::new(),
                        anchor: None,
                        auto_opened: Vec::new(),
                        held_open: Vec::new(),
                        kept_from: None,
                        classifying: None,
                        like: None,
                    }),
                }
                if activate {
                    self.active = Some(id.clone());
                }
                self.hydrate(&id, true, requests);
            }
            Intent::SelectRoot { root } => {
                if self.root(&root).is_some() {
                    self.active = Some(root.clone());
                    self.notice = Notice::default();
                    self.resync(&root, requests);
                }
            }
            Intent::ActivateRoot { root } => {
                if root.as_deref().is_none_or(|root| self.root(root).is_some()) {
                    self.active = root;
                }
            }
            Intent::RefreshRoot { root } => self.resync(&root, requests),
            Intent::RescanRoot { root } => {
                if self.root(&root).is_some_and(|root| !root.loading) {
                    self.notice = Notice::default();
                    self.hydrate(&root, true, requests);
                }
            }
            Intent::CloseRoot { root, sure } => {
                if !self.roots.iter().any(|item| item.id == root) {
                    return;
                }
                if !sure && self.queued_of(&root) > 0 {
                    self.player.closing = Some(root);
                    return;
                }
                self.close_root(root, requests);
            }
            Intent::AnswerClose { close } => {
                let Some(root) = self.player.closing.take() else {
                    return;
                };
                if close {
                    self.close_root(root, requests);
                }
            }
            Intent::ArtistPicture { root, artist, picture } => self.artist_picture(&root, &artist, picture),
            Intent::TracksGone { root, tracks } => self.tracks_gone(&root, &tracks),
            Intent::FlushMeta { root } => self.write_meta(&root, requests),
            Intent::ShowTrack { root, track, details } => self.show_track(&root, &track, details),
            Intent::Settings(settings) => self.settings = settings,
            Intent::Pick { track, range } => self.pick(&track, range),
            Intent::PickMany { tracks, on } => self.pick_many(&tracks, on),
            Intent::ClearSelection => self.clear_selection(),
            Intent::CurrentRow { row } => self.set_current_row(row),
            Intent::ToggleFolder { folder } => self.toggle_folder(&folder),
            Intent::FollowRow { row } => self.follow_row(&row),
            Intent::EnterLevel { row } => self.enter_level(&row),
            Intent::LeaveLevel { row, keep } => self.leave_level(&row, keep),
            Intent::SetView { view } => self.set_view(view),
            Intent::GoToGroup { track, group } => self.go_to_group(&track, group),
            Intent::Search { query } => self.query = query,
            Intent::Duplicates { root } => self.ask_duplicates(root),
            Intent::Saving { on } => self.saving = on,
            Intent::TreeKey { key, shift, levels } => self.tree_key(&key, shift, levels),
            Intent::Restored { active } => self.restored(active),
            Intent::Play { row, track, how } => self.play(row.as_deref(), track.as_deref(), how),
            Intent::Account { act, job } => self.account_act(act, job, requests),
            Intent::People { act, job } => self.people_act(act, job, requests),
            Intent::Mine { act, job } => self.mine_act(act, job, requests),
            Intent::RootOnServer { root, server, shelf } => {
                self.root_on_server(&root, Some(mine::Served { server, shelf }));
            }
            Intent::Server { act } => self.server_act(act, requests),
            Intent::PlayTracks {
                root,
                tracks,
                at,
                label,
                toggle,
                shuffle,
            } => {
                if shuffle {
                    self.shuffle_tracks(&root, &tracks)
                } else {
                    self.play_tracks_at(&root, &tracks, at, &label, toggle)
                }
            }
            Intent::QueueAt { at } => self.queue_at(at),
            Intent::QueueAdvanced { at } => self.queue_advanced(at),
            Intent::QueueNext => self.queue_next(),
            Intent::QueuePrevious => self.queue_previous(),
            Intent::TrackEnded => self.track_ended(),
            Intent::TurnRepeat => self.turn_repeat(),
            Intent::ShuffleQueue => self.shuffle_queue(),
            Intent::RemoveFromQueue { at } => self.remove_from_queue(at),
            Intent::MoveInQueue { from, to, queued } => self.move_in_queue(from, to, queued),
            Intent::MarkInQueue { at, queued } => self.mark_in_queue(at, queued),
            Intent::ClearUpcoming => self.clear_upcoming(),
            Intent::ClearPlayed => self.clear_played(),
            Intent::ClearQueue => self.clear_queue(),
            Intent::AnswerReplace { choice } => self.answer_replace(choice),
            Intent::Playing { on } => self.set_playing(on),
            Intent::ResumeQueue => self.resume_queue(),
            Intent::CueCurrent => self.cue_current(),
            Intent::SetQueue { queue, index, repeat } => self.set_queue(queue, index, repeat),
            Intent::RestorePlayback { saved } => self.restore_playback(saved.as_deref()),
            Intent::RestorePreferences { saved } => self.restore_preferences(&saved),
            Intent::Prefer(change) => self.prefer(change),
            Intent::SaveSmartList => self.save_smart_list(requests),
            Intent::TrackProgress { key, at, length } => self.track_progress(&key, at, length, requests),
            Intent::SaveTags {
                job,
                root,
                items,
                scope,
            } => self.save_tags(job, &root, items, scope, requests),
            Intent::OpenDialog { tab, track } => self.open_dialog(tab, track.as_deref()),
            Intent::CloseDialog => self.close_dialog(),
            Intent::DialogTab { tab } => self.dialog_tab(tab),
            Intent::DialogTargets { targets } => self.dialog_targets(targets),
            Intent::EditField { field, value } => self.edit_field(&field, value),
            Intent::ConfirmField { field, on } => self.confirm_field(&field, on),
            Intent::SetCompilation { on } => self.set_compilation(on),
            Intent::SetCover { cover } => self.set_cover(cover),
            Intent::SetScope { scope } => self.set_scope(scope),
            Intent::ClearBpms => self.clear_bpms(),
            Intent::BpmFound { track, bpm } => self.bpm_found(&track, bpm),
            Intent::SaveDialog { job } => self.save_dialog(job, requests),
            Intent::RenamePattern { pattern } => self.rename_pattern(pattern),
            Intent::RenameDirection { direction } => self.rename_direction(direction),
            Intent::RenameTracks { job } => self.rename_tracks(job, requests),
            Intent::UndoRename { job } => self.undo_rename(job, requests),
            Intent::DeleteTracks { job } => self.delete_tracks(job, requests),
            Intent::IpodWritable { root, writable } => self.ipod_writable(root, writable),
            Intent::DropPatterns {
                pattern,
                read_pattern,
                compilation_pattern,
            } => self.drop_patterns(pattern, read_pattern, compilation_pattern),
            Intent::DropStarted => self.drop_started(),
            Intent::DropRead { songs, left_out, error } => self.drop_read(songs, left_out, error),
            Intent::DropTag { index, tag, value } => self.drop_tag(index as usize, tag, value),
            Intent::ReadDropNames => self.read_drop_names(),
            Intent::CloseDrop => self.close_drop(),
            Intent::ConfirmDrop { job } => self.confirm_drop(job, requests),
            Intent::AskCopy { root, tracks, label } => self.ask_copy(root, tracks, Text::plain(&label)),
            Intent::CloseCopy => self.close_copy(),
            Intent::CopyTo { root } => self.copy_to(&root),
            Intent::LookupToken { token } => self.lookup_token(token),
            Intent::ToggleLookupSource { source, on } => self.toggle_lookup_source(source, on),
            Intent::LookupTerms { album, artist } => self.lookup_terms(album, artist),
            Intent::SearchReleases => self.search_releases(requests),
            Intent::ChooseRelease { source, id } => self.choose_release(source, &id, requests),
            Intent::LeaveRelease => self.leave_release(),
            Intent::ToggleLookupField { field, on } => self.toggle_lookup_field(field, on),
            Intent::ToggleLookupIds { on } => self.toggle_lookup_ids(on),
            Intent::ToggleLookupCover { on } => self.toggle_lookup_cover(on),
            Intent::ApplyLookup { job } => self.apply_lookup(job, requests),
            Intent::OpenMenu { target, facts } => {
                self.open_menu(target, facts);
                let items = self.menu_view().to_vec();
                self.events.push(Patch::Menu { items });
            }
            Intent::ChooseMenu { id } => self.choose_menu(&id, requests),
            Intent::DropOnQueue { target, at } => {
                self.open_menu(target, MenuFacts::default());
                self.drop_at = at;
                self.choose_menu("queue", requests);
                self.drop_at = None;
            }
            Intent::ReadNames { job } => self.read_names(job, requests),
            Intent::LoadPlaylists { root, files } => self.read_playlists(&root, &files, requests),
            Intent::CreatePlaylist {
                job,
                root,
                name,
                tracks,
            } => self.change_playlists(job, root, playlist::Change::Create { name, tracks }, requests),
            Intent::AddToPlaylist {
                job,
                root,
                path,
                tracks,
            } => self.change_playlists(job, root, playlist::Change::Add { path, tracks }, requests),
            Intent::MovePlaylistEntry {
                job,
                root,
                path,
                from,
                to,
            } => self.change_playlists(job, root, playlist::Change::Move { path, from, to }, requests),
            Intent::RemovePlaylistEntry { job, root, path, index } => {
                self.change_playlists(job, root, playlist::Change::Remove { path, index }, requests)
            }
            Intent::ToggleLike { job, root, track } => {
                self.change_playlists(job, root, playlist::Change::Like { track }, requests)
            }
            Intent::ExportList { root, name, tracks } => self.export_list(&root, &name, &tracks, requests),
            Intent::OpenPlaylistDialog {
                mode,
                root,
                tracks,
                path,
                name,
                label,
                sub,
            } => self.open_playlist_dialog(mode, root, tracks, path, name, Text::plain(&label), sub),
            Intent::ClosePlaylistDialog => self.close_playlist_dialog(),
            Intent::PlaylistName { name } => self.playlist_name_typed(name),
            Intent::PlaylistRoot { root } => self.playlist_root(root),
            Intent::SubmitPlaylist { job } => self.submit_playlist(job, requests),
            Intent::AddToChosenPlaylist { job, path } => self.add_to_chosen(job, path, requests),
        }
    }

    /// Reads a root's playlists among the files its walk found.
    fn read_playlists(&mut self, id: &str, files: &[String], requests: &mut Vec<Request>) {
        let paths = files
            .iter()
            .filter(|path| crate::domain::playlists::is_playlist_file(path))
            .cloned()
            .collect();
        // What a path written outside the folder (VLC's absolute ones) may be.
        let audio = files.iter().filter(|path| is_audio_file(path)).cloned().collect();
        let effect = Effect::ReadPlaylists { root: id.into(), paths };
        self.ask(id, Kind::Playlists { audio }, effect, requests);
    }

    /// Reads a root (again): `.meta/` first, then its files.
    fn hydrate(&mut self, id: &str, purge: bool, requests: &mut Vec<Request>) {
        let Some(root) = self.root_mut(id) else { return };
        root.generation += 1;
        root.loading = true;
        root.resyncing = false;
        root.hydration = Some(Hydration {
            purge,
            ..Hydration::default()
        });
        let root = root.id.clone();
        self.ask(&root, Kind::Meta, Effect::ReadMeta { root: root.clone() }, requests);
    }

    /// Reads a root again if its files changed since.
    fn resync(&mut self, id: &str, requests: &mut Vec<Request>) {
        let Some(root) = self.root_mut(id) else { return };
        if root.loading || root.resyncing {
            return;
        }
        root.resyncing = true;
        let root = root.id.clone();
        self.ask(&root, Kind::Resync, Effect::Walk { root: root.clone() }, requests);
    }

    fn done(&mut self, done: Done, requests: &mut Vec<Request>) {
        // A bulk scan answers in batches: waited for until its last.
        let last = !matches!(
            done.outcome,
            Outcome::Tags { done: false, .. }
                | Outcome::Sums { done: false, .. }
                | Outcome::Classified { done: false, .. }
        );
        let wait = if last {
            self.waiting.remove(&done.id)
        } else {
            self.waiting.get(&done.id).map(|wait| Wait {
                root: wait.root.clone(),
                generation: wait.generation,
                kind: wait.kind.clone(),
            })
        };
        let Some(Wait { root, generation, kind }) = wait else {
            return;
        };
        // The album lookup's requests are no root's.
        if let Kind::Lookup(step, attempt) = kind {
            self.lookup_done(step, attempt, done.outcome, requests);
            return;
        }
        if let Kind::Account(step, job) = kind {
            self.account_done(root, step, job, done.outcome, requests);
            return;
        }
        if let Kind::People(step, job) = kind {
            self.people_done(root, step, job, done.outcome, requests);
            return;
        }
        if let Kind::Mine(step, job) = kind {
            self.mine_done(root, step, job, done.outcome, requests);
            return;
        }
        if let Kind::Server(step) = kind {
            self.server_done(root, step, done.outcome, requests);
            return;
        }
        let Some(current) = self.root(&root) else { return };
        let stale = current.generation != generation;
        match (kind, done.outcome) {
            (Kind::Write, outcome) => {
                let failed = match outcome {
                    Outcome::Failed { message, .. } => Some(message),
                    _ => None,
                };
                self.written(&root, failed, requests)
            }
            (Kind::Save, outcome) => self.saved(outcome, requests),
            (Kind::Reread, outcome) => self.reread(outcome, requests),
            (Kind::Rename(step), outcome) => self.rename_step(step, outcome, requests),
            (Kind::Delete(step), outcome) => self.delete_step(step, outcome, requests),
            (Kind::Land, outcome) => self.land_done(outcome, requests),
            (Kind::Sent, outcome) => self.sent_done(outcome),
            (Kind::List(step), outcome) => self.list_done(step, outcome, requests),
            (Kind::Playlists { audio }, Outcome::Texts { texts }) => {
                if let Some(root) = self.root_mut(&root) {
                    root.playlists = texts
                        .into_iter()
                        .map(|file| Playlist {
                            name: playlist_name(&file.path),
                            entries: parse_m3u(&file.text, &file.path, &audio),
                            path: file.path,
                        })
                        .collect();
                    root.playlists_changed = true;
                }
            }
            (Kind::Resync, outcome) => self.resynced(&root, outcome, requests),
            (Kind::Verify { run, step }, outcome) => self.verifier_done(run, step, outcome, requests),
            (Kind::Classify { run }, outcome) => self.classifier_done(run, outcome, requests),
            _ if stale => {}
            (Kind::Meta, Outcome::Meta { text, older }) => self.meta_read(&root, text, older, requests),
            (Kind::Walk, Outcome::Walked { files }) => {
                self.with_hydration(&root, |hydration| hydration.walked = Some(files));
                self.walked(&root, requests);
            }
            (Kind::Missing, Outcome::Missing { names }) => {
                self.with_hydration(&root, |hydration| hydration.missing = Some(names.into_iter().collect()));
                self.walked(&root, requests);
            }
            (Kind::Missing, _) => {
                self.with_hydration(&root, |hydration| hydration.missing = Some(HashSet::new()));
                self.walked(&root, requests);
            }
            (Kind::Listed, Outcome::Listed { tracks }) => {
                let listed = tracks.map(|tracks| {
                    tracks
                        .into_iter()
                        .map(|song| (song.path.clone(), song))
                        .collect::<HashMap<_, _>>()
                });
                self.with_hydration(&root, |hydration| hydration.listed = Some(listed));
                self.walked(&root, requests);
            }
            (Kind::Listed, _) => {
                self.with_hydration(&root, |hydration| hydration.listed = Some(None));
                self.walked(&root, requests);
            }
            (Kind::Inspect { path, read_from }, Outcome::Inspected { inspection }) => {
                self.inspected(&root, &path, read_from, inspection);
                self.read_more(&root, requests);
            }
            (Kind::Inspect { .. }, _) => {
                self.with_hydration(&root, |hydration| {
                    hydration.reading -= 1;
                    hydration.failed += 1;
                });
                if let Some(root) = self.root_mut(&root) {
                    root.loaded += 1;
                }
                self.read_more(&root, requests);
            }
            (
                Kind::Scan,
                Outcome::Tags {
                    done,
                    tracks,
                    covered,
                    unread,
                },
            ) => {
                self.scanned(&root, tracks, covered, unread);
                if done {
                    self.with_hydration(&root, |hydration| hydration.reading = 0);
                    self.finish(&root, requests);
                }
            }
            (Kind::Scan, _) => {
                self.with_hydration(&root, |hydration| hydration.reading = 0);
                self.finish(&root, requests);
            }
            // The meta's read or the walk failed: what `.meta/` had is still shown.
            (Kind::Meta | Kind::Walk, _) => self.give_up(&root),
            _ => {}
        }
    }

    fn with_hydration(&mut self, root: &str, change: impl FnOnce(&mut Hydration)) {
        if let Some(hydration) = self.root_mut(root).and_then(|root| root.hydration.as_mut()) {
            change(hydration);
        }
    }

    /// `.meta/` read: its tracks shown at once; then the walk, the covers missing and a server's
    /// list, at once.
    fn meta_read(&mut self, id: &str, text: Option<String>, older: bool, requests: &mut Vec<Request>) {
        let text = text.unwrap_or_default();
        let snapshot = parse_meta_snapshot(&text);
        // Which records were kept before some fields came: their raw JSON says.
        let raw: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
        let incomplete: HashSet<String> = raw
            .get("tracks")
            .and_then(serde_json::Value::as_object)
            .map(|records| {
                records
                    .iter()
                    .filter(|(_, record)| {
                        !record
                            .get("metadata")
                            .and_then(serde_json::Value::as_object)
                            .is_some_and(reads_every_field)
                    })
                    .map(|(path, _)| path.clone())
                    .collect()
            })
            .unwrap_or_default();
        let tracks: Vec<Track> = snapshot
            .tracks
            .iter()
            .map(|(path, stored)| {
                let sum = stored
                    .full_checksum
                    .clone()
                    .filter(|sum| !sum.is_empty())
                    .unwrap_or_else(|| stored.checksum.clone());
                Track {
                    id: path.clone(),
                    name: path.rsplit('/').next().unwrap_or(path).into(),
                    relative_path: path.clone(),
                    size: stored.size.unwrap_or(0.0),
                    checksum: sum.clone(),
                    full_checksum: Some(sum),
                    audio_checksum: stored.audio_checksum.clone(),
                    last_modified: stored.last_modified,
                    last_verified_at: stored.last_verified_at.clone(),
                    metadata: stored.metadata.clone(),
                    audio: stored.audio.clone().flatten(),
                    pending: None,
                    classification: None,
                }
            })
            .collect();
        let names: Vec<String> = covers_named(&snapshot);
        let Some(root) = self.root_mut(id) else { return };
        let count = tracks.len() as u32;
        root.replace_tracks(tracks);
        root.snapshot = snapshot;
        root.loaded = count;
        root.total = None;
        let listed = root.caps.listed;
        if let Some(hydration) = root.hydration.as_mut() {
            hydration.older = older;
            hydration.incomplete = incomplete;
            if !listed {
                hydration.listed = Some(None);
            }
        }
        let root = id.to_string();
        self.ask(&root, Kind::Walk, Effect::Walk { root: root.clone() }, requests);
        self.ask(
            &root,
            Kind::Missing,
            Effect::MissingCovers {
                root: root.clone(),
                names,
            },
            requests,
        );
        if listed {
            self.ask(&root, Kind::Listed, Effect::ListTracks { root: root.clone() }, requests);
        }
    }

    /// Once the walk, the covers missing and a server's list are all in: what is new, changed and
    /// gone, and the reading of what must be read.
    fn walked(&mut self, id: &str, requests: &mut Vec<Request>) {
        let now = self.now();
        let Some(root) = self.root_mut(id) else { return };
        let Some(hydration) = root.hydration.as_mut() else {
            return;
        };
        if hydration.walked.is_none() || hydration.missing.is_none() || hydration.listed.is_none() {
            return;
        }
        let walked = hydration.walked.take().unwrap_or_default();
        // The quarantine left out; what has waited its 30 days there deleted, in the background.
        let held: Vec<String> = walked
            .iter()
            .filter(|file| in_quarantine(&file.path))
            .map(|file| file.path.clone())
            .collect();
        let expired = if hydration.purge && !held.is_empty() && !root.caps.read_only && !root.caps.ipod {
            expired_in_quarantine(&held, now as i64, QUARANTINE_DAYS)
        } else {
            Vec::new()
        };
        let walked: Vec<WalkedFile> = walked.into_iter().filter(|file| !in_quarantine(&file.path)).collect();
        let files: Vec<String> = walked.iter().map(|file| file.path.clone()).collect();
        let caps = root.caps;
        let audio: Vec<&WalkedFile> = walked
            .iter()
            .filter(|file| caps.all_tracks || is_audio_file(&file.path))
            .collect();
        let on_disk: HashSet<&str> = audio.iter().map(|file| file.path.as_str()).collect();
        let removed: Vec<String> = root
            .snapshot
            .tracks
            .iter()
            .map(|(path, _)| path.clone())
            .filter(|path| !on_disk.contains(path.as_str()))
            .collect();
        let missing = hydration.missing.clone().unwrap_or_default();
        let listed = hydration.listed.clone().flatten();
        let mut new_files: Vec<&WalkedFile> = Vec::new();
        let mut stale: Vec<String> = Vec::new();
        for file in &audio {
            let Some(stored) = root.snapshot.tracks.get(&file.path) else {
                new_files.push(file);
                continue;
            };
            let cover = ref_name(stored.metadata.cover_data_url.as_deref());
            let kept_sum = stored
                .full_checksum
                .clone()
                .filter(|sum| !sum.is_empty())
                .unwrap_or_else(|| stored.checksum.clone());
            let changed = listed.as_ref().is_some_and(|listed| {
                listed
                    .get(&file.path)
                    .map(|song| song.inspection.full_checksum.as_str())
                    != Some(kept_sum.as_str())
            }) || stored.size != Some(file.size)
                || stored.last_modified != Some(file.modified)
                || hydration.incomplete.contains(&file.path)
                || stored.audio.is_none()
                || cover.is_some_and(|cover| missing.contains(cover));
            if changed {
                stale.push(file.path.clone());
            }
        }
        let mut to_read: Vec<String> = new_files.iter().map(|file| file.path.clone()).collect();
        to_read.extend(stale);
        hydration.walked_dates = audio.iter().map(|file| (file.path.clone(), file.modified)).collect();
        hydration.adding = new_files.iter().map(|file| file.path.clone()).collect();
        hydration.total = audio.len() as u32;
        hydration.dirty = !removed.is_empty() || hydration.older;
        let fully_cached = to_read.is_empty() && removed.is_empty();
        let older = hydration.older;
        hydration.queue = to_read.iter().cloned().collect();

        // The tracks gone dropped; the new ones listed straight away with what their names say,
        // loading until their tags come (the owner's rule, 2026-11-16).
        let gone: HashSet<&str> = removed.iter().map(String::as_str).collect();
        root.tracks.retain(|track| !gone.contains(track.relative_path.as_str()));
        if !root.reset {
            root.removed.extend(removed.iter().cloned());
        }
        for file in &new_files {
            root.tracks.push(Track {
                id: file.path.clone(),
                name: file.path.rsplit('/').next().unwrap_or(&file.path).into(),
                relative_path: file.path.clone(),
                size: file.size,
                checksum: String::new(),
                last_modified: Some(file.modified),
                metadata: inferred_metadata(&file.path),
                pending: Some(true),
                ..Track::default()
            });
        }
        let added: Vec<String> = new_files.iter().map(|file| file.path.clone()).collect();
        root.touch(&added);
        if let Some(omitted) = omit_records(&root.snapshot, &removed) {
            root.snapshot = omitted;
        }
        root.loading = !fully_cached;
        root.loaded = (audio.len() - to_read.len()) as u32;
        root.total = Some(audio.len() as u32);
        if let Some(listed) = &listed {
            classify_listed(root, listed);
        }
        let (bulk, root_id) = (root.caps.bulk, root.id.clone());

        if !expired.is_empty() {
            self.request(
                Effect::Delete {
                    root: root_id.clone(),
                    paths: expired,
                },
                None,
                requests,
            );
        }
        self.read_playlists(&root_id, &files, requests);

        if fully_cached {
            if older {
                self.write_meta(&root_id, requests);
            }
            if let Some(root) = self.root_mut(&root_id) {
                root.loading = false;
                root.hydration = None;
            }
            return;
        }
        // A server's songs are all in its list: none is inspected.
        if let Some(listed) = listed {
            let found: Vec<(String, Inspection)> = to_read
                .iter()
                .filter_map(|path| listed.get(path).map(|song| (path.clone(), song.inspection.clone())))
                .collect();
            // Each song's checksum now, found once (a large library lists 20,000).
            let sums: HashMap<String, String> = self
                .root(&root_id)
                .map(|root| {
                    root.tracks
                        .iter()
                        .map(|track| (track.id.clone(), checksum_of(track).to_string()))
                        .collect()
                })
                .unwrap_or_default();
            let taken: HashSet<&str> = found.iter().map(|(path, _)| path.as_str()).collect();
            let count = found.len();
            self.with_hydration(&root_id, |hydration| {
                hydration.queue.retain(|queued| !taken.contains(queued.as_str()));
                hydration.reading += count;
            });
            for (path, inspection) in found {
                let read_from = sums.get(&path).cloned().unwrap_or_default();
                self.inspected(&root_id, &path, read_from, inspection);
            }
            // Read again, the tracks are new: their classification given again.
            if let Some(root) = self.root_mut(&root_id) {
                classify_listed(root, &listed);
            }
        }
        if bulk {
            let Some(root) = self.root_mut(&root_id) else { return };
            let Some(hydration) = root.hydration.as_mut() else {
                return;
            };
            let paths: Vec<String> = hydration.queue.drain(..).collect();
            if paths.is_empty() {
                self.finish(&root_id, requests);
                return;
            }
            let now: HashMap<&str, &str> = root
                .tracks
                .iter()
                .map(|track| (track.id.as_str(), checksum_of(track)))
                .collect();
            let sums: HashMap<String, String> = paths
                .iter()
                .map(|path| {
                    (
                        path.clone(),
                        now.get(path.as_str()).copied().unwrap_or_default().to_string(),
                    )
                })
                .collect();
            if let Some(hydration) = root.hydration.as_mut() {
                hydration.read_from = sums;
                hydration.reading = 1;
            }
            self.ask(
                &root_id,
                Kind::Scan,
                Effect::ScanTags {
                    root: root_id.clone(),
                    paths,
                },
                requests,
            );
        } else {
            self.read_more(&root_id, requests);
        }
    }

    /// Inspects the next files, a few at once; the reading finished when none is left.
    fn read_more(&mut self, id: &str, requests: &mut Vec<Request>) {
        loop {
            let Some(root) = self.root_mut(id) else { return };
            let Some(hydration) = root.hydration.as_mut() else {
                return;
            };
            if hydration.queue.is_empty() {
                if hydration.reading == 0 {
                    self.finish(id, requests);
                }
                return;
            }
            if hydration.reading >= READ_CONCURRENCY {
                return;
            }
            let Some(path) = hydration.queue.pop_front() else {
                return;
            };
            hydration.reading += 1;
            let known = root.snapshot.tracks.get(&path).and_then(|stored| {
                let cover_gone = ref_name(stored.metadata.cover_data_url.as_deref()).is_some_and(|cover| {
                    hydration
                        .missing
                        .as_ref()
                        .is_some_and(|missing| missing.contains(cover))
                });
                (!hydration.incomplete.contains(&path) && !cover_gone).then(|| {
                    stored
                        .full_checksum
                        .clone()
                        .filter(|sum| !sum.is_empty())
                        .unwrap_or_else(|| stored.checksum.clone())
                })
            });
            let read_from = root.checksum_now(&path);
            let effect = Effect::Inspect {
                root: id.into(),
                path: path.clone(),
                known,
            };
            self.ask(id, Kind::Inspect { path, read_from }, effect, requests);
        }
    }

    /// One file read: its record, and its track.
    fn inspected(&mut self, id: &str, path: &str, read_from: String, found: Inspection) {
        let now_iso = self.now_iso();
        let Some(root) = self.root_mut(id) else { return };
        let Some(hydration) = root.hydration.as_mut() else {
            return;
        };
        hydration.reading -= 1;
        hydration.dirty = true;
        let stored = root.snapshot.tracks.get(path);
        let metadata = found
            .metadata
            .or_else(|| stored.map(|stored| stored.metadata.clone()))
            .unwrap_or_default();
        let audio = found
            .audio
            .or_else(|| stored.and_then(|stored| stored.audio.clone().flatten()));
        let record = MetaRecord {
            checksum: found.full_checksum.clone(),
            full_checksum: Some(found.full_checksum),
            audio_checksum: Some(found.audio_checksum),
            size: Some(found.size),
            last_modified: found
                .last_modified
                .or_else(|| hydration.walked_dates.get(path).copied()),
            last_verified_at: Some(now_iso.clone()),
            metadata,
            audio: Some(audio),
            updated_at: now_iso,
        };
        let result = ScanResult {
            track_id: path.into(),
            read_from,
            record,
        };
        if apply_scan_results_to(&mut root.tracks, &mut root.snapshot, &[result], &hydration.adding) {
            root.touch([&path.to_string()]);
        }
        root.loaded += 1;
    }

    /// A batch of a bulk scan: its records and tracks, and its covers.
    fn scanned(&mut self, id: &str, tracks: Vec<Scanned>, covered: Vec<Covered>, unread: Vec<Unread>) {
        let now_iso = self.now_iso();
        let Some(root) = self.root_mut(id) else { return };
        let Some(hydration) = root.hydration.as_mut() else {
            return;
        };
        let results: Vec<ScanResult> = tracks
            .into_iter()
            .map(|found| ScanResult {
                read_from: hydration.read_from.get(&found.path).cloned().unwrap_or_default(),
                track_id: found.path,
                // No checksum yet: the verifier works them out next.
                record: MetaRecord {
                    checksum: String::new(),
                    full_checksum: Some(String::new()),
                    audio_checksum: Some(String::new()),
                    size: Some(found.size),
                    last_modified: Some(found.last_modified),
                    last_verified_at: None,
                    metadata: found.metadata,
                    audio: Some(found.audio),
                    updated_at: now_iso.clone(),
                },
            })
            .collect();
        hydration.failed += unread.len() as u32;
        hydration.dirty |= !results.is_empty() || !covered.is_empty();
        let count = (results.len() + unread.len()) as u32;
        let ids: Vec<String> = results
            .iter()
            .map(|result| result.track_id.clone())
            .chain(covered.iter().map(|one| one.path.clone()))
            .collect();
        // On the root itself: a large library's scan comes in many batches.
        apply_scan_results_to(&mut root.tracks, &mut root.snapshot, &results, &hydration.adding);
        apply_covers_to(&mut root.tracks, &mut root.snapshot, &covered);
        root.touch(&ids);
        root.loaded += count;
    }

    /// The reading done: `.meta/` written if anything changed, the tracks no longer loading.
    fn finish(&mut self, id: &str, requests: &mut Vec<Request>) {
        let Some(root) = self.root_mut(id) else { return };
        let Some(hydration) = root.hydration.take() else { return };
        let settled: Vec<String> = root
            .tracks
            .iter_mut()
            .filter(|track| track.pending.is_some())
            .map(|track| {
                track.pending = None;
                track.id.clone()
            })
            .collect();
        root.touch(&settled);
        root.loading = false;
        root.loaded = hydration.total;
        let label = root.label.clone();
        if hydration.failed > 0 {
            self.notice.error = Some(Text::counted("message.readFailed", hydration.failed).with("name", label));
        }
        if hydration.dirty {
            self.write_meta(id, requests);
        }
    }

    /// The reading could not go on: what `.meta/` had stays shown.
    fn give_up(&mut self, id: &str) {
        let Some(root) = self.root_mut(id) else { return };
        root.hydration = None;
        root.loading = false;
        let settled: Vec<String> = root
            .tracks
            .iter_mut()
            .filter(|track| track.pending.is_some())
            .map(|track| {
                track.pending = None;
                track.id.clone()
            })
            .collect();
        root.touch(&settled);
    }

    /// Writes a root's `.meta/` as it is when the write starts, after any write under way: two
    /// never overlap, and the last written is the latest.
    fn write_meta(&mut self, id: &str, requests: &mut Vec<Request>) {
        let Some(root) = self.root_mut(id) else { return };
        if root.writing {
            root.write_again = true;
            return;
        }
        root.writing = true;
        let text = serialize_meta_snapshot(&root.snapshot);
        let effect = Effect::WriteMeta { root: id.into(), text };
        self.ask(id, Kind::Write, effect, requests);
    }

    fn written(&mut self, id: &str, failed: Option<String>, requests: &mut Vec<Request>) {
        let Some(root) = self.root_mut(id) else { return };
        root.writing = false;
        if std::mem::take(&mut root.write_again) {
            self.write_meta(id, requests);
        } else {
            self.meta_written(id, failed);
            self.rename_written(id);
        }
    }

    /// A resync's walk: the playlists read again if theirs changed, the root read again if its
    /// tracks did.
    fn resynced(&mut self, id: &str, outcome: Outcome, requests: &mut Vec<Request>) {
        let Some(root) = self.root_mut(id) else { return };
        root.resyncing = false;
        let Outcome::Walked { files } = outcome else { return };
        if root.loading {
            return;
        }
        let paths: Vec<String> = files
            .into_iter()
            .map(|file| file.path)
            .filter(|path| !in_quarantine(path))
            .collect();
        let lists: HashSet<&str> = paths
            .iter()
            .map(String::as_str)
            .filter(|path| crate::domain::playlists::is_playlist_file(path))
            .collect();
        let known: HashSet<&str> = root.playlists.iter().map(|playlist| playlist.path.as_str()).collect();
        let reread_lists = lists != known || std::mem::take(&mut root.relist);
        let same = same_track_files(&paths, |path| root.is_track(path), &root.tracks);
        let label = root.label.clone();
        if reread_lists {
            self.read_playlists(id, &paths, requests);
        }
        if !same {
            self.notice.info = Some(Text::new("message.resyncing").with("name", label));
            self.hydrate(id, true, requests);
        }
    }

    fn patches(&mut self) -> Vec<Patch> {
        // Files renamed go first: an interface renames its tracks in place, and the tracks patch
        // after it finds them so.
        let (mut patches, events): (Vec<Patch>, Vec<Patch>) = std::mem::take(&mut self.events)
            .into_iter()
            .partition(|patch| matches!(patch, Patch::Renamed { .. }));
        self.events = events;
        let active = self.active.clone();
        let roots: Vec<RootView> = self
            .roots
            .iter()
            .map(|root| root.view(active.as_deref() == Some(root.id.as_str())))
            .collect();
        if self.sent.roots.as_ref() != Some(&roots) {
            self.sent.roots = Some(roots.clone());
            patches.push(Patch::Roots { roots });
        }
        for root in &mut self.roots {
            if self.active.as_deref() == Some(root.id.as_str())
                && (root.reset || !root.put.is_empty() || !root.removed.is_empty() || root.playlists_changed)
            {
                self.shelf_dirty = true;
            }
            if root.reset || !root.put.is_empty() || !root.removed.is_empty() {
                self.tracks_rev += 1;
                self.indexes.remove(&root.id);
                let put: Vec<Track> = if root.reset {
                    root.tracks.clone()
                } else {
                    root.tracks
                        .iter()
                        .filter(|track| root.put.contains(&track.id))
                        .cloned()
                        .collect()
                };
                if root.reset && root.snapshot.artists.is_some() {
                    patches.push(Patch::Artists {
                        root: root.id.clone(),
                        artists: root.snapshot.artists.clone(),
                    });
                }
                patches.push(Patch::Tracks {
                    root: root.id.clone(),
                    reset: root.reset,
                    put,
                    removed: std::mem::take(&mut root.removed),
                });
                root.reset = false;
                root.put.clear();
            }
            if std::mem::take(&mut root.playlists_changed) {
                patches.push(Patch::Playlists {
                    root: root.id.clone(),
                    playlists: root.playlists.clone(),
                });
            }
        }
        patches.extend(self.duplicates_patch());
        if self.sent.notice.as_ref() != Some(&self.notice) {
            self.sent.notice = Some(self.notice.clone());
            patches.push(Patch::Notice(self.notice.clone()));
        }
        let dialog = self.dialog_view();
        if self.sent.dialog.as_ref() != Some(&dialog) {
            self.sent.dialog = Some(dialog.clone());
            patches.push(Patch::Dialog(dialog));
        }
        let rename = self.rename_view();
        if self.sent.rename.as_ref() != Some(&rename) {
            self.sent.rename = Some(rename.clone());
            patches.push(Patch::Rename(rename));
        }
        let playlist = self.playlist_dialog_view();
        if self.sent.playlist.as_ref() != Some(&playlist) {
            self.sent.playlist = Some(playlist.clone());
            patches.push(Patch::PlaylistDialog(Box::new(playlist)));
        }
        let drop = self.drop_view();
        if self.sent.drop.as_ref() != Some(&drop) {
            self.sent.drop = Some(drop.clone());
            patches.push(Patch::Drop(Box::new(drop)));
        }
        let copy = self.copy_view();
        if self.sent.copy.as_ref() != Some(&copy) {
            self.sent.copy = Some(copy.clone());
            patches.push(Patch::Copy(copy));
        }
        self.lookup_follow();
        let lookup = self.lookup_view();
        if self.sent.lookup.as_ref() != Some(&lookup) {
            self.sent.lookup = Some(lookup.clone());
            patches.push(Patch::Lookup(Box::new(lookup)));
        }
        if let Some(form) = self.dialog_form() {
            patches.push(Patch::DialogForm(Box::new(form)));
        }
        let queue = self.queue_view();
        if self.sent.queue.as_ref() != Some(&queue) {
            self.sent.queue = Some(queue.clone());
            patches.push(Patch::Queue(Box::new(queue)));
        }
        let account = self.account_view();
        if self.sent.account.as_ref() != Some(&account) {
            self.sent.account = Some(account.clone());
            patches.push(Patch::Account(Box::new(account)));
        }
        let people = self.people_view();
        if self.sent.people.as_ref() != Some(&people) {
            self.sent.people = Some(people.clone());
            patches.push(Patch::People(Box::new(people)));
        }
        let server = self.server_view();
        if self.sent.server.as_ref() != Some(&server) {
            self.sent.server = Some(server.clone());
            patches.push(Patch::Server(Box::new(server)));
        }
        let mine = self.mine_view();
        if self.sent.mine.as_ref() != Some(&mine) {
            self.sent.mine = Some(mine.clone());
            patches.push(Patch::Mine(Box::new(mine)));
        }
        let kept = self.kept_playback();
        let keep = match (&kept, &self.sent.kept) {
            (Some(now), last) => now.moved_from(last.as_ref().and_then(Option::as_ref)),
            (None, last) => last.as_ref().is_some_and(Option::is_some),
        };
        if keep {
            let saved = kept
                .as_ref()
                .map(|kept| serde_json::to_string(kept).unwrap_or_default())
                .unwrap_or_default();
            self.sent.kept = Some(kept);
            patches.push(Patch::KeepPlayback { saved });
        }
        if let Some(preferences) = self.preferences_view()
            && self.sent.preferences.as_ref() != Some(preferences)
        {
            let preferences = preferences.clone();
            self.sent.preferences = Some(preferences.clone());
            patches.push(Patch::Preferences(Box::new(preferences)));
        }
        if self.sent.writing.as_ref() != Some(&self.writing) {
            self.sent.writing = Some(self.writing.clone());
            patches.push(Patch::Writing(self.writing.clone()));
        }
        if self.layout_due() {
            let began = self.now();
            patches.extend(self.shelf_patch());
            patches.extend(self.search_patch());
            self.shelf_at = self.now();
            self.shelf_cost = self.shelf_at - began;
        }
        patches.append(&mut self.events);
        patches
    }
}

/// The covers a snapshot names: its tracks' and its artists' pictures (`namesIn`).
fn covers_named(snapshot: &MetaSnapshot) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    let mut seen = HashSet::new();
    let tracks = snapshot
        .tracks
        .iter()
        .map(|(_, record)| record.metadata.cover_data_url.as_deref());
    let artists = snapshot
        .artists
        .iter()
        .flat_map(|artists| artists.iter().map(|(_, picture)| Some(picture.as_str())));
    for name in tracks.chain(artists).filter_map(ref_name) {
        if seen.insert(name) {
            names.push(name.to_string());
        }
    }
    names
}

/// A server's tracks given the classification its list says (2e): every one, as the service
/// keeps it and `.meta/` does not; only those it changes touched.
fn classify_listed(root: &mut Root, listed: &HashMap<String, Listed>) {
    let mut touched = Vec::new();
    for track in &mut root.tracks {
        let classification = listed
            .get(&track.relative_path)
            .and_then(|song| song.classification.clone());
        if track.classification != classification {
            track.classification = classification;
            touched.push(track.id.clone());
        }
    }
    root.touch(&touched);
}
