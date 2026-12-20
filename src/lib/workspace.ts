// The active root: what the library shows of it (the tree, the album sheet's scope, the
// selection) and what can be done in it. The engine lays it out (crates/ui-engine/src/library/
// shelf.rs, P2 step 3): its `shelf` patches fill the `shelf` store (lib/ui-engine/library.ts), and
// the computed values here box them for the views, with the tracks found by id in the `library`
// store. The actions are the engine's intents; what plays becomes the engine's queue (lib/player.ts).

import { $computed, $toRaw } from "jq79";
import { insideLevel, type Inside, type Levels } from "../helpers/levels";
import { dialogTrackIds } from "../helpers/selection";
import type { AlbumGroup, Crumb, LibraryView, ListCard, Track, RootWorkspace, Scope, WizardTreeRow } from "../types";
import { t } from "./i18n";
import { library } from "./library";
import { nowPlaying } from "./player";
import { followPreferences, preferWith, preferences, preferencesKept } from "./preferences";
import { ui } from "./ui";
import { act, dispatch, onPreferences, shelf } from "./ui-engine/library";
import type { AlbumView, How, ScopeView } from "./ui-engine/library-wire";

import { Opaque } from "./opaque";

export { Opaque };

// The preferences are the engine's (lib/preferences.ts): it is handed what this browser kept, and
// told each change; this page follows and keeps what it sends.
onPreferences(followPreferences);
preferWith((change) => act({ type: "prefer", ...change }));
act({ type: "restorePreferences", saved: preferencesKept() });

/** The words the engine lays the shelf out with, told again when they change. */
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
      // The automatic lists' (crates/ui-engine's domain/lists.rs).
      byTempo: t("lists.byTempo"),
      byKey: t("lists.byKey"),
      unclassified: t("lists.unclassified"),
      locale: preferences.language
    },
    untitled: t("album.untitled")
  });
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

/** The ids of the tracks Details shows: a scope in an order of its own names them, another's albums do. */
const scopeIds = (scope: ScopeView, albums: readonly AlbumView[]): string[] =>
  scope.ordered ? scope.trackIds : albums.flatMap((album) => album.discs.flatMap((disc) => disc.trackIds));

/** What the album sheet shows. */
const scopeBox = boxer((scope: Opaque<ScopeView>, albums: Opaque<AlbumView[]>, tracks: Track[]): Scope => {
  const view = scope.data;
  return { label: view.label, tracks: found(scopeIds(view, albums.data), byId(tracks)), ordered: view.ordered || undefined, whole: view.whole || undefined };
});
export const detail = $computed((): Opaque<Scope> => scopeBox(shelf.scope, shelf.albums, shelfRoot()?.tracks ?? []));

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

/** A click on a row on a computer: it becomes current, a folder opens (crates/ui-engine's domain/follow.rs). */
export function followRow(rowKey: string): void {
  act({ type: "followRow", row: rowKey });
}

// What was open inside each level left on a phone, by its key: entered again, it is open again (the
// owner, 2026-12-19: going up a level and back, the row chosen was no longer chosen, and the folder
// open inside it was closed). Kept for this run of the app only.
const inside = new Map<string, Inside>();

/** A tap on a folder's row on a phone: its content takes the list, and it becomes current; what was open inside it when it was left opens again. */
export function enterLevel(rowKey: string): void {
  const was = activeOf()?.activeRowKey ?? null;
  act({ type: "enterLevel", row: rowKey });
  const kept = inside.get(rowKey);
  if (!kept) return;
  inside.delete(rowKey);
  for (const level of kept.levels) act({ type: "enterLevel", row: level });
  // The row chosen inside it, current still (`leaveLevel` keeps it) unless another was chosen since.
  if (kept.current && kept.current === was) act({ type: "currentRow", row: kept.current });
}

/**
 * A tap on an open level's row on a phone: it closes. The list going back keeps the current row
 * (the owner, 2026-12-19: going back up lit "All", the whole root made current); with `showParent`
 * (the sheet's trail), the level holding it becomes current.
 */
export function leaveLevel(rowKey: string, showParent = false): void {
  const open = shelf.levels.data.open.map((row) => row.key);
  const kept = insideLevel(rowKey, open, shelf.crumbs.data.map((crumb) => crumb.key));
  if (kept) inside.set(rowKey, kept);
  act({ type: "leaveLevel", row: rowKey, keep: !showParent });
}

/**
 * Lists the active root by `view`; the current row goes with it (the engine's `set_view`: the
 * same thing in the new view, its rows above opened, or nothing lit and Details as it was), and
 * the list scrolls to it (`ui.revealed`; the owner, 2026-12-20: "idealmente con el scroll para
 * que sea visible").
 */
export function setView(view: LibraryView): void {
  act({ type: "setView", view });
  ui.revealed += 1;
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

/** Plays the album sheet's tracks from `trackId`; the one already playing pauses or resumes. */
export function playFromDetail(trackId: string): void {
  play({ type: "play", track: trackId, how: "play" });
}

/** Gives the engine a `play` (what it finds becomes its queue). */
function play(intent: { type: "play"; row?: string; track?: string; how: How }): void {
  void dispatch(intent);
}

/** Plays `trackIds` of the active root (an album of the sheet), in that order, from the first. */
export function playTrackIds(trackIds: readonly string[], label: string): void {
  const root = current();
  if (root && trackIds.length > 0) act({ type: "playTracks", root: root.id, tracks: [...trackIds], at: 0, label });
}

/** What Details shows (its scope), as it plays: its tracks' ids in the sheet's order, and its name. */
export function detailPlayList(): { trackIds: string[]; label: string } {
  const scope = shelf.scope.data;
  return { trackIds: scopeIds(scope, shelf.albums.data), label: scope.label };
}

/** Plays tracks of the active root in an order of chance (the engine's), the queue named after no list. */
export function shuffleTrackIds(trackIds: readonly string[]): void {
  const root = current();
  if (root && trackIds.length > 0) act({ type: "playTracks", root: root.id, tracks: [...trackIds], shuffle: true });
}

/** Plays a list's songs from one of them (Details' Lists): the one playing pauses or resumes. */
export function playFromList(trackIds: readonly string[], trackId: string, label: string): void {
  const root = current();
  if (!root) return;
  const index = trackIds.indexOf(trackId);
  if (index !== -1) act({ type: "playTracks", root: root.id, tracks: [...trackIds], at: index, label, toggle: true });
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
 * What the album sheet shows, queued in the order it plays, its first track loaded paused (nothing
 * starts by itself): the app embedded in the landing page, ready for its play keys.
 */
export function queueWhatIsShown(): void {
  play({ type: "play", how: "cue" });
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
