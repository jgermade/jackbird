// The iPod in the app (the panel, RECORD/2026-11-14.ipod-sync.WIP.md): the iPods plugged in, one
// opened as a root (lib/sources/ipod.ts), and songs sent to it from the app's folders or taken off
// it, each asked first in views/ipod-dialog.html. The desktop app reaches the iPod's disk and USB
// through its commands (src-tauri/src/ipod.rs). A browser that can write a folder does both on an iPod
// opened in it (RECORD/2026-12-23.ipod-web-writing.WIP.md, B3 to B5).

import { showToast } from "./toast";
import { $reactive, $toRaw } from "jq79";
import { parseSaved } from "../helpers/instance";
import { DEFAULT_ROCKBOX_LAYOUT, isRockboxSendable, isSendable, likelyDuplicates, rockboxPlace, rockboxShown, sendableTo, type RockboxLayout, type SendCandidate, type SendLibrary } from "../helpers/ipod";
import { ipodShare, type IpodProgress, type IpodStep } from "../helpers/ipod-progress";
import { isCompilation } from "../helpers/metadata";
import type { RootWorkspace } from "../types";
import { holdingPage, putAway } from "./background";
import { t, tn } from "./i18n";
import { library } from "./library";
import { isDesktop, isPhone } from "./platform";
import { closeRoot, hydrateRoot } from "./roots";
import { act } from "./ui-engine/library";
import { libraryShownFor, loadIpodInfo, preferredLibrary } from "./ipod-info";
import type { IpodInfo } from "./sources/ipod";
import type { LibrarySqlite } from "./ipod-db/library";
import type { IpodSend } from "./ipod-db/send";
import type { SongFile, WebWriting, WritableDrive } from "./sources/ipod-web-send";
import { readStored, STORAGE_KEYS, writeStored } from "./storage";

/** What the iPod dialog asks. */
export type IpodDialog =
  | {
      mode: "send";
      /** The iPod they go to, and what it is called. */
      target: string;
      name: string;
      /** The library of the iPod they go to: the one its root shows (Rockbox's: C2). */
      library: SendLibrary;
      /** The files that go to the iPod's library, of the app's open folders. */
      files: SendCandidate[];
      /** The positions of those that look like songs the iPod has (left out unless the person keeps them). */
      duplicates: number[];
      keepDuplicates: boolean;
      /** Songs of the selection that cannot go to that library. */
      skipped: number;
    }
  | { mode: "remove"; rootId: string; paths: string[]; label: string };

/** The Rockbox layout kept from last time: each field stored, else its default (a blank one stays blank). */
function storedLayout(): RockboxLayout {
  try {
    const stored = JSON.parse(readStored(STORAGE_KEYS.rockboxLayout) ?? "{}") as Partial<Record<keyof RockboxLayout, unknown>>;
    const field = (key: keyof RockboxLayout): string => (typeof stored[key] === "string" ? stored[key] : DEFAULT_ROCKBOX_LAYOUT[key]);
    return { root: field("root"), pattern: field("pattern"), compilationRoot: field("compilationRoot"), compilationPattern: field("compilationPattern") };
  } catch {
    return { ...DEFAULT_ROCKBOX_LAYOUT };
  }
}

export const ipods = $reactive({
  /** The iPods plugged in, as last looked for. */
  found: [] as IpodInfo[],
  /** Whether each iPod opened in a browser can be sent songs, by its root's id, once asked. */
  web: {} as Record<string, WebWriting>,
  /** Where songs sent to Rockbox's library go (the person's, kept for the next time). */
  rockbox: storedLayout(),
  dialog: null as IpodDialog | null,
  busy: false,
  /** Where the write under way is, and how much of it is done in percent; null when none is, or nothing is known of it yet. */
  progress: null as (IpodProgress & { percent: number }) | null,
  error: "",
  /** What the last send or removal did, said once. */
  done: ""
});

/** Whether this app can reach an iPod: the desktop app on a computer. */
export const ipodsHere = (): boolean => isDesktop && !isPhone;

/** Looks for the iPods plugged in. */
export async function lookForIpods(): Promise<void> {
  if (!ipodsHere()) return;
  const { listIpods } = await import("./sources/ipod");
  ipods.found = await listIpods().catch(() => []);
}

/** How often the plugged-in iPods are looked at, while the panel that lists them shows. */
const WATCH_EVERY_MS = 3000;

/** The watches held (the dialog's panel and the welcome's can both hold one), and the running one. */
let watchers = 0;
let watching: { timer: ReturnType<typeof setInterval>; seen: string } | null = null;

/** Looks at what is plugged in; reads the iPods again, and closes an unplugged one's root, when that changed. */
async function lookAtMounts(): Promise<void> {
  const { ipodMounts } = await import("./sources/ipod");
  const now = (await ipodMounts().catch(() => [])).sort().join("\n");
  if (!watching || now === watching.seen) return;
  watching.seen = now;
  await lookForIpods();
  closeUnpluggedIpods();
}

/**
 * Watches what is plugged in while the sources panel (views/sources-panel.html) shows: an iPod
 * plugged in is listed within seconds, and an unplugged one's root closes. Gives the function that
 * lets the watch go; the last one let go stops it. The first looks at once.
 */
export function watchIpods(): () => void {
  if (!ipodsHere()) return () => undefined;
  watchers += 1;
  if (!watching) {
    watching = { timer: setInterval(() => void lookAtMounts(), WATCH_EVERY_MS), seen: "\0" };
    void lookAtMounts();
  }
  let held = true;
  return () => {
    if (!held) return;
    held = false;
    watchers -= 1;
    if (watchers === 0 && watching) {
      clearInterval(watching.timer);
      watching = null;
    }
  };
}

/** A view's hold on the watch: `follow(true)` while it shows, `follow(false)` once it does not. */
export function ipodWatcher(): { follow(on: boolean): void } {
  let release: (() => void) | null = null;
  return {
    follow(on) {
      if (on && !release) release = watchIpods();
      else if (!on && release) {
        release();
        release = null;
      }
    }
  };
}

/** The open iPods' roots, as the desktop app opened them (not an iPod opened in a browser, which is only read). */
export function ipodRoots(): RootWorkspace[] {
  return $toRaw(library).roots.filter((root) => !!root.source.ipod && !root.source.ipod.web);
}

/** The iPods opened in a browser. */
const webIpodRoots = (): RootWorkspace[] => $toRaw(library).roots.filter((root) => !!root.source.ipod?.web);

/** Asks whether each iPod opened in a browser can be sent songs, those not asked yet. */
export async function checkWebIpods(): Promise<void> {
  for (const root of webIpodRoots()) {
    const handle = root.source.ipod?.handle;
    if (!handle || root.id in $toRaw(ipods).web) continue;
    const { handleWritableDrive, webWriting } = await import("./sources/ipod-web-send");
    const { load } = await import("./ipod-db/send");
    try {
      const writing = await webWriting(handleWritableDrive(handle), load);
      ipods.web = { ...$toRaw(ipods).web, [root.id]: writing };
    } catch (error) {
      // Asked again the next time one is opened.
      console.error("jackbird: could not tell whether the iPod can be written", error);
    }
  }
}

/** Whether an iPod opened in a browser can be sent songs, in words, for its sheet. */
export function webWritingSaid(root: RootWorkspace | null): string {
  if (!root?.source.ipod?.handle) return t("ipod.sheet.webReadOnly");
  const writing = ipods.web[root.id];
  if (!writing) return "";
  return t(({ yes: "ipod.sheet.writable", sysinfo: "ipod.sheet.webSysinfo", no: "ipod.sheet.webNot" } as const)[writing]);
}

/**
 * The browser's iPods a send can go to, as the dialog lists the desktop's: each told by its root's
 * id (two drives may share a name). Apple's library only: not while its root shows Rockbox's.
 */
const webTargets = (): IpodInfo[] =>
  webIpodRoots()
    .filter((root) => $toRaw(ipods).web[root.id] === "yes" && root.source.ipod?.handle && root.source.ipod.library === "apple")
    .map((root) => ({ path: root.id, name: root.label, writable: true, reason: null, needsSysinfo: false, rockbox: false }));

/** The browser's iPod a send goes to, when it is one. */
const webTarget = (target: string): RootWorkspace | undefined => webIpodRoots().find((root) => root.id === target);

/** Opens an iPod as a root, or shows it if it is open; reads its SysInfoExtended over USB first when it lacks it. */
export async function openIpodRoot(info: IpodInfo): Promise<void> {
  const open = ipodRoots().find((root) => root.source.ipod?.path === info.path);
  if (open) {
    library.activeRootId = open.id;
    return;
  }
  const { openIpod, saveSysinfo } = await import("./sources/ipod");
  library.errorMessage = null;
  try {
    if (info.needsSysinfo) {
      await saveSysinfo(info.path);
      await lookForIpods();
    }
    const fresh = ipods.found.find((one) => one.path === info.path) ?? info;
    // On the library last shown for it: Apple's, or Rockbox's when it has Rockbox (W7).
    await hydrateRoot(await preferredLibrary(await openIpod(fresh)), { rootLabel: fresh.name, groupingMode: "wizard" });
    library.infoMessage = t("ipod.opened");
  } catch (error) {
    library.errorMessage = error instanceof Error ? error.message : String(error);
  }
}

/** Reads an open iPod's songs again, after its databases changed. */
export async function reloadIpod(path: string): Promise<void> {
  const open = ipodRoots().find((root) => root.source.ipod?.path === path);
  const info = ipods.found.find((one) => one.path === path);
  if (!open || !info) return;
  // Showing its Rockbox library: songs sent went into Apple's database, not into Rockbox's files.
  // Its Apple library forgets what it read, so switching back reads the database again.
  if (open.source.ipod && open.source.ipod.library !== "apple") {
    const apple = await open.source.ipod.counterpart();
    apple.ipod?.forget?.();
    void loadIpodInfo(open.id, true);
    return;
  }
  const { openIpod } = await import("./sources/ipod");
  await hydrateRoot(await openIpod(info), { rootId: open.id, rootLabel: open.label, setActive: false });
  // Its space changed: its foot and sheet asked again.
  void loadIpodInfo(open.id, true);
}

/**
 * The folder of this machine a root's files are in, by its path: a folder the app opened, or one
 * the installed service serves (the app as its interface: a root of the home server, kept by its
 * path alone). Null for any other root.
 */
function localFolder(root: RootWorkspace): string | null {
  if (root.source.ipod || typeof root.source.saved !== "string") return null;
  if (root.source.kind === "desktop") return root.source.saved;
  const saved = parseSaved(root.source.saved);
  return root.source.kind === "service" && saved.server === null ? saved.path : null;
}

/**
 * The library songs go to on an iPod: Rockbox's when its root last showed it and Rockbox is on
 * its drive; else Apple's when jackbird can write that; else none.
 */
export function sendLibraryOf(info: IpodInfo): SendLibrary | null {
  if (info.rockbox && libraryShownFor(info.path) === "rockbox") return "rockbox";
  return info.writable ? "apple" : null;
}

/**
 * The iPods a root's songs can be sent to ("Copy to…"): those that take songs, for a folder of this
 * machine; in a browser, wherever the songs are, since the page reads them.
 */
export function sendTargets(root: RootWorkspace | null): IpodInfo[] {
  if (!root) return [];
  if (!ipodsHere()) return root.source.ipod ? [] : webTargets();
  return localFolder(root) === null ? [] : ipods.found.filter((one) => sendLibraryOf(one) !== null);
}

/** Why an iPod opened in a browser cannot take songs of `from`, for "Copy to…". */
export function webIpodRefusal(root: RootWorkspace, from: RootWorkspace | null): string {
  if (from?.source.ipod) return t("copy.ipodFromIpod");
  if (root.source.ipod?.library !== "apple") return t("copy.ipodRockbox");
  return webWritingSaid(root) || t("copy.ipodChecking");
}

/** Asks before sending songs of a root to the iPod at `to`. One write at a time: the one going is shown instead. */
export async function askSend(rootId: string, trackIds: string[], to: string): Promise<void> {
  if (ipods.busy) {
    putAway.ipod = false;
    return;
  }
  await lookForIpods();
  const root = $toRaw(library).roots.find((one) => one.id === rootId);
  const target = sendTargets(root ?? null).find((one) => one.path === to);
  if (!root || !target) return;
  const folder = ipodsHere() ? localFolder(root)! : root.id;
  const candidates: SendCandidate[] = trackIds
    .map((id) => root.tracks.find((track) => track.id === id))
    .filter((track) => !!track)
    .map((track) => ({
      root: folder,
      path: track.relativePath,
      title: track.metadata.title || track.name,
      artist: track.metadata.artist,
      name: track.name,
      metadata: track.metadata,
      apple: isSendable(track.relativePath, track.audio),
      rockbox: isRockboxSendable(track.relativePath)
    }));
  ipods.error = "";
  ipods.dialog = { mode: "send", name: target.name, keepDuplicates: false, ...sendingTo(target, candidates) };
}

/** What a send to `target` takes of `candidates`: its library, the files, the ones it seems to have already, and how many stay out. */
function sendingTo(target: IpodInfo, candidates: SendCandidate[]) {
  const library = sendLibraryOf(target) ?? "apple";
  const { files, skipped } = sendableTo(candidates, library);
  return { target: target.path, library, files, skipped, duplicates: duplicatesOn(target.path, files) };
}

/** The positions of the songs that look like ones on the iPod at `path`, by what its open root lists. */
function duplicatesOn(path: string, songs: { title: string; artist: string }[]): number[] {
  const open = webTarget(path) ?? ipodRoots().find((root) => root.source.ipod?.path === path);
  const existing = (open?.tracks ?? []).map((track) => ({ title: track.metadata.title, artist: track.metadata.artist }));
  return likelyDuplicates(songs, existing);
}

/** The files a send will take, the duplicates left out unless kept. */
export function filesToSend(dialog: Extract<IpodDialog, { mode: "send" }>): SendCandidate[] {
  const leftOut = new Set(dialog.keepDuplicates ? [] : dialog.duplicates);
  return dialog.files.filter((_, index) => !leftOut.has(index));
}

/** Changes one of the Rockbox layout's fields, kept for the next time. */
export function setRockboxLayout(key: keyof RockboxLayout, value: string): void {
  ipods.rockbox = { ...ipods.rockbox, [key]: value };
  writeStored(STORAGE_KEYS.rockboxLayout, JSON.stringify(ipods.rockbox));
}

/** Where a song goes in Rockbox's library, by the layout. */
export const rockboxPlaceOf = (song: SendCandidate) => rockboxPlace(song.name, song.metadata, ipods.rockbox);

/** Where a song goes in Rockbox's library, from the drive's root, as the dialog lists it. */
export const rockboxShownOf = (song: SendCandidate): string => rockboxShown(rockboxPlaceOf(song));

/** Whether a send's songs include a compilation: the dialog then shows the compilations' root and pattern too. */
export const sendsCompilations = (files: readonly SendCandidate[]): boolean => files.some((song) => isCompilation({ compilation: String(song.metadata.compilation ?? "") }));

/** Whether a root folder of the layout that these songs go by is refused (none of Rockbox's): nothing is sent until it is mended. */
export const rockboxRootRefused = (files: readonly SendCandidate[]): boolean => files.some((song) => rockboxPlaceOf(song).folder === "");

/** A song of an open root as a file to send: the file itself where the browser has it, else fetched. */
async function songFile(rootId: string, path: string): Promise<SongFile> {
  const root = $toRaw(library).roots.find((one) => one.id === rootId);
  if (!root) throw new Error(t("ipod.songGone", { name: path }));
  const source = root.source;
  const lastModified = root.tracks.find((track) => track.relativePath === path)?.lastModified ?? Date.now();
  // A folder's: the file on disk, read only as it is sent.
  const { FSAAdapter } = await import("@cloudauthn/vfs-sync");
  if (source.vfs instanceof FSAAdapter) {
    const { fileOf } = await import("./sources/browser");
    const file = await fileOf(source.vfs.root, path).catch(() => null);
    if (file) return { file, name: path, lastModified: file.lastModified };
  }
  // A song of the family library as its download gives it: with the tags the person sees.
  const media =
    source.kind === "library"
      ? { url: await (await import("./sources/service")).libraryDownloadUrl(path, source.shelf, source.server), release: () => undefined }
      : await source.openMedia(path);
  try {
    const response = await fetch(media.url);
    if (!response.ok) throw new Error(`${path}: HTTP ${response.status}`);
    return { file: await response.blob(), name: path, lastModified };
  } finally {
    media.release();
  }
}

/** The steps of a send: a browser's, the desktop app's to Apple's library, and to Rockbox's. */
const SEND_STEPS = { web: ["read", "prepare", "copy", "finish"], apple: ["prepare", "copy", "finish"], rockbox: ["copy"] } satisfies Record<string, IpodStep[]>;

/**
 * Tells the dialog where a write with `steps` is. Changed only when what it shows does; then waits
 * a moment, for the page to draw it before what comes next holds it.
 */
const progressOf = (steps: readonly IpodStep[]) => (now: IpodProgress): Promise<void> | void => {
  // One told after the write ended (the desktop's come apart from its answer).
  if (!ipods.busy) return;
  const percent = ipodShare(steps, now);
  const last = $toRaw(ipods).progress;
  if (last && last.percent === percent && last.step === now.step && last.at === now.at) return;
  ipods.progress = { ...now, percent };
  return new Promise((resolve) => setTimeout(resolve));
};

/** What writing to an iPod opened in a browser goes through: its drive, the send module, and SQLite for a nano. */
type WebWriter = [drive: WritableDrive, send: IpodSend, loadSqlite: () => Promise<LibrarySqlite>];

/** Writes to an iPod opened in a browser: the permission asked for, and the page held until `run` is done. */
async function writeInBrowser<T>(root: RootWorkspace, run: (writer: WebWriter) => Promise<T>): Promise<T> {
  const handle = root.source.ipod?.handle;
  if (!handle) throw new Error(t("ipod.sheet.webReadOnly"));
  // First of all: the browser asks for it only straight from the click.
  const { FSAAdapter } = await import("@cloudauthn/vfs-sync");
  if (!(await FSAAdapter.fromHandle(handle).ensurePermission())) throw new Error(t("ipod.webRefused"));
  const [{ handleWritableDrive }, { load }, { loadLibrarySqlite }] = await Promise.all([import("./sources/ipod-web-send"), import("./ipod-db/send"), import("./ipod-db/library")]);
  return holdingPage(async () => run([handleWritableDrive(handle), await load(), loadLibrarySqlite]));
}

/** Sends songs to an iPod opened in a browser (B3). Gives how many went, and how many with their cover. */
const sendInBrowser = (root: RootWorkspace, files: SendCandidate[]): Promise<{ count: number; covers: number }> =>
  writeInBrowser(root, async ([drive, send, loadSqlite]) => {
    const { sendToWebIpod } = await import("./sources/ipod-web-send");
    const songs: SongFile[] = [];
    const tell = progressOf(SEND_STEPS.web);
    for (const [index, song] of files.entries()) {
      await tell({ step: "read", at: index + 1, total: files.length, name: song.title, done: index / files.length });
      songs.push(await songFile(song.root, song.path));
    }
    // Said by their titles, as the dialog lists them.
    const { sent } = await sendToWebIpod(drive, send, songs, loadSqlite, { tell: (now) => tell({ ...now, name: files[now.at - 1]?.title ?? now.name }) });
    return { count: sent.length, covers: sent.filter((one) => one.cover).length };
  });

/** Takes songs off an iPod opened in a browser (B5). Gives how many. */
const removeInBrowser = (root: RootWorkspace, paths: string[]): Promise<number> =>
  writeInBrowser(root, async ([drive, send, loadSqlite]) => {
    const { removeFromWebIpod } = await import("./sources/ipod-web-send");
    const pids: string[] = [];
    for (const path of paths) {
      const pid = await root.source.ipod?.pidOf(path);
      if (!pid) throw new Error(t("ipod.songGone", { name: path }));
      pids.push(pid);
    }
    return (await removeFromWebIpod(drive, send, pids, loadSqlite)).removed.length;
  });

/** Reads an iPod opened in a browser again, after a send or a removal. */
async function reloadWebIpod(root: RootWorkspace): Promise<void> {
  const handle = root.source.ipod?.handle;
  // Its tab may have been closed while it was written.
  if (!handle || !webTarget(root.id)) return;
  try {
    const { reopenWebIpod } = await import("./sources/ipod-web");
    await hydrateRoot(await reopenWebIpod(handle), { rootId: root.id, rootLabel: root.label, setActive: false });
    void loadIpodInfo(root.id, true);
  } catch (error) {
    // The iPod was written: a failure to read it again is not the send's, or the removal's.
    library.errorMessage = error instanceof Error ? error.message : String(error);
  }
}

/** The desktop app's progress, told by each song's position among `files`. */
const desktopProgress = (steps: readonly IpodStep[], files: readonly SendCandidate[]) => (now: { step: IpodStep; at: number }): void =>
  void progressOf(steps)({ step: now.step, at: now.at, total: files.length, name: files[now.at - 1]?.title ?? "", done: now.at > 0 ? (now.at - 1) / files.length : 0 });

/** Sends what the dialog lists. */
export async function confirmSend(): Promise<void> {
  const dialog = ipods.dialog;
  if (dialog?.mode !== "send" || ipods.busy) return;
  const files = filesToSend(dialog);
  if (files.length === 0) {
    ipods.dialog = null;
    return;
  }
  if (dialog.library === "rockbox" && rockboxRootRefused(files)) return;
  ipods.busy = true;
  ipods.error = "";
  ipods.progress = null;
  const web = webTarget(dialog.target);
  try {
    if (web) {
      const { count, covers } = await sendInBrowser(web, files);
      ipods.done = `${tn("ipod.sent", count, { covers })} ${t("ipod.sheet.ejectWeb")}`;
      library.infoMessage = ipods.done;
      ipods.dialog = null;
      await reloadWebIpod(web);
      return;
    }
    const { sendFiles, sendToRockbox } = await import("./sources/ipod");
    if (dialog.library === "rockbox") {
      const sent = await sendToRockbox(
        dialog.target,
        files.map((song) => {
          const place = rockboxPlaceOf(song);
          return { root: song.root, path: song.path, folder: place.folder, to: place.path };
        }),
        desktopProgress(SEND_STEPS.rockbox, files)
      );
      ipods.done = tn("ipod.sentRockbox", sent.length);
    } else {
      const sent = await sendFiles(dialog.target, files.map(({ root, path }) => ({ root, path })), desktopProgress(SEND_STEPS.apple, files));
      const covers = sent.filter((one) => one.cover).length;
      ipods.done = tn("ipod.sent", sent.length, { covers });
    }
    library.infoMessage = ipods.done;
    ipods.dialog = null;
    await reloadIpod(dialog.target);
  } catch (error) {
    ipods.error = error instanceof Error ? error.message : String(error);
  } finally {
    ipods.busy = false;
    ipods.progress = null;
    // Put away, one that failed comes back to say why.
    putAway.ipod = false;
  }
}

/** Whether songs can be taken off an iPod opened in a browser (the desktop app's say so themselves: `ipodApple`). */
export const canRemoveInBrowser = (root: RootWorkspace | null): boolean => !!root && webTargets().some((one) => one.path === root.id);

/** Asks before taking songs of an iPod's root off it. */
export function askRemove(rootId: string, trackIds: string[]): void {
  const root = $toRaw(library).roots.find((one) => one.id === rootId);
  if (!root?.source.ipod || trackIds.length === 0) return;
  if (ipods.busy) {
    putAway.ipod = false;
    return;
  }
  const first = root.tracks.find((track) => track.id === trackIds[0]);
  ipods.error = "";
  ipods.dialog = {
    mode: "remove",
    rootId,
    paths: trackIds,
    label: trackIds.length === 1 && first ? first.metadata.title || first.name : tn("tracks.count", trackIds.length)
  };
}

/** Takes what the dialog lists off the iPod. */
export async function confirmRemove(): Promise<void> {
  const dialog = ipods.dialog;
  if (dialog?.mode !== "remove" || ipods.busy) return;
  const root = $toRaw(library).roots.find((one) => one.id === dialog.rootId);
  const ipod = root?.source.ipod;
  if (!root || !ipod) return;
  ipods.busy = true;
  ipods.error = "";
  ipods.progress = null;
  try {
    if (ipod.web) {
      const removed = await removeInBrowser(root, dialog.paths);
      ipods.done = `${tn("ipod.removed", removed)} ${t("ipod.sheet.ejectWeb")}`;
      library.infoMessage = ipods.done;
      ipods.dialog = null;
      act({ type: "tracksGone", root: root.id, tracks: [...dialog.paths] });
      // Its source listed the songs once, when it was opened.
      await reloadWebIpod(root);
      return;
    }
    const pids = (await Promise.all(dialog.paths.map((path) => ipod.pidOf(path)))).filter((pid): pid is string => !!pid);
    const { removePids } = await import("./sources/ipod");
    const removed = await removePids(ipod.path, pids);
    ipods.done = tn("ipod.removed", removed);
    library.infoMessage = ipods.done;
    ipods.dialog = null;
    void loadIpodInfo(root.id, true);
    // The songs leave the root's list as they left the iPod: no need to read it all again.
    act({ type: "tracksGone", root: root.id, tracks: [...dialog.paths] });
  } catch (error) {
    ipods.error = error instanceof Error ? error.message : String(error);
  } finally {
    ipods.busy = false;
    ipods.progress = null;
    // Put away, one that failed comes back to say why.
    putAway.ipod = false;
  }
}

/** Closes the dialog; while songs are written, only puts it away (lib/background.ts). */
export function closeIpodDialog(): void {
  if (ipods.busy) putAway.ipod = true;
  else ipods.dialog = null;
}

/** Where the write under way is, in words. */
export function ipodStepSaid(): string {
  const now = ipods.progress;
  const sending = ipods.dialog?.mode === "send";
  if (sending && now) return t(`ipod.step.${now.step}`, { at: now.at, total: now.total });
  return t(sending ? "ipod.step.start" : "ipod.step.finish");
}

/** The dialog's title. */
export function ipodDialogTitle(): string {
  const dialog = ipods.dialog;
  if (!dialog) return "";
  return dialog.mode === "send" ? tn("ipod.sendTitle", dialog.files.length) : t("ipod.removeTitle", { name: dialog.label });
}

/**
 * Ejects the iPod at `path` (W6): its roots closed first (the queue lets go of its songs), then
 * the system asked to eject its drive. Said once done, or why not. Not while a send or a removal
 * writes to it.
 */
export async function ejectIpod(path: string): Promise<void> {
  if (!ipodsHere() || ipods.busy) return;
  const roots = ipodRoots().filter((root) => root.source.ipod?.path === path);
  const name = ipods.found.find((one) => one.path === path)?.name ?? roots[0]?.label ?? path;
  ipods.busy = true;
  library.errorMessage = null;
  try {
    for (const root of roots) closeRoot(root.id, true);
    const { ejectDrive } = await import("./sources/ipod");
    await ejectDrive(path);
    ipods.found = ipods.found.filter((one) => one.path !== path);
    // A toast, not the library's message: the iPod's tab is closed, and that message would sit over
    // another root's list (lib/toast.ts).
    showToast(t("ipod.ejected", { name }));
  } catch (error) {
    library.errorMessage = t("ipod.ejectFailed", { name, reason: error instanceof Error ? error.message : String(error) });
  } finally {
    ipods.busy = false;
  }
}

/** Closes an iPod's root when it is unplugged (it is gone from the iPods found). */
export function closeUnpluggedIpods(): void {
  for (const root of ipodRoots()) {
    if (!ipods.found.some((one) => one.path === root.source.ipod?.path)) closeRoot(root.id, true);
  }
}
