// The active root: what the library shows of it (the tree, the album sheet's scope, the
// selection) and what can be done in it. The engine lays it out (crates/ui-engine/src/library/
// shelf.rs, P2 step 3): its `shelf` patches fill the `shelf` store (lib/ui-engine/library.ts), and
// the computed values here box them for the views, with the tracks found by id in the `library`
// store. The actions are the engine's intents; what plays comes back as a `play` the queue runs.

import { $computed, $toRaw } from "jq79";
import type { AlbumGroup } from "../helpers/albums";
import { queueOf } from "../helpers/queue";
import type { Levels } from "../helpers/levels";
import type { ListCard } from "../helpers/lists";
import { shuffledOrder } from "../helpers/order";
import type { Crumb, Scope } from "../helpers/scope";
import { dialogTrackIds } from "../helpers/selection";
import { orderDetailPlaylist } from "../helpers/tracks";
import type { LibraryView, Track, RootWorkspace, WizardTreeRow } from "../types";
import { t, tn } from "./i18n";
import { library } from "./library";
import { addToQueue, cueTracks, dropFromQueue, nowPlaying, playNext, playTracks, togglePlay } from "./player";
import { preferences } from "./preferences";
import { updateRoots } from "./roots";
import { ui } from "./ui";
import { showToast } from "./toast";
import { act, ask, dispatch, onPlay, shelf } from "./ui-engine/library";
import type { How } from "./ui-engine/library-wire";

import { Opaque } from "./opaque";

export { Opaque };

/** The words and preferences the engine lays the shelf out with, told again when they change. */
preferences.$effect(() => {
  void dispatch({
    type: "settings",
    labels: {
      unknownArtist: t("album.unknownArtist"),
      unknownAlbum: t("album.untitled"),
      variousArtists: t("views.variousArtists"),
      missing: t("playlist.missing"),
      liked: t("likes.list"),
      allSongs: t("lists.allSongs"),
      locale: preferences.language
    },
    untitled: t("album.untitled"),
    songsInFolders: preferences.songsInFolders,
    songsInViews: preferences.songsInViews
  });
});

/** What the engine says plays, run by the queue (P4 moves it). */
onPlay((play) => {
  const items = queueOf(play.root, play.trackIds, play.label).items;
  if (play.how === "play") {
    const playing = $toRaw(nowPlaying.value);
    if (play.toggle && playing && playing.rootId === play.root && playing.trackId === play.toggle) togglePlay();
    else playTracks(items, play.index, play.label);
  } else if (play.how === "cue") {
    // Suggested, as a disc played is: nothing of it was queued on purpose.
    cueTracks(items, play.label);
  } else if (play.how === "next") {
    playNext(items, play.label);
    showToast(tn("message.playNext", items.length, { title: play.label }));
  } else if (play.how === "end") {
    addToQueue(items, play.label);
    showToast(tn("message.queued", items.length, { title: play.label }));
  }
});

/** The root the shelf is laid out for, as the store holds it (its tracks). */
function shelfRoot(): RootWorkspace | null {
  const id = shelf.root;
  return id ? ($toRaw(library.roots).find((root) => root.id === id) ?? null) : null;
}

/** A root's tracks by id, kept while its tracks are the same array. */
let byIdOf: { tracks: Track[]; map: Map<string, Track> } | null = null;
function byId(tracks: Track[]): Map<string, Track> {
  if (byIdOf?.tracks !== tracks) byIdOf = { tracks, map: new Map(tracks.map((track) => [track.id, track])) };
  return byIdOf.map;
}

function found(ids: readonly string[], tracks: Map<string, Track>): Track[] {
  return ids.flatMap((id) => {
    const track = tracks.get(id);
    return track ? [track] : [];
  });
}

/** A box for `data` that is the last one when `key` is the same: a computed that gets it does not wake its views. */
function boxer<T, K extends unknown[]>(make: (...key: K) => T): (...key: K) => Opaque<T> {
  let last: { key: K; box: Opaque<T> } | null = null;
  return (...key) => {
    if (last && last.key.length === key.length && last.key.every((part, at) => part === key[at])) return last.box;
    last = { key, box: new Opaque(make(...key)) };
    return last.box;
  };
}

/**
 * The active root as the store holds it. A $computed reads the library store here, never another
 * $computed's object value: one that does wakes itself again (jq79 gives up after 100 rounds).
 */
function activeOf(): RootWorkspace | null {
  const id = library.activeRootId;
  return $toRaw(library.roots).find((root) => root.id === id) ?? null;
}

const rootBox = boxer((root: RootWorkspace | null) => root);
export const activeRoot = $computed((): Opaque<RootWorkspace | null> => rootBox(activeOf()));

/** The tree's visible rows, in order. */
export const treeRows = $computed((): Opaque<WizardTreeRow[]> => shelf.rows);

/** A phone's list of the same rows: the open folders, one per level, and what the last one holds. */
export const treeLevels = $computed((): Opaque<Levels> => shelf.levels);

/** What the album sheet shows. */
const scopeBox = boxer((scope: Opaque<{ label: string; trackIds: string[]; ordered: boolean; whole: boolean }>, tracks: Track[]): Scope => {
  const view = scope.data;
  return { label: view.label, tracks: found(view.trackIds, byId(tracks)), ordered: view.ordered || undefined, whole: view.whole || undefined };
});
export const detail = $computed((): Opaque<Scope> => scopeBox(shelf.scope, shelfRoot()?.tracks ?? []));

/** Where the album sheet's scope comes from, as a breadcrumb. */
export const detailCrumbs = $computed((): Opaque<Crumb[]> => shelf.crumbs);

/** Back to the whole root in the album sheet: no current row. */
export function showWhole(): void {
  act({ type: "currentRow", row: null });
}

/** The sheet's tracks as albums and discs, titled in the current language. */
const albumsBox = boxer((albums: Opaque<{ key: string; title: string; artist: string; year: string; genre: string; coverDataUrl: string | null; discs: { number: number; trackIds: string[] }[] }[]>, tracks: Track[]): AlbumGroup[] => {
  const map = byId(tracks);
  return albums.data.map((album) => ({ ...album, discs: album.discs.map((disc) => ({ number: disc.number, tracks: found(disc.trackIds, map) })) }));
});
export const detailAlbums = $computed((): Opaque<AlbumGroup[]> => albumsBox(shelf.albums, shelfRoot()?.tracks ?? []));

/** The Lists view's Details: a card per list, or only the one chosen in the library. Empty in the other views. */
export const detailLists = $computed((): Opaque<ListCard[]> => shelf.lists);

export const selectedTracks = $computed((): Opaque<Track[]> => {
  const root = activeOf();
  if (!root || root.selectedTrackIds.length === 0) {
    return new Opaque([]);
  }
  const selected = new Set(root.selectedTrackIds);
  return new Opaque(root.tracks.filter((track) => selected.has(track.id)));
});

/**
 * The tracks the selection dialog works on (boxed): those of a track's menu (`ui.selectionTargets`),
 * else the selection; in the library's order.
 */
export const dialogTracks = $computed((): Opaque<Track[]> => {
  const root = activeOf();
  const targets = ui.selectionTargets ? [...$toRaw(ui.selectionTargets)] : null;
  if (!root) return new Opaque([]);
  const ids = new Set(dialogTrackIds(root.selectedTrackIds, targets));
  return new Opaque(ids.size === 0 ? [] : root.tracks.filter((track) => ids.has(track.id)));
});

/** The active root as a plain object. */
function current(): RootWorkspace | null {
  const id = $toRaw(library).activeRootId;
  return $toRaw(library.roots).find((root) => root.id === id) ?? null;
}

function updateActive(update: (root: RootWorkspace) => RootWorkspace): void {
  const id = $toRaw(library).activeRootId;
  if (id) {
    updateRoots((roots) => roots.map((root) => (root.id === id ? update(root) : root)));
  }
}

function clearedSelection(root: RootWorkspace): RootWorkspace {
  return { ...root, selectedTrackId: null, selectedTrackIds: [], selectionAnchorTrackId: null };
}

/**
 * A click on a track's box: `toggle` (plain) adds or removes it, `range` (Shift) selects from the
 * anchor to it, in the tree's order. It does not move the current row.
 */
export function selectTrack(trackId: string, mode: "toggle" | "range" = "toggle"): void {
  act({ type: "pick", track: trackId, range: mode === "range" });
  library.infoMessage = null;
  library.errorMessage = null;
}

/** Selects all of `trackIds` (`on`) or none of them (a disc's box), the rest as it was. */
export function selectTracks(trackIds: readonly string[], on: boolean): void {
  act({ type: "pickMany", tracks: [...trackIds], on });
  library.infoMessage = null;
  library.errorMessage = null;
}

/** Makes a tree row the current one: a folder scopes the album sheet, a track shows its folder. */
export function setCurrentRow(rowKey: string): void {
  act({ type: "currentRow", row: rowKey });
}

/**
 * A key on the tree: the arrows move and open or close folders, Enter plays the current row, Space
 * picks the current track (Shift: up to it). True when the tree took it, so the view can stop the
 * page scrolling.
 */
export function navigateTree(key: string, shiftKey = false, levels = false): boolean {
  const listed = levels ? shelf.levels.data : null;
  const count = listed ? listed.open.length + listed.rows.length : shelf.rows.data.length;
  act({ type: "treeKey", key, shift: shiftKey, levels });
  return count > 0 && (key.startsWith("Arrow") || key === " " || key === "Enter");
}

export function clearSelection(): void {
  act({ type: "clearSelection" });
}

export function toggleFolder(folder: string): void {
  act({ type: "toggleFolder", folder });
}

/** A click on a row on a computer: it becomes current, a folder opens (helpers/follow.ts). */
export function followRow(rowKey: string): void {
  act({ type: "followRow", row: rowKey });
}

/** A tap on a folder's row on a phone: its content takes the list, and it becomes current. */
export function enterLevel(rowKey: string): void {
  act({ type: "enterLevel", row: rowKey });
}

/** A tap on an open level's row on a phone: it closes, and the level holding it becomes current. */
export function leaveLevel(rowKey: string): void {
  act({ type: "leaveLevel", row: rowKey });
}

/** Lists the active root by `view`; the current row stays if the view has it. */
export function setView(view: LibraryView): void {
  act({ type: "setView", view });
}

/** Goes to a track's album or artist: Albums or Artists, with that group the current row. */
export function goToGroup(trackId: string, group: "album" | "artist"): void {
  act({ type: "goToGroup", track: trackId, group });
}

/** The dialog's tracks (a track's menu's, or the selection), as ids. */
export function dialogTrackIdsNow(): string[] {
  const root = current();
  return root ? [...dialogTrackIds(root.selectedTrackIds, $toRaw(ui).selectionTargets)] : [];
}

/**
 * Takes tracks out of the active root as shown, and out of the queue (if the one playing goes, the
 * next one plays): once their files are gone (lib/deleting.ts), or, where nothing can be deleted,
 * only from the list (their files come back the next time the folder is read). Opened from a
 * track's menu, the selection stays, but for any of them.
 */
export function dropTracks(trackIds: readonly string[]): void {
  const root = current();
  const gone = new Set(trackIds);
  if (!root || gone.size === 0) return;
  const targets = $toRaw(ui).selectionTargets;
  dropFromQueue((item) => item.rootId === root.id && gone.has(item.trackId));
  const kept = (item: RootWorkspace): RootWorkspace => {
    if (!targets) return clearedSelection(item);
    const selected = item.selectedTrackIds.filter((id) => !gone.has(id));
    const keep = (id: string | null): string | null => (id && !gone.has(id) ? id : null);
    return { ...item, selectedTrackIds: selected, selectedTrackId: keep(item.selectedTrackId), selectionAnchorTrackId: keep(item.selectionAnchorTrackId) };
  };
  updateActive((item) => ({ ...kept(item), tracks: item.tracks.filter((track) => !gone.has(track.id)) }));
  ui.selectionTargets = null;
}


/** Plays the album sheet's tracks from `trackId`; the one already playing pauses or resumes. */
export function playFromDetail(trackId: string): void {
  play({ type: "play", track: trackId, how: "play" });
}

/** Gives the engine a `play` (what it finds is run by the queue, `onPlay` above). */
function play(intent: { type: "play"; row?: string; track?: string; how: How }): void {
  void dispatch(intent);
}

/** Plays `trackIds` of the active root (an album of the sheet), in that order, from the first. */
export function playTrackIds(trackIds: readonly string[], label: string): void {
  const root = current();
  if (root && trackIds.length > 0) playTracks(queueOf(root.id, [...trackIds], label).items, 0, label);
}

/** What Details shows (its scope), as it plays: its tracks' ids in the sheet's order, and its name. */
export function detailPlayList(): { trackIds: string[]; label: string } {
  const scope = shelf.scope.data;
  const trackIds = scope.ordered ? scope.trackIds : shelf.albums.data.flatMap((album) => album.discs.flatMap((disc) => disc.trackIds));
  return { trackIds, label: scope.label };
}

/** Plays tracks of the active root in an order of chance, the queue named after no list. */
export function shuffleTrackIds(trackIds: readonly string[]): void {
  const root = current();
  if (!root || trackIds.length === 0) return;
  const order = shuffledOrder(trackIds.length, Math.floor(Math.random() * trackIds.length));
  // Mixed, it is no longer the list in its order: the queue is not named after it (the owner, 2026-11-25).
  playTrackIds(order.map((at) => trackIds[at]), "");
}

/** Plays a list's songs from one of them (Details' Lists): the one playing pauses or resumes. */
export function playFromList(trackIds: readonly string[], trackId: string, label: string): void {
  const root = current();
  if (!root) return;
  const playing = $toRaw(nowPlaying.value);
  if (playing && playing.rootId === root.id && playing.trackId === trackId) {
    togglePlay();
    return;
  }
  const index = trackIds.indexOf(trackId);
  if (index !== -1) playTracks(queueOf(root.id, [...trackIds], label).items, index, label);
}

/**
 * Plays from a tree row. A track plays its folder (what the album sheet shows for that row) from
 * that track, or pauses and resumes it if it is the one playing; a folder plays the tracks under it
 * from the first.
 */
export function playFromTree(rowKey: string): void {
  play({ type: "play", row: rowKey, how: "play" });
}

/**
 * What a track's menu acts on: the selection, in the order it plays, when
 * the track is in it; else the track alone.
 */
export function menuTargets(trackId: string): string[] {
  const root = current();
  if (!root || !root.selectedTrackIds.includes(trackId)) {
    return [trackId];
  }
  const chosen = new Set(root.selectedTrackIds);
  return orderDetailPlaylist(root.tracks.filter((track) => chosen.has(track.id))).map((track) => track.id);
}

/** How many tracks a track's menu acts on (see menuTargets). */
export function menuTargetCount(trackId: string): number {
  const root = current();
  return root?.selectedTrackIds.includes(trackId) ? root.selectedTrackIds.length : 1;
}

function queue(tracks: Track[], label: string, where: "next" | "end"): void {
  const root = current();
  if (!root || tracks.length === 0) {
    return;
  }
  const items = tracks.map((track) => ({ rootId: root.id, trackId: track.id }));
  if (where === "next") {
    playNext(items, label);
    showToast(tn("message.playNext", items.length, { title: label }));
  } else {
    addToQueue(items, label);
    showToast(tn("message.queued", items.length, { title: label }));
  }
}

/** Queues tracks of the active root (in the order they play), next or at the end. */
export function queueTracks(trackIds: readonly string[], where: "next" | "end"): void {
  const root = current();
  if (!root) {
    return;
  }
  const wanted = new Set(trackIds);
  const tracks = orderDetailPlaylist(root.tracks.filter((track) => wanted.has(track.id)));
  const label = tracks.length === 1 ? tracks[0].metadata.title || tracks[0].name : tn("tracks.count", tracks.length);
  queue(tracks, label, where);
}

/** A folder row's (or a view's group's) tracks, in the order they play, and its name. */
export async function folderTracks(rowKey: string): Promise<{ label: string; trackIds: string[] } | null> {
  const found = await ask({ type: "play", row: rowKey, how: "list" });
  return found ? { label: found.label, trackIds: found.trackIds } : null;
}

/**
 * What the album sheet shows, queued in the order it plays, its first track loaded paused (nothing
 * starts by itself): the app embedded in the landing page, ready for its play keys.
 */
export function queueWhatIsShown(): void {
  play({ type: "play", how: "cue" });
}

/** Queues a folder row's tracks, in the order the folder plays them, next or at the end. */
export function queueFolder(rowKey: string, where: "next" | "end"): void {
  play({ type: "play", row: rowKey, how: where });
}

/**
 * Shows a track in the library: its root active, the rows above it open in the root's view (its
 * folders in Files; its artist, album or both in the others), and it the current row; then the
 * list scrolls to it (`ui.revealed`). A view with no row of it (Playlists) gives way to Files.
 * The selection stays as it is. On a phone the library comes into view; with `details`, Details
 * does instead (its group's or folder's songs), scrolled to the track (`ui.shownTrack`), and the
 * rows above it are the only ones open of their levels (a phone's way back goes up through them).
 */
export function revealTrack(rootId: string, trackId: string, details = false): void {
  act({ type: "showTrack", root: rootId, track: trackId, details });
  ui.pane = details ? "details" : "library";
  ui.revealed += 1;
  if (details) {
    ui.shownTrack = trackId;
    ui.shown += 1;
  }
}

/** Shows the track playing in the library (the faceplate's key); nothing when none plays. */
export function revealPlaying(): void {
  const playing = $toRaw(nowPlaying.value);
  if (playing) revealTrack(playing.rootId, playing.trackId);
}
