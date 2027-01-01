// The desktop app's native player (E5, crates/audio behind src-tauri/src/audio.rs)
// as lib/player.ts sees it: shaped like the <audio> element it already
// drives (src, paused, currentTime, duration, play, pause, the same events),
// so the queue, the restore after a reload and the played counts work the
// same over both. What the element has no word for comes as events of its
// own: "started" (a song began sounding, with its format and its way to the
// device), "advance" (the next song began by itself, gapless) and "fallback"
// (the native player could not play it: the embedded output takes over).
// See RECORD/2026-08-11.musikmatch-rust-migration.WIP.md (E5).

import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { PcmFormat, Route } from "../helpers/output";
import type { Transition } from "../types";

/**
 * A song for the player, and its key: a file of an open root (on a phone, a phone folder's, its
 * tree's `content://` address as the root), or on a phone a server's song by its URL.
 */
export type NativeTrack = { root?: string; path?: string; url?: string; key: string };

/** What sounds: its format and where it goes. */
export type Sounding = { key: string; codec: string; format: PcmFormat; route: Route };

type NativeEvent =
  | { event: "started"; key: string; codec: string; format: PcmFormat; route: Route; duration: number | null }
  | { event: "ended"; key: string }
  | { event: "failed"; key: string; message: string };

type Status = { key: string | null; playing: boolean; position: number };

/** How often the position is asked for while it plays, in milliseconds. */
const POLL = 200;
/** A spectrum answer this old (ms) is not shown: while playing, one comes every few tens of ms. */
const STALE_MS = 1000;

export class NativeAudio extends EventTarget {
  paused = true;
  duration = Number.NaN;
  readyState = 0;
  /** What sounds now; null until a song starts. */
  sounding: Sounding | null = null;
  #track: NativeTrack | null = null;
  #next: NativeTrack | null = null;
  #position = 0;
  /**
   * The load under way: true once the app has the song, false if it could not get it. On a phone a server's
   * song is loaded only once the server answers, and what is asked of it meanwhile (to play, to go to
   * a second, what follows it) waits: told at once, it went to the song before, and the new one then
   * came paused, with the page saying that it played.
   */
  #loading: Promise<boolean> = Promise.resolve(false);
  #timer: ReturnType<typeof setInterval> | null = null;
  #bins: Uint8Array<ArrayBuffer> | null = null;
  #rate = 0;
  #asked = 0;
  /** When the last answer came (Date.now()): one older than STALE_MS is the last song's, not this one's. */
  #answeredAt = 0;
  /** Whether a spectrum call is on its way. */
  #asking = false;

  constructor() {
    super();
    void listen<NativeEvent>("audio", (event) => this.#heard(event.payload));
  }

  /** The track loaded, as a string (empty: none), as the element's `src`. */
  get src(): string {
    return this.#track ? (this.#track.url ?? `${this.#track.root}\n${this.#track.path}`) : "";
  }

  get currentTime(): number {
    return this.#position;
  }

  set currentTime(seconds: number) {
    this.#position = seconds;
    void this.#loaded().then((here) => {
      if (here) void invoke("audio_seek", { seconds }).catch(() => undefined);
    });
    this.dispatchEvent(new Event("timeupdate"));
  }

  /** How one song follows another (crates/audio's `Transition`): from the next one. */
  setTransition(way: Transition, seconds: number): void {
    void invoke("audio_transition", { transition: way === "crossfade" ? { kind: way, seconds } : { kind: way } }).catch(() => undefined);
  }

  /** Loads a track, paused, at its start. */
  open(track: NativeTrack): void {
    this.#track = track;
    this.#next = null;
    this.#position = 0;
    this.duration = Number.NaN;
    this.readyState = 0;
    this.paused = true;
    this.sounding = null;
    this.#stopPolling();
    this.#loading = invoke("audio_load", { root: track.root, path: track.path, url: track.url, key: track.key, at: 0, play: false }).then(
      () => true,
      (error: unknown) => {
        if (this.#track === track) this.#fail(track.key, error);
        return false;
      }
    );
  }

  /** Waits for the song loaded now to be with the app: false when another took its place, or none (it failed, it was let go). */
  async #loaded(): Promise<boolean> {
    const track = this.#track;
    if (!track) return false;
    return (await this.#loading) && this.#track === track;
  }

  async play(): Promise<void> {
    if (!this.#track) return;
    this.paused = false;
    // Paused again, or another song chosen, while it loaded: not played.
    if (!(await this.#loaded()) || this.paused) return;
    await invoke("audio_play");
    if (this.paused) return;
    this.dispatchEvent(new Event("play"));
    this.#startPolling();
  }

  pause(): void {
    if (this.paused) return;
    this.paused = true;
    void invoke("audio_pause").catch(() => undefined);
    this.#stopPolling();
    this.dispatchEvent(new Event("pause"));
  }

  /** `removeAttribute("src")`, as on the element: stops, and lets the device go. */
  removeAttribute(name: string): void {
    if (name !== "src" || !this.#track) return;
    this.#track = null;
    this.#next = null;
    this.paused = true;
    this.sounding = null;
    this.#stopPolling();
    void invoke("audio_stop").catch(() => undefined);
    this.dispatchEvent(new Event("emptied"));
  }

  /** The song to follow the one loaded without a gap (null: none). */
  setNext(track: NativeTrack | null): void {
    if (track?.key === this.#next?.key && track?.path === this.#next?.path && track?.root === this.#next?.root && track?.url === this.#next?.url) return;
    this.#next = track;
    void this.#loaded().then((here) => {
      if (!here || this.#next !== track) return;
      const next = track ? { root: track.root, path: track.path, url: track.url, key: track.key } : { root: null, path: null, url: null, key: null };
      void invoke("audio_next", next).catch(() => undefined);
    });
  }

  /** The spectrum of what the device took last, and its rate; asks for the next one, one call at a time (as lib/phone-audio.ts). */
  spectrum(): { bins: Uint8Array<ArrayBuffer>; rate: number } | null {
    const now = Date.now();
    if (!this.paused && !this.#asking && now - this.#asked > 25) {
      this.#asked = now;
      this.#asking = true;
      void invoke<{ bins: number[]; rate: number } | null>("audio_spectrum")
        .then((answer) => {
          // None: nothing plays.
          this.#bins = answer ? new Uint8Array(answer.bins) : null;
          if (answer) this.#rate = answer.rate;
          this.#answeredAt = Date.now();
        })
        .catch(() => undefined)
        .finally(() => {
          this.#asking = false;
        });
    }
    // An answer from before a pause or a stop is not shown when the music starts again: none until
    // the next comes.
    return this.#bins && now - this.#answeredAt < STALE_MS ? { bins: this.#bins, rate: this.#rate } : null;
  }

  #fail(key: string, error: unknown): void {
    const message = error instanceof Error ? error.message : typeof error === "object" && error && "message" in error ? String(error.message) : String(error);
    this.dispatchEvent(new CustomEvent("fallback", { detail: { key, message } }));
  }

  #heard(event: NativeEvent): void {
    const track = this.#track;
    if (!track) return;
    if (event.event === "started") {
      if (event.key !== track.key) {
        if (this.#next?.key !== event.key) return;
        // The next song started by itself: it is the one loaded now.
        this.#track = this.#next;
        this.#next = null;
        this.#position = 0;
        this.dispatchEvent(new CustomEvent("advance", { detail: event.key }));
      }
      this.duration = event.duration ?? Number.NaN;
      this.readyState = 4;
      this.sounding = { key: event.key, codec: event.codec, format: event.format, route: event.route };
      this.dispatchEvent(new CustomEvent("started", { detail: this.sounding }));
      this.dispatchEvent(new Event("durationchange"));
      this.dispatchEvent(new Event("canplay"));
    } else if (event.event === "ended" && event.key === track.key) {
      this.paused = true;
      this.#stopPolling();
      if (Number.isFinite(this.duration)) this.#position = this.duration;
      this.dispatchEvent(new Event("ended"));
    } else if (event.event === "failed" && (event.key === track.key || event.key === this.#next?.key)) {
      if (event.key === this.#next?.key) {
        this.#next = null;
        return;
      }
      this.#fail(event.key, event.message);
    }
  }

  #startPolling(): void {
    this.#stopPolling();
    this.#timer = setInterval(() => {
      void invoke<Status>("audio_status")
        .then((status) => {
          if (status.key && status.key === this.#track?.key && !this.paused) {
            this.#position = status.position;
            this.dispatchEvent(new Event("timeupdate"));
          }
        })
        .catch(() => undefined);
    }, POLL);
  }

  #stopPolling(): void {
    if (this.#timer) clearInterval(this.#timer);
    this.#timer = null;
  }
}
