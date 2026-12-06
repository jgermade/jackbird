// The desktop app's unattended check (E4-D8, desktop.yml): when the app is
// started with JACKBIRD_CHECK_FOLDER, it opens that folder through the same
// source the app uses, inspects every track, saves a title into one of them
// and reads it back, plays one MP3 and one FLAC for a few seconds through a
// Web Audio analyser and a 24/96 FLAC through the native player (E5), then opens the folder in the library as a person would
// (so the session keeps it), saves a title as the editor does (the engine's job, P3), turns the window compact and back
// (C2), and reports what it found as JSON; then the app quits. Started again with JACKBIRD_CHECK_RESTORE, it reports what the
// session reopened. Nothing happens otherwise. See RECORD/2026-08-11.musikmatch-rust-migration.WIP.md.

import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { isAudioFile } from "../../helpers/formats";
import { emptyMetadata } from "../../helpers/metadata";
import { library } from "../library";
import { isNativeRoot } from "../ui-engine/library";
import { hydrateRoot } from "../roots";
import { restoreSource } from "./index";

const wait = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

/** Plays a track a few seconds; how far it got and the analyser's loudest band. */
async function play(url: string): Promise<{ played: number; analyser: number; error?: string }> {
  const audio = new Audio();
  audio.crossOrigin = "anonymous";
  const context = new AudioContext();
  const analyser = context.createAnalyser();
  context.createMediaElementSource(audio).connect(analyser);
  analyser.connect(context.destination);
  audio.src = url;
  let loudest = 0;
  try {
    await context.resume();
    await audio.play();
    const bins = new Uint8Array(analyser.frequencyBinCount);
    for (let step = 0; step < 30; step += 1) {
      await wait(100);
      analyser.getByteFrequencyData(bins);
      loudest = Math.max(loudest, ...bins);
    }
    return { played: audio.currentTime, analyser: loudest };
  } catch (error) {
    return { played: audio.currentTime, analyser: loudest, error: `${error} (media error ${audio.error?.code ?? "none"})` };
  } finally {
    audio.pause();
    void context.close();
  }
}

type NativeReport = { devices: number; started: unknown; ended: boolean; failed: string | null; position: number; spectrum: number };

/**
 * Plays a track a few seconds with the native player (E5): the devices it lists, how the song
 * reached the device (or why it could not: a runner may have no sound card), how far it got,
 * whether it ended, and the loudest bin of its spectrum.
 */
async function playNative(root: string, path: string): Promise<NativeReport> {
  const report: NativeReport = { devices: 0, started: null, ended: false, failed: null, position: 0, spectrum: 0 };
  report.devices = (await invoke<unknown[]>("audio_devices").catch(() => [])).length;
  const stop = await listen<{ event: string; route?: unknown; message?: string }>("audio", ({ payload }) => {
    if (payload.event === "started") report.started = payload.route;
    if (payload.event === "failed") report.failed = payload.message ?? "failed";
    if (payload.event === "ended") report.ended = true;
  });
  try {
    await invoke("audio_configure", { settings: { mode: "shared", device: null } });
    await invoke("audio_load", { root, path, key: "check", at: 0, play: true });
    for (let step = 0; step < 300 && !report.failed && !report.ended; step += 1) {
      await wait(10);
      const heard = await invoke<{ bins: number[] } | null>("audio_spectrum").catch(() => null);
      report.spectrum = Math.max(report.spectrum, ...(heard?.bins ?? [0]));
      report.position = Math.max(report.position, (await invoke<{ position: number }>("audio_status")).position);
    }
  } catch (error) {
    report.failed = String(error);
  } finally {
    await invoke("audio_stop").catch(() => undefined);
    stop();
  }
  return report;
}

type WindowShape = { width: number; height: number; outerWidth: number; outerHeight: number; decorated: boolean; onTop: boolean; workHeight: number | null };

/**
 * The compact mode's window (C2): turned compact and back, through the app's own actions; the
 * window's logical size, its decorations and "on top" before, while compact, and after.
 */
async function checkCompact(): Promise<Record<string, unknown>> {
  const { compact, enterCompact, leaveCompact } = await import("../compact");
  const { currentMonitor, getCurrentWindow } = await import("@tauri-apps/api/window");
  const win = getCurrentWindow();
  // The inside, the whole window's height, and the screen's work area's height (a window cannot be
  // made taller than it), all in logical pixels.
  const shape = async (): Promise<WindowShape> => {
    const [size, outer, scale, decorated, onTop, monitor] = await Promise.all([
      win.innerSize(),
      win.outerSize(),
      win.scaleFactor(),
      win.isDecorated(),
      win.isAlwaysOnTop(),
      currentMonitor().catch(() => null)
    ]);
    const work = monitor?.workArea?.size;
    return {
      width: Math.round(size.width / scale),
      height: Math.round(size.height / scale),
      // X with no window manager (the Linux runner) reports no frame: the inside is the whole window.
      outerWidth: Math.round((outer.width > 0 ? outer.width : size.width) / scale),
      outerHeight: Math.round((outer.height > 0 ? outer.height : size.height) / scale),
      decorated,
      onTop,
      workHeight: work ? Math.round(work.height / scale) : null
    };
  };
  const before = await shape();
  await enterCompact();
  await wait(800);
  const during = { ...(await shape()), mode: compact.mode, drawn: Boolean(document.querySelector("section.compact")) };
  await leaveCompact();
  await wait(800);
  const after = { ...(await shape()), mode: compact.mode };
  return { before, during, after };
}

/** Waits until the library has its roots loaded (or 20 s). */
async function settled(): Promise<void> {
  for (let step = 0; step < 200; step += 1) {
    if (!library.restoring && library.roots.length > 0 && library.roots.every((root) => !root.loadingMetadata)) {
      return;
    }
    await wait(100);
  }
}

/** Waits until `ready` says so (or ten minutes: a large folder's measure); how long it took, in milliseconds. */
async function until(ready: () => boolean): Promise<number> {
  const start = performance.now();
  for (let step = 0; step < 120000 && !ready(); step += 1) await wait(5);
  return Math.round(performance.now() - start);
}

/** Two frames: what was put in the store is drawn. */
const drawn = (): Promise<void> => new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(() => resolve())));

/** What the measure's search looks for: in its folder (200 artists × 10 albums), ten artists. */
const MEASURE_QUERY = "Artist 01";

/**
 * The library's times on a large folder (P2, step 7: `JACKBIRD_CHECK_MEASURE`), opened as a person
 * opens one, in its first view: until its first rows are drawn, until every file is read, a folder
 * opened, a scroll, and a search (P6, step 7, as the Flutter app's: apps/flutter/lib/measure.dart,
 * driven by scripts/measure-apps.mjs).
 */
async function measure(folder: string): Promise<Record<string, unknown>> {
  const { act, shelf } = await import("../ui-engine/library");
  await drawn();
  // When the page's first frame was drawn, for the driver to tell from when it started the app.
  const drawnAt = Date.now();
  const source = await restoreSource(folder);
  if (!source) throw new Error("the folder could not be opened");
  const rows = (): number => document.querySelectorAll('.library [role="treeitem"]').length;
  const start = performance.now();
  const opening = hydrateRoot(source, { view: "files" });
  const firstRows = await until(() => rows() > 0);
  await opening;
  const root = (): (typeof library.roots)[number] | undefined => library.roots.find((one) => one.source.saved === folder);
  const read = Math.round(performance.now() - start) + (await until(() => !!root() && !root()?.loadingMetadata && root()?.tracks.length === 20000));
  await wait(1000);
  const folderRow = shelf.rows.data.find((row) => row.kind !== "track" && !row.expanded);
  let opened = -1;
  if (folderRow) {
    const before = shelf.rows;
    const at = performance.now();
    act({ type: "toggleFolder", folder: folderRow.album });
    await until(() => shelf.rows !== before);
    await drawn();
    opened = Math.round(performance.now() - at);
  }
  const tree = document.querySelector(".library .tree, .library [role='tree']");
  let scrolled = -1;
  if (tree) {
    const at = performance.now();
    tree.scrollTop += 4000;
    await drawn();
    scrolled = Math.round(performance.now() - at);
  }
  const searching = performance.now();
  act({ type: "search", query: MEASURE_QUERY });
  await until(() => shelf.found.data.query === MEASURE_QUERY);
  await drawn();
  const searched = Math.round(performance.now() - searching);
  const found = shelf.found.data.total;
  return {
    measure: { drawnAt, tracks: root()?.tracks.length ?? 0, native: isNativeRoot(root()?.id ?? ""), firstRows, read, opened, scrolled, searched, found, rowsDrawn: rows() }
  };
}

/** What the library holds: each root's path, how many tracks it shows, and whether the app's engine reads it (P2, step 7). */
const holding = () =>
  library.roots.map((root) => ({ path: root.source.saved, tracks: root.tracks.length, kind: root.source.kind, native: isNativeRoot(root.id) }));

export async function runCheckIfAsked(): Promise<void> {
  const measuring = await invoke<boolean>("check_measure").catch(() => false);
  if (await invoke<boolean>("check_restore").catch(() => false)) {
    await settled();
    // Measuring: how long after the page started the session's folder was shown, then read.
    const restoredAt = measuring ? Math.round(performance.now()) : undefined;
    await invoke("check_report", { report: JSON.stringify({ restored: holding(), restoredAt }) });
    return;
  }
  const folder = await invoke<string | null>("check_folder").catch(() => null);
  if (!folder) {
    return;
  }
  if (measuring) {
    await invoke("check_report", { report: JSON.stringify(await measure(folder).catch((error: unknown) => ({ error: String(error) }))) });
    return;
  }
  const report: Record<string, unknown> = { folder, userAgent: navigator.userAgent, drawn: Boolean(document.querySelector("#app")?.children.length) };
  try {
    const source = await restoreSource(folder);
    if (!source) {
      throw new Error("the folder could not be opened");
    }
    const tracks = (await source.walk()).filter((entry) => isAudioFile(entry.path));
    report.tracks = tracks.length;
    const titles: Record<string, string> = {};
    for (const track of tracks) {
      titles[track.path] = (await source.inspect(track.path)).metadata?.title ?? "";
    }
    report.titles = titles;
    const target = tracks.find((track) => /padded\.mp3$/.test(track.path)) ?? tracks[0];
    if (target) {
      const before = (await source.inspect(target.path)).metadata ?? emptyMetadata();
      const saved = await source.save(target.path, before, { ...before, title: "Checked by the desktop app" });
      const after = await source.inspect(target.path);
      report.save = { path: target.path, title: after.metadata?.title, audioKept: saved.audioChecksum === after.audioChecksum };
    }
    const played: Record<string, unknown> = {};
    for (const extension of [".mp3", ".flac"]) {
      const track = tracks.find((one) => one.path.toLowerCase().endsWith(extension));
      if (track) {
        const media = await source.openMedia(track.path);
        played[extension] = { url: media.url.split(":")[0], ...(await play(media.url)) };
      }
    }
    report.played = played;
    const hires = tracks.find((one) => /24-96\.flac$/.test(one.path));
    if (hires) report.native = await playNative(folder, hires.path);
    // As a person opens a folder: the library shows it and the session keeps it.
    await hydrateRoot(source, {});
    await settled();
    report.library = holding();
    // A save as the editor makes it (P3, step 1): the engine's job, run natively for a desktop folder.
    const root = library.roots.find((one) => one.source.saved === folder);
    const track = root?.tracks.find((one) => /padded\.mp3$/.test(one.relativePath));
    if (root && track) {
      const { saveTags } = await import("../ui-engine/library");
      const end = await saveTags(root.id, [{ track: track.id, metadata: { ...track.metadata, title: "Saved by the engine" } }], "family");
      const after = await source.inspect(track.relativePath);
      const held = library.roots.find((one) => one.id === root.id)?.tracks.find((one) => one.id === track.id);
      report.engineSave = { ...end, title: after.metadata?.title, held: held?.metadata.title, id: !!after.metadata?.jackbirdTrackId, native: isNativeRoot(root.id) };
      // A rename into a folder the pattern names (P3, step 3): the engine's job, natively too.
      const engine = await import("../ui-engine/library");
      engine.act({ type: "clearSelection" });
      engine.act({ type: "pick", track: track.id });
      await engine.dispatch({ type: "openDialog", tab: "rename" });
      await engine.dispatch({ type: "renameDirection", direction: "toName" });
      await engine.dispatch({ type: "renamePattern", pattern: "Renamed/%filename% (engine)" });
      const renamed = await engine.renameTracks();
      const to = `Renamed/${track.name.replace(/\.mp3$/, "")} (engine).mp3`;
      const ids = library.roots.find((one) => one.id === root.id)?.tracks.map((one) => one.id) ?? [];
      report.engineRename = { ...renamed, to, moved: !!(await source.vfs.stat(to)), gone: !(await source.vfs.stat(track.relativePath)), held: ids.includes(to) };
      // A playlist made and a track liked (P3, step 4): written natively, then read back natively
      // when the folder is read again.
      const made = await engine.job((id) => ({ type: "createPlaylist", job: id, root: root.id, name: "Engine", tracks: [to] }));
      const liked = await engine.job((id) => ({ type: "toggleLike", job: id, root: root.id, track: to }));
      const text = async (path: string) => new TextDecoder().decode(await source.vfs.read(path).catch(() => new Uint8Array()));
      const written = await text("Playlists/Engine.m3u8");
      await engine.dispatch({ type: "refreshRoot", root: root.id });
      await settled();
      const lists = library.roots.find((one) => one.id === root.id)?.playlists ?? [];
      const read = lists.find((one) => one.path === "Playlists/Engine.m3u8")?.entries.map((one) => one.path) ?? [];
      report.enginePlaylist = { made: made.ok, liked: liked.ok, written: written.includes(`../${to}`), likedFile: (await text("Liked.m3u8")).includes(to), read: read.join() === to };
      // The renamed song deleted (P3, step 5): into the folder's quarantine, natively.
      engine.act({ type: "clearSelection" });
      engine.act({ type: "pick", track: to });
      await engine.dispatch({ type: "openDialog", tab: "danger" });
      const deleted = await engine.deleteTracks();
      const day = new Date().toISOString().slice(0, 10);
      const left = library.roots.find((one) => one.id === root.id)?.tracks.map((one) => one.id) ?? [];
      report.engineDelete = { ok: deleted.ok, gone: !(await source.vfs.stat(to)), quarantined: !!(await source.vfs.stat(`.jackbird-trash/${day}/${to}`)), held: left.includes(to) };
      // A song dropped on the folder (P3, step 6): the engine's dialog and its job; the page writes it.
      const dropping = await import("../dropping");
      const kept = dropping.dropping.pattern;
      dropping.setDropPattern("Dropped/%title%");
      const song = library.roots.find((one) => one.id === root.id)?.tracks.find((one) => one.relativePath.endsWith(".mp3"));
      const from = song ? await source.vfs.read(song.relativePath) : new Uint8Array();
      await dropping.drop({ dataTransfer: { items: [], files: [new File([from as BlobPart], "dropped.mp3", { type: "audio/mpeg" })] }, preventDefault() {} } as unknown as DragEvent);
      // Natively, what the engine sent comes once its call returns.
      for (let i = 0; i < 50 && dropping.drops.songs.data.length === 0; i++) await wait(100);
      const shown = { open: dropping.drops.open, songs: dropping.drops.songs.data.length, to: dropping.drops.songs.data[0]?.to ?? "" };
      const landed = await engine.job((id) => ({ type: "confirmDrop", job: id }));
      await settled();
      // The folder is read again natively: the song is listed when that reading is in.
      const listed = () => library.roots.find((one) => one.id === root.id)?.tracks.some((one) => one.id === shown.to);
      for (let i = 0; i < 50 && !listed(); i++) await wait(100);
      const there = library.roots.find((one) => one.id === root.id)?.tracks.map((one) => one.id) ?? [];
      report.engineDrop = { ...shown, ok: landed.ok, added: dropping.drops.report?.added ?? 0, written: !!shown.to && !!(await source.vfs.stat(shown.to)), held: there.includes(shown.to) };
      dropping.closeDrop();
      dropping.setDropPattern(kept);
    }
    // A song's menu (P3, step 8): its items made natively, a moment later; one chosen and said.
    const menuRoot = library.roots.find((one) => one.source.saved === folder);
    const menuTrack = menuRoot?.tracks[0];
    if (menuRoot && menuTrack) {
      const menus = await import("../menus");
      const { menu } = await import("../ui-engine/library");
      const { toast } = await import("../toast");
      menus.openMenu({ type: "track", track: menuTrack.id });
      for (let i = 0; i < 50 && menu.items.data.length === 0; i++) await wait(100);
      const items = menus.menuItems().map((item) => item.id);
      menus.chooseMenu("queue");
      for (let i = 0; i < 50 && !toast.text; i++) await wait(100);
      report.engineMenu = { items, toast: toast.text };
    }
    report.compact = await checkCompact().catch((error: unknown) => ({ error: String(error) }));
    await wait(1500);
  } catch (error) {
    report.error = error instanceof Error ? `${error.name}: ${error.message}` : String(error);
  }
  await invoke("check_report", { report: JSON.stringify(report) });
}
