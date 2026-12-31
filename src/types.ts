import type { VFSAdapter, WalkedFile } from "@cloudauthn/vfs-sync";
import type { ServiceClient } from "./lib/sources/service";

export type TrackMetadata = {
  title: string;
  artist: string;
  album: string;
  year: string;
  genre: string;
  trackNumber: string;
  /** The disc, `n` or `n/total`. */
  discNumber: string;
  /** The album's artist, when it is not each track's. */
  albumArtist: string;
  /** Part of a compilation: "1" (or as the file holds it); "" when not. */
  compilation: string;
  /** Who wrote the music. */
  composer: string;
  /** The comment (ID3's `COMM` with no description, Vorbis' `COMMENT`). */
  comment: string;
  /** The lyrics, unsynchronised (`USLT`, `LYRICS`). */
  lyrics: string;
  /** Beats per minute, a whole number as text (`TBPM`, `BPM`); "" when not known. */
  bpm: string;
  coverDataUrl: string | null;
} & Partial<Record<IdField, string>>;

/**
 * The ids a file may carry (the owner, 2026-11-25): MusicBrainz' release, release group, album
 * artist, track and recording, Discogs' release (as Picard writes them), and jackbird's own identity
 * of the song (`TXXX:jackbird track_id`, `JACKBIRD_TRACK_ID`). Absent: as the file has it, untouched
 * by a save; "": removed.
 */
export type IdField =
  | "mbAlbumId"
  | "mbReleaseGroupId"
  | "mbAlbumArtistId"
  | "mbReleaseTrackId"
  | "mbRecordingId"
  | "discogsReleaseId"
  | "jackbirdTrackId";

export type Track = {
  id: string;
  name: string;
  relativePath: string;
  size: number;
  checksum: string;
  fullChecksum?: string;
  audioChecksum?: string;
  lastModified?: number;
  lastVerifiedAt?: string;
  metadata: TrackMetadata;
  /** Its audio's length and rates (crates/tags `Audio`), when known. */
  audio?: AudioProps | null;
  /** Its tags not read yet: what its name says shown meanwhile (a folder opened with no `.meta/`). */
  pending?: boolean;
  /** What it sounds like and how it is classified, once its folder's songs are (the engine's). */
  classification?: Classification;
};

/**
 * What a song sounds like, and how it is classified (crates/ui-engine `Classification`): its tags'
 * values where they have them, else what its analysis measured. See
 * RECORD/2026-12-15.song-classification.WIP.md (1d).
 */
export type Classification = {
  /** Beats a minute. */
  bpm?: number;
  /** As DJ programs write it: `Am`, `F#`. */
  key?: string;
  /** Its place on the Camelot wheel: `8A`. */
  camelot?: string;
  /** Its styles, several joined by `; `. */
  style?: string;
  /** EBU R128's integrated loudness, LUFS. */
  loudness?: number;
  /** ReplayGain 2.0's track gain, dB. */
  replayGain?: number;
  /** Its true peak, dBTP. */
  truePeak?: number;
  /** Its RMS level, dBFS. */
  energy?: number;
  /** Its spectral centroid, Hz. */
  brightness?: number;
  /** Notes started a second. */
  onsets?: number;
};

export type EditableMetadata = TrackMetadata;

/** One row of the library tree: a folder ("album"), a disc or a track. */
export type WizardTreeRow = {
  key: string;
  kind: "album" | "disc" | "track";
  /** A folder's path (Files), or a group's key (the other views): what opens and closes it. */
  album: string;
  label: string;
  parentKey: string | null;
  depth: number;
  disc?: string;
  expanded?: boolean;
  /** With the songs out of the tree (crates/ui-engine's domain/folders.rs): a folder or group that holds no other, which a phone opens in Details. */
  leaf?: boolean;
  trackId?: string;
  trackNumber?: string;
  artist?: string;
  relativePath?: string;
  /** A track's codec, as its mark shows it (`codecLabel`). */
  format?: string;
  /** Small text at the row's end; else a track's artist. */
  meta?: string;
  /** An album's line under its name (who it is by, its year), drawn there in place of `meta`. */
  sub?: string;
  /** An album's (or an album folder's) cover, as its tracks hold it (`jackbird-cover:<name>`). */
  cover?: string;
  /** Drawn with a cover's room, with or without one: every album row, and folders beside one with a cover, line up. */
  framed?: boolean;
  /** Its picture drawn round: an artist's. */
  round?: boolean;
  /** A view's group: its tracks' ids, in the order they play. */
  trackIds?: string[];
  /** The view a row belongs to, when it is not Files. */
  inView?: LibraryView;
  /** A playlist's path (its group and entries), and an entry's place in it. */
  playlist?: string;
  playlistIndex?: number;
  /** The liked songs' list (helpers/playlists.ts `LIKED_PATH`): drawn with a heart. */
  liked?: boolean;
  /** "All songs", the first of the lists (its key `@all-songs`): every song of the root. */
  allSongs?: boolean;
  /** A playlist entry that is not in the library. */
  missing?: boolean;
  /** A track whose tags are not read yet (`Track.pending`). */
  pending?: boolean;
};

/** How the library lists a root: its folders, or grouped by tags, or its playlists. */
export type LibraryView =
  | "files"
  | "playlists"
  | "albumsByArtist"
  | "albums"
  | "compilations";

/** One entry of a playlist: its path in the root when it resolves, and what the file said of it. */
export type PlaylistEntry = {
  /** The track's path in the root; null when it cannot be resolved (absolute, a URL, outside the root). */
  path: string | null;
  /** The line as the file had it. */
  raw: string;
  /** From `#EXTINF`, when there was one. */
  title?: string;
  duration?: number;
};

/** A playlist file of a root (`.m3u8`, `.m3u`). */
export type Playlist = {
  /** Its path in the root. */
  path: string;
  /** Its file name without the extension. */
  name: string;
  entries: PlaylistEntry[];
};

/** What `.meta/mp3-manager.json` keeps about one track, by relative path. */
/** A file's audio (crates/tags `Audio`): its length, rates, channels and depth. */
export type AudioProps = {
  durationMs: number;
  /** kbit/s; its average for a variable one. */
  bitrate: number;
  /** Hz; 0 where it is not known (an iPod's database keeps none). */
  sampleRate: number;
  channels: number;
  /** Bits per sample; 0 for MP3. */
  bits: number;
  vbr: boolean;
  /** Its type as an iPod's database names it ("Apple Lossless audio file"), where one does: the
   * codec an `.m4a` holds, which its name does not tell. */
  kind?: string;
};

export type MetaRecord = {
  checksum: string;
  fullChecksum?: string;
  audioChecksum?: string;
  size?: number;
  lastModified?: number;
  lastVerifiedAt?: string;
  metadata: TrackMetadata;
  /** Its audio; null when it cannot be told; absent in a record kept before it was read (read again then). */
  audio?: AudioProps | null;
  updatedAt: string;
};

/** The whole `.meta/mp3-manager.json` file. */
export type MetaSnapshot = {
  version: 1;
  tracks: Record<string, MetaRecord>;
  /** Each artist's picture, by the artist's name without case (helpers/views.ts `artistName`): a cover's reference. */
  artists?: Record<string, string>;
};

export type Theme = "light" | "dark";

/** The interface's look: Deck (keys, LEDs, a display) or Colibrí (RECORD/2026-12-15.colibri-theme.WIP.md). */
export type Look = "deck" | "colibri";
/** How tall the lists' rows are (helpers/density.ts). */
export type Density = "compact" | "comfortable" | "spacious";

/** The interface languages; English is the source and the fallback. */
export type Language = "en" | "es";

/** How the display's spectrum draws its columns (helpers/spectrum.ts): stacked segments, or fine horizontal lines. */
export type SpectrumLook = "segments" | "lines" | "solid";

/** How the display's spectrum's peaks fall (helpers/spectrum.ts), or none drawn. */
export type PeakFall = "none" | "fast" | "slow" | "very-slow";

/** How one song follows another: as it always did, without a pause, or crossfaded (helpers/transition.ts). */
export type Transition = "normal" | "gapless" | "crossfade";

export type GroupingMode = "flat" | "wizard";

/** One open folder ("root") and everything the library shows of it. */
export type RootWorkspace = {
  id: string;
  label: string;
  /** The storage seam for small files (`.meta/`, playlists) and renames: `source.vfs`. */
  vfs: VFSAdapter;
  /** Where the root lives (the browser's folder, or the desktop app's path), and the work done on its files. */
  source: RootSource;
  /**
   * An iPod's other library's tracks while this one is shown (W7: both share the root), so a song
   * playing from it keeps its name and can be shown again (`locatePlaying`).
   */
  shelved?: Track[];
  tracks: Track[];
  selectedTrackId: string | null;
  selectedTrackIds: string[];
  selectionAnchorTrackId: string | null;
  loadingMetadata: boolean;
  loadedCount: number;
  /** While loading, how many tracks the folder has (its walk's count): its tracks may not all be in the list yet. */
  total?: number;
  /** Its songs being classified (their tempo, key, loudness…): how many of how many. */
  classifying?: { done: number; total: number };
  groupingMode: GroupingMode;
  /** Its artists' pictures, by name without case (`MetaSnapshot.artists`, the engine's `artists` patch). */
  artistPictures: Record<string, string>;
  expandedAlbums: string[];
  expandedDiscs: string[];
  activeRowKey: string | null;
  /** How the library lists it (Files by default). */
  view: LibraryView;
  /** Its playlist files, as the walk found them. */
  playlists: Playlist[];
};

/** One track of the queue: which open root it is in, and its id there. */
export type QueueItem = {
  rootId: string;
  trackId: string;
  /** Put in the queue on purpose (Play next, Add to queue), not suggested by a disc played. */
  queued?: boolean;
  /**
   * Queued by Shuffle, not by the person (crates/ui-engine/src/domain/queue.rs `shuffle_upcoming`): shown with the queued
   * ones, mixed again by the next Shuffle, where the ones put there on purpose keep their place.
   */
  mixed?: boolean;
  /** Came in with a disc played whole (an album, an artist): next, but not queued by hand. */
  disc?: boolean;
};

/**
 * What is playing: tracks of any open roots, in order, and where they came from. Before the
 * current one, the tracks played; right after it, the ones queued on purpose (`queued`), then the
 * ones suggested (crates/ui-engine/src/domain/queue.rs keeps that order).
 */
export type PlaybackQueue = {
  items: QueueItem[];
  sourceLabel: string;
};

/** A file as a source finds it: its size and date, both checksums, and its tags when they were read. */
export type Inspection = {
  size: number;
  lastModified: number | undefined;
  fullChecksum: string;
  audioChecksum: string;
  /** Null when the file still has the checksum the caller knew: its tags were not read again. */
  metadata: TrackMetadata | null;
  /** Its audio, when it can be told. */
  audio?: AudioProps | null;
};

/**
 * A song as a server's library lists it (`/library/tracks`, `TrackJson` in crates/service): what
 * `inspect` gives of it, with its path; its cover by reference (`jackbird-cover:<name>`); its
 * classification, the service's from its tags and analysis
 * (RECORD/2026-12-15.song-classification.WIP.md, 2e).
 */
export type ListedTrack = Inspection & { path: string; classification?: Classification };

/** What the player's <audio> element plays a track from. */
export type MediaHandle = {
  url: string;
  /** Whether the file was rewritten since it was opened (its size or date). */
  changed: () => Promise<boolean>;
  /** Gives the URL back; the media is no use after it. */
  release: () => void;
  /** In the desktop app, the file by its root and path, for the native player (E5). */
  native?: { root: string; path: string };
  /** It comes from a server, read as it plays: its buffer is shown, whole or not (a file here is whole at once). */
  streams?: boolean;
  /** In the Android app, a phone folder's file (its tree's `content://` address and its path in it), for jackbird's own player. */
  inTree?: { tree: string; path: string };
};

/** A file the bulk reads could not read, and why. */
export type Unread = { path: string; message: string };

/** Tags read in bulk: the files (covers by reference, or after them in `covered`), the covers met for the first time (base64), the files not read. */
export type TagsBatch = {
  done: boolean;
  tracks: {
    path: string;
    size: number;
    lastModified: number;
    metadata: TrackMetadata;
    audio?: AudioProps | null;
  }[];
  /** The desktop scan's second pass: each file's cover by reference (its tags came without one). */
  covered?: { path: string; cover: string }[];
  /** Each cover's bytes come as base64 (`data`), or as they are (`bytes`, the web's iPod: no round trip through text). */
  covers: { name: string; data: string; bytes?: Uint8Array }[];
  unread: Unread[];
};

/** Checksums worked out in bulk, with each file's size and date then, and the files not read. */
export type SumsBatch = {
  done: boolean;
  sums: {
    path: string;
    size: number;
    lastModified: number;
    fullChecksum: string;
    audioChecksum: string;
  }[];
  unread: Unread[];
};

/**
 * Where a root lives, and the work on its files, so that nothing above knows
 * whether it is the browser's folder (File System Access, the tag engine as
 * wasm) or the desktop app's (a path, the engine natively, no file bytes over
 * the IPC). See RECORD/2026-08-11.musikmatch-rust-migration.WIP.md (E4-D1, E4-D2).
 */
/**
 * What an iPod says of itself and of its drive (W5, RECORD/2026-11-14.ipod-sync.WIP.md): from its
 * `SysInfo`, its copy of `SysInfoExtended` and Rockbox's `rockbox-info.txt`, its database's
 * checksum scheme, and its drive's size and free space (none in a browser, which cannot know them).
 */
export type IpodDeviceInfo = {
  modelNumber: string | null;
  familyId: string | null;
  firmware: string | null;
  serial: string | null;
  /** Rockbox's version when it is installed ("" when its file names none); null without Rockbox. */
  rockbox: string | null;
  checksum: number | null;
  total: number | null;
  free: number | null;
  /** The bytes of its covers (`iPod_Control/Artwork`), photos (`Photos`) and Rockbox (`.rockbox`): the desktop app's (W5b). */
  artworkBytes: number | null;
  photoBytes: number | null;
  rockboxBytes: number | null;
};

export type RootSource = {
  readonly kind: "browser" | "desktop" | "service" | "library";
  /** The small-file adapter: `.meta/`, playlists, renames, deletes. */
  readonly vfs: VFSAdapter;
  /** What the session keeps to reopen it: a directory handle, or a path (with its server's address, on a server other than the home one). */
  readonly saved: FileSystemDirectoryHandle | string;
  /** A folder the browser can only read (Safari, Firefox: lib/sources/picked.ts): it plays and its tags are read, nothing is written to it, and it is not reopened after a reload. */
  readonly readOnly?: boolean;
  /** The server it is on (E6b-D11); none for the browser's and the device's own folders. */
  readonly server?: ServiceClient;
  /** In a server's library, whose music it is when not one's own (SH-D6): their id. */
  readonly shelf?: number;
  /** A folder of a server's machine the service has open: its id there (the `root` its routes take). */
  readonly serverRoot?: string;
  /** Every file under it, with its size and date. */
  walk(): Promise<WalkedFile[]>;
  /**
   * Many files' tags at once, from their heads (no checksum), handed to `take` in batches; the
   * desktop app's (src-tauri/src/scan.rs). `knownCovers` are the covers' names the interface has,
   * not sent again. Where there is none, each file is inspected.
   */
  scanTags?(
    paths: string[],
    knownCovers: string[],
    take: (batch: TagsBatch) => void,
  ): Promise<void>;
  /** Many files' checksums at once, handed to `take` in batches; the desktop app's, as `scanTags`. */
  scanSums?(paths: string[], take: (batch: SumsBatch) => void): Promise<void>;
  /** One file's checksums, size and date; its tags too, unless its full checksum is still `known`. */
  inspect(path: string, known?: string): Promise<Inspection>;
  /**
   * A server's library: every song as the person sees it, in one answer, opened from it instead
   * of an `inspect` each; its covers by reference, read with `cover` when shown.
   */
  tracks?(): Promise<ListedTrack[]>;
  /** A song's picture as the person sees it (`name`, the one `tracks` gave); null when it cannot be had. */
  cover?(path: string, name: string): Promise<Uint8Array | null>;
  /** Writes `metadata` over the tags the library held (`previous`); the file as it is after. In the family library (F3), for everyone (`family`) or for oneself (`mine`), refused (`stale`, F4) when it changed since its full checksum was `expected`. */
  save(
    path: string,
    previous: TrackMetadata,
    metadata: TrackMetadata,
    scope?: "family" | "mine",
    expected?: string,
  ): Promise<Inspection>;
  /** Opens a track's file for playing, without reading it into memory. */
  openMedia(path: string): Promise<MediaHandle>;
  /** The root was closed: on the desktop, nothing under it can be reached any more. */
  close(): void;
  /** Which of its walked files are tracks; by extension (`isAudioFile`) when absent. An iPod's are all (its AAC songs too). */
  isTrack?(path: string): boolean;
  /**
   * An iPod's root (lib/sources/ipod.ts): its mount point, and each song's pid in its database. Its
   * files are not hashed. `web`: opened in a browser (lib/sources/ipod-web.ts); its
   * `path` is its drive's name.
   */
  readonly ipod?: {
    path: string;
    pidOf(path: string): Promise<string | undefined>;
    web?: boolean;
    /** In a browser that gave its folder's handle (Chrome, Edge): what a send writes through. */
    handle?: FileSystemDirectoryHandle;
    info(): Promise<IpodDeviceInfo>;
    /** Which of its libraries this root lists (W7): Apple's database, or the drive as Rockbox lists it. */
    library: "apple" | "rockbox";
    /** The same iPod's other library, as a source over the same drive (made once, then the same). */
    counterpart(): Promise<RootSource>;
    /** Drops what it read of the iPod, so it is read again the next time it is shown (its database changed). */
    forget?(): void;
  };
};

// What Details shows of the active root, as the UI engine lays it out (crates/ui-engine's
// library/shelf.rs; its scope, crumbs, albums and lists) and the page draws it.

/** What the album sheet shows: a label and the tracks under it. */
export type Scope = {
  label: string;
  tracks: Track[];
  /** Whether `tracks` are in the order to play (a view's group, a playlist), not to be sorted by folder and number. */
  ordered?: boolean;
  /** Whether it is the whole root: its label is then the root's, which its tab already shows. */
  whole?: boolean;
};

/** One step of the album sheet's breadcrumb: a row of the library to go back to, or the root's top (`key` null). */
export type Crumb = { key: string | null; label: string };

/** An album as Details shows it. */
export type AlbumDisc = {
  number: number;
  /** In track-number order; tracks without one last, as they came. */
  tracks: Track[];
};

/** An album of Details: its discs, each with its tracks. */
export type AlbumGroup = {
  key: string;
  title: string;
  artist: string;
  year: string;
  genre: string;
  coverDataUrl: string | null;
  /** In disc-number order. */
  discs: AlbumDisc[];
};

/** One song of a list's card: found in the root, or an entry whose file is not there. */
export type ListEntry = {
  /** Unique in its card: the song's id, or the entry's place for one missing. */
  key: string;
  /** Its place in the list (a playlist's entry index). */
  index: number;
  trackId?: string;
  title: string;
  /** Who and which album, under its title. */
  sub: string;
  /** Its own cover, by reference (`jackbird-cover:<name>`); none for a song without one, or missing. */
  cover?: string;
  missing: boolean;
};

/** A list as Details shows it. */
export type ListCard = {
  key: string;
  name: string;
  kind: "all" | "liked" | "playlist" | "smart";
  /** A playlist's file (the liked songs' too); none for "All songs". */
  path?: string;
  entries: ListEntry[];
  /** Its songs found, in its order: what plays. */
  trackIds: string[];
  /** How long its songs found last, all told. */
  durationMs: number;
};
