//! The library's view models as Dart sees them (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md,
//! P2 step 8): flutter_rust_bridge's mirrors of the engine's own types (`jackbird_ui_engine::library`
//! and its `domain`), from which it generates the Dart classes, as `wire.rs` does for P0's slice.
//! Each mirror is the engine's definition copied as it is, its serde attributes left out. They
//! cannot drift: the generated code builds and takes apart each type field by field, so a field or
//! variant that differs from the engine's fails to compile.

#![allow(dead_code, non_camel_case_types, missing_docs)]

use flutter_rust_bridge::frb;
use jackbird_ui_engine::Text;

pub use jackbird_ui_engine::domain::levels::Levels;
pub use jackbird_ui_engine::domain::lists::ListCard;
pub use jackbird_ui_engine::domain::lists::ListEntry;
pub use jackbird_ui_engine::domain::lists::ListKind;
pub use jackbird_ui_engine::domain::lists::SmartList;
pub use jackbird_ui_engine::domain::lookup::LookupChange;
pub use jackbird_ui_engine::domain::lookup::LookupField;
pub use jackbird_ui_engine::domain::lookup::LookupSource;
pub use jackbird_ui_engine::domain::lookup::Release;
pub use jackbird_ui_engine::domain::lookup::ReleaseTrack;
pub use jackbird_ui_engine::domain::order::Repeat;
pub use jackbird_ui_engine::domain::output::OutputKind;
pub use jackbird_ui_engine::domain::queue::PlaybackQueue;
pub use jackbird_ui_engine::domain::queue::QueueItem;
pub use jackbird_ui_engine::domain::rename::ReadStatus;
pub use jackbird_ui_engine::domain::rename::RenamePlan;
pub use jackbird_ui_engine::domain::rename::RenameStatus;
pub use jackbird_ui_engine::domain::roles::Role;
pub use jackbird_ui_engine::domain::scope::Crumb;
pub use jackbird_ui_engine::domain::suggest::{SearchSuggestion, SuggestionKind};
pub use jackbird_ui_engine::domain::transition::Transition;
pub use jackbird_ui_engine::domain::types::AudioProps;
pub use jackbird_ui_engine::domain::types::Classification;
pub use jackbird_ui_engine::domain::types::LibraryView;
pub use jackbird_ui_engine::domain::types::Playlist;
pub use jackbird_ui_engine::domain::types::PlaylistEntry;
pub use jackbird_ui_engine::domain::types::TextField;
pub use jackbird_ui_engine::domain::types::Track;
pub use jackbird_ui_engine::domain::types::TrackMetadata;
pub use jackbird_ui_engine::domain::types::TreeRow;
pub use jackbird_ui_engine::domain::types::TreeRowKind;
pub use jackbird_ui_engine::domain::views::ViewLabels;
pub use jackbird_ui_engine::library::AccountAct;
pub use jackbird_ui_engine::library::AccountView;
pub use jackbird_ui_engine::library::AlbumView;
pub use jackbird_ui_engine::library::Backups;
pub use jackbird_ui_engine::library::Candidate;
pub use jackbird_ui_engine::library::Caps;
pub use jackbird_ui_engine::library::Change;
pub use jackbird_ui_engine::library::ChosenView;
pub use jackbird_ui_engine::library::Closing;
pub use jackbird_ui_engine::library::CopyTab;
pub use jackbird_ui_engine::library::CopyView;
pub use jackbird_ui_engine::library::CoverState;
pub use jackbird_ui_engine::library::DeleteWay;
pub use jackbird_ui_engine::library::Density;
pub use jackbird_ui_engine::library::DialogTab;
pub use jackbird_ui_engine::library::Direction;
pub use jackbird_ui_engine::library::DiscView;
pub use jackbird_ui_engine::library::Disk;
pub use jackbird_ui_engine::library::DropFailure;
pub use jackbird_ui_engine::library::DropReport;
pub use jackbird_ui_engine::library::DropSongView;
pub use jackbird_ui_engine::library::DropTarget;
pub use jackbird_ui_engine::library::DropView;
pub use jackbird_ui_engine::library::DuplicateCopy;
pub use jackbird_ui_engine::library::DuplicateSet;
pub use jackbird_ui_engine::library::DuplicatesView;
pub use jackbird_ui_engine::library::Group;
pub use jackbird_ui_engine::library::GroupKind;
pub use jackbird_ui_engine::library::How;
pub use jackbird_ui_engine::library::InstanceSettings;
pub use jackbird_ui_engine::library::JobState;
pub use jackbird_ui_engine::library::KeyInfo;
pub use jackbird_ui_engine::library::LayerSuggestion;
pub use jackbird_ui_engine::library::Look;
pub use jackbird_ui_engine::library::LookupBusy;
pub use jackbird_ui_engine::library::LookupCover;
pub use jackbird_ui_engine::library::LookupView;
pub use jackbird_ui_engine::library::Me;
pub use jackbird_ui_engine::library::MenuAct;
pub use jackbird_ui_engine::library::MenuFacts;
pub use jackbird_ui_engine::library::MenuFor;
pub use jackbird_ui_engine::library::MenuItem;
pub use jackbird_ui_engine::library::MineAct;
pub use jackbird_ui_engine::library::MineView;
pub use jackbird_ui_engine::library::Moved;
pub use jackbird_ui_engine::library::MySettings;
pub use jackbird_ui_engine::library::Notice;
pub use jackbird_ui_engine::library::Pane;
pub use jackbird_ui_engine::library::PeakFall;
pub use jackbird_ui_engine::library::PeopleView;
pub use jackbird_ui_engine::library::PlanView;
pub use jackbird_ui_engine::library::PlayerAct;
pub use jackbird_ui_engine::library::PlaylistChoice;
pub use jackbird_ui_engine::library::PlaylistDialogView;
pub use jackbird_ui_engine::library::PlaylistMode;
pub use jackbird_ui_engine::library::Preferences;
pub use jackbird_ui_engine::library::PreferencesChange;
pub use jackbird_ui_engine::library::Profile;
pub use jackbird_ui_engine::library::Progress;
pub use jackbird_ui_engine::library::QueueView;
pub use jackbird_ui_engine::library::Replace;
pub use jackbird_ui_engine::library::Resume;
pub use jackbird_ui_engine::library::RootView;
pub use jackbird_ui_engine::library::Scope;
pub use jackbird_ui_engine::library::ScopeView;
pub use jackbird_ui_engine::library::SearchGroup;
pub use jackbird_ui_engine::library::SearchResult;
pub use jackbird_ui_engine::library::SearchView;
pub use jackbird_ui_engine::library::ServerAct;
pub use jackbird_ui_engine::library::ServerView;
pub use jackbird_ui_engine::library::SessionInfo;
pub use jackbird_ui_engine::library::Settings;
pub use jackbird_ui_engine::library::ShareCandidate;
pub use jackbird_ui_engine::library::SharingView;
pub use jackbird_ui_engine::library::ShelfPatch;
pub use jackbird_ui_engine::library::ShowView;
pub use jackbird_ui_engine::library::SignInStep;
pub use jackbird_ui_engine::library::SmtpShown;
pub use jackbird_ui_engine::library::SongLayers;
pub use jackbird_ui_engine::library::Sound;
pub use jackbird_ui_engine::library::SpectrumLook;
pub use jackbird_ui_engine::library::TargetKind;
pub use jackbird_ui_engine::library::Tone;
pub use jackbird_ui_engine::library::TrashedSong;
pub use jackbird_ui_engine::library::UpdateView;
pub use jackbird_ui_engine::library::UpdateWay;
pub use jackbird_ui_engine::library::UsageView;
pub use jackbird_ui_engine::library::Writing;

/// What a root's source can do, as the host tells it when the root is added.
#[frb(mirror(Caps))]
pub struct _Caps {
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

/// A root as its tab and the library around it show it.
#[frb(mirror(RootView))]
pub struct _RootView {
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
    /// Its songs being classified: how many of how many.
    pub classifying: Option<Progress>,
}

/// How far a long work has gone.
#[frb(mirror(Progress))]
pub struct _Progress {
    /// How many are done.
    pub done: u32,
    /// Of how many.
    pub total: u32,
}

/// What the library says to the person: an error, and a word.
#[frb(mirror(Notice))]
pub struct _Notice {
    /// Something went wrong.
    pub error: Option<Text>,
    /// Something to know.
    pub info: Option<Text>,
}

/// How the library lists a root: its folders, or grouped by tags, or its playlists.
#[frb(mirror(LibraryView))]
pub enum _LibraryView {
    /// Its folders.
    Files,
    /// Its playlists.
    Playlists,
    /// By album artist, then album.
    AlbumsByArtist,
    /// By album.
    Albums,
    /// Its compilations.
    Compilations,
}

/// What a tree row is.
#[frb(mirror(TreeRowKind))]
pub enum _TreeRowKind {
    /// A folder (Files) or a group (the other views).
    Album,
    /// A disc of an album.
    Disc,
    /// A song.
    Track,
}

/// One row of the library's tree (`WizardTreeRow`).
#[frb(mirror(TreeRow))]
pub struct _TreeRow {
    /// Unique in the tree.
    pub key: String,
    /// A folder, a disc or a song.
    pub kind: Option<TreeRowKind>,
    /// A folder's path (Files), or a group's key (the other views): what opens and closes it.
    pub album: String,
    /// Its name.
    pub label: String,
    /// The row it is under.
    pub parent_key: Option<String>,
    /// How deep it is.
    pub depth: u32,
    /// A disc's number.
    pub disc: Option<String>,
    /// Open.
    pub expanded: Option<bool>,
    /// With the songs out of the tree: a folder or group that holds no other.
    pub leaf: Option<bool>,
    /// A song's id.
    pub track_id: Option<String>,
    /// A song's number.
    pub track_number: Option<String>,
    /// A song's artist.
    pub artist: Option<String>,
    /// A song's path in the root.
    pub relative_path: Option<String>,
    /// A song's codec, as its mark shows it.
    pub format: Option<String>,
    /// Small text at the row's end.
    pub meta: Option<String>,
    /// An album's line under its name.
    pub sub: Option<String>,
    /// An album's cover, as its tracks hold it.
    pub cover: Option<String>,
    /// Drawn with a cover's room.
    pub framed: Option<bool>,
    /// Its picture drawn round: an artist's.
    pub round: Option<bool>,
    /// A view's group: its tracks' ids, in the order they play.
    pub track_ids: Option<Vec<String>>,
    /// The view a row belongs to, when it is not Files.
    pub in_view: Option<LibraryView>,
    /// A playlist's path.
    pub playlist: Option<String>,
    /// An entry's place in its playlist.
    pub playlist_index: Option<u32>,
    /// The liked songs' list.
    pub liked: Option<bool>,
    /// "All songs".
    pub all_songs: Option<bool>,
    /// A playlist entry that is not in the library.
    pub missing: Option<bool>,
    /// A song whose tags are not read yet.
    pub pending: Option<bool>,
}

/// A track's tags (`TrackMetadata`): the text fields, the cover, and the ids a file may carry.
/// A field a record kept before it existed reads as empty.
#[frb(mirror(TrackMetadata))]
pub struct _TrackMetadata {
    /// The title.
    pub title: String,
    /// The artist.
    pub artist: String,
    /// The album.
    pub album: String,
    /// The year.
    pub year: String,
    /// The genre.
    pub genre: String,
    /// The track, `n` or `n/total`.
    pub track_number: String,
    /// The disc, `n` or `n/total`.
    pub disc_number: String,
    /// The album's artist, when it is not each track's.
    pub album_artist: String,
    /// Part of a compilation: "1" (or as the file holds it); "" when not.
    pub compilation: String,
    /// Who wrote the music.
    pub composer: String,
    /// The comment.
    pub comment: String,
    /// The lyrics, unsynchronised.
    pub lyrics: String,
    /// Beats per minute, a whole number as text; "" when not known.
    pub bpm: String,
    /// The cover, as a data URL; none without one.
    pub cover_data_url: Option<String>,
    /// MusicBrainz' release.
    pub mb_album_id: Option<String>,
    /// MusicBrainz' release group.
    pub mb_release_group_id: Option<String>,
    /// MusicBrainz' album artist.
    pub mb_album_artist_id: Option<String>,
    /// MusicBrainz' release track.
    pub mb_release_track_id: Option<String>,
    /// MusicBrainz' recording.
    pub mb_recording_id: Option<String>,
    /// Discogs' release.
    pub discogs_release_id: Option<String>,
    /// jackbird's own identity of the song.
    pub jackbird_track_id: Option<String>,
}

/// A file's audio (`AudioProps`, crates/tags' `Audio`): its length, rates, channels and depth.
#[frb(mirror(AudioProps))]
pub struct _AudioProps {
    /// Its length.
    pub duration_ms: f64,
    /// kbit/s; its average for a variable one.
    pub bitrate: f64,
    /// Hz; 0 where it is not known.
    pub sample_rate: f64,
    /// Its channels.
    pub channels: f64,
    /// Bits per sample; 0 for MP3.
    pub bits: f64,
    /// A variable bitrate.
    pub vbr: bool,
    /// Its type as an iPod's database names it.
    pub kind: Option<String>,
}

/// A track of a root (`Track`).
#[frb(mirror(Track))]
pub struct _Track {
    /// Its id.
    pub id: String,
    /// Its file's name.
    pub name: String,
    /// Its path in the root.
    pub relative_path: String,
    /// Its size in bytes.
    pub size: f64,
    /// Its checksum.
    pub checksum: String,
    /// The whole file's checksum.
    pub full_checksum: Option<String>,
    /// Its audio's checksum.
    pub audio_checksum: Option<String>,
    /// When it was last changed (ms).
    pub last_modified: Option<f64>,
    /// When it was last verified.
    pub last_verified_at: Option<String>,
    /// Its tags.
    pub metadata: TrackMetadata,
    /// Its audio, when known.
    pub audio: Option<AudioProps>,
    /// Its tags not read yet.
    pub pending: Option<bool>,
    /// How it is classified, once its folder's songs are.
    pub classification: Option<Classification>,
}

/// What a song sounds like and how it is classified (`Classification`).
#[frb(mirror(Classification))]
pub struct _Classification {
    /// Beats a minute.
    pub bpm: Option<f64>,
    /// Its key, as DJ programs write it.
    pub key: Option<String>,
    /// Its place on the Camelot wheel.
    pub camelot: Option<String>,
    /// Its styles.
    pub style: Option<String>,
    /// Its loudness, LUFS.
    pub loudness: Option<f64>,
    /// ReplayGain's track gain, dB.
    pub replay_gain: Option<f64>,
    /// Its true peak, dBTP.
    pub true_peak: Option<f64>,
    /// Its RMS level, dBFS.
    pub energy: Option<f64>,
    /// Its spectral centroid, Hz.
    pub brightness: Option<f64>,
    /// Notes started a second.
    pub onsets: Option<f64>,
}

/// One entry of a playlist (`PlaylistEntry`).
#[frb(mirror(PlaylistEntry))]
pub struct _PlaylistEntry {
    /// The track's path in the root; none when it cannot be resolved.
    pub path: Option<String>,
    /// The line as the file had it.
    pub raw: String,
    /// From `#EXTINF`, when there was one.
    pub title: Option<String>,
    /// From `#EXTINF`, in seconds.
    pub duration: Option<f64>,
}

/// A playlist of a root (`Playlist`).
#[frb(mirror(Playlist))]
pub struct _Playlist {
    /// Its path in the root.
    pub path: String,
    /// Its file name without the extension.
    pub name: String,
    /// Its entries.
    pub entries: Vec<PlaylistEntry>,
}

/// The open folders, and what the last of them holds.
#[frb(mirror(Levels))]
pub struct _Levels {
    /// The open folders, from the top one down: one per level.
    pub open: Vec<TreeRow>,
    /// What the last of them holds; with none open, the list's top level.
    pub rows: Vec<TreeRow>,
}

/// One step of the album sheet's breadcrumb: a row to go back to, or the root's top (`key` none).
#[frb(mirror(Crumb))]
pub struct _Crumb {
    /// The row's key.
    pub key: Option<String>,
    /// Its label.
    pub label: String,
}

/// One song of a list's card: found in the root, or an entry whose file is not there.
#[frb(mirror(ListEntry))]
pub struct _ListEntry {
    /// Unique in its card.
    pub key: String,
    /// Its place in the list.
    pub index: u32,
    /// The song's id.
    pub track_id: Option<String>,
    /// Its title.
    pub title: String,
    /// Who and which album.
    pub sub: String,
    /// Its own cover.
    pub cover: Option<String>,
    /// Not in the root.
    pub missing: bool,
}

/// What a list is.
#[frb(mirror(ListKind))]
pub enum _ListKind {
    /// "All songs".
    All,
    /// The liked songs.
    Liked,
    /// A playlist.
    Playlist,
    /// A smart list: a search kept.
    Smart,
}

/// A smart list: a search kept by name.
#[frb(mirror(SmartList))]
pub struct _SmartList {
    /// Its name.
    pub name: String,
    /// The search, as typed.
    pub query: String,
}

/// A list as Details shows it.
#[frb(mirror(ListCard))]
pub struct _ListCard {
    /// Its key.
    pub key: String,
    /// Its name.
    pub name: String,
    /// What it is.
    pub kind: ListKind,
    /// A playlist's file.
    pub path: Option<String>,
    /// Its songs.
    pub entries: Vec<ListEntry>,
    /// Its songs found, in its order.
    pub track_ids: Vec<String>,
    /// How long its songs found last.
    pub duration_ms: f64,
}

/// The words and the order a view needs.
#[frb(mirror(ViewLabels))]
pub struct _ViewLabels {
    /// An artist not known.
    pub unknown_artist: String,
    /// An album not known.
    pub unknown_album: String,
    /// A compilation's artist.
    pub various_artists: String,
    /// A playlist's entry not found.
    pub missing: String,
    /// The liked songs' list's name.
    pub liked: String,
    /// "All songs".
    pub all_songs: String,
    /// The language.
    pub locale: String,
    /// The automatic lists' "By tempo".
    pub by_tempo: String,
    /// "By key".
    pub by_key: String,
    /// "Not classified yet".
    pub unclassified: String,
}

/// What the shelf is laid out with: the interface's words and preferences.
#[frb(mirror(Settings))]
pub struct _Settings {
    /// The views' words, and the language.
    pub labels: ViewLabels,
    /// An album without a title.
    pub untitled: String,
}

/// What a click on a group's song plays with: a track's album, or its artist.
#[frb(mirror(Group))]
pub enum _Group {
    /// Its album (Albums).
    Album,
    /// Its artist (Artists).
    Artist,
}

/// What to do with the tracks a `play` intent finds.
#[frb(mirror(How))]
pub enum _How {
    /// Play them from the one found (the one playing: paused or resumed, `toggle`).
    Play,
    /// Queue them after the one playing.
    Next,
    /// Queue them at the end.
    End,
    /// Queue them with the first loaded, paused (nothing starts by itself).
    Cue,
    /// Nothing: the interface wants the list (a menu's).
    List,
}

/// What Details shows: a label and its tracks, by id.
#[frb(mirror(ScopeView))]
pub struct _ScopeView {
    /// Its label.
    pub label: String,
    /// Its tracks, by id.
    pub track_ids: Vec<String>,
    /// Its tracks in the order they play (a view's group, a playlist); else its albums say it.
    pub ordered: bool,
    /// The whole root.
    pub whole: bool,
}

/// A disc of an album of Details.
#[frb(mirror(DiscView))]
pub struct _DiscView {
    /// Its number.
    pub number: f64,
    /// Its tracks, by id, in order.
    pub track_ids: Vec<String>,
}

/// An album of Details.
#[frb(mirror(AlbumView))]
pub struct _AlbumView {
    /// Who it is by and its title, without case.
    pub key: String,
    /// Its title.
    pub title: String,
    /// Its artist.
    pub artist: String,
    /// Its first year.
    pub year: String,
    /// Its first track's genre.
    pub genre: String,
    /// The first cover one of its tracks has.
    pub cover_data_url: Option<String>,
    /// In disc-number order.
    pub discs: Vec<DiscView>,
}

/// What changed of the shelf; a part left out is as it was. With another root, every part.
#[frb(mirror(ShelfPatch))]
pub struct _ShelfPatch {
    /// The active root.
    pub root: Option<String>,
    /// The tree's visible rows, in order.
    pub rows: Option<Vec<TreeRow>>,
    /// A phone's list of the same rows.
    pub levels: Option<Levels>,
    /// What Details shows.
    pub scope: Option<ScopeView>,
    /// Where it comes from, as a breadcrumb.
    pub crumbs: Option<Vec<Crumb>>,
    /// Its tracks as albums and discs.
    pub albums: Option<Vec<AlbumView>>,
    /// The Lists view's cards (none in the other views).
    pub lists: Option<Vec<ListCard>>,
}

/// What a group found is.
#[frb(mirror(GroupKind))]
pub enum _GroupKind {
    /// An artist.
    Artist,
    /// An album.
    Album,
}

/// An artist or an album found: its name, what goes under it, a song of it (to go to it), a cover.
#[frb(mirror(SearchGroup))]
pub struct _SearchGroup {
    /// Its key in Artists or Albums.
    pub key: String,
    /// An artist or an album.
    pub kind: GroupKind,
    /// Its name.
    pub title: String,
    /// An album's artist.
    pub sub: String,
    /// A song of it.
    pub track_id: String,
    /// The first cover of its songs.
    pub cover: Option<String>,
    /// How many songs it has.
    pub count: u32,
}

/// A song found, as the queue draws a track.
#[frb(mirror(SearchResult))]
pub struct _SearchResult {
    /// The track.
    pub id: String,
    /// Its title (its file's name without one).
    pub title: String,
    /// Its artist.
    pub artist: String,
    /// Its album.
    pub album: String,
    /// How long it lasts, written.
    pub duration: String,
    /// Its codec's family (its colour).
    pub codec: String,
    /// Its cover.
    pub cover: Option<String>,
}

/// What the query finds in the active root.
#[frb(mirror(SearchView))]
pub struct _SearchView {
    /// What was searched.
    pub query: String,
    /// A few artists.
    pub artists: Vec<SearchGroup>,
    /// A few albums.
    pub albums: Vec<SearchGroup>,
    /// The first songs, best first.
    pub results: Vec<SearchResult>,
    /// How many songs answer.
    pub total: u32,
    /// What the filter being written can be, or the filters a word begins.
    pub suggestions: Vec<SearchSuggestion>,
    /// It can be kept as a smart list: it has a filter, and no list keeps it yet.
    pub can_save: bool,
}

/// One suggestion of the search's (`SearchSuggestion`).
#[frb(mirror(SearchSuggestion))]
pub struct _SearchSuggestion {
    /// The query once taken.
    pub query: String,
    /// What it writes.
    pub text: String,
    /// What it shows; empty for a filter's name.
    pub label: String,
    /// Which filter.
    pub kind: SuggestionKind,
    /// A filter's name, not a value.
    pub name: bool,
    /// How many songs it finds.
    pub count: Option<u32>,
}

/// Which filter a suggestion is of (`SuggestionKind`).
#[frb(mirror(SuggestionKind))]
pub enum _SuggestionKind {
    /// A tempo.
    Bpm,
    /// A key.
    Key,
    /// A genre.
    Genre,
    /// A style.
    Style,
    /// An energy's third.
    Energy,
    /// A year.
    Year,
    /// A decade.
    Decade,
}

/// A song of a group of copies.
#[frb(mirror(DuplicateCopy))]
pub struct _DuplicateCopy {
    /// Its track.
    pub id: String,
    /// Where it is in the root.
    pub path: String,
    /// Its format, rates and length, then its size.
    pub facts: String,
    /// It has a cover.
    pub cover: bool,
}

/// A group of copies, as the dialog lists it.
#[frb(mirror(DuplicateSet))]
pub struct _DuplicateSet {
    /// `audio:<checksum>` or `song:<key>`.
    pub key: String,
    /// Its first song's title (or file name).
    pub title: String,
    /// Its first song's artist.
    pub artist: String,
    /// Its songs, in path order.
    pub copies: Vec<DuplicateCopy>,
    /// Of exact copies, the one kept; of probable ones, the best in quality.
    pub chosen: String,
}

/// A root's duplicates.
#[frb(mirror(DuplicatesView))]
pub struct _DuplicatesView {
    /// The root.
    pub root: String,
    /// The same audio.
    pub exact: Vec<DuplicateSet>,
    /// The same artist and title, the audio not the same.
    pub probable: Vec<DuplicateSet>,
    /// Songs whose audio is not summed yet.
    pub unchecked: u32,
}

/// Which file is being written: the `at`-th (from 1) of `total`; `total` 0 when none is.
#[frb(mirror(Writing))]
pub struct _Writing {
    /// Which, from 1.
    pub at: u32,
    /// Of how many.
    pub total: u32,
    /// Its file's name.
    pub name: String,
}

/// Whose tags a save changes in the family library: everyone's (an editor's) or one's own version.
/// Elsewhere it is always the file's.
#[frb(mirror(Scope))]
pub enum _Scope {
    /// The file's, for everyone.
    Family,
    /// One's own version.
    Mine,
}

/// The dialog's tabs.
#[frb(mirror(DialogTab))]
pub enum _DialogTab {
    /// The files' info.
    Info,
    /// Their tags.
    Edit,
    /// Their names.
    Rename,
    /// Removing them.
    Danger,
}

/// A text field of the tags (every field but the cover and the ids).
#[frb(mirror(TextField))]
pub enum _TextField {
    Title,
    Artist,
    Album,
    Year,
    Genre,
    TrackNumber,
    DiscNumber,
    AlbumArtist,
    Compilation,
    Composer,
    Comment,
    Lyrics,
    Bpm,
}

/// What a drop's root is.
#[frb(mirror(TargetKind))]
pub enum _TargetKind {
    /// One's own music on a server: uploaded.
    Server,
    /// A folder: written into it.
    Folder,
    /// An iPod: staged and sent.
    Ipod,
}

/// Where songs dropped (or copied) go.
#[frb(mirror(DropTarget))]
pub struct _DropTarget {
    /// The root.
    pub root: String,
    /// What it is.
    pub kind: TargetKind,
    /// Its name.
    pub label: String,
}

/// A song in the dialog.
#[frb(mirror(DropSongView))]
pub struct _DropSongView {
    /// Its path in what was dropped (or in its tab).
    pub from: String,
    /// Where it would land.
    pub to: String,
    /// The tags its place needs that it lacks.
    pub missing: Vec<TextField>,
    /// Its tags, as they will be written.
    pub tags: TrackMetadata,
}

/// A song that could not land, and why.
#[frb(mirror(DropFailure))]
pub struct _DropFailure {
    /// Its path in what was dropped.
    pub from: String,
    /// Why.
    pub why: String,
}

/// What became of the songs.
#[frb(mirror(DropReport))]
pub struct _DropReport {
    /// Landed.
    pub added: u32,
    /// There already.
    pub existing: u32,
    /// Not landed.
    pub failed: Vec<DropFailure>,
    /// Not songs (or not copied).
    pub left_out: u32,
}

/// The drop's dialog and its placeholder, as the interface draws them. The patterns are not sent
/// back (what is typed is the interface's).
#[frb(mirror(DropView))]
pub struct _DropView {
    /// Where a drop on the active root would go…
    pub here: Option<DropTarget>,
    /// …or why it cannot.
    pub refusal: Option<Text>,
    /// The dialog shown.
    pub open: bool,
    /// Its songs come from another tab.
    pub copied: bool,
    /// The songs dropped are being read.
    pub reading: bool,
    /// Where they go.
    pub target: Option<DropTarget>,
    /// The songs.
    pub songs: Vec<DropSongView>,
    /// Those that lack tags their place needs.
    pub lacking: u32,
    /// Files that are not songs (or not copied).
    pub left_out: u32,
    /// A song is a compilation: their pattern shows too.
    pub compilations: bool,
    /// What reading the names filled.
    pub read_note: Option<Text>,
    /// Landing them.
    pub busy: bool,
    /// How many have landed (or not).
    pub done: u32,
    /// The one landing.
    pub current: String,
    /// The bytes of those done, and of them all.
    pub bytes_done: f64,
    /// The bytes of them all.
    pub bytes_total: f64,
    /// What became of them.
    pub report: Option<DropReport>,
    /// Why it all failed.
    pub error: Option<Text>,
}

/// A tab "Copy to…" offers.
#[frb(mirror(CopyTab))]
pub struct _CopyTab {
    /// The root.
    pub id: String,
    /// Its name.
    pub label: String,
    /// What it is, when it can take songs…
    pub kind: Option<TargetKind>,
    /// …or why it cannot.
    pub why: Option<Text>,
}

/// "Copy to…", as the interface draws it.
#[frb(mirror(CopyView))]
pub struct _CopyView {
    /// Shown.
    pub open: bool,
    /// What the songs are called.
    pub label: Text,
    /// The other tabs, in their order.
    pub tabs: Vec<CopyTab>,
}

/// Where a release comes from.
#[frb(mirror(LookupSource))]
pub enum _LookupSource {
    /// MusicBrainz.
    Musicbrainz,
    /// Discogs.
    Discogs,
}

/// The tags a release gives, and only those.
#[frb(mirror(LookupField))]
pub enum _LookupField {
    Title,
    Artist,
    Album,
    AlbumArtist,
    TrackNumber,
    DiscNumber,
    Year,
    Genre,
    MbAlbumId,
    MbReleaseGroupId,
    MbAlbumArtistId,
    MbReleaseTrackId,
    MbRecordingId,
    DiscogsReleaseId,
}

/// One track of a release, where it is on it.
#[frb(mirror(ReleaseTrack))]
pub struct _ReleaseTrack {
    /// Its disc.
    pub disc: i64,
    /// Its number on it.
    pub number: i64,
    /// Its title.
    pub title: String,
    /// Its own artist, else the release's.
    pub artist: String,
    /// Its length.
    pub length_ms: Option<f64>,
    /// MusicBrainz's recording.
    pub recording_id: Option<String>,
    /// MusicBrainz's track of the release.
    pub release_track_id: Option<String>,
}

/// A release as either source gives it: a search's summary (no tracks) or the whole of it.
#[frb(mirror(Release))]
pub struct _Release {
    /// Its source.
    pub source: LookupSource,
    /// Its id there.
    pub id: String,
    /// Its title.
    pub title: String,
    /// Its artist.
    pub artist: String,
    /// "" when not known.
    pub year: String,
    /// Its country.
    pub country: String,
    /// "CD", "2×Vinyl", …
    pub format: String,
    /// How many tracks, when known.
    pub track_count: Option<i64>,
    /// How many discs.
    pub disc_count: i64,
    /// The genre most said.
    pub genre: String,
    /// Empty in a search's summary.
    pub tracks: Vec<ReleaseTrack>,
    /// MusicBrainz's release group.
    pub release_group_id: Option<String>,
    /// MusicBrainz's album artist.
    pub artist_id: Option<String>,
}

/// One tag a release would change.
#[frb(mirror(LookupChange))]
pub struct _LookupChange {
    /// The tag.
    pub field: LookupField,
    /// What the file has.
    pub from: String,
    /// What the release says.
    pub to: String,
}

/// A release found, and how well it fits the files, 0 to 100.
#[frb(mirror(Candidate))]
pub struct _Candidate {
    /// Its summary.
    pub release: Release,
    /// Its fit.
    pub fit: u32,
}

/// What is being asked.
#[frb(mirror(LookupBusy))]
pub enum _LookupBusy {
    /// The releases.
    Search,
    /// The one chosen, whole.
    Release,
}

/// Where the chosen release's cover is.
#[frb(mirror(CoverState))]
pub enum _CoverState {
    /// Being fetched.
    Loading,
    /// Here.
    Ready,
    /// It has none.
    Missing,
    /// Discogs' pictures cannot be read by a page (their server does not allow it).
    Discogs,
}

/// The chosen release's cover.
#[frb(mirror(LookupCover))]
pub struct _LookupCover {
    /// Where it is; none before a release is chosen.
    pub state: Option<CoverState>,
    /// The picture, scaled, as a data URL.
    pub data_url: String,
    /// Written with the fields.
    pub on: bool,
}

/// One file of the chosen release's plan, as the table shows it.
#[frb(mirror(PlanView))]
pub struct _PlanView {
    /// The file.
    pub track_id: String,
    /// Its file's name.
    pub name: String,
    /// The release's track it is.
    pub track: Option<ReleaseTrack>,
    /// What would change.
    pub changes: Vec<LookupChange>,
}

/// The release chosen.
#[frb(mirror(ChosenView))]
pub struct _ChosenView {
    /// It, whole.
    pub release: Release,
    /// Its fit.
    pub fit: u32,
    /// Per file, what would change.
    pub plans: Vec<PlanView>,
    /// The fields some file would change, as the table's columns (the ids apart).
    pub columns: Vec<LookupField>,
    /// The ids some file would change, under one box.
    pub ids: Vec<LookupField>,
    /// The files paired with none of its tracks.
    pub unpaired: u32,
}

/// The lookup, as its panel shows it.
#[frb(mirror(LookupView))]
pub struct _LookupView {
    /// The album looked for.
    pub album: String,
    /// Its artist.
    pub artist: String,
    /// Where to look.
    pub sources: Vec<LookupSource>,
    /// Whether Discogs' token is known.
    pub token: bool,
    /// What is being asked.
    pub busy: Option<LookupBusy>,
    /// What failed, each source's.
    pub errors: Vec<Text>,
    /// Searched at least once (an empty list then says nothing was found).
    pub searched: bool,
    /// The releases found, the best fit first.
    pub candidates: Vec<Candidate>,
    /// The one chosen.
    pub chosen: Option<ChosenView>,
    /// The fields ticked.
    pub fields: Vec<LookupField>,
    /// Its cover.
    pub cover: LookupCover,
    /// The files the fields ticked (and the cover) would change.
    pub count: u32,
}

/// How a root's songs are deleted, for the Delete tab's text and its key.
#[frb(mirror(DeleteWay))]
pub enum _DeleteWay {
    /// To the server's trash (a family library's).
    Trash,
    /// Into the folder's quarantine.
    Quarantine,
    /// Only out of the list (a folder only read, an iPod's).
    List,
}

/// Which way the Rename tab works.
#[frb(mirror(Direction))]
pub enum _Direction {
    /// The tags give the file's name.
    ToName,
    /// The name (and its folders) gives the tags.
    FromName,
    /// A database gives them (lookup, step 7).
    Lookup,
}

/// A file renamed: its path before and after.
#[frb(mirror(Moved))]
pub struct _Moved {
    /// Its path before.
    pub from: String,
    /// And now.
    pub to: String,
}

/// What a track's rename would do.
#[frb(mirror(RenameStatus))]
pub enum _RenameStatus {
    /// A new name.
    Ok,
    /// Nothing.
    Same,
    /// No name left.
    Empty,
    /// A name taken.
    Clash,
}

/// What renaming one track would do.
#[frb(mirror(RenamePlan))]
pub struct _RenamePlan {
    /// The track.
    pub track_id: String,
    /// Its path.
    pub from: String,
    /// Its new path.
    pub to: String,
    /// The new file name, extension included.
    pub name: String,
    /// The part of the path the pattern names, before.
    pub shown_from: String,
    /// And after.
    pub shown: String,
    /// What it would do.
    pub status: RenameStatus,
}

/// What reading a track's name would do.
#[frb(mirror(ReadStatus))]
pub enum _ReadStatus {
    /// Set tags.
    Ok,
    /// Nothing new.
    Same,
    /// The name does not match.
    Nomatch,
}

/// What the playlist dialog asks.
#[frb(mirror(PlaylistMode))]
pub enum _PlaylistMode {
    /// Add tracks to a playlist (one of the root's, or a new one).
    Add,
    /// Save the queue as a playlist.
    Queue,
    /// Delete a playlist.
    Delete,
    /// Rename a playlist.
    Rename,
}

/// One of the root's playlists, to add to.
#[frb(mirror(PlaylistChoice))]
pub struct _PlaylistChoice {
    /// Its path.
    pub path: String,
    /// Its name.
    pub name: String,
    /// How many entries it has.
    pub count: u32,
}

/// The playlist dialog as the interface draws it. The name typed is the interface's: it is not
/// sent back.
#[frb(mirror(PlaylistDialogView))]
pub struct _PlaylistDialogView {
    /// Shown.
    pub open: bool,
    /// What it asks.
    pub mode: PlaylistMode,
    /// The root it is for (saving the queue: the one chosen).
    pub root: Option<String>,
    /// The playlist renamed or deleted.
    pub path: Option<String>,
    /// Its name.
    pub name: String,
    /// What the tracks added are (a menu's words).
    pub label: Text,
    /// In the queue's dialog.
    pub sub: bool,
    /// Adding: the root's playlists, by name.
    pub choices: Vec<PlaylistChoice>,
    /// Why the name typed cannot be used (once something is typed).
    pub problem: Option<Text>,
    /// Why it failed.
    pub error: Option<Text>,
    /// Where a new playlist goes.
    pub hint: Option<Text>,
    /// Its heading.
    pub title: Option<Text>,
    /// Working.
    pub busy: bool,
    /// Its main key can run.
    pub ready: bool,
}

/// What a menu is for.
#[frb(mirror(MenuFor))]
pub enum _MenuFor {
    /// A tree row: a track, a folder or group, a playlist, or a playlist's entry.
    Row {
        /// Its key.
        key: String,
    },
    /// A track in Details' album sheet (which adds "Show in library").
    Track {
        /// Its id.
        track: String,
    },
    /// An album's card in Details.
    Album {
        /// Its title.
        title: String,
        /// Its tracks, in the order they play.
        tracks: Vec<String>,
    },
    /// A list's card in Details (all songs, the liked ones, a playlist).
    List {
        /// What list.
        kind: ListKind,
        /// Its name.
        name: String,
        /// A playlist's file.
        path: Option<String>,
        /// Its tracks, in its order.
        tracks: Vec<String>,
    },
    /// What Details shows (its own ⋮): its songs queued; an artist's picture.
    Shown {
        /// The artist it shows, if it shows one.
        artist: Option<String>,
    },
}

/// What only the interface knows yet, given with the menu.
#[frb(mirror(MenuFacts))]
pub struct _MenuFacts {
    /// There is an iPod to send the root's songs to.
    pub send_to_ipod: bool,
    /// The root is an iPod opened in a browser that its songs can be taken off (B5 of
    /// RECORD/2026-12-23.ipod-web-writing.WIP.md): known only some time after it opens.
    pub remove_from_ipod: bool,
    /// The root's server has a shared queue the person may add to
    /// (ROADMAP/2026-12-24/shared-queue.md, Q2).
    pub shared_queue: bool,
}

/// An item of a menu.
#[frb(mirror(MenuItem))]
pub struct _MenuItem {
    /// What it does (its glyph and row are the interface's, by it).
    pub id: String,
    /// What it says.
    pub label: Text,
    /// It removes or deletes.
    pub danger: bool,
    /// A rule above it.
    pub rule: bool,
    /// Shown, but not to be chosen.
    pub disabled: bool,
}

/// Which pane comes into view (a phone's).
#[frb(mirror(Pane))]
pub enum _Pane {
    /// The library's tree.
    Library,
    /// Details.
    Details,
}

/// What a menu's item asks of the interface, where it is still its own.
#[frb(mirror(MenuAct))]
pub enum _MenuAct {
    /// A pane in view.
    Pane {
        /// Which.
        pane: Pane,
    },
    /// A track shown in the library (the engine opened the rows above it): the list scrolls to it.
    Revealed {
        /// Its root.
        root: String,
        /// The track.
        track: String,
    },
    /// "Copy to…" asked: the interface looks for the iPods (whether each can be written).
    CopyAsked,
    /// Songs to send to an iPod (the iPod's dialog).
    SendToIpod {
        /// Their root.
        root: String,
        /// The songs.
        tracks: Vec<String>,
    },
    /// Songs to take off an iPod (the iPod's dialog).
    RemoveFromIpod {
        /// Their root.
        root: String,
        /// The songs.
        tracks: Vec<String>,
    },
    /// Songs of the family library to add to its shared queue (the service's `queue/add`).
    SharedQueue {
        /// Their root.
        root: String,
        /// The songs.
        tracks: Vec<String>,
    },
    /// An artist's picture to choose (the picture dialog).
    ArtistPicture {
        /// The artist.
        artist: String,
    },
    /// Songs of someone's music shared with one, to add to one's own (the service's `adopt`).
    Adopt {
        /// Their root.
        root: String,
        /// The songs.
        tracks: Vec<String>,
    },
}

/// One track of the queue: which open root it is in, and its id there.
#[frb(mirror(QueueItem))]
pub struct _QueueItem {
    /// Its root.
    pub root_id: String,
    /// Its id in the root.
    pub track_id: String,
    /// Put in the queue on purpose.
    pub queued: Option<bool>,
    /// Queued by Shuffle, not by the person.
    pub mixed: Option<bool>,
    /// Came in with a disc played whole: next, but not queued by hand.
    pub disc: Option<bool>,
}

/// What is playing, and where it came from.
#[frb(mirror(PlaybackQueue))]
pub struct _PlaybackQueue {
    /// Its tracks.
    pub items: Vec<QueueItem>,
    /// Where they came from.
    pub source_label: String,
}

/// Repeat: off, the whole queue, or this track.
#[frb(mirror(Repeat))]
pub enum _Repeat {
    /// Off.
    Off,
    /// The whole queue.
    All,
    /// This track.
    One,
}

/// The queue as the interfaces draw and play it.
#[frb(mirror(QueueView))]
pub struct _QueueView {
    /// The queue (its `sourceLabel` empty: its name is `label`); none when empty.
    pub queue: Option<PlaybackQueue>,
    /// Its name: the list it came from; none once mixed, or for a queue of no list.
    pub label: Option<Text>,
    /// The current track's place.
    pub index: u32,
    /// Repeat.
    pub repeat: Repeat,
    /// The places of the tracks after the current one, in the order they play (up to [`AHEAD`]).
    pub upcoming: Vec<u32>,
    /// The next key has a track to go to.
    pub has_next: bool,
    /// The previous key has a track to go to.
    pub has_previous: bool,
    /// The track (`root:track`) to load without playing it: the first one queued into an empty
    /// queue, or the one that became current while the music was paused.
    pub cue: Option<String>,
    /// Asking whether a disc played replaces the tracks queued on purpose.
    pub asking: bool,
    /// Asking whether a tab whose songs are in the queue is closed.
    pub closing: Option<Closing>,
    /// Where the current track comes back to after a reload, until it is loaded there.
    pub resume: Option<Resume>,
    /// How one song follows another, as every player is told.
    pub sound: Sound,
}

/// A tab asked about before it is closed: its songs in the queue would leave it.
#[frb(mirror(Closing))]
pub struct _Closing {
    /// The root.
    pub root: String,
    /// How many of the queue's songs are its.
    pub songs: u32,
    /// The song playing is one of them.
    pub playing: bool,
}

/// What the interface's player is asked to do with the track it holds.
#[frb(mirror(PlayerAct))]
pub enum _PlayerAct {
    /// Play the current track: resumed if it is the one loaded, paused (else it plays once loaded).
    Play,
    /// Pause or resume the current track.
    Toggle,
    /// The current track again, from its start (repeating it).
    Restart,
}

/// The person's answer about a disc waiting to replace the queue.
#[frb(mirror(Replace))]
pub enum _Replace {
    /// Keep the queue: the disc comes in as the track playing, the queued ones still next.
    Keep,
    /// Save the queue as a playlist first, then replace it.
    Save,
    /// Replace it now.
    Replace,
}

/// Where a track comes back to: the second, and whether it plays.
#[frb(mirror(Resume))]
pub struct _Resume {
    /// Seconds into it.
    pub at: f64,
    /// It plays again.
    pub play: bool,
}

/// How one song follows another (Preferences › Sound), as every player is told.
#[frb(mirror(Sound))]
pub struct _Sound {
    /// As it always did, without a pause, or crossfaded.
    pub transition: Transition,
    /// The crossfade's length, in whole seconds from 1 to 12.
    pub crossfade_seconds: f64,
}

/// The way one song follows another.
#[frb(mirror(Transition))]
pub enum _Transition {
    /// As it always did.
    Normal,
    /// With no pause.
    Gapless,
    /// Crossfaded.
    Crossfade,
}

/// A role, from the least to the most.
#[frb(mirror(Role))]
pub enum _Role {
    /// Listens.
    Listener,
    /// Edits tags.
    Editor,
    /// Manages editors and listeners.
    Admin,
    /// Manages everyone.
    Owner,
}

/// The person signed in.
#[frb(mirror(Me))]
pub struct _Me {
    /// Their id.
    pub id: u64,
    /// Their name.
    pub name: String,
    /// Their address (none on an open instance).
    pub email: Option<String>,
    /// Whether their address was confirmed.
    pub confirmed: bool,
    /// Their role.
    pub role: Role,
    /// Whether they may sign in.
    pub enabled: bool,
    /// How many bytes they may keep (none: no limit).
    pub quota: Option<f64>,
}

/// A profile to pick, on an open instance with several people.
#[frb(mirror(Profile))]
pub struct _Profile {
    /// Its id.
    pub id: u64,
    /// Its name.
    pub name: String,
    /// Its role.
    pub role: Role,
}

/// One of one's sessions (a device signed in).
#[frb(mirror(SessionInfo))]
pub struct _SessionInfo {
    /// Its id.
    pub id: u64,
    /// The browser or app it is.
    pub agent: String,
    /// When it began (ms).
    pub created: f64,
    /// When it was last seen (ms).
    pub seen: f64,
}

/// One of one's passkeys, or of one's keys for other apps.
#[frb(mirror(KeyInfo))]
pub struct _KeyInfo {
    /// Its id.
    pub id: u64,
    /// Its name.
    pub name: String,
    /// When it was made (ms).
    pub created: f64,
    /// When it was last used (ms).
    pub used: Option<f64>,
    /// A passkey's: its authenticator's AAGUID (who keeps it), when the browser said it.
    pub aaguid: Option<String>,
    /// A passkey's: the User-Agent of the browser it was added in.
    pub agent: Option<String>,
}

/// The sign-in's step: the address, or the code sent to it.
#[frb(mirror(SignInStep))]
pub enum _SignInStep {
    /// The address is typed.
    Email,
    /// The code sent to it is typed.
    Code,
}

/// The account as the interfaces show it: the sign-in dialog, the preferences' "Account".
#[frb(mirror(AccountView))]
pub struct _AccountView {
    /// Whether the page works through a service, which has people.
    pub active: bool,
    /// Whether the server spoken to signs people in (off: an open instance).
    pub signin: bool,
    /// Who is in.
    pub me: Option<Me>,
    /// The profiles to pick (an open instance with several people).
    pub profiles: Option<Vec<Profile>>,
    /// Whether the server can send email (the code's step is offered).
    pub smtp: bool,
    /// The server's own address for people, as it says it.
    pub address: String,
    /// Whether the sign-in dialog (or the profiles) is shown.
    pub needed: bool,
    /// The sign-in's step.
    pub step: SignInStep,
    /// The address the code was asked for.
    pub email: String,
    /// Whether a request of the person's is under way.
    pub busy: bool,
    /// Whether the server's state is being read (after following another server).
    pub loading: bool,
    /// What failed.
    pub error: Option<Text>,
    /// One's sessions, passkeys and keys for other apps (read by [`AccountAct::LoadMine`]).
    pub sessions: Vec<SessionInfo>,
    /// One's passkeys.
    pub passkeys: Vec<KeyInfo>,
    /// One's keys for other apps (OpenSubsonic).
    pub keys: Vec<KeyInfo>,
    /// The key just made, shown once.
    pub new_key: String,
    /// The new address a code was sent to, to make it one's own once typed (empty: none).
    pub new_email: String,
}

/// What the person (or the interface) does with the account.
#[frb(mirror(AccountAct))]
pub enum _AccountAct {
    /// The page works through a service, its home server at `home` (empty: the page's own
    /// origin): who is using it is read, and sign-in asked for if no one is.
    Start {
        /// The home server's address.
        home: String,
    },
    /// The root in front is on `server` (none: on no server, the home one is spoken to, if any).
    /// Its state is read; sign-in is asked for if its session is gone, unless `quiet` (the caller
    /// asks, once it has done what comes first: [`AccountAct::AskSignIn`]).
    FollowServer {
        /// The server's address.
        server: Option<String>,
        /// Not asked to sign in yet.
        quiet: bool,
    },
    /// Sign-in asked for, if no one is in on the server spoken to.
    AskSignIn,
    /// Signing in given up: the account goes back to the home server
    /// ([`Patch::SignedIn`] with `done` false). The home server's own cannot be given up.
    CancelSignIn,
    /// A server refused a request: no one is signed in there (any more).
    Unauthorized {
        /// The server's address.
        server: String,
    },
    /// Picks who is listening, on an open instance with several people.
    PickProfile {
        /// The profile.
        id: u64,
    },
    /// Asks for a code at an address.
    AskCode {
        /// The address.
        email: String,
        /// The language the email is written in.
        lang: String,
    },
    /// The code sent by email, typed.
    CheckCode {
        /// The code.
        code: String,
    },
    /// Back to the address, for another one or a new code.
    OtherAddress,
    /// Signs in with a passkey, with no address first.
    PasskeySignIn,
    /// Signs out (or, open, stops being this profile): the page starts again ([`Patch::Reload`]).
    SignOut,
    /// One's own sessions, passkeys and keys read, for "Account".
    LoadMine,
    /// One's own name changed.
    RenameMe {
        /// The name.
        name: String,
    },
    /// One of one's sessions (another device) ended.
    EndSession {
        /// The session.
        id: u64,
    },
    /// A passkey added on this device.
    AddPasskey {
        /// Its name.
        name: String,
    },
    /// One of one's passkeys renamed.
    RenamePasskey {
        /// The passkey.
        id: u64,
        /// Its name.
        name: String,
    },
    /// One of one's passkeys removed.
    RemovePasskey {
        /// The passkey.
        id: u64,
    },
    /// A key for another app made; it is shown once (`newKey`).
    AddKey {
        /// Its name.
        name: String,
    },
    /// A key for another app removed.
    RemoveKey {
        /// The key.
        id: u64,
    },
    /// One's own address changed: at once on an open instance; with sign-in on, a code is sent to
    /// it first (`newEmail`), typed with `CheckEmailCode`.
    ChangeEmail {
        /// The new address.
        email: String,
        /// The language the email is written in.
        lang: String,
    },
    /// The code sent to the new address, typed.
    CheckEmailCode {
        /// The code.
        code: String,
    },
    /// The new address given up: one's own stays.
    KeepEmail,
}

/// A change in the log.
#[frb(mirror(Change))]
pub struct _Change {
    /// When (seconds).
    pub at: f64,
    /// Who.
    pub person: String,
    /// What (`save`, `rename`…).
    pub action: String,
    /// The root.
    pub root: String,
    /// The file.
    pub path: String,
}

/// Email as the service shows it (its password never: only whether there is one).
#[frb(mirror(SmtpShown))]
pub struct _SmtpShown {
    /// The server.
    pub host: String,
    /// Its port.
    pub port: u32,
    /// `starttls`, `tls` or `none`.
    pub security: String,
    /// Who signs in to it.
    pub username: String,
    /// Who the mail is from.
    pub from: String,
    /// Whether a password is kept.
    pub password: bool,
}

/// The instance's settings (owners).
#[frb(mirror(InstanceSettings))]
pub struct _InstanceSettings {
    /// Whether people sign in.
    pub signin: bool,
    /// Its address for people.
    pub address: String,
    /// Whether the home network reaches it.
    pub network: bool,
    /// The proxies it trusts.
    pub proxies: Vec<String>,
}

/// A song in the family library's trash.
#[frb(mirror(TrashedSong))]
pub struct _TrashedSong {
    /// Its id.
    pub id: u64,
    /// Where it was.
    pub path: String,
    /// Who removed it.
    pub by: String,
    /// When (seconds).
    pub at: f64,
}

/// A job in the background (the scrub, the export): under way, or how the last one ended.
#[frb(mirror(JobState))]
pub struct _JobState {
    /// Whether it is under way.
    pub running: bool,
    /// Done so far.
    pub done: u64,
    /// In all.
    pub total: u64,
    /// When the last one ended (ms).
    pub at: Option<f64>,
    /// Why it stopped, if it failed.
    pub error: Option<String>,
    /// What went wrong in it: the scrub's damaged files, the export's songs not written.
    pub problems: u64,
    /// The export's songs written.
    pub written: u64,
}

/// The family library's backups (owners).
#[frb(mirror(Backups))]
pub struct _Backups {
    /// Where they are kept.
    pub folder: String,
    /// Its snapshots, oldest first.
    pub snapshots: Vec<String>,
    /// The scrub.
    pub scrub: JobState,
    /// The export.
    pub export: JobState,
}

/// The people panel as the interfaces show it (the server's details' tabs).
#[frb(mirror(PeopleView))]
pub struct _PeopleView {
    /// Whether it shows (its jobs are followed only then).
    pub open: bool,
    /// The people.
    pub list: Vec<Me>,
    /// The log of changes.
    pub log: Vec<Change>,
    /// Email, once set up.
    pub smtp: Option<SmtpShown>,
    /// The instance's settings (owners).
    pub settings: Option<InstanceSettings>,
    /// Whether a request of the person's is under way.
    pub busy: bool,
    /// What failed.
    pub error: Option<Text>,
    /// What was done.
    pub notice: Option<Text>,
    /// The family library's trash.
    pub trash: Vec<TrashedSong>,
    /// Its backups.
    pub backups: Option<Backups>,
    /// Turning sign-in on: the address the code went to, once asked for.
    pub setup_email: String,
    /// Whether the code was sent (it is typed back).
    pub setup_asked: bool,
}

/// Someone on the server, to share with.
#[frb(mirror(ShareCandidate))]
pub struct _ShareCandidate {
    /// Their id.
    pub id: u64,
    /// Their name.
    pub name: String,
}

/// Whom one's music is shared with ("Share my music").
#[frb(mirror(SharingView))]
pub struct _SharingView {
    /// Read from the server.
    pub loaded: bool,
    /// With everyone, newcomers included.
    pub everyone: bool,
    /// The people chosen, when not everyone.
    pub people: Vec<u64>,
    /// Everyone else on the server, to choose from.
    pub candidates: Vec<ShareCandidate>,
    /// A change being saved.
    pub busy: bool,
    /// Why the last one was refused.
    pub error: Option<Text>,
}

/// The disk the server's music is on (owners).
#[frb(mirror(Disk))]
pub struct _Disk {
    /// Its size (bytes).
    pub total: f64,
    /// Its room (bytes).
    pub free: f64,
}

/// What one's own music takes on a server.
#[frb(mirror(UsageView))]
pub struct _UsageView {
    /// Read from the server.
    pub loaded: bool,
    /// One's songs.
    pub songs: u64,
    /// What they take (bytes).
    pub bytes: f64,
    /// What they may take (bytes; none: no limit).
    pub quota: Option<f64>,
    /// The disk (owners).
    pub disk: Option<Disk>,
}

/// Whether the server can update itself, and if not, why.
#[frb(mirror(UpdateWay))]
pub enum _UpdateWay {
    /// It can.
    Yes,
    /// It runs in a container: its image is updated.
    Container,
    /// A system's package: the system updates it.
    System,
    /// Installed by hand.
    Manual,
    /// Its files cannot be written.
    Readonly,
}

/// Updating the server (owners).
#[frb(mirror(UpdateView))]
pub struct _UpdateView {
    /// Asked.
    pub loaded: bool,
    /// The version it runs.
    pub version: String,
    /// The latest release's (empty while not known).
    pub latest: String,
    /// Whether that is newer.
    pub newer: bool,
    /// Whether it can update itself.
    pub can: Option<UpdateWay>,
    /// What failed.
    pub error: Option<Text>,
    /// Updating, until it answers with the new version.
    pub busy: bool,
    /// The version it was just updated to.
    pub done: String,
}

/// The server's parts as the interfaces show them.
#[frb(mirror(ServerView))]
pub struct _ServerView {
    /// Sharing one's music.
    pub sharing: SharingView,
    /// One's usage.
    pub usage: UsageView,
    /// The server's update.
    pub update: UpdateView,
}

/// One's settings, kept with one on the service.
#[frb(mirror(MySettings))]
pub struct _MySettings {
    /// The theme ("light", "dark"; none: the system's).
    pub theme: Option<String>,
    /// The language (none: the device's).
    pub language: Option<String>,
    /// Whether one sees one's own version of the songs (else the family's).
    pub mine: bool,
    /// One's smart lists as the service keeps them; none until kept there.
    pub smart_lists: Option<Vec<SmartList>>,
}

/// Other tags brought with a song's audio.
#[frb(mirror(LayerSuggestion))]
pub struct _LayerSuggestion {
    /// Its id, to apply it.
    pub id: u64,
    /// The title it brought.
    pub title: String,
    /// The artist it brought.
    pub artist: String,
    /// The album it brought.
    pub album: String,
    /// Who brought it.
    pub by: String,
    /// When (milliseconds since 1970).
    pub at: f64,
}

/// What a song's tags are made of, for its Info.
#[frb(mirror(SongLayers))]
pub struct _SongLayers {
    /// The fields one's own version sets.
    pub own_fields: Vec<String>,
    /// The suggestions.
    pub suggestions: Vec<LayerSuggestion>,
    /// Whether it is one of one's favourites.
    pub favourite: bool,
}

/// One's own as the interfaces show it.
#[frb(mirror(MineView))]
pub struct _MineView {
    /// One's settings as the service keeps them, once read (each interface applies the theme and
    /// the language then, and saves them as they change).
    pub settings: Option<MySettings>,
    /// Whether one sees one's own version (else the family's).
    pub own_version: bool,
    /// The song whose layers are asked ("" none).
    pub layers_path: String,
    /// Its layers, once read.
    pub layers: Option<SongLayers>,
    /// What failed last.
    pub error: Option<Text>,
}

/// What the person does with the server's parts.
#[frb(mirror(ServerAct))]
pub enum _ServerAct {
    /// Whom one's music is shared with, read.
    LoadSharing,
    /// Shared with everyone, or (off) with the people chosen.
    ShareWithEveryone {
        /// With everyone.
        on: bool,
    },
    /// Shared with one person more, or one less.
    ShareWith {
        /// Who.
        person: u64,
        /// With them.
        on: bool,
    },
    /// What one's music takes on a server (none: the one the account speaks to), read.
    LoadUsage {
        /// The server's address.
        server: Option<String>,
    },
    /// The server's version, and what it could run, read.
    LoadUpdate,
    /// The server updated, then waited for until it answers with the new version.
    Update,
}

/// What the person does with their own.
#[frb(mirror(MineAct))]
pub enum _MineAct {
    /// Someone is in: their settings read.
    Start,
    /// A song of the music in view made a favourite, or no longer one.
    ToggleFavourite {
        /// Its path in the root.
        path: String,
    },
    /// What a song of the music in view is made of, read (none: forgotten).
    LoadLayers {
        /// Its path in the root.
        path: Option<String>,
    },
    /// Back to the family's version of a song.
    BackToFamily {
        /// Its path in the root.
        path: String,
    },
    /// A suggestion applied to the family's version (editors).
    ApplySuggestion {
        /// The song's path in the root.
        path: String,
        /// The suggestion.
        id: u64,
    },
    /// One's history cleared.
    ClearHistory,
    /// The theme or the language saved with one (if someone is in).
    SaveSettings {
        /// The theme (none: the system's).
        theme: Option<String>,
        /// The language.
        language: Option<String>,
    },
    /// One's own version seen, or the family's: the page starts again if the library is open.
    ShowOwnVersion {
        /// One's own.
        on: bool,
    },
}

/// The interface's tone: one of the two, or the system's.
#[frb(mirror(Tone))]
pub enum _Tone {
    /// The system's.
    Auto,
    /// Light.
    Light,
    /// Dark.
    Dark,
}

/// The interface's look: Deck, or Colibrí (the page's for now; Flutter keeps Deck).
#[frb(mirror(Look))]
pub enum _Look {
    /// Deck.
    Deck,
    /// Colibrí.
    Colibri,
}

/// How tall the lists' rows are.
#[frb(mirror(Density))]
pub enum _Density {
    /// As they were first drawn.
    Compact,
    /// The default.
    Comfortable,
    /// Taller.
    Spacious,
}

/// How the display's spectrum draws its columns.
#[frb(mirror(SpectrumLook))]
pub enum _SpectrumLook {
    /// Lit segments.
    Segments,
    /// Thin lines.
    Lines,
    /// Solid columns over a solid ground, their peaks thin lines.
    Solid,
}

/// How the display spectrum's peaks fall, or none.
#[frb(mirror(PeakFall))]
pub enum _PeakFall {
    /// No peaks.
    None,
    /// The default.
    Fast,
    /// Slower.
    Slow,
    /// Slowest.
    VerySlow,
}

/// Which output plays.
#[frb(mirror(OutputKind))]
pub enum _OutputKind {
    /// The webview's `<audio>`.
    Embedded,
    /// The native player, through the system's mixer.
    Shared,
    /// The native player, the device to itself.
    Exclusive,
}

/// A view shown or hidden in the library's head.
#[frb(mirror(ShowView))]
pub struct _ShowView {
    /// The view.
    pub view: LibraryView,
    /// Shown.
    pub on: bool,
}

/// The person's preferences, as every interface shows and keeps them.
#[frb(mirror(Preferences))]
pub struct _Preferences {
    /// The look.
    pub look: Look,
    /// The tone.
    pub tone: Tone,
    /// The language ("en", "es"), or "" for the system's.
    pub language: String,
    /// How tall the lists' rows are.
    pub density: Density,
    /// The library's views whose keys are shown, in their order.
    pub shown_views: Vec<LibraryView>,
    /// Files' tree shows the songs.
    pub songs_in_folders: bool,
    /// The other views' tree shows the songs.
    pub songs_in_views: bool,
    /// Artists' groups named with "The" last.
    pub articles_last: bool,
    /// The display spectrum's look.
    pub spectrum_look: SpectrumLook,
    /// How its peaks fall.
    pub peak_fall: PeakFall,
    /// The mini player opens by itself.
    pub auto_mini: bool,
    /// How one song follows another.
    pub transition: Transition,
    /// The crossfade's length, in whole seconds from 1 to 12.
    pub crossfade_seconds: f64,
    /// The desktop app's output.
    pub output: OutputKind,
    /// The native player's device, or "" for the system's.
    pub output_device: String,
    /// An Android phone's "Bit-perfect to a USB DAC".
    pub bit_perfect: bool,
    /// An Android phone's player: jackbird's own in place of Media3's (M0).
    pub own_player: bool,
    /// A phone classifies its folders' songs only while it charges.
    pub classify_only_charging: bool,
    /// A radio of a server's music chooses from that server's other music open too.
    pub suggest_shared: bool,
    /// The rename tab's pattern.
    pub rename_pattern: String,
    /// The rename tab's way.
    pub rename_direction: Direction,
    /// Where a dropped song goes.
    pub drop_pattern: String,
    /// How a dropped song's name is read.
    pub drop_read_pattern: String,
    /// Where a dropped compilation's song goes.
    pub drop_compilation_pattern: String,
    /// Where the album lookup looks.
    pub lookup_sources: Vec<LookupSource>,
    /// The smart lists: searches kept by name.
    pub smart_lists: Vec<SmartList>,
}

/// What `prefer` changes: the fields given.
#[frb(mirror(PreferencesChange))]
pub struct _PreferencesChange {
    /// The look.
    pub look: Option<Look>,
    pub tone: Option<Tone>,
    pub language: Option<String>,
    pub density: Option<Density>,
    pub shown_views: Option<Vec<LibraryView>>,
    pub show_view: Option<ShowView>,
    pub songs_in_folders: Option<bool>,
    pub songs_in_views: Option<bool>,
    pub articles_last: Option<bool>,
    pub spectrum_look: Option<SpectrumLook>,
    pub peak_fall: Option<PeakFall>,
    pub auto_mini: Option<bool>,
    pub transition: Option<Transition>,
    pub crossfade_seconds: Option<f64>,
    pub output: Option<OutputKind>,
    pub output_device: Option<String>,
    pub bit_perfect: Option<bool>,
    pub own_player: Option<bool>,
    pub classify_only_charging: Option<bool>,
    pub suggest_shared: Option<bool>,
    pub rename_pattern: Option<String>,
    pub rename_direction: Option<Direction>,
    pub drop_pattern: Option<String>,
    pub drop_read_pattern: Option<String>,
    pub drop_compilation_pattern: Option<String>,
    pub lookup_sources: Option<Vec<LookupSource>>,
}
