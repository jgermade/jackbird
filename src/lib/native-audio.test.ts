// The native player as the page drives it: what is asked of a song waits for it to be loaded, which
// takes a while on a phone (a server's song is loaded once the server answers). The app is a
// stand-in here: it takes the page's commands and plays as `src-tauri/src/audio.rs` does.

import assert from "node:assert/strict";
import { afterEach, describe, it } from "node:test";
import { NativeAudio } from "./native-audio.ts";

type Args = { key?: string | null; play?: boolean; seconds?: number };

/** An app whose loads end when told: what it was asked, and the song it has, playing or not. */
function app() {
  const loads: { key: string; end: (error?: string) => void }[] = [];
  const state = { key: null as string | null, playing: false, next: null as string | null, at: 0, asked: [] as string[], loads };
  const invoke = (command: string, args: Args = {}): Promise<unknown> => {
    state.asked.push(command);
    if (command === "audio_load") {
      return new Promise((resolve, reject) => {
        const key = args.key ?? "";
        loads.push({
          key,
          end: (error) => {
            if (error) return reject(new Error(error));
            Object.assign(state, { key, playing: args.play === true, next: null, at: 0 });
            resolve(null);
          }
        });
      });
    }
    if (command === "audio_play") state.playing = state.key !== null;
    if (command === "audio_pause") state.playing = false;
    if (command === "audio_next") state.next = args.key ?? null;
    if (command === "audio_seek") state.at = args.seconds ?? 0;
    return Promise.resolve(null);
  };
  Object.assign(globalThis, { window: { __TAURI_INTERNALS__: { invoke, transformCallback: () => 0 } } });
  return state;
}

// Each test's player, paused at its end: one playing asks where it is now and then, for ever.
const players: NativeAudio[] = [];
const player = () => {
  const made = new NativeAudio();
  players.push(made);
  return made;
};
afterEach(() => players.splice(0).forEach((one) => one.pause()));

const settled = () => new Promise((resolve) => setTimeout(resolve, 5));
const song = (key: string) => ({ url: `https://server.example/${key}`, key });

describe("the native player, a song slow to load", () => {
  it("plays it once it is loaded", async () => {
    const native = app();
    const audio = player();
    audio.open(song("one"));
    void audio.play();
    await settled();
    native.loads[0].end();
    await settled();
    assert.deepEqual([native.key, native.playing], ["one", true]);
  });

  it("starts where it was told, with the next one kept", async () => {
    const native = app();
    const audio = player();
    audio.open(song("one"));
    audio.currentTime = 42;
    audio.setNext(song("two"));
    await settled();
    native.loads[0].end();
    await settled();
    assert.deepEqual([native.at, native.next], [42, "two"]);
  });

  it("stays paused when it was paused meanwhile", async () => {
    const native = app();
    const audio = player();
    audio.open(song("one"));
    const playing = audio.play();
    audio.pause();
    native.loads[0].end();
    await playing;
    await settled();
    assert.deepEqual([native.playing, audio.paused], [false, true]);
  });

  it("another song chosen meanwhile is the one that plays, once", async () => {
    const native = app();
    const audio = player();
    audio.open(song("one"));
    void audio.play();
    audio.open(song("two"));
    void audio.play();
    native.loads[1].end();
    await settled();
    assert.deepEqual([native.key, native.playing], ["two", true]);
    assert.equal(native.asked.filter((command) => command === "audio_play").length, 1);
  });

  it("one that fails to load says so, still to be played", async () => {
    const native = app();
    const audio = player();
    const failed: [string, boolean][] = [];
    audio.addEventListener("fallback", (event) => failed.push([(event as CustomEvent<{ key: string }>).detail.key, !audio.paused]));
    audio.open(song("one"));
    void audio.play();
    native.loads[0].end("404");
    await settled();
    assert.deepEqual(failed, [["one", true]]);
    assert.ok(!native.asked.includes("audio_play"));
  });
});
