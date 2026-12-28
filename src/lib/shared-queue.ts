// The family's shared queue in the page (Q2 of ROADMAP/2026-12-24/shared-queue.md): read from the
// server the page works through, kept up to date by its events (lib/server-events.ts), and changed
// through its routes (crates/service/src/queue_api.rs). Each change carries the version it read; a
// song added again after another change came first (adding is the same whenever it is done), any
// other change read again and said. Followed from the first time a menu or the queue's panel asks,
// for as long as the page speaks to that server.

import { $reactive, $toRaw } from "jq79";
import { DEFAULT_IN_A_ROW, DEFAULT_PERMISSIONS, type QueueAnswer, type QueuePermissions, type SharedQueue, type SharedSong } from "../helpers/shared-queue";
import { account } from "./account";
import { t, tn } from "./i18n";
import { library } from "./library";
import { followEvents } from "./server-events";
import { currentServer, post, type ServiceClient } from "./sources/service";
import { TagError } from "./tags";

export const sharedQueue = $reactive({
  /** Whether the page works through a server, signed in: one has a shared queue, or may make it. */
  here: false,
  /** The queue; null when there is none. */
  queue: null as SharedQueue | null,
  /** How far this machine's clock is behind the server's, in milliseconds. */
  offset: 0,
  /** Which queue the queue's panel shows: chosen in its menu (lib/queue-menu.ts). */
  tab: "mine" as "mine" | "shared",
  /** Its dialog (views/shared-queue-dialog.html): making the queue, or its creator's settings. */
  dialog: null as null | "make" | "settings",
  /** What the dialog holds: what others may do, and the songs in a row (0: no limit). */
  draft: { permissions: { ...DEFAULT_PERMISSIONS }, inARow: DEFAULT_IN_A_ROW as number },
  busy: false,
  error: ""
});

let followed: { client: ServiceClient; stop: () => void } | null = null;

let listener: (queue: SharedQueue | null) => void = () => undefined;

/** Who hears each queue told, after it is kept (lib/shared-listening.ts). */
export function onSharedQueue(listen: (queue: SharedQueue | null) => void): void {
  listener = listen;
}

/** The queue as the server told it now. */
function told(queue: SharedQueue | null): void {
  sharedQueue.queue = queue;
  // Made meanwhile (here or by another), or deleted: its dialog has nothing left to do.
  if (sharedQueue.dialog === (queue ? "make" : "settings")) sharedQueue.dialog = null;
  listener(queue);
}

/** The person looking, by their id on the server; null when not known. */
export const me = (): number | null => account.me?.id ?? null;

async function read(client: ServiceClient): Promise<void> {
  const answer = await client.json<QueueAnswer>("queue");
  if (followed?.client !== client) return;
  told(answer.queue);
}

let asking = false;

/**
 * Follows the shared queue of the server the page works through, if it does; idempotent. From the
 * first call on, whoever signs in or out is followed too: a view drawn before the account is known
 * (Colibrí's, as the page loads) asks only once.
 */
export function followSharedQueue(): void {
  if (asking) return follow();
  asking = true;
  account.$effect(() => {
    void [account.active, account.me];
    follow();
  });
}

function follow(): void {
  const client = account.active && account.me ? currentServer() : null;
  if (followed && followed.client === client) return;
  followed?.stop();
  followed = null;
  sharedQueue.here = client !== null;
  told(null);
  if (!client) return;
  const stop = followEvents(client, {
    event(name, data) {
      if (name === "queue" && followed?.client === client) told((data as QueueAnswer).queue);
    },
    reset: () => void read(client).catch(() => undefined),
    connected(offset) {
      sharedQueue.offset = offset;
      void read(client).catch(() => undefined);
    }
  });
  followed = { client, stop };
}

/** Whether there is a queue the person may add to (the songs' menus offer it). */
export function mayAddToShared(): boolean {
  followSharedQueue();
  const queue = sharedQueue.queue;
  const id = me();
  return !!queue && id !== null && (queue.permissions.add === "anyone" || (queue.permissions.add === "creator" && queue.creator === id));
}

/** How a change went: done, refused because another came first (the queue is read again), or refused. */
type Asked = "done" | "stale" | "refused";

/** Asks the server; its answer becomes the queue. A refusal is said. */
async function asked(path: string, body: unknown): Promise<Asked> {
  const client = followed?.client;
  if (!client) return "refused";
  sharedQueue.busy = true;
  sharedQueue.error = "";
  try {
    told((await client.json<QueueAnswer>(path, post(body))).queue);
    return "done";
  } catch (error) {
    const code = error instanceof TagError ? error.code : "";
    sharedQueue.error = code === "stale" ? t("sharedQueue.stale") : code === "not-allowed" ? t("sharedQueue.notAllowed") : error instanceof Error ? error.message : String(error);
    if (code === "stale" || code === "not-found") await read(client).catch(() => undefined);
    return code === "stale" ? "stale" : "refused";
  } finally {
    sharedQueue.busy = false;
  }
}

const ask = async (path: string, body: unknown): Promise<boolean> => (await asked(path, body)) === "done";

const version = (): number => sharedQueue.queue?.version ?? 0;

/** Makes the queue, with what others may do and the limit of songs in a row (0: none). */
export const makeSharedQueue = (permissions: QueuePermissions, inARow: number): Promise<boolean> => ask("queue", { permissions, inARow });

/** Its creator changes what others may do, and the limit. */
export const settleSharedQueue = (permissions: QueuePermissions, inARow: number): Promise<boolean> =>
  ask("queue/settings", { version: version(), permissions, inARow });

/** Opens its dialog: to make the queue, or, with one, for its creator to change its settings. */
export function openSharedDialog(): void {
  const queue = sharedQueue.queue;
  sharedQueue.draft = queue
    ? { permissions: { ...queue.permissions }, inARow: queue.inARow ?? 0 }
    : { permissions: { ...DEFAULT_PERMISSIONS }, inARow: DEFAULT_IN_A_ROW };
  sharedQueue.error = "";
  sharedQueue.dialog = queue ? "settings" : "make";
}

export function closeSharedDialog(): void {
  sharedQueue.dialog = null;
}

/** The dialog's key: the queue made, or its settings kept; refused, it stays open and says why. */
export async function submitSharedDialog(): Promise<void> {
  const { permissions, inARow } = $toRaw(sharedQueue.draft);
  const done = sharedQueue.dialog === "make" ? await makeSharedQueue(permissions, inARow) : await settleSharedQueue(permissions, inARow);
  if (done) closeSharedDialog();
}

export const removeShared = (song: SharedSong): Promise<boolean> => ask("queue/remove", { version: version(), item: song.id });

/** Moves a song to just after `after` (null: first of those to come). */
export const moveShared = (song: SharedSong, after: number | null): Promise<boolean> => ask("queue/move", { version: version(), item: song.id, after });

export const skipShared = (): Promise<boolean> => ask("queue/skip", { version: version() });

export const pauseShared = (paused: boolean): Promise<boolean> => ask("queue/pause", { version: version(), paused });

export const clearShared = (): Promise<boolean> => ask("queue/clear", { version: version() });

export const deleteShared = (): Promise<boolean> => ask("queue/delete", {});

/**
 * Songs of a root of the family library added to the shared queue, in order (the songs' menu). A
 * song refused as stale is added again on the queue read since: adding is the same whenever done.
 */
export async function addToShared(rootId: string, trackIds: string[]): Promise<void> {
  const root = $toRaw(library).roots.find((one) => one.id === rootId);
  const source = root?.source;
  if (!root || source?.kind !== "library" || !followed) return;
  const ids = new Set(trackIds);
  const paths = root.tracks.filter((track) => ids.has(track.id)).map((track) => track.relativePath);
  let added = 0;
  for (const path of paths) {
    const body = () => ({ version: version(), path, shelf: source.shelf ?? null });
    let done = await asked("queue/add", body());
    if (done === "stale") done = await asked("queue/add", body());
    if (done !== "done") break;
    added += 1;
  }
  if (added > 0) library.infoMessage = tn("sharedQueue.added", added);
  if (sharedQueue.error) library.errorMessage = sharedQueue.error;
}

/** Where a song of the queue is heard: whoever's music it is in (crates/service/src/queue_api.rs). */
export async function sharedMediaUrl(song: SharedSong): Promise<string | null> {
  const client = followed?.client;
  if (!client) return null;
  // An <audio> sends no header: an app's URL carries its media token, the page's own origin its cookie.
  const grant = client.usesToken ? `&t=${encodeURIComponent(await client.mediaToken())}` : "";
  return `${client.address}/api/queue/media?item=${song.id}${grant}`;
}
