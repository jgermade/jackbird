// Songs dropped on the library (RECORD/2026-11-03.deck-design-system.WIP.md, 2026-11-19, plan H):
// over the library and Details a placeholder says where they would go (views/drop-zone.html); once
// dropped, a dialog shows each song's new path, by a pattern of one's own, and asks for the tags it
// lacks, which it can read from the dropped name (views/drop-dialog.html); then each lands as a
// copy, its tags tidied: one's own music on a server (uploaded), a folder (written into it), or an
// iPod (staged on the machine and sent as the send to iPod does; the desktop app).
//
// The engine keeps where a drop goes, the dialog and the landing (crates/ui-engine/src/library/
// drops.rs, P3's step 6): this reads what was dropped (a `DataTransfer` and the files' tags), keeps
// their bytes under a handle, keeps the patterns, finds which iPods can be written, and lands each
// song the engine asks for (its bytes with its tags, uploaded, written or staged). See
// RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md.

import { $reactive, $toRaw } from "jq79";
import { DEFAULT_COMPILATION_PATTERN, DEFAULT_DROP_PATTERN, DEFAULT_READ_PATTERN, currentDropPattern, tagsChanged, tidyTags } from "../helpers/drop";
import { isAudioFile } from "../helpers/formats";
import { isNoSpace, withoutPath } from "../helpers/land-failure";
import type { RootWorkspace, TrackMetadata } from "../types";
import { holdingPage, putAway } from "./background";
import { coverDataUrl } from "./covers";
import { t, tn } from "./i18n";
import { fileBytes } from "./file-bytes";
import { ipods, lookForIpods, reloadIpod } from "./ipod";
import { library } from "./library";
import { isDesktop } from "./platform";
import { STORAGE_KEYS, readStored } from "./storage";
import { showToast } from "./toast";
import { readBlobTags, readTags, writeTags } from "./tags";
import { post, uploadToLibrary } from "./sources/service";
import { act, dispatch, drops, job, onLand } from "./ui-engine/library";
import type { DroppedSongIn, TagField } from "./ui-engine/library-wire";

export { drops };

/** What is the page's own: the drag over the area, the patterns typed, and the bytes of the song uploading. */
export const dropping = $reactive({
  /** Files are being dragged over the area. */
  over: false,
  pattern: currentDropPattern(readStored(STORAGE_KEYS.dropPattern) || DEFAULT_DROP_PATTERN),
  readPattern: readStored(STORAGE_KEYS.dropReadPattern) || DEFAULT_READ_PATTERN,
  /** The pattern a compilation's path is made by (`_compilations/%album%/…`). */
  compilationPattern: readStored(STORAGE_KEYS.dropCompilationPattern) || DEFAULT_COMPILATION_PATTERN,
  /** The bytes of the song being uploaded that have gone so far (to a server; 0 elsewhere). */
  bytesSent: 0
});

// Read at once from what this browser kept, which the engine was handed too (lib/preferences.ts);
// it keeps them, with the preferences, when they change.
const tellPatterns = (): void =>
  act({ type: "dropPatterns", pattern: dropping.pattern, readPattern: dropping.readPattern, compilationPattern: dropping.compilationPattern });

/** The dropped songs' bytes, by handle, while their dialog is open. */
const files = new Map<string, File>();
let handles = 0;

/** Looks for the iPods plugged in, and tells the engine which open ones can be written. */
export async function tellIpods(): Promise<void> {
  if (!isDesktop) return;
  await lookForIpods();
  for (const root of $toRaw(library).roots) {
    const path = root.source.ipod?.path;
    if (!path) continue;
    const writable = ipods.found.some((one) => one.path === path && one.writable);
    void dispatch({ type: "ipodWritable", root: root.id, writable });
  }
}

/**
 * Whether a drop is taken now: with the dialog closed; on its report (a drop anew); on a drop's
 * songs still listed (the new ones join them). Not while songs are read or land, nor on "Copy to…"
 * asking (the engine's `drop_started`).
 */
export function takesDrop(): boolean {
  if (!drops.open || drops.report !== null) return true;
  return !drops.copied && !drops.reading && !drops.busy;
}

/** Files dragged in from outside (a row dragged within the app carries none). */
export const carriesFiles = (event: DragEvent): boolean => Array.from(event.dataTransfer?.types ?? []).includes("Files");

/** How deep the drag is in the area: each element it enters counts, each it leaves uncounts. */
let depth = 0;

/** Files entered the area (or an element in it): what a drop would do. */
export function dragEntered(event: DragEvent): void {
  if (!carriesFiles(event)) return;
  event.preventDefault();
  depth += 1;
  dragOver();
}

/** Files moving over the area: a drop is let happen (and says it copies). */
export function dragMoved(event: DragEvent): void {
  if (!carriesFiles(event)) return;
  event.preventDefault();
  if (event.dataTransfer) event.dataTransfer.dropEffect = drops.here && takesDrop() ? "copy" : "none";
  dragOver();
}

/** Files left an element of the area; out of it, the placeholder goes. */
export function dragExited(event: DragEvent): void {
  if (!carriesFiles(event)) return;
  depth = Math.max(0, depth - 1);
  if (depth === 0) dragLeft();
}

/** Files dropped on the area. */
export function dropped(event: DragEvent): void {
  if (!carriesFiles(event)) return;
  event.preventDefault();
  depth = 0;
  void drop(event);
}

/**
 * While the dialog is open the page under it is inert, and the panes hear no drag: the document
 * takes a drag of files then, the placeholder shown over the dialog (views/drop-zone.html), and the
 * drop as the panes take it. One refused is still kept from the browser, which would open the file.
 * Returns what stops it.
 */
export function catchDropsOverDialog(): () => void {
  let inside = 0;
  const ours = (event: DragEvent): boolean => drops.open && !event.defaultPrevented && carriesFiles(event);
  const entered = (event: DragEvent) => {
    if (!ours(event)) return;
    event.preventDefault();
    inside += 1;
    if (takesDrop()) dragOver();
  };
  const moved = (event: DragEvent) => {
    if (!ours(event)) return;
    event.preventDefault();
    const taken = takesDrop() && !!drops.here;
    if (event.dataTransfer) event.dataTransfer.dropEffect = taken ? "copy" : "none";
    if (takesDrop()) dragOver();
  };
  const exited = (event: DragEvent) => {
    if (!drops.open || !carriesFiles(event)) return;
    inside = Math.max(0, inside - 1);
    if (inside === 0) dragLeft();
  };
  const droppedHere = (event: DragEvent) => {
    if (!ours(event)) return;
    event.preventDefault();
    inside = 0;
    if (takesDrop()) void drop(event);
    else dragLeft();
  };
  document.addEventListener("dragenter", entered);
  document.addEventListener("dragover", moved);
  document.addEventListener("dragleave", exited);
  document.addEventListener("drop", droppedHere);
  return () => {
    document.removeEventListener("dragenter", entered);
    document.removeEventListener("dragover", moved);
    document.removeEventListener("dragleave", exited);
    document.removeEventListener("drop", droppedHere);
  };
}

function dragOver(): void {
  // Not while songs land with their dialog put away.
  if (dropping.over || !takesDrop()) return;
  void tellIpods();
  dropping.over = true;
}

export function dragLeft(): void {
  depth = 0;
  dropping.over = false;
}

/** Every file under an entry, with its path in what was dropped. */
async function filesOf(entry: FileSystemEntry): Promise<{ file: File; path: string }[]> {
  if (entry.isFile) {
    const file = await new Promise<File>((ok, fail) => (entry as FileSystemFileEntry).file(ok, fail));
    return [{ file, path: entry.fullPath.replace(/^\/+/, "") || file.name }];
  }
  if (!entry.isDirectory) return [];
  const reader = (entry as FileSystemDirectoryEntry).createReader();
  const all: FileSystemEntry[] = [];
  // readEntries answers in batches, until an empty one.
  for (;;) {
    const batch = await new Promise<FileSystemEntry[]>((ok, fail) => reader.readEntries(ok, fail));
    if (batch.length === 0) break;
    all.push(...batch);
  }
  return (await Promise.all(all.map(filesOf))).flat();
}

/** The files a drop brought, folders walked: read at once, while the drop's items can still be. */
function droppedFiles(transfer: DataTransfer): Promise<{ file: File; path: string }[]> {
  const entries = Array.from(transfer.items ?? [])
    .map((item) => (item.kind === "file" ? item.webkitGetAsEntry() : null))
    .filter((entry): entry is FileSystemEntry => entry !== null);
  if (entries.length > 0) return Promise.all(entries.map(filesOf)).then((lists) => lists.flat());
  return Promise.resolve(Array.from(transfer.files).map((file) => ({ file, path: file.name })));
}

/** Files dropped: the dialog opens (where they can go), and their songs' tags are read for it. */
export async function drop(event: DragEvent): Promise<void> {
  dropping.over = false;
  const transfer = event.dataTransfer;
  if (!transfer || !drops.here || !takesDrop()) return;
  // On the dialog still listing a drop's songs, these join them: their files are kept.
  const adding = drops.open && drops.report === null;
  const all = droppedFiles(transfer);
  // The dialog opens at once (act puts what the engine sent into the store now).
  act({ type: "dropStarted" });
  if (!adding) files.clear();
  const songs: DroppedSongIn[] = [];
  let leftOut = 0;
  let error: string | null = null;
  try {
    const found = await all;
    for (const { file, path } of found) {
      const tags = isAudioFile(file.name) ? await readBlobTags(file).catch(() => null) : null;
      if (!tags) {
        leftOut += 1;
        continue;
      }
      const handle = `drop-${(handles += 1)}`;
      files.set(handle, file);
      songs.push({ handle, name: file.name, size: file.size, from: path, read: tags });
    }
  } catch (caught) {
    error = caught instanceof Error ? caught.message : String(caught);
  }
  act({ type: "dropRead", songs, leftOut, error });
}

/** The pattern the paths are made by, kept for the next time. */
export function setDropPattern(pattern: string): void {
  dropping.pattern = pattern;
  tellPatterns();
}

/** The pattern the compilations' paths are made by, kept for the next time. */
export function setCompilationPattern(pattern: string): void {
  dropping.compilationPattern = pattern;
  tellPatterns();
}

export function setReadPattern(pattern: string): void {
  dropping.readPattern = pattern;
  tellPatterns();
}

/** A tag typed for a song (by its place in the dialog). */
export function setTag(index: number, tag: TagField, value: string): void {
  act({ type: "dropTag", index, tag, value });
}

/** What each song's dropped path gives of the tags it lacks, by the read pattern (the engine says how many it filled). */
export function readFromNames(): void {
  act({ type: "readDropNames" });
}

/** How much of the songs' bytes is in, in percent, the one being uploaded's as it goes: a large file counts for more than a small one. */
export const dropShare = (): number =>
  drops.bytesTotal > 0 ? Math.min(100, Math.round(((drops.bytesDone + dropping.bytesSent) / drops.bytesTotal) * 100)) : 0;

/** Closes the dialog; while songs land, only puts it away (lib/background.ts). */
export function closeDrop(): void {
  if (drops.busy) {
    putAway.drop = true;
    return;
  }
  act({ type: "closeDrop" });
  files.clear();
}

/** Every song lands where the drop was: the engine's job. */
export async function confirmDrop(): Promise<void> {
  if (drops.busy) return;
  full.clear();
  try {
    await holdingPage(() => job((id) => ({ type: "confirmDrop", job: id })));
    // Put away, and all of them in: said in a word. Its report, when any was not.
    const report = drops.report;
    if (putAway.drop && report && report.failed.length === 0 && !drops.error) {
      showToast([tn("drop.added", report.added), report.existing ? tn("drop.existing", report.existing) : ""].join(" ").trim());
      closeDrop();
    }
  } finally {
    putAway.drop = false;
  }
}

/**
 * A song's bytes as it lands: its tags, and the cover its listing shows, written over what the file
 * itself holds; the same bytes, untouched, when they are the file's already. What the file holds is
 * read from it, not taken from its listing: an iPod's songs have their tags in its database, and
 * those Music re-encoded for it (the nano's AAC songs) have none in their files
 * (RECORD/2026-11-28.aac-m4a.WIP.md, A1 and A4). A listing with no cover leaves the file's as it is.
 */
async function copyOf(bytes: Uint8Array, given: TrackMetadata): Promise<Uint8Array> {
  const inFile = await readTags(bytes);
  const tags = tidyTags(given);
  // Both as pictures (data URLs): a cover is held by reference, and the same picture has one name.
  const coverNow = await coverDataUrl(inFile.coverDataUrl ?? null);
  const cover = (await coverDataUrl(tags.coverDataUrl ?? null)) ?? coverNow;
  if (!tagsChanged(inFile, tags) && cover === coverNow) return bytes;
  return writeTags(bytes, { ...inFile, coverDataUrl: coverNow }, { ...tags, coverDataUrl: cover });
}

const rootOf = (id: string): RootWorkspace | undefined => $toRaw(library).roots.find((root) => root.id === id);
const message = (error: unknown): string => (error instanceof Error ? error.message : String(error));

/**
 * The tabs whose disk was found full while songs landed, and what was said: the songs after are
 * not tried (each would fail alike), and fail for the same reason. Cleared as songs are added.
 */
const full = new Map<string, string>();

/** An iPod's staging folder on this machine, while songs are staged for it. */
const staging = new Map<string, { root: string; vfs: { write(path: string, bytes: Uint8Array): Promise<void> }; staged: { root: string; path: string }[] }>();

// The engine asks each song to land, then an iPod to be sent what was staged.
onLand(async (effect) => {
  const target = rootOf(effect.root);
  if (!target) return { type: "failed", code: "gone", message: "" };
  if (effect.type === "sendStaged") {
    const staged = staging.get(effect.root);
    staging.delete(effect.root);
    if (!staged) return { type: "sent", count: 0 };
    const { releaseStaging } = await import("./sources/desktop");
    try {
      const ipod = target.source.ipod?.path;
      if (!effect.any || !ipod || staged.staged.length === 0) return { type: "sent", count: 0 };
      const { sendFiles } = await import("./sources/ipod");
      const sent = await sendFiles(ipod, staged.staged, () => undefined);
      await reloadIpod(ipod);
      return { type: "sent", count: sent.length };
    } finally {
      await releaseStaging(staged.root).catch(() => undefined);
    }
  }
  const song = effect.song;
  const fullAlready = full.get(effect.root);
  if (fullAlready) return { type: "copied", result: "failed", why: fullAlready };
  try {
    // A folder the same server has open, into one's music there (the owner, 2026-12-20: "si tengo
    // abierta una carpeta del mismo servidor, la copia a mi carpeta no debería pasar por la
    // aplicación"): the server copies it, its tags written there; the bytes never come here.
    if (song.type !== "dropped" && target.source.kind === "library" && target.source.server) {
      const from = rootOf(song.root);
      const server = target.source.server;
      const serverRoot = from?.source.serverRoot;
      if (from?.source.kind === "service" && serverRoot !== undefined && from.source.server?.address === server.address) {
        const answer = await server.json<{ result: string; why?: string }>(
          "library/copy-in",
          post({ root: serverRoot, path: song.path, to: effect.path, tags: effect.tags })
        );
        if (answer.result === "added" || answer.result === "suggested") return { type: "copied", result: "added", why: "" };
        if (answer.result === "existing") return { type: "copied", result: "existing", why: "" };
        return { type: "copied", result: "failed", why: answer.why ?? "" };
      }
    }
    let bytes: Uint8Array;
    let size: number;
    if (song.type === "dropped") {
      const file = files.get(song.handle);
      if (!file) return { type: "copied", result: "failed", why: "" };
      bytes = new Uint8Array(await file.arrayBuffer());
      size = file.size;
    } else {
      const from = rootOf(song.root);
      if (!from) return { type: "copied", result: "failed", why: "" };
      bytes = new Uint8Array(await fileBytes(from.source, song.path));
      size = bytes.byteLength;
    }
    const copy = await copyOf(bytes, effect.tags);
    if (target.source.kind === "library") {
      // To the target's own server: with "Copy to…" the tab in front (whose server the app speaks
      // to now) may be another, an iPod or a folder of this machine.
      const sent = (count: number) => (dropping.bytesSent = Math.min(count, size));
      try {
        const answer = await uploadToLibrary(effect.path, new Blob([copy.slice()]), undefined, sent, target.source.server);
        if (answer.result === "added" || answer.result === "suggested") return { type: "copied", result: "added", why: "" };
        if (answer.result === "existing") return { type: "copied", result: "existing", why: "" };
        return { type: "copied", result: "failed", why: answer.why ?? "" };
      } finally {
        dropping.bytesSent = 0;
      }
    }
    if (target.source.ipod) {
      let stage = staging.get(effect.root);
      if (!stage) {
        const { stageDrop } = await import("./sources/desktop");
        const made = await stageDrop();
        stage = { root: made.root, vfs: made.vfs, staged: [] };
        staging.set(effect.root, stage);
      }
      await stage.vfs.write(effect.path, copy);
      stage.staged.push({ root: stage.root, path: effect.path });
      return { type: "copied", result: "added", why: "" };
    }
    await target.source.vfs.write(effect.path, copy);
    return { type: "copied", result: "added", why: "" };
  } catch (error) {
    const said = message(error);
    if (isNoSpace(said)) {
      // An iPod's songs are staged on this computer first: its disk, not the iPod's, was full.
      const why = t(target.source.ipod ? "drop.noSpaceStaging" : "drop.noSpace");
      full.set(effect.root, why);
      return { type: "copied", result: "failed", why };
    }
    return { type: "copied", result: "failed", why: withoutPath(said, effect.path) };
  }
});
