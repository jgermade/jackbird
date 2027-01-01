// The shared queue on an Android phone (Q5 of ROADMAP/2026-12-24/shared-queue.md): played by the
// phone's native player (lib/phone-audio.ts), handed the song and those after it, so it goes on with
// the screen off or another app in front, when the page may not be able to ask for the next one.
// What others change meanwhile (a skip, a pause) is applied when the page hears of it, at the latest
// back on screen: better out of step than stopped. lib/shared-listening.ts decides what to play.

import { caughtUp, songsAfter, strayed, whenEnded, whenJoining, whenTold, type Step } from "../helpers/shared-listening.ts";
import type { SharedQueue, SharedSong } from "../helpers/shared-queue.ts";
import { positionAt } from "../helpers/shared-queue.ts";
import { PhoneAudio, type PhoneSong } from "./phone-audio.ts";

/** How many songs after the one playing the phone is given. */
const AHEAD = 50;

/** What it needs of the page, and what it tells it. */
export type PhoneHost = {
  /** The queue as last told, and how far this machine's clock is behind the service's. */
  queue(): { queue: SharedQueue | null; offset: number };
  url(song: SharedSong): Promise<string | null>;
  /** The line under the song on the lock screen. */
  album(): string;
  /** The song it plays (null: none), whether sound comes out, and whether it was paused on this phone. */
  changed(state: { song: SharedSong | null; sounding: boolean; held: boolean }): void;
  /** A song could not be heard here. */
  failed(song: SharedSong): void;
  /** One's own music took the player. */
  displaced(): void;
};

const keyOf = (song: SharedSong): string => `shared:${song.id}`;

export class SharedPhone {
  #audio = new PhoneAudio();
  #host: PhoneHost;
  #on = false;
  #song: SharedSong | null = null;
  /** The songs handed to the player, to know the one it says it goes on to. */
  #handed: SharedSong[] = [];
  /** Paused on this phone (the notification, a headset, a DAC that blinked), not for everyone. */
  #held = false;
  /** Which of the songs asked for is the last: another's addresses, come later, are let go. */
  #turn = 0;
  /** The same of the songs handed ahead. */
  #handing = 0;

  constructor(host: PhoneHost) {
    this.#host = host;
    const audio = this.#audio;
    audio.addEventListener("play", () => {
      if (!this.#on) return;
      const held = this.#held;
      this.#held = false;
      this.#say();
      // Played again from the notification: its song goes on, or the queue's if that one is over.
      if (held) this.told();
    });
    audio.addEventListener("pause", () => {
      if (!this.#on || !this.#song) return;
      if (this.#now().queue?.paused == null) this.#held = true;
      this.#say();
    });
    audio.addEventListener("advance", (event) => {
      const key = (event as CustomEvent<string>).detail;
      const song = this.#handed.find((one) => keyOf(one) === key);
      if (!this.#on || !song) return;
      this.#song = song;
      this.#say();
      if (!this.#back()) void this.#handAhead();
    });
    audio.addEventListener("ended", () => {
      const { queue, position } = this.#now();
      if (this.#on && this.#song) this.#apply(whenEnded(queue, this.#song.id, position));
    });
    audio.addEventListener("fallback", () => {
      const song = this.#song;
      if (this.#on && song) this.#lost(song);
    });
    audio.addEventListener("displaced", () => {
      if (this.#on) host.displaced();
    });
  }

  /** Whether it has a song (one that could not be heard is not kept). */
  get playing(): boolean {
    return this.#song !== null;
  }

  /** Joins at the second the queue is at; also, a phone paused here or silent, again. */
  join(): void {
    this.#on = true;
    this.#held = false;
    const { queue, position } = this.#now();
    this.#apply(whenJoining(queue, position));
  }

  /** The queue told, or the phone back on screen. Paused on this phone, it stays so. */
  told(): void {
    if (!this.#on || this.#held || this.#back()) return;
    const { queue, position } = this.#now();
    this.#apply(whenTold(queue, this.#song?.id ?? null, position));
  }

  leave(): void {
    this.#on = false;
    this.#held = false;
    this.#silence();
  }

  set muted(muted: boolean) {
    this.#audio.muted = muted;
  }

  /** The queue by the service's clock now, and where its song is. */
  #now(): { queue: SharedQueue | null; position: number } {
    const { queue: known, offset } = this.#host.queue();
    const now = Date.now();
    const queue = caughtUp(known, now + offset);
    return { queue, position: queue ? positionAt(queue, offset, now) : 0 };
  }

  /** Skipped ahead by the notification's ⏭: back to the song the others hear. */
  #back(): boolean {
    const { queue, position } = this.#now();
    if (!strayed(queue, this.#song?.id ?? null, position)) return false;
    this.#apply(whenJoining(queue, position));
    return true;
  }

  #say(): void {
    this.#host.changed({ song: this.#song, sounding: this.#song !== null && !this.#audio.paused, held: this.#held });
  }

  #silence(): void {
    this.#turn += 1;
    this.#song = null;
    this.#handed = [];
    this.#audio.removeAttribute("src");
    this.#say();
  }

  /** Its song cannot be heard. The player is left as it is: stopped, Android may not let it start again from the background. */
  #lost(song: SharedSong): void {
    this.#turn += 1;
    this.#song = null;
    this.#say();
    this.#host.failed(song);
  }

  #apply(step: Step): void {
    if (step.kind === "silent") this.#silence();
    else if (step.kind === "play") void this.#play(step.song, step.at);
    else {
      this.#sound();
      void this.#handAhead();
    }
  }

  async #play(song: SharedSong, at: number): Promise<void> {
    const turn = (this.#turn += 1);
    const asked = Date.now();
    this.#song = song;
    this.#say();
    const made = await this.#phoneSong(song);
    if (turn !== this.#turn) return;
    if (!made) return this.#lost(song);
    this.#handed = [];
    this.#audio.open(made);
    // At the second the queue is at now, not when its address was asked for.
    if (at > 0) this.#audio.currentTime = (at + Date.now() - asked) / 1000;
    // The ones after it before it plays: the phone may go to the background at any time.
    await this.#handAhead();
    if (turn === this.#turn) this.#sound();
  }

  /** Plays, or not, as the queue says: paused for everyone, or not. */
  #sound(): void {
    const song = this.#song;
    if (!song || this.#held) return;
    if (this.#now().queue?.paused != null) {
      this.#audio.pause();
      this.#say();
    } else if (this.#audio.paused) {
      void this.#audio.play().catch(() => {
        if (this.#on && this.#song === song) this.#lost(song);
      });
    }
  }

  /** Gives the player the songs after its own, as the queue has them now. */
  async #handAhead(): Promise<void> {
    const mine = this.#song;
    if (!mine) return;
    const turn = this.#turn;
    const handing = (this.#handing += 1);
    const songs = songsAfter(this.#now().queue, mine.id, AHEAD);
    const made = await Promise.all(songs.map((song) => this.#phoneSong(song)));
    // Another song, or another queue, meanwhile.
    if (turn !== this.#turn || handing !== this.#handing || this.#song !== mine) return;
    const end = made.indexOf(null);
    this.#handed = end < 0 ? songs : songs.slice(0, end);
    this.#audio.setUpcoming(made.slice(0, this.#handed.length) as PhoneSong[]);
  }

  async #phoneSong(song: SharedSong): Promise<PhoneSong | null> {
    const url = await this.#host.url(song).catch(() => null);
    return url ? { key: keyOf(song), url, title: song.title || song.path.split("/").pop() || "", artist: song.artist, album: this.#host.album() } : null;
  }
}
