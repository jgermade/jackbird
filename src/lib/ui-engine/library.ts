// The library as the engine keeps it (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, P2, step
// 2): the engine runs in this page as WebAssembly (in the desktop app too, until step 7), its
// effects are run with each root's source as `roots.ts` ran them (lib/sources: the browser's
// folders, the desktop app's, a server's, an iPod's, the samples), and what it sends is copied into
// the `library` store, which every view and module reads as before.
//
// The store is a mirror: the engine owns the roots, their tracks and their `.meta/`. The modules not
// moved yet (the editor, renaming, the verifier, artists' pictures, playlists, the iPod: P3–P5) still
// change it through `updateRoots` (lib/roots.ts), which tells the engine what they changed
// (`record`). What is the interface's alone (the selection, the open folders, the view) stays the
// store's until step 3 moves it.

import { $batch, $toRaw } from "jq79";
import { emptySnapshot } from "../../helpers/snapshot";
import type { GroupingMode, LibraryView, MetaRecord, MetaSnapshot, RootSource, RootWorkspace, Track } from "../../types";
import { coverFrom, coversIn, internSnapshot } from "../covers";
import { library } from "../library";
import { readMetaSnapshot, writeMetaSnapshot } from "../meta";
import { say } from "./index";
import type { Caps, LibraryEffect, LibraryInput, LibraryIntent, LibraryOutcome, LibraryPatch, Notice } from "./library-wire";
import type { WasmEngine } from "./wasm";
import { refName } from "../../helpers/cover";

/** What the store keeps of a root's source, beside the engine's root. */
type Held = { source: RootSource; groupingMode: GroupingMode };

const held = new Map<string, Held>();

/** What the engine last said of each root's view, open folders and current row, and which root is in front. */
const told = new Map<string, { view: LibraryView; expanded: string; row: string | null }>();
let toldActive: string | null | undefined;
let toldNotice: Notice = { error: null, info: null };

let engine: Promise<WasmEngine["library"]> | null = null;
/** The engine once loaded: inputs go to it at once, in the order they are made. */
let ready: WasmEngine["library"] | null = null;

function started(): Promise<WasmEngine["library"]> {
  engine ??= import("./wasm")
    .then(({ load }) => load())
    .then((loaded) => (ready = loaded.library));
  return engine;
}

/** The patches not yet in the store, and when they were last put there. */
const queued: LibraryPatch[] = [];
let flushedAt = 0;
let flushing: ReturnType<typeof setTimeout> | null = null;
/** Called once the patches waiting now are in the store. */
let afterFlush: (() => void)[] = [];

/**
 * How often the store takes what the engine sent while a library is read: each time lays the
 * library out again (its tree, its albums), which on a large one was most of the reading's time
 * (roots.ts flushed every 400 ms for it). The first patch after a quiet spell goes at the next frame.
 */
const FLUSH_EVERY_MS = 300;

function schedule(): void {
  if (flushing) return;
  const wait = Math.max(0, FLUSH_EVERY_MS - (Date.now() - flushedAt));
  flushing = setTimeout(flushNow, wait > 0 ? wait : 16);
}

/** Puts every patch waiting into the store now. */
export function flushNow(): void {
  if (flushing) clearTimeout(flushing);
  flushing = null;
  flushedAt = Date.now();
  const patches = queued.splice(0);
  if (patches.length > 0) $batch(() => patches.forEach(apply));
  const after = afterFlush;
  afterFlush = [];
  for (const done of after) done();
}

const same = (left: unknown, right: unknown): boolean => JSON.stringify(left) === JSON.stringify(right);

function apply(patch: LibraryPatch): void {
  switch (patch.part) {
    case "roots": {
      const was = new Map($toRaw(library).roots.map((root) => [root.id, root]));
      const roots: RootWorkspace[] = [];
      for (const view of patch.roots) {
        const keep = held.get(view.id);
        if (!keep) continue;
        const before = was.get(view.id);
        const said = told.get(view.id);
        const now = { view: view.view, expanded: JSON.stringify(view.expandedAlbums), row: view.activeRowKey };
        told.set(view.id, now);
        const base: RootWorkspace = before ?? {
          id: view.id,
          label: view.label,
          vfs: keep.source.vfs,
          source: keep.source,
          tracks: [],
          selectedTrackId: null,
          selectedTrackIds: [],
          selectionAnchorTrackId: null,
          loadingMetadata: true,
          loadedCount: 0,
          groupingMode: keep.groupingMode,
          metaSnapshot: emptySnapshot(),
          expandedAlbums: view.expandedAlbums,
          expandedDiscs: [],
          activeRowKey: view.activeRowKey,
          view: view.view,
          playlists: []
        };
        roots.push({
          ...base,
          label: view.label,
          vfs: keep.source.vfs,
          source: keep.source,
          groupingMode: keep.groupingMode,
          loadingMetadata: view.loading,
          loadedCount: view.loaded,
          total: view.total ?? undefined,
          // What the engine changed wins; what the interface changed since stays.
          view: said && said.view === now.view ? base.view : view.view,
          expandedAlbums: said && said.expanded === now.expanded ? base.expandedAlbums : view.expandedAlbums,
          activeRowKey: said && said.row === now.row ? base.activeRowKey : view.activeRowKey
        });
      }
      library.roots = roots;
      const active = patch.roots.find((root) => root.active)?.id ?? null;
      if (active !== toldActive) {
        toldActive = active;
        library.activeRootId = active;
      }
      break;
    }
    case "tracks": {
      library.roots = $toRaw(library).roots.map((root) => {
        if (root.id !== patch.root) return root;
        let tracks: Track[];
        if (patch.reset) {
          tracks = patch.put;
        } else {
          const gone = new Set(patch.removed);
          const put = new Map(patch.put.map((track) => [track.id, track]));
          tracks = root.tracks.filter((track) => !gone.has(track.id)).map((track) => put.get(track.id) ?? track);
          const known = new Set(tracks.map((track) => track.id));
          for (const track of patch.put) if (!known.has(track.id)) tracks.push(track);
        }
        let metaSnapshot: MetaSnapshot = patch.meta ?? root.metaSnapshot;
        const records = Object.entries(patch.records);
        if (!patch.meta && (records.length > 0 || patch.removed.some((path) => path in root.metaSnapshot.tracks))) {
          const kept: Record<string, MetaRecord> = { ...root.metaSnapshot.tracks };
          for (const path of patch.removed) delete kept[path];
          for (const [path, record] of records) kept[path] = record;
          metaSnapshot = { ...root.metaSnapshot, tracks: kept };
        }
        return { ...root, tracks, metaSnapshot };
      });
      break;
    }
    case "playlists":
      library.roots = $toRaw(library).roots.map((root) => (root.id === patch.root ? { ...root, playlists: patch.playlists } : root));
      break;
    case "notice": {
      const notice = { error: patch.error, info: patch.info };
      if (!same(notice.error, toldNotice.error)) library.errorMessage = notice.error ? say(notice.error) : null;
      if (!same(notice.info, toldNotice.info)) library.infoMessage = notice.info ? say(notice.info) : null;
      toldNotice = notice;
      break;
    }
  }
}

/** Gives the engine one input, queues what it sends, and runs the effects it asks for. */
function take(library: WasmEngine["library"], input: LibraryInput): void {
  const output = library.input(input);
  queued.push(...output.patches);
  if (queued.length > 0) schedule();
  for (const request of output.requests) {
    void run(request.effect, (outcome) => take(library, { done: { id: request.id, outcome } }));
  }
}

/** Something done to the library: given to the engine once it has started. */
export function dispatch(intent: LibraryIntent): Promise<void> {
  if (ready) {
    take(ready, { intent });
    return Promise.resolve();
  }
  return started().then((library) => take(library, { intent }));
}

/** Waits until every patch the engine has sent so far is in the store. */
function settled(): Promise<void> {
  return new Promise((resolve) => {
    if (queued.length === 0 && !flushing) {
      resolve();
      return;
    }
    afterFlush.push(resolve);
  });
}

/** Roots waiting for their `.meta/` to be shown, by id. */
const shown = new Map<string, (() => void)[]>();

/** Waiting writes of `.meta/`, by root: resolved by the next write the engine asks for. */
const flushes = new Map<string, { resolve: () => void; reject: (error: unknown) => void }[]>();

/** What a source can do, as the engine is told. */
function capsOf(source: RootSource): Caps {
  return {
    bulk: !!source.scanTags,
    listed: !!source.tracks,
    readOnly: !!source.readOnly,
    ipod: !!source.ipod,
    allTracks: !!source.isTrack
  };
}

/**
 * Opens a root from its source (or reads one open again from its new source), as `hydrateRoot`
 * did: resolves once what its `.meta/` remembers is in the store, while its files are read in the
 * background.
 */
export async function addRoot(
  id: string,
  source: RootSource,
  options: { label: string; groupingMode: GroupingMode; view?: LibraryView; expandedAlbums?: string[]; activeRowKey?: string | null; activate: boolean }
): Promise<void> {
  // A root read from a new source (an iPod's other library) shares the old one's device: it is not
  // closed here.
  held.set(id, { source, groupingMode: options.groupingMode });
  const ready = new Promise<void>((resolve) => shown.set(id, [...(shown.get(id) ?? []), resolve]));
  await dispatch({
    type: "addRoot",
    id,
    label: options.label,
    caps: capsOf(source),
    view: options.view ?? null,
    expandedAlbums: options.expandedAlbums ?? [],
    activeRowKey: options.activeRowKey ?? null,
    activate: options.activate
  });
  await ready;
}

/** Writes a root's `.meta/` as the engine holds it now, after any write under way; rejects when it fails. */
export function flushMeta(rootId: string): Promise<void> {
  if (!held.has(rootId)) return Promise.resolve();
  return new Promise((resolve, reject) => {
    flushes.set(rootId, [...(flushes.get(rootId) ?? []), { resolve, reject }]);
    void dispatch({ type: "flushMeta", root: rootId });
  });
}

/** Forgets a root's source: the engine has closed it. */
function release(rootId: string): void {
  held.get(rootId)?.source.close();
  held.delete(rootId);
  told.delete(rootId);
  for (const waiter of flushes.get(rootId) ?? []) waiter.resolve();
  flushes.delete(rootId);
}

/**
 * What the modules not moved yet changed in the store (`updateRoots`), told to the engine: the
 * tracks, records, artists' pictures and playlists whose objects are new.
 */
export function recordChanges(before: readonly RootWorkspace[], after: readonly RootWorkspace[]): void {
  const was = new Map(before.map((root) => [root.id, root]));
  for (const root of after) {
    const old = was.get(root.id);
    if (!old || !held.has(root.id)) continue;
    const intent: Extract<LibraryIntent, { type: "record" }> = { type: "record", root: root.id };
    let changed = false;
    if (old.tracks !== root.tracks) {
      const oldById = new Map(old.tracks.map((track) => [track.id, track]));
      const ids = new Set(root.tracks.map((track) => track.id));
      const put = root.tracks.filter((track) => oldById.get(track.id) !== track);
      const removed = old.tracks.filter((track) => !ids.has(track.id)).map((track) => track.id);
      if (put.length || removed.length) Object.assign(intent, { put, removed }), (changed = true);
    }
    if (old.metaSnapshot !== root.metaSnapshot) {
      const records = Object.fromEntries(Object.entries(root.metaSnapshot.tracks).filter(([path, record]) => old.metaSnapshot.tracks[path] !== record));
      const recordsRemoved = Object.keys(old.metaSnapshot.tracks).filter((path) => !(path in root.metaSnapshot.tracks));
      if (Object.keys(records).length || recordsRemoved.length) Object.assign(intent, { records, recordsRemoved }), (changed = true);
      if (old.metaSnapshot.artists !== root.metaSnapshot.artists) Object.assign(intent, { artists: root.metaSnapshot.artists ?? null }), (changed = true);
    }
    if (old.playlists !== root.playlists) Object.assign(intent, { playlists: root.playlists ?? [] }), (changed = true);
    if (changed) void dispatch(intent);
  }
}

/** The store as the engine left it, before a module changes it: nothing it sent is lost under the change. */
export const beforeChange = flushNow;

/** Tells the engine which root is in front (the interface chose it otherwise). */
export function activate(rootId: string | null): void {
  toldActive = rootId;
  void dispatch({ type: "activateRoot", root: rootId });
}

function failed(error: unknown): LibraryOutcome {
  return { type: "failed", code: "source", message: error instanceof Error ? error.message : String(error) };
}

/** Runs one effect with its root's source, and gives its outcome (or outcomes: a bulk scan's batches). */
async function run(effect: LibraryEffect, give: (outcome: LibraryOutcome) => void): Promise<void> {
  const keep = held.get(effect.root);
  if (effect.type === "release") {
    release(effect.root);
    return;
  }
  if (!keep) return;
  const { source } = keep;
  try {
    switch (effect.type) {
      case "readMeta": {
        // Its covers taken by reference, each picture kept once (lib/covers.ts).
        const { snapshot, changed } = internSnapshot(await readMetaSnapshot(source.vfs));
        give({ type: "meta", text: JSON.stringify(snapshot), older: changed });
        await settled();
        for (const resolve of shown.get(effect.root) ?? []) resolve();
        shown.delete(effect.root);
        return;
      }
      case "walk": {
        const walked = await source.walk();
        give({ type: "walked", files: walked.map((entry) => ({ path: entry.path, size: entry.stat.size, modified: entry.stat.mtime ?? 0 })) });
        return;
      }
      case "missingCovers":
        give({ type: "missing", names: [...(await coversIn(source.vfs, effect.names))] });
        return;
      case "listTracks": {
        const listed = await source.tracks?.().catch((error: unknown) => {
          console.error(`jackbird: could not list the songs of ${effect.root}; each is read instead`, error);
          return null;
        });
        // Their pictures, fetched from the server when shown.
        const fetchCover = source.cover;
        if (listed && fetchCover) {
          for (const song of listed) {
            const name = refName(song.metadata?.coverDataUrl);
            if (name) coverFrom(name, () => fetchCover(song.path, name));
          }
        }
        give({ type: "listed", tracks: listed ?? null });
        return;
      }
      case "inspect": {
        const found = await source.inspect(effect.path, effect.known ?? undefined);
        give({ type: "inspected", inspection: found });
        return;
      }
      case "scanTags": {
        let ended = false;
        await source.scanTags?.(effect.paths, [], (batch) => {
          for (const unread of batch.unread) console.error(`jackbird: could not read ${unread.path}`, unread.message);
          ended ||= batch.done;
          give({ type: "tags", done: batch.done, tracks: batch.tracks, covered: batch.covered ?? [], unread: batch.unread });
        });
        if (!ended) give({ type: "tags", done: true, tracks: [], covered: [], unread: [] });
        return;
      }
      case "writeMeta": {
        const waiting = flushes.get(effect.root) ?? [];
        flushes.delete(effect.root);
        try {
          await writeMetaSnapshot(source.vfs, JSON.parse(effect.text) as MetaSnapshot);
          for (const waiter of waiting) waiter.resolve();
        } catch (error) {
          for (const waiter of waiting) waiter.reject(error);
          throw error;
        }
        give({ type: "finished" });
        return;
      }
      case "delete":
        for (const path of effect.paths) {
          await source.vfs.delete(path).catch((error: unknown) => console.error(`jackbird: could not delete ${path} from the quarantine`, error));
        }
        return;
      case "loadPlaylists": {
        // The store must have the root (playlists.ts reads it there).
        flushNow();
        const { loadPlaylists } = await import("../playlists");
        await loadPlaylists(effect.root, effect.files).catch((error: unknown) => console.error(`jackbird: could not read the playlists of ${effect.root}`, error));
        flushNow();
        const root = $toRaw(library).roots.find((item) => item.id === effect.root);
        give({ type: "playlists", playlists: root?.playlists ?? [] });
        return;
      }
    }
  } catch (error) {
    if (effect.type !== "writeMeta") console.error(`jackbird: ${effect.type} failed for ${effect.root}`, error);
    give(failed(error));
    if (effect.type === "readMeta") {
      for (const resolve of shown.get(effect.root) ?? []) resolve();
      shown.delete(effect.root);
    }
  }
}
