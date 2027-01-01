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

/**
 * The queue as it is by now, as far as this device knows: the songs whose time is up dropped, as the
 * service drops them. For a phone back on screen (or its page, woken a moment by the next song),
 * told nothing since it slept; `now` is the service's clock.
 */
export function caughtUp(queue: SharedQueue | null, now: number): SharedQueue | null {
  if (!queue || queue.paused !== null) return queue;
  let { started, songs } = queue;
  while (songs.length > 0 && songs[0].lengthMs > 0 && started + songs[0].lengthMs <= now) {
    started += songs[0].lengthMs;
    songs = songs.slice(1);
  }
  return songs === queue.songs ? queue : { ...queue, started, songs };
}

/** More ahead of the queue than this, a phone did not get there by its own pace: ⏭ was pressed on it. */
export const STRAYED_BY = 30_000;

/**
 * Whether the song `mine` starts that much later in the queue than it is at now: the next key of the
 * phone's notification moves its own player alone, and it comes back to the song the others hear.
 */
export function strayed(queue: SharedQueue | null, mine: number | null, position: number): boolean {
  const songs = queue?.songs ?? [];
  const at = songs.findIndex((song) => song.id === mine);
  if (at < 1) return false;
  return songs.slice(0, at).reduce((length, song) => length + song.lengthMs, 0) - position > STRAYED_BY;
}

/** The songs after `mine` in the queue, up to `count`: what a phone's player is handed to go on by itself. */
export function songsAfter(queue: SharedQueue | null, mine: number, count: number): SharedSong[] {
  const songs = queue?.songs ?? [];
  const at = songs.findIndex((song) => song.id === mine);
  return at < 0 ? [] : songs.slice(at + 1, at + 1 + count);
}

/** The song to fetch ahead of time: the one after `mine` in the queue, if any. */
export function songAhead(queue: SharedQueue | null, mine: number | null): SharedSong | null {
  const songs = queue?.songs ?? [];
  const at = mine === null ? -1 : songs.findIndex((song) => song.id === mine);
  return at < 0 ? null : (songs[at + 1] ?? null);
}
