// The library's wire (crates/ui-engine/src/library/mod.rs, P2): its intents, effects, outcomes and
// patches as JSON. Written by hand over the app's own types (`Track`, `MetaRecord`, `Playlist`…),
// which the engine's domain types read and write unchanged (the shared fixtures check them); the
// shapes here are the serde names of mod.rs, checked by its tests (`the_wire_reads_as_the_executor_
// writes_it`) and by this app's use.

import type { Levels } from "../../helpers/levels";
import type { OutputKind } from "../../helpers/output";
import type {
  AudioProps,
  Classification,
  Density,
  Look,
  PeakFall,
  SpectrumLook,
  Theme,
  Transition,
  Crumb,
  ListCard,
  LibraryView,
  PlaybackQueue,
  Playlist,
  Track,
  TrackMetadata,
  WizardTreeRow,
} from "../../types";
import type { Role } from "../../helpers/roles";
import type { Text } from "./wire";

/** What a root's source can do. */
export type Caps = {
  bulk?: boolean;
  listed?: boolean;
  readOnly?: boolean;
  sums?: boolean;
  ipod?: boolean;
  ipodApple?: boolean;
  allTracks?: boolean;
  family?: boolean;
  shared?: boolean;
  served?: boolean;
};

/** Whose tags a save changes in the family library: everyone's, or one's own version. */
export type Scope = "family" | "mine";

/** A track and the tags it is to have. */
export type SaveItem = { track: string; metadata: TrackMetadata };

/** Where songs dropped (or copied) go (library/drops.rs). */
export type TargetKind = "server" | "folder" | "ipod";
export type DropTarget = { root: string; kind: TargetKind; label: string };
/** Where a song's bytes are: dropped (the page keeps them under a handle), or a file of another tab. */
export type SongSource =
  | { type: "dropped"; handle: string }
  | { type: "track"; root: string; path: string };
/** A song dropped, as the page read it. */
export type DroppedSongIn = {
  handle: string;
  name: string;
  size: number;
  from: string;
  read: TrackMetadata;
};
/** A text field of the tags (`TextField`). */
export type TagField =
  | "title"
  | "artist"
  | "album"
  | "year"
  | "genre"
  | "trackNumber"
  | "discNumber"
  | "albumArtist"
  | "compilation"
  | "composer"
  | "comment"
  | "lyrics"
  | "bpm";
export type DropSongView = {
  from: string;
  to: string;
  missing: TagField[];
  tags: TrackMetadata;
};
export type DropReport = {
  added: number;
  existing: number;
  failed: { from: string; why: string }[];
  leftOut: number;
};
export type DropView = {
  here: DropTarget | null;
  refusal: Text | null;
  open: boolean;
  copied: boolean;
  reading: boolean;
  target: DropTarget | null;
  songs: DropSongView[];
  lacking: number;
  leftOut: number;
  compilations: boolean;
  readNote: Text | null;
  busy: boolean;
  done: number;
  current: string;
  bytesDone: number;
  bytesTotal: number;
  report: DropReport | null;
  error: Text | null;
};
export type CopyTab = {
  id: string;
  label: string;
  kind: TargetKind | null;
  why: Text | null;
};
export type CopyView = { open: boolean; label: Text; tabs: CopyTab[] };
export type CopyResult = "added" | "existing" | "failed";

/** The album lookup (library/lookup.rs; its reading of the answers, domain/lookup.rs). */
export type LookupSource = "musicbrainz" | "discogs";
export type LookupField =
  | "title"
  | "artist"
  | "album"
  | "albumArtist"
  | "trackNumber"
  | "discNumber"
  | "year"
  | "genre"
  | "mbAlbumId"
  | "mbReleaseGroupId"
  | "mbAlbumArtistId"
  | "mbReleaseTrackId"
  | "mbRecordingId"
  | "discogsReleaseId";
/** One track of a release, where it is on it. */
export type ReleaseTrack = {
  disc: number;
  number: number;
  title: string;
  artist: string;
  lengthMs: number | null;
  recordingId?: string;
  releaseTrackId?: string;
};
/** A release as either source gives it: a search's summary (no tracks) or the whole of it. */
export type Release = {
  source: LookupSource;
  id: string;
  title: string;
  artist: string;
  year: string;
  country: string;
  format: string;
  trackCount: number | null;
  discCount: number;
  genre: string;
  tracks: ReleaseTrack[];
  releaseGroupId?: string;
  artistId?: string;
};
export type Candidate = { release: Release; fit: number };
export type LookupChange = { field: LookupField; from: string; to: string };
export type LookupPlanView = {
  trackId: string;
  name: string;
  track: ReleaseTrack | null;
  changes: LookupChange[];
};
export type ChosenView = {
  release: Release;
  fit: number;
  plans: LookupPlanView[];
  columns: LookupField[];
  ids: LookupField[];
  unpaired: number;
};
export type CoverState = "loading" | "ready" | "none" | "discogs";
export type LookupView = {
  album: string;
  artist: string;
  sources: LookupSource[];
  token: boolean;
  busy: "search" | "release" | null;
  errors: Text[];
  searched: boolean;
  candidates: Candidate[];
  chosen: ChosenView | null;
  fields: LookupField[];
  cover: { state: CoverState | null; dataUrl: string; on: boolean };
  count: number;
};

/** The selection dialog's tabs. */
export type Tab = "info" | "edit" | "rename" | "danger";

/** The selection's dialog as the engine keeps it (library/dialog.rs); its form comes apart (`dialogForm`). */
export type DialogView = {
  open: boolean;
  tab: Tab;
  targets: string[] | null;
  confirmed: string[];
  scope: Scope;
  bpms: Record<string, string>;
  varied: string[];
  way: DeleteWay;
};

/** How a root's songs are deleted (library/delete.rs): to the server's trash, into the folder's quarantine, or only out of the list. */
export type DeleteWay = "trash" | "quarantine" | "list";

/** Which way the Rename tab works: the tags give the name, the name gives the tags, or a database does. */
export type Direction = "toName" | "fromName" | "lookup";

/** What renaming a track would do (domain/rename.rs). */
export type RenamePlan = {
  trackId: string;
  from: string;
  to: string;
  name: string;
  shownFrom: string;
  shown: string;
  status: "ok" | "same" | "empty" | "clash";
};

/** What reading a track's name would set. */
export type ReadPlan = {
  trackId: string;
  from: string;
  tags: Record<string, string>;
  status: "ok" | "same" | "nomatch";
};

/** The Rename tab while it shows (library/rename.rs): the plans, the reading's columns, what can run, the examples. */
export type RenameView = {
  plans: RenamePlan[];
  reads: ReadPlan[];
  fields: string[];
  runnable: boolean;
  count: number;
  readCount: number;
  example: Text | null;
  /** How many files the last renaming moved, which `undoRename` puts back (0: none). */
  undo: number;
};

/** What the playlist dialog asks. */
export type PlaylistMode = "add" | "queue" | "delete" | "rename";

/** The playlist dialog (library/playlist.rs); the name typed is the page's. */
export type PlaylistDialogView = {
  open: boolean;
  mode: PlaylistMode;
  root: string | null;
  path: string | null;
  name: string;
  label: Text;
  sub: boolean;
  choices: { path: string; name: string; count: number }[];
  problem: Text | null;
  error: Text | null;
  hint: Text | null;
  title: Text | null;
  busy: boolean;
  ready: boolean;
};

/** A file renamed. */
export type Moved = { from: string; to: string };

/** Which file is being written: the `at`-th (from 1) of `total`; `total` 0 when none is. */
export type Writing = { at: number; total: number; name: string };

export type LibraryIntent =
  | { type: "account"; act: AccountAct; job?: number }
  | { type: "people"; act: PeopleAct; job?: number }
  | { type: "server"; act: ServerAct }
  | { type: "mine"; act: MineAct; job?: number }
  | {
      type: "rootOnServer";
      root: string;
      server: string;
      shelf?: number | null;
    }
  | {
      type: "addRoot";
      id?: string;
      label: string;
      caps?: Caps;
      view?: LibraryView | null;
      expandedAlbums?: string[];
      activeRowKey?: string | null;
      activate?: boolean;
    }
  | { type: "selectRoot"; root: string }
  | { type: "activateRoot"; root: string | null }
  | { type: "refreshRoot"; root: string }
  | { type: "rescanRoot"; root: string }
  | { type: "closeRoot"; root: string; sure?: boolean }
  | { type: "answerClose"; close: boolean }
  | {
      type: "artistPicture";
      root: string;
      artist: string;
      picture?: string | null;
    }
  | { type: "tracksGone"; root: string; tracks: string[] }
  | { type: "openMenu"; target: MenuFor; facts?: MenuFacts }
  | { type: "chooseMenu"; id: string }
  | { type: "dropOnQueue"; target: MenuFor; at?: number }
  | {
      type: "playTracks";
      root: string;
      tracks: string[];
      at?: number;
      label?: string;
      toggle?: boolean;
      shuffle?: boolean;
    }
  | { type: "queueAt"; at: number }
  | { type: "queueAdvanced"; at: number }
  | { type: "queueNext" }
  | { type: "queuePrevious" }
  | { type: "trackEnded" }
  | { type: "turnRepeat" }
  | { type: "shuffleQueue" }
  | { type: "removeFromQueue"; at: number }
  | { type: "moveInQueue"; from: number; to: number; queued?: boolean | null }
  | { type: "markInQueue"; at: number; queued: boolean }
  | { type: "clearUpcoming" }
  | { type: "clearPlayed" }
  | { type: "clearQueue" }
  | { type: "answerReplace"; choice?: Replace | null }
  | { type: "playing"; on: boolean }
  | { type: "resumeQueue" }
  | { type: "cueCurrent" }
  | {
      type: "setQueue";
      queue?: PlaybackQueue | null;
      index?: number;
      repeat?: Repeat;
    }
  | { type: "restorePlayback"; saved?: string | null }
  | { type: "restorePreferences"; saved: Record<string, unknown> }
  | ({ type: "prefer" } & PreferencesChange)
  /** The search kept as a smart list (2d), named as it is written. */
  | { type: "saveSmartList" }
  | { type: "trackProgress"; key: string; at: number; length: number }
  | { type: "flushMeta"; root: string }
  | { type: "showTrack"; root: string; track: string; details?: boolean }
  | ({ type: "settings" } & Settings)
  | { type: "pick"; track: string; range?: boolean }
  | { type: "pickMany"; tracks: string[]; on: boolean }
  | { type: "clearSelection" }
  | { type: "currentRow"; row: string | null }
  | { type: "toggleFolder"; folder: string }
  | { type: "followRow"; row: string }
  | { type: "enterLevel"; row: string }
  | { type: "leaveLevel"; row: string; keep?: boolean }
  | { type: "setView"; view: LibraryView }
  | { type: "goToGroup"; track: string; group: "album" | "artist" }
  | { type: "search"; query: string }
  | { type: "saving"; on: boolean }
  | { type: "treeKey"; key: string; shift?: boolean; levels?: boolean }
  | { type: "restored"; active: string | null }
  | { type: "play"; row?: string | null; track?: string | null; how: How }
  | {
      type: "saveTags";
      job: number;
      root: string;
      items: SaveItem[];
      scope?: Scope;
    }
  | { type: "openDialog"; tab: Tab; track?: string | null }
  | { type: "closeDialog" }
  | { type: "dialogTab"; tab: Tab }
  | { type: "dialogTargets"; targets: string[] | null }
  | { type: "editField"; field: string; value: string }
  | { type: "confirmField"; field: string; on: boolean }
  | { type: "setCompilation"; on: boolean }
  | { type: "setCover"; cover: string | null }
  | { type: "setScope"; scope: Scope }
  | { type: "clearBpms" }
  | { type: "bpmFound"; track: string; bpm: string }
  | { type: "saveDialog"; job: number }
  | { type: "renamePattern"; pattern: string }
  | { type: "renameDirection"; direction: Direction }
  | { type: "renameTracks"; job: number }
  | { type: "undoRename"; job: number }
  | { type: "deleteTracks"; job: number }
  | { type: "ipodWritable"; root: string; writable: boolean }
  | {
      type: "dropPatterns";
      pattern: string;
      readPattern: string;
      compilationPattern: string;
    }
  | { type: "dropStarted" }
  | {
      type: "dropRead";
      songs: DroppedSongIn[];
      leftOut: number;
      error?: string | null;
    }
  | { type: "dropTag"; index: number; tag: TagField; value: string }
  | { type: "readDropNames" }
  | { type: "closeDrop" }
  | { type: "confirmDrop"; job: number }
  | { type: "askCopy"; root: string; tracks: string[]; label: string }
  | { type: "closeCopy" }
  | { type: "copyTo"; root: string }
  | { type: "lookupToken"; token: string }
  | { type: "toggleLookupSource"; source: LookupSource; on: boolean }
  | { type: "lookupTerms"; album?: string | null; artist?: string | null }
  | { type: "searchReleases" }
  | { type: "chooseRelease"; source: LookupSource; id: string }
  | { type: "leaveRelease" }
  | { type: "toggleLookupField"; field: LookupField; on: boolean }
  | { type: "toggleLookupIds"; on: boolean }
  | { type: "toggleLookupCover"; on: boolean }
  | { type: "applyLookup"; job: number }
  | { type: "readNames"; job: number }
  | { type: "loadPlaylists"; root: string; files: string[] }
  | {
      type: "createPlaylist";
      job?: number | null;
      root: string;
      name: string;
      tracks: string[];
    }
  | {
      type: "addToPlaylist";
      job?: number | null;
      root: string;
      path: string;
      tracks: string[];
    }
  | {
      type: "movePlaylistEntry";
      job?: number | null;
      root: string;
      path: string;
      from: number;
      to: number;
    }
  | {
      type: "removePlaylistEntry";
      job?: number | null;
      root: string;
      path: string;
      index: number;
    }
  | { type: "toggleLike"; job?: number | null; root: string; track: string }
  | { type: "exportList"; root: string; name: string; tracks: string[] }
  | {
      type: "openPlaylistDialog";
      mode: PlaylistMode;
      root?: string | null;
      tracks?: string[];
      path?: string | null;
      name?: string;
      label?: string;
      sub?: boolean;
    }
  | { type: "closePlaylistDialog" }
  | { type: "playlistName"; name: string }
  | { type: "playlistRoot"; root: string }
  | { type: "submitPlaylist"; job: number }
  | { type: "addToChosenPlaylist"; job: number; path: string };

/** The words and preferences the shelf is laid out with (library/shelf.rs). */
export type Settings = {
  labels: {
    unknownArtist: string;
    unknownAlbum: string;
    variousArtists: string;
    missing: string;
    liked: string;
    allSongs: string;
    locale: string;
    byTempo: string;
    byKey: string;
    unclassified: string;
  };
  untitled: string;
};

/**
 * The person's preferences (library/preferences.rs): sent once restored (`restorePreferences`, read
 * leniently from what this page kept) and whenever they change, for the page to apply its parts and
 * keep. `language` is "" for the browser's.
 */
export type Preferences = {
  look: Look;
  tone: Theme | "auto";
  language: string;
  density: Density;
  shownViews: LibraryView[];
  songsInFolders: boolean;
  songsInViews: boolean;
  /** The artists' groups named with "The" last ("Beatles, The"). */
  articlesLast: boolean;
  spectrumLook: SpectrumLook;
  peakFall: PeakFall;
  autoMini: boolean;
  transition: Transition;
  crossfadeSeconds: number;
  output: OutputKind;
  outputDevice: string;
  bitPerfect: boolean;
  /** jackbird's own player on an Android phone (M0), in place of Media3's: the Flutter app's and the Android app's. */
  ownPlayer: boolean;
  /** A phone classifies its folders' songs only while it charges (on until turned off). */
  classifyOnlyCharging: boolean;
  /** A radio of a server's music chooses from that server's other music open too (on until turned off). */
  suggestShared: boolean;
  renamePattern: string;
  renameDirection: Direction;
  dropPattern: string;
  dropReadPattern: string;
  dropCompilationPattern: string;
  lookupSources: LookupSource[];
  /** The smart lists (2d): searches kept by name, shown in every root's Lists. */
  smartLists: SmartList[];
};

/** A smart list: a search kept by name (domain/lists.rs). */
export type SmartList = { name: string; query: string };

/** What `prefer` changes: the fields given (`showView`: one view's key on or off; the last one shown stays). */
export type PreferencesChange = Partial<Preferences> & {
  showView?: { view: LibraryView; on: boolean };
};

/** What a `play` does with the tracks it finds; `list` only hands them back. */
export type How = "play" | "next" | "end" | "cue" | "list";

/** A root's view, open folders, current row and selection, as a module not moved yet left them. */

/** What the session keeps of the open roots (library/session.rs): the host adds each one's handle and grouping. */
export type Kept = {
  roots: {
    id: string;
    label: string;
    view: LibraryView;
    expandedAlbums: string[];
    activeRowKey: string | null;
  }[];
  activeRootId: string | null;
};

export type LibraryEffect =
  | { type: "readMeta"; root: string }
  | { type: "walk"; root: string }
  | { type: "missingCovers"; root: string; names: string[] }
  | { type: "listTracks"; root: string }
  | { type: "inspect"; root: string; path: string; known: string | null }
  | { type: "scanTags"; root: string; paths: string[] }
  | { type: "writeMeta"; root: string; text: string }
  | { type: "delete"; root: string; paths: string[] }
  | { type: "readPlaylists"; root: string; paths: string[] }
  | { type: "writePlaylist"; root: string; path: string; text: string }
  | { type: "deletePlaylist"; root: string; path: string }
  | { type: "export"; name: string; text: string }
  | { type: "wait"; root: string; ms: number }
  | { type: "sums"; root: string; paths: string[] }
  | {
      type: "classify";
      root: string;
      songs: { path: string; audioChecksum: string }[];
    }
  | { type: "release"; root: string }
  | { type: "keep"; session: Kept }
  | {
      type: "saveTags";
      root: string;
      path: string;
      previous: TrackMetadata;
      metadata: TrackMetadata;
      scope: Scope;
      expected: string | null;
    }
  | { type: "stat"; root: string; path: string }
  | { type: "mkdir"; root: string; path: string }
  | { type: "rename"; root: string; from: string; to: string }
  | { type: "trash"; root: string; path: string }
  | {
      type: "copyIn";
      root: string;
      song: SongSource;
      path: string;
      tags: TrackMetadata;
    }
  | { type: "sendStaged"; root: string; any: boolean }
  | {
      type: "fetch";
      url: string;
      headers: Record<string, string>;
      delayMs: number;
    }
  | { type: "fetchCover"; url: string; max: number }
  | {
      type: "service";
      server: string;
      path: string;
      body: unknown;
      token: TokenUse;
      delayMs: number;
    }
  | {
      type: "passkey";
      create: boolean;
      options: { publicKey: Record<string, unknown> & { challenge: string } };
    };

export type Inspection = {
  size: number;
  lastModified?: number | null;
  fullChecksum: string;
  audioChecksum: string;
  metadata?: TrackMetadata | null;
  audio?: AudioProps | null;
};

export type LibraryOutcome =
  | { type: "meta"; text: string | null; older: boolean }
  | {
      type: "walked";
      files: { path: string; size: number; modified: number }[];
    }
  | { type: "missing"; names: string[] }
  | { type: "listed"; tracks: (Inspection & { path: string })[] | null }
  | { type: "inspected"; inspection: Inspection }
  | {
      type: "tags";
      done: boolean;
      tracks: {
        path: string;
        size: number;
        lastModified: number;
        metadata: TrackMetadata;
        audio?: AudioProps | null;
      }[];
      covered?: { path: string; cover: string }[];
      unread?: { path: string; message: string }[];
    }
  | {
      type: "sums";
      done: boolean;
      sums: {
        path: string;
        size: number;
        lastModified: number;
        fullChecksum: string;
        audioChecksum: string;
      }[];
      unread?: { path: string; message: string }[];
    }
  | {
      type: "classified";
      done: boolean;
      songs: {
        path: string;
        classification: Classification;
        tagged?: Inspection;
      }[];
      unread?: { path: string; message: string }[];
    }
  | { type: "texts"; texts: { path: string; text: string }[] }
  | { type: "saved"; inspection: Inspection }
  | { type: "stat"; found: boolean }
  | { type: "copied"; result: CopyResult; why: string }
  | { type: "sent"; count: number }
  | { type: "fetched"; status: number; text: string }
  | { type: "picture"; dataUrl: string }
  | { type: "answered"; json: unknown }
  | { type: "credential"; credential: unknown }
  | { type: "failed"; code: string; message: string }
  | { type: "finished" };

export type LibraryInput =
  { intent: LibraryIntent } | { done: { id: number; outcome: LibraryOutcome } };

export type LibraryRequest = { id: number; effect: LibraryEffect };

export type RootView = {
  id: string;
  label: string;
  active: boolean;
  caps: Required<Caps>;
  loading: boolean;
  loaded: number;
  total: number | null;
  view: LibraryView;
  expandedAlbums: string[];
  activeRowKey: string | null;
  selected: string[];
  anchor: string | null;
  /** Its songs being classified: how many of how many (library/classify.rs). */
  classifying?: { done: number; total: number };
};

/** What Details shows, by id: `trackIds` only when `ordered` (else its albums name them). */
export type ScopeView = {
  label: string;
  trackIds: string[];
  ordered: boolean;
  whole: boolean;
};

/** An album of Details, its discs' tracks by id. */
export type AlbumView = {
  key: string;
  title: string;
  artist: string;
  year: string;
  genre: string;
  coverDataUrl: string | null;
  discs: { number: number; trackIds: string[] }[];
};

/** A song found, as the queue draws a track. */
export type SearchResult = {
  id: string;
  title: string;
  artist: string;
  album: string;
  duration: string;
  codec: string;
  cover: string | null;
};

/** An artist or an album found: its name, what goes under it, a song of it (to go to it), a cover. */
export type SearchGroup = {
  key: string;
  kind: "artist" | "album";
  title: string;
  sub: string;
  trackId: string;
  cover: string | null;
  count: number;
};

/**
 * What the search suggests as a filter is written (domain/suggest.rs): a filter a word begins
 * (`name`), or a value of the one being written, with how many songs it finds. `query` is the
 * whole query once it is taken.
 */
export type SearchSuggestion = {
  query: string;
  text: string;
  label: string;
  kind: "bpm" | "key" | "genre" | "style" | "energy" | "year" | "decade";
  name: boolean;
  count?: number;
};

/** What the search finds in the active root (library/find.rs). */
export type SearchView = {
  query: string;
  artists: SearchGroup[];
  albums: SearchGroup[];
  results: SearchResult[];
  total: number;
  suggestions: SearchSuggestion[];
  /** It can be kept as a smart list (2d): it has a filter, and no list keeps it yet. */
  canSave: boolean;
};

/** What changed of the active root's shelf (a part left out is as it was; another root, every part). */
export type ShelfPatch = {
  root: string | null;
  rows?: WizardTreeRow[];
  levels?: Levels;
  scope?: ScopeView;
  crumbs?: Crumb[];
  albums?: AlbumView[];
  lists?: ListCard[];
};

export type Notice = { error: Text | null; info: Text | null };

export type LibraryPatch =
  | { part: "roots"; roots: RootView[] }
  | {
      part: "tracks";
      root: string;
      reset: boolean;
      put: Track[];
      removed: string[];
    }
  | { part: "playlists"; root: string; playlists: Playlist[] }
  | ({ part: "notice" } & Notice)
  | ({ part: "shelf" } & ShelfPatch)
  | ({ part: "search" } & SearchView)
  | ({ part: "queue" } & QueueView)
  | { part: "player"; act: PlayerAct }
  | { part: "played"; root: string; path: string }
  | { part: "keepPlayback"; saved: string }
  | ({ part: "preferences" } & Preferences)
  | ({ part: "account" } & AccountView)
  | ({ part: "people" } & PeopleView)
  | ({ part: "server" } & ServerView)
  | ({ part: "mine" } & MineView)
  | { part: "signedIn"; done: boolean }
  | { part: "reload" }
  | { part: "artists"; root: string; artists: Record<string, string> | null }
  | ({ part: "toast" } & Text)
  | { part: "menu"; items: MenuItem[] }
  | ({ part: "menuAct" } & MenuAct)
  | ({ part: "writing" } & Writing)
  | ({ part: "dialog" } & DialogView)
  | ({ part: "dialogForm" } & TrackMetadata)
  | ({ part: "rename" } & RenameView)
  | { part: "renamed"; root: string; moved: Moved[] }
  | { part: "removed"; root: string; tracks: string[] }
  | ({ part: "drop" } & DropView)
  | ({ part: "copy" } & CopyView)
  | ({ part: "lookup" } & LookupView)
  | ({ part: "playlistDialog" } & PlaylistDialogView)
  | { part: "jobDone"; job: number; ok: boolean; stale: boolean };

export type LibraryOutput = {
  requests: LibraryRequest[];
  patches: LibraryPatch[];
};

/** What a menu is for (library/menus.rs). */
export type MenuFor =
  | { type: "row"; key: string }
  | { type: "track"; track: string }
  | { type: "album"; title: string; tracks: string[] }
  | {
      type: "list";
      kind: "all" | "liked" | "playlist" | "smart";
      name: string;
      path?: string | null;
      tracks: string[];
    }
  | { type: "shown"; artist?: string | null };

/** What only the interface knows yet, given with the menu. */
export type MenuFacts = { sendToIpod?: boolean; removeFromIpod?: boolean; sharedQueue?: boolean };

/** An item of a menu: its glyph and row are the interface's, by its id. */
export type MenuItem = {
  id: string;
  label: Text;
  danger: boolean;
  rule: boolean;
  disabled: boolean;
};

/** Which pane comes into view (a phone's). */
export type Pane = "library" | "details";

/** What a menu's item asks of the interface, where it is still its own. */
export type MenuAct =
  | { type: "pane"; pane: Pane }
  | { type: "revealed"; root: string; track: string }
  | { type: "copyAsked" }
  | { type: "sendToIpod"; root: string; tracks: string[] }
  | { type: "adopt"; root: string; tracks: string[] }
  | { type: "removeFromIpod"; root: string; tracks: string[] }
  | { type: "sharedQueue"; root: string; tracks: string[] }
  | { type: "artistPicture"; artist: string };

/** Repeat: off, the whole queue, or this track. */
export type Repeat = "off" | "all" | "one";

/** The queue (library/player.rs): its `sourceLabel` empty, its name `label`. */
/** A tab asked about before it is closed: its songs in the queue would leave it. */
export type Closing = {
  root: string;
  /** How many of the queue's songs are its. */
  songs: number;
  /** The song playing is one of them. */
  playing: boolean;
};

export type QueueView = {
  queue: PlaybackQueue | null;
  label: Text | null;
  index: number;
  repeat: Repeat;
  /** The places of the tracks after the current one, in the order they play. */
  upcoming: number[];
  hasNext: boolean;
  hasPrevious: boolean;
  /** The track (`root:track`) to load without playing it. */
  cue: string | null;
  /** Asking whether a disc played replaces the tracks queued on purpose. */
  asking: boolean;
  /** Asking whether a tab whose songs are in the queue is closed (they would leave it). */
  closing?: Closing | null;
  /** Where the current track comes back to after a reload, until it is loaded there. */
  resume: Resume | null;
  /** How one song follows another, as every player is told. */
  sound: { transition: Transition; crossfadeSeconds: number };
};

/** Where a track comes back to: the second, and whether it plays. */
export type Resume = { at: number; play: boolean };

/** What the player is asked to do with the track it holds. */
export type PlayerAct = "play" | "toggle" | "restart";

/** The answer about a disc waiting to replace the queue. */
export type Replace = "keep" | "save" | "replace";

/** The account (library/account.rs). */
export type Me = {
  id: number;
  name: string;
  email: string | null;
  confirmed: boolean;
  role: Role;
  enabled: boolean;
  quota: number | null;
};
export type Profile = { id: number; name: string; role: Role };
export type SessionInfo = {
  id: number;
  agent: string;
  created: number;
  seen: number;
};
/** One of one's passkeys, or a key another app signs in with. */
export type KeyInfo = {
  id: number;
  name: string;
  created: number;
  used: number | null;
  aaguid?: string;
  agent?: string;
};
export type AccountView = {
  active: boolean;
  signin: boolean;
  me: Me | null;
  profiles: Profile[] | null;
  smtp: boolean;
  address: string;
  needed: boolean;
  step: "email" | "code";
  email: string;
  busy: boolean;
  loading: boolean;
  error: Text | null;
  sessions: SessionInfo[];
  passkeys: KeyInfo[];
  keys: KeyInfo[];
  newKey: string;
  newEmail?: string;
};
/** How a request to the service treats the session's token (`ask`: a sign-in; `keep`: one answered kept; `forget`: a sign-out). */
export type TokenUse = "send" | "ask" | "keep" | "forget";
export type AccountAct =
  | { type: "start"; home: string }
  | { type: "followServer"; server: string | null; quiet?: boolean }
  | { type: "askSignIn" }
  | { type: "cancelSignIn" }
  | { type: "unauthorized"; server: string }
  | { type: "pickProfile"; id: number }
  | { type: "askCode"; email: string; lang: string }
  | { type: "checkCode"; code: string }
  | { type: "otherAddress" }
  | { type: "passkeySignIn" }
  | { type: "signOut" }
  | { type: "loadMine" }
  | { type: "renameMe"; name: string }
  | { type: "endSession"; id: number }
  | { type: "addPasskey"; name: string }
  | { type: "renamePasskey"; id: number; name: string }
  | { type: "removePasskey"; id: number }
  | { type: "addKey"; name: string }
  | { type: "removeKey"; id: number }
  | { type: "changeEmail"; email: string; lang: string }
  | { type: "checkEmailCode"; code: string }
  | { type: "keepEmail" };

/** The people panel (library/people.rs). */
export type Change = {
  at: number;
  person: string;
  action: string;
  root: string;
  path: string;
};
export type SmtpShown = {
  host: string;
  port: number;
  security: string;
  username: string;
  from: string;
  password: boolean;
};
export type InstanceSettings = {
  signin: boolean;
  address: string;
  network: boolean;
  proxies: string[];
};
export type TrashedSong = { id: number; path: string; by: string; at: number };
/** A job in the background: `problems` are the scrub's damaged files or the export's songs not written. */
export type JobState = {
  running: boolean;
  done: number;
  total: number;
  at: number | null;
  error: string | null;
  problems: number;
  written: number;
};
export type Backups = {
  folder: string;
  snapshots: string[];
  scrub: JobState;
  export: JobState;
};
export type PeopleView = {
  open: boolean;
  list: Me[];
  log: Change[];
  smtp: SmtpShown | null;
  settings: InstanceSettings | null;
  busy: boolean;
  error: Text | null;
  notice: Text | null;
  trash: TrashedSong[];
  backups: Backups | null;
  setupEmail: string;
  setupAsked: boolean;
};
export type PeopleAct =
  | { type: "show" }
  | { type: "hide" }
  | { type: "loadPeople" }
  | { type: "loadLog" }
  | { type: "loadTrash" }
  | { type: "loadBackups" }
  | { type: "addPerson"; name: string; email: string; role: Role; lang: string }
  | {
      type: "updatePerson";
      id: number;
      name?: string;
      email?: string;
      role?: Role;
      quota?: number | null;
      lang: string;
    }
  | { type: "removePerson"; id: number }
  | {
      type: "saveSmtp";
      host: string;
      port: number;
      security: string;
      username: string;
      password: string;
      from: string;
    }
  | { type: "testSmtp"; to: string }
  | { type: "saveSettings"; address?: string; network?: boolean }
  | { type: "sendSetupCode"; email: string; lang: string }
  | { type: "confirmSetupCode"; code: string; lang: string }
  | { type: "cancelSetup" }
  | { type: "signinOff" }
  | { type: "restoreSong"; id: number }
  | { type: "emptyTrash" }
  | { type: "takeSnapshot" }
  | { type: "startScrub" }
  | { type: "exportLibrary"; path: string };

/** Sharing one's music, one's usage and the server's update (library/server.rs). */
export type SharingView = {
  loaded: boolean;
  everyone: boolean;
  people: number[];
  candidates: { id: number; name: string }[];
  busy: boolean;
  error: Text | null;
};
export type UsageView = {
  loaded: boolean;
  songs: number;
  bytes: number;
  quota: number | null;
  disk: { total: number; free: number } | null;
};
/** Whether the server can update itself, and if not, why. */
export type UpdateWay = "yes" | "container" | "system" | "manual" | "readonly";
export type UpdateView = {
  loaded: boolean;
  version: string;
  latest: string;
  newer: boolean;
  can: UpdateWay | null;
  error: Text | null;
  busy: boolean;
  done: string;
};
export type ServerView = {
  sharing: SharingView;
  usage: UsageView;
  update: UpdateView;
};
export type ServerAct =
  | { type: "loadSharing" }
  | { type: "shareWithEveryone"; on: boolean }
  | { type: "shareWith"; person: number; on: boolean }
  | { type: "loadUsage"; server?: string | null }
  | { type: "loadUpdate" }
  | { type: "update" };

/** One's own in the family library (library/mine.rs). */
export type MySettings = {
  theme: "light" | "dark" | null;
  language: string | null;
  mine: boolean;
  /** One's smart lists as the service keeps them; none until kept there. */
  smartLists?: SmartList[] | null;
};
export type LayerSuggestion = {
  id: number;
  title: string;
  artist: string;
  album: string;
  by: string;
  at: number;
};
export type SongLayers = {
  ownFields: string[];
  suggestions: LayerSuggestion[];
  favourite: boolean;
};
export type MineView = {
  settings: MySettings | null;
  ownVersion: boolean;
  layersPath: string;
  layers: SongLayers | null;
  error: Text | null;
};
export type MineAct =
  | { type: "start" }
  | { type: "toggleFavourite"; path: string }
  | { type: "loadLayers"; path?: string | null }
  | { type: "backToFamily"; path: string }
  | { type: "applySuggestion"; path: string; id: number }
  | { type: "clearHistory" }
  | { type: "saveSettings"; theme?: string | null; language?: string | null }
  | { type: "showOwnVersion"; on: boolean };
