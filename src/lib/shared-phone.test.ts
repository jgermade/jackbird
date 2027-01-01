// The shared queue through the phone's native player, and the player's two queues (one's own and the
// shared one) taking turns. The phone is a stand-in: it takes the plugin's commands and keeps a queue
// as PhonePlayer.kt does.

import assert from "node:assert/strict";
import { afterEach, beforeEach, describe, it } from "node:test";
import type { SharedQueue, SharedSong } from "../helpers/shared-queue.ts";

type Song = { key: string; url: string };
type Args = { event?: string; handler?: { id: number }; songs?: Song[]; at?: number; play?: boolean; seconds?: number; muted?: boolean; crossfade?: number };

const phone = { songs: [] as Song[], playing: false, at: 0, muted: false, crossfade: 0, asked: [] as string[] };
const heard: { event: string; run: (status: unknown) => void }[] = [];
const callbacks: ((message: unknown) => void)[] = [];

const invoke = (command: string, args: Args = {}): Promise<unknown> => {
  const name = command.split("|")[1];
  if (name === "register_listener" || name === "registerListener") {
    const run = callbacks[args.handler?.id ?? 0];
    let index = 0;
    heard.push({ event: args.event ?? "", run: (message) => run({ message, index: index++ }) });
    return Promise.resolve(null);
  }
  phone.asked.push(name);
  if (name === "set_queue") Object.assign(phone, { songs: args.songs, at: args.at, playing: args.play });
  if (name === "set_upcoming") phone.songs = [phone.songs[0], ...(args.songs ?? [])];
  if (name === "play") phone.playing = phone.songs.length > 0;
  if (name === "pause") phone.playing = false;
  if (name === "seek") phone.at = args.seconds ?? 0;
  if (name === "stop") Object.assign(phone, { songs: [], playing: false });
  if (name === "set_muted") phone.muted = args.muted === true;
  if (name === "set_transition") phone.crossfade = args.crossfade ?? 0;
  return Promise.resolve(name === "status" ? status() : null);
};
const status = () => ({ key: phone.songs[0]?.key ?? null, playing: phone.playing, playWhenReady: phone.playing, position: phone.at, duration: 180 });
/** The phone says something of itself. */
const says = (event: string): void => heard.filter((one) => one.event === event).forEach((one) => one.run(status()));
/** The next song starts by itself, or from the notification. */
const advance = (): void => {
  phone.songs = phone.songs.slice(1);
  phone.at = 0;
  says("advance");
};

Object.defineProperty(globalThis, "navigator", { value: { userAgent: "Android" }, configurable: true });
Object.assign(globalThis, {
  document: new EventTarget(),
  window: {
    __TAURI_INTERNALS__: { invoke, transformCallback: (run: (message: unknown) => void) => callbacks.push(run) - 1, unregisterCallback: () => undefined }
  }
});
const { PhoneAudio } = await import("./phone-audio.ts");
const { SharedPhone } = await import("./shared-phone.ts");

const song = (id: number): SharedSong => ({ id, path: `${id}.mp3`, title: `Song ${id}`, artist: "", lengthMs: 180_000, by: 1, byName: null, added: 0 });
/** A queue of songs of 180 s, its first `at` ms in. */
const queue = (at: number, ...ids: number[]): SharedQueue => ({
  creator: 1,
  creatorName: null,
  permissions: { add: "anyone", own: "anyone", others: "anyone", skip: "anyone", pause: "anyone" },
  inARow: null,
  songs: ids.map(song),
  started: Date.now() - at,
  paused: null,
  version: 1
});

const settled = () => new Promise((resolve) => setTimeout(resolve, 5));
const keys = () => phone.songs.map((one) => one.key);

let known: SharedQueue | null = null;
let online = true;
let state = { song: null as SharedSong | null, sounding: false, held: false };
let failed = 0;
let displaced = 0;
let shared: InstanceType<typeof SharedPhone>;
let mine: InstanceType<typeof PhoneAudio>;

beforeEach(() => {
  // Another page each time: the players before are not heard any more.
  Object.assign(globalThis, { document: new EventTarget() });
  heard.length = 0;
  Object.assign(phone, { songs: [], playing: false, at: 0, muted: false, crossfade: 0, asked: [] });
  known = queue(60_000, 1, 2, 3);
  online = true;
  failed = displaced = 0;
  shared = new SharedPhone({
    queue: () => ({ queue: known, offset: 0 }),
    url: async (one) => (online ? `https://server.example/${one.id}` : null),
    album: () => "Shared queue",
    changed: (now) => (state = now),
    failed: () => (failed += 1),
    displaced: () => {
      displaced += 1;
      shared.leave();
    }
  });
  mine = new PhoneAudio();
});
afterEach(() => {
  shared.leave();
  mine.removeAttribute("src");
});

describe("the shared queue on a phone", () => {
  it("is handed whole to the phone's player, at the second it is at", async () => {
    shared.join();
    await settled();
    assert.deepEqual(keys(), ["shared:1", "shared:2", "shared:3"]);
    assert.ok(phone.at >= 60 && phone.at < 61, String(phone.at));
    assert.equal(phone.playing, true);
    assert.deepEqual([state.song?.id, state.sounding], [1, true]);
  });

  it("goes on to the next song by itself, the page told nothing", async () => {
    shared.join();
    await settled();
    known = queue(179_000, 1, 2, 3);
    advance();
    await settled();
    assert.deepEqual([state.song?.id, state.sounding], [2, true]);
    // Back on screen much later, still told nothing: the song it plays is the queue's by the clock.
    known = queue(182_000, 1, 2, 3);
    phone.asked = [];
    shared.told();
    await settled();
    assert.ok(!phone.asked.includes("set_queue"), "its song goes on");
  });

  it("catches up when told others skipped, and takes the songs added", async () => {
    shared.join();
    await settled();
    known = queue(60_000, 1, 2, 3, 4);
    shared.told();
    await settled();
    assert.deepEqual(keys(), ["shared:1", "shared:2", "shared:3", "shared:4"]);
    known = queue(1_000, 3, 4);
    shared.told();
    await settled();
    assert.deepEqual(keys(), ["shared:3", "shared:4"]);
    assert.deepEqual([phone.at, phone.playing], [0, true]);
  });

  it("pauses and goes on with everyone", async () => {
    shared.join();
    await settled();
    known = { ...queue(60_000, 1, 2), paused: Date.now() };
    shared.told();
    await settled();
    assert.deepEqual([phone.playing, state.held], [false, false]);
    known = queue(60_000, 1, 2);
    shared.told();
    await settled();
    assert.equal(phone.playing, true);
  });

  it("paused from the notification stays so until asked, then is where the queue is", async () => {
    shared.join();
    await settled();
    phone.playing = false;
    says("state");
    assert.deepEqual([state.sounding, state.held], [false, true]);
    shared.told();
    await settled();
    assert.equal(phone.playing, false);
    known = queue(90_000, 1, 2);
    shared.join();
    await settled();
    assert.deepEqual([phone.playing, state.held], [true, false]);
    assert.ok(phone.at >= 90, String(phone.at));
  });

  it("played again from the notification, its song goes on", async () => {
    shared.join();
    await settled();
    phone.playing = false;
    says("state");
    phone.playing = true;
    phone.asked = [];
    says("state");
    await settled();
    assert.deepEqual([state.sounding, state.held, phone.asked.includes("set_queue")], [true, false, false]);
  });

  it("skipped ahead from the notification comes back to the song the others hear", async () => {
    shared.join();
    await settled();
    advance();
    await settled();
    assert.equal(keys()[0], "shared:1");
    assert.ok(phone.at >= 60, String(phone.at));
  });

  it("says a song it cannot fetch, and plays when asked again", async () => {
    online = false;
    shared.join();
    await settled();
    assert.deepEqual([failed, shared.playing, state.song], [1, false, null]);
    online = true;
    shared.join();
    await settled();
    assert.deepEqual([phone.playing, state.sounding], [true, true]);
  });
});

describe("one's own queue and the shared one, in the phone's one player", () => {
  const own = { key: "root:a.mp3", url: "https://server.example/a" };
  const after = { key: "root:b.mp3", url: "https://server.example/b" };

  it("one's own comes back as it was once played: its songs, its place, its crossfade, its sound", async () => {
    mine.setTransition("crossfade", 6);
    mine.open(own);
    mine.setUpcoming([after]);
    await mine.play();
    mine.currentTime = 42;
    mine.pause();
    shared.muted = true;
    shared.join();
    await settled();
    assert.deepEqual([keys()[0], phone.crossfade, phone.muted], ["shared:1", 0, true]);
    await mine.play();
    await settled();
    assert.equal(displaced, 1);
    assert.deepEqual(keys(), [own.key, after.key]);
    assert.deepEqual([phone.at, phone.playing, phone.crossfade, phone.muted], [42, true, 6, false]);
    assert.equal(state.sounding, false);
  });

  it("one's own changing while paused does not stop the shared one", async () => {
    mine.open(own);
    shared.join();
    await settled();
    mine.pause();
    mine.open(after);
    mine.setUpcoming([own]);
    mine.currentTime = 7;
    await settled();
    assert.deepEqual([keys()[0], phone.playing, displaced], ["shared:1", true, 0]);
    mine.removeAttribute("src");
    await settled();
    assert.equal(phone.playing, true);
  });
});
