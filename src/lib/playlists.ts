// Playlists: each root's playlist files and what the library does with them (make one from
// tracks or from the queue, add to one, move and take out its entries, like a track, rename,
// delete, export). The engine reads, changes and writes them, one change at a time, and keeps the
// playlist dialog (crates/ui-engine/src/library/playlist.rs, P3's step 4): this tells it what the
// person did and waits for what it started. The queue is still the page's (P4): what it holds is
// given when it is saved. See RECORD/2026-11-04.github-actions-workflows.WIP.md (22:00, 22:12 and
// W8's plan) and RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md.

import { $toRaw } from "jq79";
import { library } from "./library";
import { playback } from "./playback";
import { queueNotSaved, queueSaved } from "./player";
import { ui, type PlaylistDialog } from "./ui";
import { act, job, playlistForm } from "./ui-engine/library";

export { playlistForm };

/** Moves a playlist's entry from `from` to `to`. Resolves to whether it was written. */
export async function moveInPlaylist(rootId: string, path: string, from: number, to: number): Promise<boolean> {
  return (await job((id) => ({ type: "movePlaylistEntry", job: id, root: rootId, path, from, to }))).ok;
}

/** Takes the entry at `index` out of a playlist (its file stays where it is). */
export async function removeFromPlaylist(rootId: string, path: string, index: number): Promise<boolean> {
  return (await job((id) => ({ type: "removePlaylistEntry", job: id, root: rootId, path, index }))).ok;
}

/**
 * Likes a track of a root, or no longer (the display's heart): it goes at the end of the root's
 * liked songs' list (`Liked.m3u8`, made on the first like), or out of it. Resolves to whether it
 * was written; when not, the list is as it was.
 */
export async function toggleLike(rootId: string, trackId: string): Promise<boolean> {
  return (await job((id) => ({ type: "toggleLike", job: id, root: rootId, track: trackId }))).ok;
}

/**
 * A list as a `.m3u8` file to save, for other players: its songs' paths relative to the root's top
 * (where the file is meant to sit), each with its artist and title.
 */
export function exportList(rootId: string, name: string, trackIds: readonly string[]): void {
  act({ type: "exportList", root: rootId, name, tracks: [...trackIds] });
}

/**
 * How many of the queue's tracks are in a root, and how many in others
 * (which a playlist there cannot hold: a `.m3u8` points at files under its
 * own folder). Read by the dialog, so it follows the queue.
 */
export function queueSplit(rootId: string): { inRoot: number; elsewhere: number } {
  const items = playback.queue?.items ?? [];
  const inRoot = items.filter((item) => item.rootId === rootId).length;
  return { inRoot, elsewhere: items.length - inRoot };
}

/**
 * Opens the playlist dialog. Saving the queue, the folder offered is the one
 * of the track playing, else the active one.
 */
export function openPlaylistDialog(dialog: PlaylistDialog): void {
  const { queue } = $toRaw(playback);
  const playing = queue?.items[$toRaw(playback).index]?.rootId;
  playlistForm.name = dialog.mode === "rename" ? dialog.name : "";
  if (dialog.mode === "queue") {
    act({ type: "openPlaylistDialog", mode: "queue", root: playing ?? $toRaw(library).activeRootId, sub: !!dialog.sub });
  } else if (dialog.mode === "add") {
    act({ type: "openPlaylistDialog", mode: "add", root: dialog.rootId, tracks: dialog.trackIds, label: dialog.label });
  } else {
    act({ type: "openPlaylistDialog", mode: dialog.mode, root: dialog.rootId, path: dialog.path, name: dialog.name });
  }
}

export function closePlaylistDialog(): void {
  if ($toRaw(ui).playlist?.mode === "queue") queueNotSaved();
  act({ type: "closePlaylistDialog" });
}

/** The name typed: kept here at once, and told to the engine, which says what is wrong with it. */
export function setPlaylistName(name: string): void {
  playlistForm.name = name;
  act({ type: "playlistName", name });
}

/** Saving the queue: the folder chosen. */
export function setPlaylistRoot(rootId: string): void {
  act({ type: "playlistRoot", root: rootId });
}

/** The dialog's heading, by what it asks. */
export function playlistTitle(): string {
  return playlistForm.title;
}

/** Why the name typed cannot be used, once something is typed ("" when it can). */
export function playlistProblem(): string {
  return playlistForm.problem;
}

/** Whether the dialog's main key can run: deleting, or a usable name in an open folder. */
export function playlistReady(): boolean {
  return playlistForm.ready;
}

/**
 * The dialog's main key: make the playlist named (with the tracks, or from the queue), rename or
 * delete the one asked about. The engine closes it when it went, or says why not.
 */
export async function submitPlaylistDialog(): Promise<void> {
  const shown = $toRaw(ui).playlist;
  if (!shown || !playlistReady()) return;
  // Saving the queue: its tracks of the folder chosen, in its order (the page's until P4).
  const tracks =
    shown.mode === "queue" ? ($toRaw(playback).queue?.items ?? []).filter((item) => item.rootId === playlistForm.rootId).map((item) => item.trackId) : [];
  const end = await job((id) => ({ type: "submitPlaylist", job: id, tracks }));
  // Saved, a disc waiting for it replaces the queue (lib/player.ts playTracks).
  if (end.ok && shown.mode === "queue") queueSaved();
}

/** Adds the dialog's tracks to one of the root's playlists. */
export async function addToChosenPlaylist(path: string): Promise<void> {
  await job((id) => ({ type: "addToChosenPlaylist", job: id, path }));
}
