// The library's wire (crates/ui-engine/src/library/mod.rs, P2): its intents, effects, outcomes and
// patches as JSON. Written by hand over the app's own types (`Track`, `MetaRecord`, `Playlist`…),
// which the engine's domain types read and write unchanged (the shared fixtures check them); the
// shapes here are the serde names of mod.rs, checked by its tests (`the_wire_reads_as_the_executor_
// writes_it`) and by this app's use.

import type { AudioProps, LibraryView, MetaRecord, MetaSnapshot, Playlist, Track, TrackMetadata } from "../../types";
import type { Text } from "./wire";

/** What a root's source can do. */
export type Caps = { bulk?: boolean; listed?: boolean; readOnly?: boolean; ipod?: boolean; allTracks?: boolean };

export type LibraryIntent =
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
  | { type: "closeRoot"; root: string }
  | {
      type: "record";
      root: string;
      put?: Track[];
      removed?: string[];
      records?: Record<string, MetaRecord>;
      recordsRemoved?: string[];
      artists?: Record<string, string> | null;
      playlists?: Playlist[];
    }
  | { type: "flushMeta"; root: string }
  | { type: "showTrack"; root: string; track: string };

export type LibraryEffect =
  | { type: "readMeta"; root: string }
  | { type: "walk"; root: string }
  | { type: "missingCovers"; root: string; names: string[] }
  | { type: "listTracks"; root: string }
  | { type: "inspect"; root: string; path: string; known: string | null }
  | { type: "scanTags"; root: string; paths: string[] }
  | { type: "writeMeta"; root: string; text: string }
  | { type: "delete"; root: string; paths: string[] }
  | { type: "loadPlaylists"; root: string; files: string[] }
  | { type: "release"; root: string };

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
  | { type: "walked"; files: { path: string; size: number; modified: number }[] }
  | { type: "missing"; names: string[] }
  | { type: "listed"; tracks: (Inspection & { path: string })[] | null }
  | { type: "inspected"; inspection: Inspection }
  | {
      type: "tags";
      done: boolean;
      tracks: { path: string; size: number; lastModified: number; metadata: TrackMetadata; audio?: AudioProps | null }[];
      covered?: { path: string; cover: string }[];
      unread?: { path: string; message: string }[];
    }
  | { type: "playlists"; playlists: Playlist[] }
  | { type: "failed"; code: string; message: string }
  | { type: "finished" };

export type LibraryInput = { intent: LibraryIntent } | { done: { id: number; outcome: LibraryOutcome } };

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
      meta: MetaSnapshot | null;
      records: Record<string, MetaRecord>;
    }
  | { part: "playlists"; root: string; playlists: Playlist[] }
  | ({ part: "notice" } & Notice);

export type LibraryOutput = { requests: LibraryRequest[]; patches: LibraryPatch[] };
