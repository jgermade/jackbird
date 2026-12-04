// The library as the engine keeps it (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, P2, step
// 2): the engine runs in this page as WebAssembly (in the desktop app too, until step 7), its
// effects are run with each root's source as `roots.ts` ran them (lib/sources: the browser's
// folders, the desktop app's, a server's, an iPod's, the samples), and what it sends is copied into
// the `library` store, which every view and module reads as before.
//
// The store is a mirror: the engine owns the roots, their tracks and their `.meta/`. The modules not
// moved yet (the editor, renaming, the verifier, artists' pictures, playlists, the iPod: P3–P5) still
// change it through `updateRoots` (lib/roots.ts), which tells the engine what they changed
// (`record`), their view, open folders, current row and selection included.
//
// Step 7: in the desktop app the engine runs in the app's Rust process (src-tauri/src/engine.rs,
// crates/ui-engine-host/src/library.rs): a desktop folder's effects run there, natively, and only
// the other roots' (a server's, an iPod's, the samples) come here to be run. Its outputs come back
// numbered, as the command's answer or as an event, and are applied in their order.
//
// Step 3: the engine also lays the active root out (its tree's rows, what Details shows, the
// selection), sent as `shelf` patches into the `shelf` store, and says what plays (`play`), which
// the queue (still this page's, P4) runs at once.
//
// P3, step 1: a save of tags is the engine's job (`saveTags`, library/save.rs): it asks for each
// file's write (`saveTags` effect, run here with the root's source, or natively for a desktop
// folder), says which file is being written (`writing`, into lib/progress.ts) and ends with
// `jobDone`, which the page that started it waits for.

import { $batch, $reactive, $toRaw } from "jq79";
import type { Levels } from "../../helpers/levels";
import { emptySnapshot } from "../../helpers/snapshot";
import type { Crumb, GroupingMode, ListCard, LibraryView, MetaRecord, MetaSnapshot, RootSource, RootWorkspace, Track, TrackMetadata, WizardTreeRow } from "../../types";
import { Opaque } from "../opaque";
import { coverAt, coverFrom, coversIn, internSnapshot, keepCover, writeCovers } from "../covers";
import { library } from "../library";
import { readMetaSnapshot, writeMetaSnapshot } from "../meta";
import { say } from "./index";
import type { AlbumView, Caps, Candidate, ChosenView, CoverState, LookupField, LookupSource, DeleteWay, DialogView, DropReport, DropSongView, DropTarget, TargetKind, Kept, PlaylistDialogView, ReadPlan, RenamePlan, LibraryEffect, LibraryInput, LibraryIntent, LibraryOutcome, LibraryOutput, LibraryPatch, Notice, Place, SaveItem, Scope, ScopeView, SearchView } from "./library-wire";
import { doneWriting, writingFile } from "../progress";
import { ui } from "../ui";
import { emptyMetadata } from "../../helpers/metadata";
import { TagError } from "../tags";
import { fromBase64, refName } from "../../helpers/cover";
import { decodePlaylist } from "../../helpers/playlists";
import { isDesktop, isPhone } from "../platform";
import type { Session, SessionRoot } from "../../helpers/session";

/** What the store keeps of a root's source, beside the engine's root. */
type Held = { source: RootSource; groupingMode: GroupingMode };

const held = new Map<string, Held>();

/** Which root the engine last put in front. */
let toldActive: string | null | undefined;
let toldNotice: Notice = { error: null, info: null };

/** What the engine gave for one input: in the desktop app, with its number and what its native effects did. */
type Sent = LibraryOutput & {
  seq?: number;
  /** Roots whose `.meta/` is now shown. */
  shown?: string[];
  /** `.meta/` written, or not. */
  written?: { root: string; error: string | null }[];
  /** Covers their folder could not keep: kept here. */
  covers?: { name: string; data: string }[];
};

/** Gives the engine one input; what it gives is handled (`handle`) before this resolves. */
type Send = (input: LibraryInput) => Play[] | Promise<Play[]>;

/** Whether the engine runs in the desktop app's process (P2, step 7); not on a phone, which keeps the page's. */
const native = isDesktop && !isPhone;

let engine: Promise<Send> | null = null;
/** The engine once started: inputs go to it at once, in the order they are made. */
let ready: Send | null = null;

/** The roots whose effects the desktop app runs (desktop folders), by id. */
const nativeRoots = new Set<string>();

function started(): Promise<Send> {
  engine ??= (native ? startNative() : startWasm()).then((send) => (ready = send));
  return engine;
}

async function startWasm(): Promise<Send> {
  const { load } = await import("./wasm");
  const library = (await load()).library;
  return (input) => handle(library.input(input));
}

/** The desktop app's engine: emptied (a page started again has none of the sources it had), then listened to. */
async function startNative(): Promise<Send> {
  const [{ invoke }, { listen }] = await Promise.all([import("@tauri-apps/api/core"), import("@tauri-apps/api/event")]);
  let next = 1;
  const pending = new Map<number, { sent: Sent; done: (plays: Play[]) => void }>();
  const receive = (sent: Sent): Promise<Play[]> =>
    new Promise((done) => {
      pending.set(sent.seq ?? next, { sent, done });
      for (let at = pending.get(next); at; at = pending.get(next)) {
        pending.delete(next);
        next += 1;
        at.done(handle(at.sent));
      }
    });
  await invoke("library_reset");
  await listen<Sent>("ui-engine://library", (event) => void receive(event.payload));
  // A listener may not write a folder's `.meta/` (S3).
  const { can } = await import("../account");
  let told: boolean | null = null;
  library.$effect(() => {
    void library.activeRootId;
    const may = can("editor");
    if (may !== told) void invoke("library_may_write", { may: (told = may) });
  });
  return (input) => invoke<Sent>("library_input", { input }).then(receive);
}

/**
 * The active root as the engine lays it out (library/shelf.rs): each part boxed, a new box when the
 * engine sends it again, so a view drawing one wakes only when it changed.
 */
export const shelf = $reactive({
  root: null as string | null,
  rows: new Opaque<WizardTreeRow[]>([]),
  levels: new Opaque<Levels>({ open: [], rows: [] }),
  scope: new Opaque<ScopeView>({ label: "", trackIds: [], ordered: false, whole: true }),
  crumbs: new Opaque<Crumb[]>([]),
  albums: new Opaque<AlbumView[]>([]),
  lists: new Opaque<ListCard[]>([]),
  /** What the search finds (library/find.rs). */
  found: new Opaque<SearchView>({ query: "", artists: [], albums: [], results: [], total: 0 })
});

/**
 * The selection dialog's edit tab as the engine keeps it (library/dialog.rs): the form, the varied
 * fields ticked, whose tags a save changes, the BPMs found, and the fields its tracks differ in. The
 * dialog's being open, its tab and its tracks go into `ui` (`selectionOpen`, `selectionTab`,
 * `selectionTargets`). What is typed goes into the form here at once, and to the engine, which does
 * not send it back.
 */
export const editor = $reactive({
  form: emptyMetadata() as TrackMetadata,
  confirmed: [] as string[],
  scope: "family" as Scope,
  bpms: {} as Record<string, string>,
  varied: [] as string[],
  /** How the Delete tab deletes them (library/delete.rs). */
  way: "list" as DeleteWay
});

/** The selection dialog's Rename tab as the engine works it out (library/rename.rs), while it shows. */
export const renaming = $reactive({
  plans: new Opaque<RenamePlan[]>([]),
  reads: new Opaque<ReadPlan[]>([]),
  fields: [] as string[],
  runnable: false,
  count: 0,
  readCount: 0,
  example: ""
});

/**
 * The playlist dialog as the engine keeps it (library/playlist.rs), its texts said. The name typed
 * is the page's (`name`), sent as typed and not sent back; `ui.playlist` says what it asks.
 */
export const playlistForm = $reactive({
  name: "",
  rootId: "",
  choices: new Opaque<{ path: string; name: string; count: number }[]>([]),
  problem: "",
  error: "",
  hint: "",
  title: "",
  busy: false,
  ready: false
});

/** The drop's placeholder and dialog as the engine keeps them (library/drops.rs); the patterns typed and the upload's bytes are the page's (lib/dropping.ts). */
export const drops = $reactive({
  here: null as DropTarget | null,
  refusal: "",
  open: false,
  copied: false,
  reading: false,
  target: null as DropTarget | null,
  songs: new Opaque<DropSongView[]>([]),
  lacking: 0,
  leftOut: 0,
  compilations: false,
  readNote: "",
  busy: false,
  done: 0,
  current: "",
  bytesDone: 0,
  bytesTotal: 0,
  report: null as DropReport | null,
  error: ""
});

/** "Copy to…" as the engine keeps it: the other tabs, each with what it is or why it cannot take songs. */
export const copying = $reactive({
  open: false,
  label: "",
  tabs: new Opaque<{ id: string; label: string; kind: TargetKind | null; why: string }[]>([])
});

/** The album lookup as the engine keeps it (library/lookup.rs); its requests are the page's (lib/lookup.ts). */
export const lookup = $reactive({
  album: "",
  artist: "",
  sources: ["musicbrainz", "discogs"] as LookupSource[],
  token: false,
  busy: null as "search" | "release" | null,
  /** What failed, said. */
  error: "",
  searched: false,
  /** Boxed (see Opaque): the store never copies them field by field. */
  candidates: new Opaque<Candidate[]>([]),
  chosen: null as Opaque<ChosenView> | null,
  fields: [] as LookupField[],
  cover: { state: null as CoverState | null, dataUrl: "", on: false },
  count: 0
});

type Fetch = Extract<LibraryEffect, { type: "fetch" | "fetchCover" }>;

/** Asks a database (or the Cover Art Archive): lib/lookup.ts. */
let fetcher: (effect: Fetch) => Promise<LibraryOutcome> = async () => ({ type: "failed", code: "unsupported", message: "" });

export function onFetch(run: (effect: Fetch) => Promise<LibraryOutcome>): void {
  fetcher = run;
}

type Land = Extract<LibraryEffect, { type: "copyIn" | "sendStaged" }>;

/** Lands a song (or sends an iPod what was staged): lib/dropping.ts, whose bytes and uploads they are. */
let lander: (effect: Land) => Promise<LibraryOutcome> = async () => ({ type: "failed", code: "unsupported", message: "" });

export function onLand(run: (effect: Land) => Promise<LibraryOutcome>): void {
  lander = run;
}

type Play = Extract<LibraryPatch, { part: "play" }>;

/** Follows files renamed outside the engine's own state (the queue, the player, the playlists: lib/rename.ts). */
let follower: (root: string, renames: ReadonlyMap<string, string>) => void = () => undefined;

export function onRenamed(follow: (root: string, renames: ReadonlyMap<string, string>) => void): void {
  follower = follow;
}

/** Follows tracks deleted outside the engine's own state (the queue: lib/workspace.ts, until P4). */
let remover: (root: string, tracks: readonly string[]) => void = () => undefined;

export function onRemoved(follow: (root: string, tracks: readonly string[]) => void): void {
  remover = follow;
}

/** Runs what the engine says plays (lib/workspace.ts gives it the queue). */
let player: (play: Play) => void = () => undefined;

export function onPlay(run: (play: Play) => void): void {
  player = run;
}

/** Keeps the session where the host keeps it (lib/session.ts): each root with its handle and grouping. */
let keeper: (session: Session<FileSystemDirectoryHandle | string>) => void = () => undefined;

export function onKeep(keep: (session: Session<FileSystemDirectoryHandle | string>) => void): void {
  keeper = keep;
}

/** The session the engine says to keep, each root's handle and grouping beside it (those it holds). */
function keepSession(kept: Kept): void {
  const roots: SessionRoot<FileSystemDirectoryHandle | string>[] = [];
  for (const root of kept.roots) {
    const keep = held.get(root.id);
    if (!keep) continue;
    roots.push({ ...root, handle: keep.source.saved, groupingMode: keep.groupingMode });
  }
  keeper({ roots, activeRootId: kept.activeRootId });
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
          // The engine's own (what a module changed reached it first: `recordChanges`); the same
          // arrays when nothing changed, so a view comparing them is not woken.
          view: view.view,
          expandedAlbums: same(base.expandedAlbums, view.expandedAlbums) ? base.expandedAlbums : view.expandedAlbums,
          activeRowKey: view.activeRowKey,
          selectedTrackIds: same(base.selectedTrackIds, view.selected) ? base.selectedTrackIds : view.selected,
          selectedTrackId: view.selected.length === 1 ? view.selected[0] : null,
          selectionAnchorTrackId: view.anchor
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
    case "shelf": {
      if (patch.root !== shelf.root) shelf.root = patch.root;
      if (patch.rows) shelf.rows = new Opaque(patch.rows);
      if (patch.levels) shelf.levels = new Opaque(patch.levels);
      if (patch.scope) shelf.scope = new Opaque(patch.scope);
      if (patch.crumbs) shelf.crumbs = new Opaque(patch.crumbs);
      if (patch.albums) shelf.albums = new Opaque(patch.albums);
      if (patch.lists) shelf.lists = new Opaque(patch.lists);
      break;
    }
    case "search": {
      const { part: _, ...found } = patch;
      shelf.found = new Opaque(found);
      break;
    }
    case "writing":
      if (patch.total > 0) writingFile(patch.at, patch.total, patch.name);
      else doneWriting();
      break;
    case "dialog": {
      const view: DialogView = patch;
      if (ui.selectionOpen !== view.open) ui.selectionOpen = view.open;
      if (ui.selectionTab !== view.tab) ui.selectionTab = view.tab;
      if (!same(ui.selectionTargets, view.targets)) ui.selectionTargets = view.targets;
      if (!same(editor.confirmed, view.confirmed)) editor.confirmed = view.confirmed;
      if (editor.scope !== view.scope) editor.scope = view.scope;
      if (!same(editor.bpms, view.bpms)) editor.bpms = view.bpms;
      if (!same(editor.varied, view.varied)) editor.varied = view.varied;
      if (editor.way !== view.way) editor.way = view.way;
      break;
    }
    case "dialogForm": {
      const { part: _, ...form } = patch;
      editor.form = form;
      break;
    }
    case "rename": {
      if (!same(renaming.plans.data, patch.plans)) renaming.plans = new Opaque(patch.plans);
      if (!same(renaming.reads.data, patch.reads)) renaming.reads = new Opaque(patch.reads);
      if (!same(renaming.fields, patch.fields)) renaming.fields = patch.fields;
      renaming.runnable = patch.runnable;
      renaming.count = patch.count;
      renaming.readCount = patch.readCount;
      renaming.example = patch.example ? say(patch.example) : "";
      break;
    }
    case "renamed": {
      // Before the tracks patch with their new ids: renamed in place, so each keeps its place (that
      // patch then finds them so), and the player follows in the same batch, never seeing one missing.
      const renames = new Map(patch.moved.map((one) => [one.from, one.to]));
      const nameOf = (path: string): string => path.split("/").pop() ?? path;
      library.roots = $toRaw(library).roots.map((root) => {
        if (root.id !== patch.root) return root;
        const tracks = root.tracks.map((track) => {
          const to = renames.get(track.id);
          return to ? { ...track, id: to, relativePath: to, name: nameOf(to) } : track;
        });
        const records: Record<string, MetaRecord> = {};
        for (const [path, record] of Object.entries(root.metaSnapshot.tracks)) records[renames.get(path) ?? path] = record;
        return { ...root, tracks, metaSnapshot: { ...root.metaSnapshot, tracks: records } };
      });
      follower(patch.root, renames);
      break;
    }
    case "drop": {
      const { part: _, songs, refusal, readNote, error, ...rest } = patch;
      if (!same(drops.songs.data, songs)) drops.songs = new Opaque(songs);
      Object.assign(drops, { ...rest, refusal: refusal ? say(refusal) : "", readNote: readNote ? say(readNote) : "", error: error ? say(error) : "" });
      break;
    }
    case "lookup": {
      const { part: _, candidates, chosen, errors, ...rest } = patch;
      if (!same(lookup.candidates.data, candidates)) lookup.candidates = new Opaque(candidates);
      if (!same(lookup.chosen?.data ?? null, chosen)) lookup.chosen = chosen ? new Opaque(chosen) : null;
      Object.assign(lookup, { ...rest, error: errors.map(say).join(" ") });
      break;
    }
    case "copy": {
      copying.open = patch.open;
      copying.label = patch.label;
      copying.tabs = new Opaque(patch.tabs.map((tab) => ({ ...tab, why: tab.why ? say(tab.why) : "" })));
      break;
    }
    case "removed":
      // After the tracks patch without them.
      remover(patch.root, patch.tracks);
      break;
    case "playlistDialog": {
      const view: PlaylistDialogView = patch;
      const shown = view.open ? { mode: view.mode, rootId: view.root ?? "", path: view.path ?? "", name: view.name, label: view.label, sub: view.sub } : null;
      if (!same(ui.playlist, shown)) ui.playlist = shown;
      if (playlistForm.rootId !== (view.root ?? "")) playlistForm.rootId = view.root ?? "";
      if (!same(playlistForm.choices.data, view.choices)) playlistForm.choices = new Opaque(view.choices);
      playlistForm.problem = view.problem ? say(view.problem) : "";
      playlistForm.error = view.error ? say(view.error) : "";
      playlistForm.hint = view.hint ? say(view.hint) : "";
      playlistForm.title = view.title ? say(view.title) : "";
      playlistForm.busy = view.busy;
      playlistForm.ready = view.ready;
      break;
    }
    case "jobDone": {
      const done = jobs.get(patch.job);
      jobs.delete(patch.job);
      done?.({ ok: patch.ok, stale: patch.stale });
      break;
    }
    case "play":
      break;
  }
}

/** The jobs the page started (a save), waited for by their number. */
const jobs = new Map<number, (end: { ok: boolean; stale: boolean }) => void>();
let nextJob = 1;

/**
 * Writes tags into a root's files (library/save.rs): each track's file in turn, the library and
 * `.meta/` following. Resolves once the job ended (`ok`: every file written; `stale`: a song saved
 * by someone else meanwhile was read again), with what it changed in the store.
 */
export function saveTags(root: string, items: SaveItem[], scope: Scope): Promise<{ ok: boolean; stale: boolean }> {
  return job((id) => ({ type: "saveTags", job: id, root, items, scope }));
}

/** Saves the selection dialog's form to its tracks (library/dialog.rs), which closes it when every file was written. */
export function saveDialog(): Promise<{ ok: boolean; stale: boolean }> {
  return job((id) => ({ type: "saveDialog", job: id }));
}

/** Renames the selection dialog's tracks by the Rename tab's pattern (library/rename.rs); resolves once it ended. */
/** Deletes the dialog's tracks as their root does: the engine's job. */
export function deleteTracks(): Promise<{ ok: boolean; stale: boolean }> {
  return job((id) => ({ type: "deleteTracks", job: id }));
}

export function renameTracks(): Promise<{ ok: boolean; stale: boolean }> {
  return job((id) => ({ type: "renameTracks", job: id }));
}

/** Writes the tags the selection dialog's tracks' names give (a save); resolves once it ended. */
export function readNames(): Promise<{ ok: boolean; stale: boolean }> {
  return job((id) => ({ type: "readNames", job: id }));
}

/** Starts a job (its intent made with its number) and waits for its end. */
export function job(intent: (id: number) => LibraryIntent): Promise<{ ok: boolean; stale: boolean }> {
  const id = nextJob++;
  return new Promise((resolve) => {
    jobs.set(id, resolve);
    void dispatch(intent(id));
  });
}

/** Queues what the engine sent, runs the effects it asks of this page, and gives what plays. */
function handle(sent: Sent): Play[] {
  const plays: Play[] = [];
  let ended = false;
  for (const patch of sent.patches) {
    if (patch.part === "play") plays.push(patch);
    // Which file is being written: shown at once, not at a reading's pace.
    else if (patch.part === "writing") apply(patch);
    else queued.push(patch);
    ended ||= patch.part === "jobDone";
    // A desktop folder's covers are in its `.meta/covers/`, where the app keeps them: read from there when shown.
    if (patch.part === "tracks" && nativeRoots.has(patch.root)) coversOf(patch);
  }
  // A job's end is waited for: the store has what it changed at once.
  if (ended) flushNow();
  else if (queued.length > 0) schedule();
  for (const cover of sent.covers ?? []) {
    const data = fromBase64(cover.data);
    if (data) keepCover(cover.name, data);
  }
  for (const root of sent.shown ?? []) {
    void settled().then(() => {
      for (const resolve of shown.get(root) ?? []) resolve();
      shown.delete(root);
    });
  }
  for (const { root, error } of sent.written ?? []) {
    const waiting = flushes.get(root) ?? [];
    flushes.delete(root);
    for (const waiter of waiting) {
      if (error) waiter.reject(new Error(error));
      else waiter.resolve();
    }
  }
  for (const request of sent.requests) {
    void run(request.effect, (outcome) => void send({ done: { id: request.id, outcome } }));
  }
  return plays;
}

/** The covers a desktop folder's tracks patch names, found in its `.meta/covers/`. */
function coversOf(patch: Extract<LibraryPatch, { part: "tracks" }>): void {
  const vfs = held.get(patch.root)?.source.vfs;
  if (!vfs) return;
  // A picture the page has that the folder lacks (one the editor set): written there, as the page's
  // own writing of `.meta/` did.
  if (Object.keys(patch.records).length > 0) void writeCovers(vfs, { version: 1, tracks: patch.records });
  for (const track of patch.put) {
    const name = refName(track.metadata.coverDataUrl);
    if (name) coverAt(name, vfs);
  }
  for (const ref of Object.values(patch.meta?.artists ?? {})) {
    const name = refName(ref);
    if (name) coverAt(name, vfs);
  }
}

/** Whether a root's effects run in the desktop app's process (a desktop folder: P2, step 7). */
export const isNativeRoot = (id: string): boolean => nativeRoots.has(id);

/** Gives the engine one input, once it has started. */
function send(input: LibraryInput): Promise<Play[]> {
  if (ready) return Promise.resolve(ready(input));
  return started().then((go) => go(input));
}

/** Something done to the library: given to the engine once it has started. */
export function dispatch(intent: LibraryIntent): Promise<void> {
  return send({ intent }).then((plays) => plays.forEach((play) => (play.how === "list" ? undefined : player(play))));
}

/**
 * Something the person did on the shelf: given to the engine, and what it changed put into the
 * store at once (not at a reading's pace), so a click shows straight away.
 */
export function act(intent: LibraryIntent): void {
  const done = dispatch(intent);
  if (ready && !native) flushNow();
  else void done.then(flushNow);
}

/** The tracks a `play` intent finds, without playing them (a menu's). */
export async function ask(intent: Extract<LibraryIntent, { type: "play" }>): Promise<Play | null> {
  return (await send({ intent: { ...intent, how: "list" } }))[0] ?? null;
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
    sums: !!source.scanSums,
    ipod: !!source.ipod,
    allTracks: !!source.isTrack,
    family: source.kind === "library",
    shared: source.shelf !== undefined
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
  // A desktop folder's effects run in the app (P2, step 7); a root read again from another source
  // (an iPod's other library) is no longer one.
  nativeRoots.delete(id);
  if (native && source.kind === "desktop" && typeof source.saved === "string") {
    const { invoke } = await import("@tauri-apps/api/core");
    await started();
    if (await invoke("library_native", { id, path: source.saved }).then(() => true, () => false)) nativeRoots.add(id);
  }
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
  nativeRoots.delete(rootId);
  held.get(rootId)?.source.close();
  held.delete(rootId);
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
    if (
      old.view !== root.view ||
      old.activeRowKey !== root.activeRowKey ||
      old.selectionAnchorTrackId !== root.selectionAnchorTrackId ||
      !same(old.expandedAlbums, root.expandedAlbums) ||
      !same(old.selectedTrackIds, root.selectedTrackIds)
    ) {
      const place: Place = {
        view: root.view ?? "files",
        expandedAlbums: [...root.expandedAlbums],
        activeRowKey: root.activeRowKey,
        selected: [...root.selectedTrackIds],
        anchor: root.selectionAnchorTrackId
      };
      Object.assign(intent, { place });
      changed = true;
    }
    if (!changed) continue;
    void dispatch(intent);
    // The pictures the page has that a desktop folder lacks (one the editor set): written there,
    // as the page's own writing of `.meta/` did.
    const vfs = held.get(root.id)?.source.vfs;
    if (nativeRoots.has(root.id) && vfs && (intent.records || intent.artists !== undefined)) void writeCovers(vfs, root.metaSnapshot);
  }
}

/** The store as the engine left it, before a module changes it: nothing it sent is lost under the change. */
export const beforeChange = flushNow;

/** Tells the engine which root is in front (the interface chose it otherwise). */
export function activate(rootId: string | null): void {
  toldActive = rootId;
  void dispatch({ type: "activateRoot", root: rootId });
}

// A module that puts a root in front by writing the store (the session restored, a server's or an
// iPod's library opened, music added) tells the engine too: it lays out the root in front.
// A save under way (the editor's): the engine's verifier records nothing meanwhile.
let toldSaving = false;
library.$effect(() => {
  const saving = library.saving;
  if (saving !== toldSaving) {
    toldSaving = saving;
    void dispatch({ type: "saving", on: saving });
  }
});

// Read again as roots come: one put in front before the engine had it is told once it has.
library.$effect(() => {
  const id = library.activeRootId;
  void library.roots;
  if (id !== toldActive && (id === null || held.has(id))) activate(id);
});

function failed(error: unknown): LibraryOutcome {
  return { type: "failed", code: "source", message: error instanceof Error ? error.message : String(error) };
}

/** Runs one effect with its root's source, and gives its outcome (or outcomes: a bulk scan's batches). */
async function run(effect: LibraryEffect, give: (outcome: LibraryOutcome) => void): Promise<void> {
  if (effect.type === "keep") {
    keepSession(effect.session);
    return;
  }
  if (effect.type === "export") {
    // A file for the person to keep (an exported list).
    const url = URL.createObjectURL(new Blob([effect.text], { type: "audio/x-mpegurl;charset=utf-8" }));
    const link = document.createElement("a");
    link.href = url;
    link.download = effect.name;
    document.body.append(link);
    link.click();
    link.remove();
    window.setTimeout(() => URL.revokeObjectURL(url), 1000);
    return;
  }
  if (effect.type === "copyIn" || effect.type === "sendStaged") {
    give(await lander(effect).catch(failed));
    return;
  }
  if (effect.type === "fetch" || effect.type === "fetchCover") {
    give(await fetcher(effect).catch(failed));
    return;
  }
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
      case "wait":
        // The verifier's pauses, so it stays in the background.
        await new Promise((resolve) => setTimeout(resolve, effect.ms));
        give({ type: "finished" });
        return;
      case "sums": {
        // The checksums missing, in bulk (the desktop app: src-tauri/src/scan.rs).
        let ended = false;
        await source.scanSums?.(effect.paths, (batch) => {
          ended ||= batch.done;
          give({ type: "sums", done: batch.done, sums: batch.sums, unread: batch.unread });
        });
        if (!ended) give({ type: "sums", done: true, sums: [], unread: [] });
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
      case "saveTags": {
        let outcome: LibraryOutcome;
        try {
          const written = await source.save(effect.path, effect.previous, effect.metadata, effect.scope, effect.expected ?? undefined);
          const { size, lastModified, fullChecksum, audioChecksum } = written;
          outcome = { type: "saved", inspection: { size, lastModified: lastModified ?? null, fullChecksum, audioChecksum } };
        } catch (error) {
          outcome = error instanceof TagError ? { type: "failed", code: error.code, message: error.message } : failed(error);
        }
        give(outcome);
        return;
      }
      case "stat":
        give({ type: "stat", found: !!(await source.vfs.stat(effect.path)) });
        return;
      case "mkdir":
        // Where the source can make one; elsewhere the rename makes it, or says why not.
        await source.vfs.mkdir?.(effect.path);
        give({ type: "finished" });
        return;
      case "rename":
        await source.vfs.rename(effect.from, effect.to);
        give({ type: "finished" });
        return;
      case "trash":
        // A family library's source deletes to the server's trash.
        await source.vfs.delete(effect.path);
        give({ type: "finished" });
        return;
      case "readPlaylists": {
        const texts: { path: string; text: string }[] = [];
        for (const path of effect.paths) {
          try {
            texts.push({ path, text: decodePlaylist(await source.vfs.read(path), path) });
          } catch (error) {
            console.error(`jackbird: could not read the playlist ${path}`, error);
          }
        }
        give({ type: "texts", texts });
        return;
      }
      case "writePlaylist":
        await source.vfs.write(effect.path, new TextEncoder().encode(effect.text));
        give({ type: "finished" });
        return;
      case "deletePlaylist":
        await source.vfs.delete(effect.path);
        give({ type: "finished" });
        return;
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
