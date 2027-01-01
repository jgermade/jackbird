// Listening to the family's shared queue on this device (Q3 of ROADMAP/2026-12-24/shared-queue.md):
// in step, loosely, as helpers/shared-listening.ts decides: told the queue (lib/shared-queue.ts),
// or its song ended, the device keeps on, plays a song from a point, or is silent. It never waits
// to be told and never corrects inside a song. Its own Audio element, apart from the player's
// (lib/player.ts): joining pauses one's own music, and playing one's own music leaves. The next
// song is fetched ahead in a second element, which becomes the playing one when its turn comes.
// Pausing, muting and the volume of this device are its own; pausing for everyone is the queue's.
// On an Android phone the phone's native player plays it instead, in the background too
// (lib/shared-phone.ts); the volume there is the phone's own keys'.

import { $reactive, $toRaw } from "jq79";
import { positionAt, type SharedQueue, type SharedSong } from "../helpers/shared-queue";
import { songAhead, whenEnded, whenJoining, whenTold, type Step } from "../helpers/shared-listening";
import { t } from "./i18n";
import { phoneAudioAvailable } from "./phone-audio";
import { playback } from "./playback";
import { togglePlay } from "./player";
import { onSharedQueue, sharedMediaUrl, sharedQueue } from "./shared-queue";
import { SharedPhone } from "./shared-phone";

export const listening = $reactive({
  /** Whether the phone's native player plays it: its volume is the phone's. */
  phone: phoneAudioAvailable,
  /** Whether this device listens to the shared queue. */
  on: false,
  /** The song it plays (null: silent, waiting to be told one). */
  song: null as SharedSong | null,
  /** Whether sound comes out: it plays, not paused for everyone, not waiting. */
  sounding: false,
  /** Paused on this phone alone (its notification, a headset): it goes on when asked. */
  held: false,
  muted: false,
  /** This device's volume, 0 to 1. */
  volume: 1,
  error: ""
});

/** How long a device that could not fetch its song waits before trying the queue's again. */
const RETRY = 5_000;
let retry: ReturnType<typeof setTimeout> | null = null;

/**
 * Silent after a song could not be fetched (a phone between networks, a slow tunnel): tries the
 * song the queue is at, at its second, every RETRY, rather than waiting for the next song, which
 * may be minutes away. With the service out of reach the queue it knows has run out, and nothing
 * is asked.
 */
function retryLater(): void {
  if (retry) clearTimeout(retry);
  retry = setTimeout(() => {
    retry = null;
    if (!listening.on || playing || phone?.playing) return;
    if (phone) phone.join();
    else void apply(whenJoining(queueNow(), position()));
    retryLater();
  }, RETRY);
}

/** The song on the lock screen and in the system's controls; pausing there stops listening here. */
function showSong(song: SharedSong | null): void {
  const session = typeof navigator === "undefined" ? undefined : navigator.mediaSession;
  if (!session || typeof MediaMetadata === "undefined") return;
  try {
    session.metadata = song ? new MediaMetadata({ title: song.title || song.path.split("/").pop() || "", artist: song.artist, album: t("sharedQueue.title") }) : null;
    session.setActionHandler("pause", song ? () => leaveShared() : null);
  } catch {
    // A browser that does not know the action.
  }
}

/** An element and the song it holds. */
type Held = { element: HTMLAudioElement; song: SharedSong };

let playing: Held | null = null;
let joinedAt = 0;

/** How long after joining one's own music is taken to be still pausing, not started again. */
const SETTLING = 2_000;
let ahead: Held | null = null;

const queueNow = (): SharedQueue | null => $toRaw(sharedQueue).queue;
const position = (): number => {
  const queue = queueNow();
  return queue ? positionAt(queue, sharedQueue.offset, Date.now()) : 0;
};

/** The phone's native player, where there is one: it plays the queue in place of the elements. */
const phone: SharedPhone | null = phoneAudioAvailable
  ? new SharedPhone({
      queue: () => ({ queue: queueNow(), offset: sharedQueue.offset }),
      url: sharedMediaUrl,
      album: () => t("sharedQueue.title"),
      changed({ song, sounding, held }) {
        listening.song = song;
        listening.sounding = sounding;
        listening.held = held;
        if (sounding) listening.error = "";
      },
      failed(song) {
        listening.error = song.title || song.path;
        retryLater();
      },
      displaced: () => leaveShared()
    })
  : null;

function element(): HTMLAudioElement {
  const made = new Audio();
  made.preload = "auto";
  made.addEventListener("ended", () => {
    if (playing?.element === made) void apply(whenEnded(queueNow(), playing.song.id, position()));
  });
  made.addEventListener("error", () => {
    if (playing?.element !== made) return;
    // A song that cannot be heard here (the service out of reach, a file it cannot read): silent
    // until told the next, which comes when the song's time is up or when the service is reached
    // again. Going on through the list would pass every song over while the network is out.
    listening.error = playing.song.title || playing.song.path;
    void apply({ kind: "silent" }).then(retryLater);
  });
  made.addEventListener("playing", () => {
    if (playing?.element !== made) return;
    listening.sounding = true;
    listening.error = "";
  });
  made.addEventListener("pause", () => {
    if (playing?.element === made) listening.sounding = false;
  });
  // One's own music started: the shared queue is left. Not in the moment after joining, while
  // one's own music, paused by joining, may still say it plays.
  made.addEventListener("timeupdate", () => {
    if (playing?.element === made && $toRaw(playback).playing && Date.now() - joinedAt > SETTLING) leaveShared();
  });
  return made;
}

function drop(held: Held | null): void {
  if (!held) return;
  held.element.pause();
  held.element.removeAttribute("src");
  held.element.load();
}

/**
 * Puts the element at `at` ms, once it knows the song's length if it does not yet: on a slow
 * network, at the second the song is at when it comes in, not when it was asked for. A song
 * played from its start starts there.
 */
function seek(target: HTMLAudioElement, at: number): void {
  if (at <= 0) return;
  if (target.readyState >= 1) {
    target.currentTime = at / 1000;
    return;
  }
  const asked = Date.now();
  const src = target.src;
  target.addEventListener(
    "loadedmetadata",
    () => {
      // Another song took the element meanwhile: this point was the other's.
      if (target.src === src) target.currentTime = (at + Date.now() - asked) / 1000;
    },
    { once: true }
  );
}

/** Sounds, or not, as the queue says: paused for everyone, or not. */
function sound(): void {
  if (!playing) return;
  playing.element.muted = listening.muted;
  playing.element.volume = listening.volume;
  if (queueNow()?.paused) {
    playing.element.pause();
    return;
  }
  void playing.element.play().catch((error: unknown) => {
    // A browser that asks for a touch first: the view's key plays it.
    if ((error as { name?: string })?.name !== "AbortError") listening.sounding = false;
  });
}

/**
 * Whether an element can play what it holds: not failed, and with something of it in (one asked
 * while the service was out of reach may never have started, and never say it failed).
 */
const healthy = (held: Held | null): boolean => !!held && !held.element.error && held.element.readyState > 0;

/** Fetches the song after the one playing ahead of time, in the second element. */
async function fetchAhead(): Promise<void> {
  const next = songAhead(queueNow(), playing?.song.id ?? null);
  if (!next || (ahead?.song.id === next.id && healthy(ahead))) return;
  const url = await sharedMediaUrl(next);
  if (!url || !listening.on || songAhead(queueNow(), playing?.song.id ?? null)?.id !== next.id) return;
  const held = ahead ?? { element: element(), song: next };
  held.song = next;
  held.element.src = url;
  held.element.load();
  ahead = held;
}

async function apply(step: Step): Promise<void> {
  if (!listening.on) return;
  if (step.kind === "keep" && playing && !healthy(playing)) {
    // Its song never came in (the service was out of reach): fetched again, at the second the
    // queue is at when it is the song playing, else from its start.
    step = { kind: "play", song: playing.song, at: playing.song.id === queueNow()?.songs[0]?.id ? position() : 0 };
  }
  if (step.kind === "keep") {
    sound();
    void fetchAhead();
    return;
  }
  if (step.kind === "silent") {
    drop(playing);
    playing = null;
    listening.song = null;
    listening.sounding = false;
    return;
  }
  const { song, at } = step;
  listening.song = song;
  let next: Held;
  if (ahead?.song.id === song.id && healthy(ahead)) {
    // Fetched ahead: it becomes the playing one, and the old one waits for the next song.
    next = ahead;
    ahead = playing;
    drop(ahead);
  } else {
    const url = await sharedMediaUrl(song);
    if (!url || listening.song?.id !== song.id) return;
    next = playing ?? { element: element(), song };
    next.element.src = url;
    next.element.load();
  }
  next.song = song;
  playing = next;
  showSong(song);
  seek(next.element, at);
  sound();
  void fetchAhead();
}

onSharedQueue((queue) => {
  if (!listening.on) return;
  // One's own music started while this device was silent: it is not drowned by the queue's.
  if (!queue || ($toRaw(playback).playing && Date.now() - joinedAt > SETTLING)) {
    leaveShared();
    return;
  }
  if (phone) phone.told();
  else void apply(whenTold(queue, playing?.song.id ?? null, position()));
});

/** This device listens to the shared queue, from the second it is at. One's own music pauses. */
export function joinShared(): void {
  if ($toRaw(playback).playing) togglePlay();
  listening.on = true;
  listening.error = "";
  joinedAt = Date.now();
  if (phone) phone.join();
  else void apply(whenJoining(queueNow(), position()));
}

/** This device stops listening to the shared queue. */
export function leaveShared(): void {
  if (retry) clearTimeout(retry);
  retry = null;
  listening.on = false;
  listening.held = false;
  phone?.leave();
  showSong(null);
  listening.song = null;
  listening.sounding = false;
  drop(playing);
  drop(ahead);
  playing = null;
  ahead = null;
}

/** Mutes this device, or not: the queue goes on. */
export function muteShared(muted: boolean): void {
  listening.muted = muted;
  if (phone) phone.muted = muted;
  if (playing) playing.element.muted = muted;
}

/** This device's volume, 0 to 1. */
export function setSharedVolume(volume: number): void {
  listening.volume = Math.min(1, Math.max(0, volume));
  if (playing) playing.element.volume = listening.volume;
}

/** Plays what the browser would not start by itself (it asks for a touch first), or what was paused on this phone. */
export function soundShared(): void {
  if (phone) phone.join();
  else sound();
}

// One's own music started in jackbird's own player, not the phone's, which then does not say it
// was displaced: the shared queue is left, as with the elements (`timeupdate` above).
if (phone) {
  playback.$on("playing", () => {
    if (listening.on && $toRaw(playback).playing && Date.now() - joinedAt > SETTLING) leaveShared();
  });
}

// Back on screen (a phone's browser may have slept, its events late): the queue as it is now.
// The network back: a device silent for want of its song tries again at once.
if (typeof window !== "undefined") {
  window.addEventListener("online", () => {
    if (!listening.on) return;
    if (phone) {
      if (!phone.playing) phone.join();
    } else if (!playing) void apply(whenJoining(queueNow(), position()));
  });
}
if (typeof document !== "undefined") {
  document.addEventListener("visibilitychange", () => {
    if (document.visibilityState !== "visible" || !listening.on) return;
    if (phone) phone.told();
    else void apply(whenTold(queueNow(), playing?.song.id ?? null, position()));
  });
}
