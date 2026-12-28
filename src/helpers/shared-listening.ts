/**
 * Listening to the family's shared queue in step, loosely (Q3 of ROADMAP/2026-12-24/shared-queue.md;
 * the owner: "prefiero que se desincronice a que se pare", and no change of speed: "prefiero que
 * salte de canción cuando se entere que ha cambiado"). Nothing is corrected inside a song: a device
 * only decides what to do when it is told the queue (a `queue` event, or joining) and when its own
 * song ends.
 *
 * - Told the song playing is another than its own: it jumps to it, from its start when told within
 *   FROM_START_WITHIN of it starting, else at the second it is at.
 * - Its own song still in the queue after the one playing: it is ahead, and goes on.
 * - Its own song ended: it goes on to the next it knows, without waiting to be told; with none, it
 *   is silent until told.
 * - Joining, it starts at the second the song playing is at.
 */

import type { SharedQueue, SharedSong } from "./shared-queue";

/** Told a new song within this much of its start, a device plays it from the start. */
export const FROM_START_WITHIN = 5_000;

/** What a device does: go on as it is, play a song from a point (ms), or be silent. */
export type Step = { kind: "keep" } | { kind: "play"; song: SharedSong; at: number } | { kind: "silent" };

const KEEP: Step = { kind: "keep" };
const SILENT: Step = { kind: "silent" };

/**
 * Told the queue (or joining it), with `mine` the song this device plays (null: none) and
 * `position` where the song playing is by the service's clock (helpers/shared-queue.ts positionAt).
 */
export function whenTold(queue: SharedQueue | null, mine: number | null, position: number): Step {
  const first = queue?.songs[0];
  if (!queue || !first) return SILENT;
  if (mine === first.id) return KEEP;
  // Ahead: it ended the song playing before the service did, and plays one that comes after.
  if (mine !== null && queue.songs.some((song, at) => at > 0 && song.id === mine)) return KEEP;
  const at = position < FROM_START_WITHIN ? 0 : position;
  // Told so late the song is over: the service will tell the next one, the device waits for it.
  if (at >= first.lengthMs && first.lengthMs > 0) return SILENT;
  return { kind: "play", song: first, at };
}

/** Joining: the song playing, at the second it is at. */
export function whenJoining(queue: SharedQueue | null, position: number): Step {
  const first = queue?.songs[0];
  if (!first || (first.lengthMs > 0 && position >= first.lengthMs)) return SILENT;
  return { kind: "play", song: first, at: position };
}

/** This device's song `mine` ended: the next it knows, from its start; else as when told. */
export function whenEnded(queue: SharedQueue | null, mine: number, position: number): Step {
  const songs = queue?.songs ?? [];
  const at = songs.findIndex((song) => song.id === mine);
  if (at < 0) return whenTold(queue, null, position);
  const next = songs[at + 1];
  return next ? { kind: "play", song: next, at: 0 } : SILENT;
}

/** The song to fetch ahead of time: the one after `mine` in the queue, if any. */
export function songAhead(queue: SharedQueue | null, mine: number | null): SharedSong | null {
  const songs = queue?.songs ?? [];
  const at = mine === null ? -1 : songs.findIndex((song) => song.id === mine);
  return at < 0 ? null : (songs[at + 1] ?? null);
}
