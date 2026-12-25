/**
 * The family's shared queue as a page shows it (Q2 of ROADMAP/2026-12-24/shared-queue.md): the
 * service's answer (`GET /api/queue`, and each `queue` event), what the person looking may do with
 * it (the buttons they may not use are not shown; the service refuses them anyway:
 * crates/service/src/queue.rs holds the rules), and where the song playing is by this machine's
 * clock.
 */

/** Who may do something, as the queue's creator chose. */
export type Who = "anyone" | "creator" | "nobody";

/** What the creator lets others do. */
export type QueuePermissions = { add: Who; own: Who; others: Who; skip: Who; pause: Who };

/** A song of the queue. */
export type SharedSong = {
  id: number;
  path: string;
  title: string;
  artist: string;
  lengthMs: number;
  by: number;
  byName: string | null;
  added: number;
};

/** The queue: its first song plays (or is paused), the rest are to come. */
export type SharedQueue = {
  creator: number;
  creatorName: string | null;
  permissions: QueuePermissions;
  /** The most songs in a row by one person; null: no limit. */
  inARow: number | null;
  songs: SharedSong[];
  /** When the first song started, by the service's clock (ms since 1970). */
  started: number;
  /** When it was paused; null: it plays. */
  paused: number | null;
  version: number;
};

/** The service's answer: the queue (null when there is none), and its clock then. */
export type QueueAnswer = { queue: SharedQueue | null; now: number };

/** The permissions marked when a queue is made, as the service's. */
export const DEFAULT_PERMISSIONS: QueuePermissions = { add: "anyone", own: "anyone", others: "creator", skip: "creator", pause: "nobody" };

/** The limit of songs in a row marked when a queue is made. */
export const DEFAULT_IN_A_ROW = 3;

/** Whether `me` may do what `who` allows in `queue`. */
export const may = (queue: SharedQueue, who: Who, me: number | null): boolean =>
  me !== null && (who === "anyone" || (who === "creator" && me === queue.creator));

/** Whether `me` may remove or move `song`: theirs, or another's. */
export const mayTouch = (queue: SharedQueue, song: SharedSong, me: number | null): boolean =>
  may(queue, song.by === me ? queue.permissions.own : queue.permissions.others, me);

/** Whether `me` made the queue: its settings, emptying and deleting it are theirs. */
export const isCreator = (queue: SharedQueue, me: number | null): boolean => me !== null && me === queue.creator;

/**
 * Where the song playing is, in milliseconds, at this machine's `now`: `offset` is how far its
 * clock is behind the service's. Never past the song's end, nor before its start.
 */
export function positionAt(queue: SharedQueue, offset: number, now: number): number {
  const playing = queue.songs[0];
  if (!playing) return 0;
  const at = (queue.paused ?? now + offset) - queue.started;
  return Math.min(playing.lengthMs, Math.max(0, at));
}

/** The song before `song` among those to come (null: it is the first of them), to move it up after. */
export function moveUpAfter(queue: SharedQueue, song: SharedSong): number | null | undefined {
  const at = queue.songs.findIndex((one) => one.id === song.id);
  if (at < 2) return undefined;
  return at === 2 ? null : queue.songs[at - 2].id;
}

/** The song after `song`, to move it down after; undefined when it is the last. */
export function moveDownAfter(queue: SharedQueue, song: SharedSong): number | undefined {
  const at = queue.songs.findIndex((one) => one.id === song.id);
  if (at < 1 || at >= queue.songs.length - 1) return undefined;
  return queue.songs[at + 1].id;
}
