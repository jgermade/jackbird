// The audio: one Audio element, owned here rather than by any view, so the
// faceplate, the album sheet and whatever comes next all drive the same
// player. It plays the queue in `playback`, each track from the root it
// belongs to (a queue spans the open roots), and writes back whether it
// plays, where it is and how long the track is. It plays the file itself
// (the root's source: lib/sources/), not a copy of its bytes, and opens it again when it is
// rewritten (see refresh). The queue's actions (play next, add, move,
// remove…) are here too; their list logic is helpers/queue.ts. On the desktop it may play through
// the app's native output (E5, lib/native-audio.ts); on a phone, through the phone's native player
// (E6b, lib/phone-audio.ts), handed the queue's next tracks ahead so it goes on in the background.

import { $batch, $computed, $reactive, $toRaw } from "jq79";
import {
  addTo,
  clearPlayed as clearBeforeCurrent,
  clearUpcoming as clearAfterCurrent,
  dropItems,
  hasQueued,
  jumpTo,
  markQueued,
  moveTo,
  playFrom,
  playNextIn,
  queuedCount,
  removeAt,
  replaceWith,
  restoreQueue,
  shuffleUpcoming,
  type QueuePosition
} from "../helpers/queue";
import { bufferedTo, rangesOf } from "../helpers/buffered";
import { isOrderOf, nextIndex, nextRepeat, previousIndex, shuffledOrder, upcoming as upcomingIndices, type PlayMode } from "../helpers/order";
import { fileUrl } from "../helpers/output";
import { formatDuration } from "../helpers/format";
import { codecFamily, codecLabel, type CodecFamily } from "../helpers/formats";
import { countsAsPlayed } from "../helpers/plays";
import { parsePlaybackState } from "../helpers/session";
import { DISPLAY_BANDS, SPECTRUM_DECIBELS, SPECTRUM_FFT, SPECTRUM_RANGE, SPECTRUM_SMOOTHING, SPECTRUM_TILT, foldBands, spectrumBands } from "../helpers/spectrum";
import { streamInfo, streamInfoNeeds, type StreamInfo } from "../helpers/stream-info";
import type { MediaHandle, PlaybackQueue, QueueItem, RootWorkspace, Track } from "../types";
import { NativeAudio, type Sounding } from "./native-audio";
import { PhoneAudio, phoneAudioAvailable, type PhoneSong } from "./phone-audio";
import { TwinAudio } from "./twin-audio";
import { preferences } from "./preferences";
import { coverDataUrlNow } from "./covers";
import { output } from "./output";
import { mirror, mirroredSpectrum, sendCommand } from "./mirror";
import { played } from "./mine";
import { t } from "./i18n";
import { library } from "./library";
import { Opaque } from "./opaque";
import { playback } from "./playback";
import { ui } from "./ui";
import { SESSION_KEYS, readSession, writeSession } from "./storage";

/** The current track of the queue, as the display shows it; null when nothing is queued. */
export type NowPlaying = {
  /** Root and track id: what a reload is keyed on. */
  key: string;
  rootId: string;
  trackId: string;
  relativePath: string;
  title: string;
  artist: string;
  /** 1-based position in the queue, and the queue's length. */
  position: number;
  total: number;
  sourceLabel: string;
  /** The file's date as the library knows it: a save changes it. */
  lastModified?: number;
};

/**
 * A track of a root by its id: among those it shows, else among those of an iPod's other library
 * (`shelved`, W7), so a song playing from it goes on being known after the switch.
 */
export function trackIn(root: Pick<RootWorkspace, "tracks" | "shelved"> | undefined, trackId: string): Track | undefined {
  return root?.tracks.find((one) => one.id === trackId) ?? root?.shelved?.find((one) => one.id === trackId);
}

export const nowPlaying = $computed((): NowPlaying | null => {
  const queue = playback.queue;
  const item = queue?.items[playback.index];
  if (!queue || !item) {
    return null;
  }
  const track = trackIn(library.roots.find((root) => root.id === item.rootId), item.trackId);
  if (!track) {
    return null;
  }
  return {
    key: keyOf(item),
    rootId: item.rootId,
    trackId: track.id,
    relativePath: track.relativePath,
    title: track.metadata.title || track.name,
    artist: track.metadata.artist,
    position: playback.index + 1,
    total: queue.items.length,
    sourceLabel: queue.sourceLabel,
    lastModified: track.lastModified
  };
});

/**
 * Whether a failed `play()` was only interrupted (a pause, or another track,
 * before it started): not an error to show.
 */
function interrupted(error: unknown): boolean {
  return error instanceof DOMException && error.name === "AbortError";
}

/** What a track of the queue is keyed on: its root and its id. */
function keyOf(item: QueueItem): string {
  return `${item.rootId}:${item.trackId}`;
}

/** One track of the queue, as its dialog lists it. */
export type QueueEntry = {
  index: number;
  title: string;
  artist: string;
  album: string;
  /** Its length ("3:41"), and the family of its codec, whose colour the length takes. */
  duration: string;
  codec: CodecFamily;
  /** The open root it is in. */
  rootLabel: string;
  /** Its cover, as the library holds it (lib/covers.ts's coverSrc draws it); null without one. */
  cover: string | null;
  /** Its part of the queue: played, playing, queued on purpose, or suggested. */
  state: "played" | "current" | "queued" | "suggested";
  /** No longer in the library (removed from it since it was queued). */
  missing: boolean;
};

/** The queue's heading: where it comes from (or "Queue"). */
export function queueTitle(): string {
  return playback.queue?.sourceLabel || t("queue.title");
}

/** The line above the queue's heading: "Queue · 3 of 12" (or "Queue"). */
export function queueEyebrow(): string {
  const queue = playback.queue;
  return queue && queue.items.length > 0 ? t("queue.eyebrow", { position: playback.index + 1, total: queue.items.length }) : t("queue.title");
}

/** The queue's tracks for its dialog, boxed (see Opaque): read `.value.data` in views. */
export const queueEntries = $computed((): Opaque<QueueEntry[]> => {
  const queue = playback.queue;
  if (!queue) {
    return new Opaque([]);
  }
  const roots = new Map(library.roots.map((root) => [root.id, root]));
  const index = playback.index;
  return new Opaque(
    queue.items.map((item, at) => {
      const root = roots.get(item.rootId);
      const track = trackIn(root, item.trackId);
      return {
        index: at,
        title: track ? track.metadata.title || track.name : item.trackId.split("/").pop() || item.trackId,
        artist: track?.metadata.artist ?? "",
        album: track?.metadata.album ?? "",
        duration: track ? formatDuration(track.audio?.durationMs) : "",
        codec: track ? codecFamily(codecLabel(track.relativePath, track.audio)) : "other",
        rootLabel: root?.label ?? "",
        cover: track?.metadata.coverDataUrl ?? null,
        state: at < index ? "played" : at === index ? "current" : item.queued ? "queued" : "suggested",
        missing: !track
      };
    })
  );
});

// The browser's player: two elements, one holding the next song ahead (gapless, crossfade:
// lib/twin-audio.ts). The analyser reads them only when their media is not cross-origin, as it is
// from the desktop app's asset protocol on Windows and its local server on Linux (E4-D5): asked for
// with CORS (twin-audio.ts), those allow it; a blob: URL in the browser is same-origin anyway.
const embedded: TwinAudio | null = typeof Audio === "function" ? new TwinAudio() : null;
// The desktop app's native player (E5), shaped like the element; it plays the desktop's own
// folders' tracks unless the embedded output is chosen.
const native: NativeAudio | null = output.available && embedded ? new NativeAudio() : null;
// The phone's native player (E6b), shaped like the element too: on a phone it plays every track,
// and the queue's next ones are handed to it ahead, so it goes on with the app in the background.
const phone: PhoneAudio | null = phoneAudioAvailable && embedded ? new PhoneAudio() : null;
/** The element that plays the loaded track: the embedded one, the desktop's native one or the phone's. */
let audio: TwinAudio | NativeAudio | PhoneAudio | null = phone ?? embedded;
/** A track after the loaded one, as handed to a native player to follow by itself. */
type Ahead = { key: string; rootId: string; relativePath: string; lastModified?: number; media: MediaHandle };
/** The tracks handed ahead: the next one to the desktop's player and the browser's (gapless, crossfade), up to PHONE_AHEAD to the phone's. */
let upcoming: Ahead[] = [];
/** How many tracks after the loaded one the phone's player is given. */
const PHONE_AHEAD = 50;

// Bookkeeping, not state: which track the element holds, where its file is,
// the file it opened, and the date the library gave it then.
let loadedKey: string | null = null;
let loaded: { rootId: string; relativePath: string; lastModified?: number } | null = null;
/** The load whose play was counted (F3). */
let countedFor: { rootId: string; relativePath: string; lastModified?: number } | null = null;
let media: MediaHandle | null = null;

// After a reload: the track to come back to, where in it, and whether it was
// playing (see restorePlayback). Taken by the load of that track.
let resumeAt: { key: string; position: number; play: boolean } | null = null;
// A track to load without playing it: the first one added to an empty queue,
// or the one that became current when the current one left the queue while
// the music was paused. Taken by the load of that track.
let startPaused: string | null = null;
// When the first interaction after a blocked restart played the music: the
// ▶ that interaction may have been must not pause it again at once.
let resumedAt = 0;

/**
 * Plays on the first click or key anywhere: what is left when the browser
 * does not let a page start sound by itself after a reload.
 */
function resumeOnFirstInteraction(element: TwinAudio): void {
  const events = ["pointerdown", "keydown"] as const;
  const resume = () => {
    events.forEach((type) => document.removeEventListener(type, resume, true));
    if (element.src && element.paused) {
      resumedAt = Date.now();
      void element.play().catch(() => undefined);
    }
  };
  events.forEach((type) => document.addEventListener(type, resume, true));
}

// The spectrum: the element routed through an analyser on its way to the
// speakers, built on the first play that finds the context running (made on
// the person's gestures: see wakeAudioOnGestures) and resumed on each one. Once routed, the
// element sounds only through the context, so a context that cannot be made
// leaves the element as it was. The context runs at the device's own rate
// (one resampling, as the element alone; forcing one would add another) and
// with the latency meant for music: larger buffers, fewer dropouts.
let context: AudioContext | null = null;
let analyser: AnalyserNode | null = null;
let bins: Uint8Array<ArrayBuffer> | null = null;

/** The context, made on the first call (none where the browser has no Web Audio). */
function audioContext(): AudioContext | null {
  if (!context && typeof AudioContext === "function") {
    try {
      context = new AudioContext({ latencyHint: "playback" });
    } catch {
      return null;
    }
  }
  return context;
}

/**
 * Safari lets a context start only inside a click or a key, not in the `play` event that comes after
 * the file has loaded: made then, it stays suspended, and the element routed through it is silent.
 * So it is made, and woken again (Safari also suspends it when another app takes the sound), on each
 * of the person's gestures. Chrome and Firefox allow it later as well.
 */
function wakeAudioOnGestures(): void {
  if (typeof document === "undefined") return;
  const wake = () => {
    const made = audioContext();
    if (made && made.state !== "running") void made.resume().catch(() => undefined);
  };
  for (const type of ["pointerdown", "keydown", "touchend"] as const) document.addEventListener(type, wake, true);
}
wakeAudioOnGestures();

function routeThroughAnalyser(element: TwinAudio): void {
  const made = audioContext();
  if (!made) return;
  if (made.state === "suspended") {
    void made.resume().catch(() => undefined);
  }
  if (analyser) return;
  // Routed through a context that is not running, the element would play in silence: it is left as
  // it is (no spectrum) until a play finds the context running.
  if (made.state !== "running") return;
  try {
    const node = made.createAnalyser();
    node.fftSize = SPECTRUM_FFT;
    node.smoothingTimeConstant = SPECTRUM_SMOOTHING;
    // Headroom for the bass (see SPECTRUM_DECIBELS); crates/audio's spectrum spans the same.
    node.minDecibels = SPECTRUM_DECIBELS.min;
    node.maxDecibels = SPECTRUM_DECIBELS.max;
    element.route(made, node);
    node.connect(made.destination);
    analyser = node;
    bins = new Uint8Array(node.frequencyBinCount);
  } catch {
    return;
  }
}

/**
 * What the music sounds like now, in `bands` levels from 0 to 1, low
 * frequencies first (see spectrumBands); `null` before the first play, or
 * where the browser has no Web Audio.
 */
export function readSpectrum(bands: number): number[] | null {
  // The landing page's phone, following its windows: what they hear.
  if (mirror.following) {
    const heard = mirroredSpectrum();
    return heard ? spectrumBands(heard.bins, bands, heard.rate, SPECTRUM_RANGE, SPECTRUM_TILT) : null;
  }
  if (phone && audio === phone) {
    const heard = phone.spectrum();
    return heard ? spectrumBands(heard.bins, bands, heard.rate, SPECTRUM_RANGE, SPECTRUM_TILT) : null;
  }
  if (native && audio === native) {
    const heard = native.spectrum();
    return heard ? spectrumBands(heard.bins, bands, heard.rate, SPECTRUM_RANGE, SPECTRUM_TILT) : null;
  }
  if (!analyser || !bins || !context) {
    return null;
  }
  analyser.getByteFrequencyData(bins);
  return spectrumBands(bins, bands, context.sampleRate, SPECTRUM_RANGE, SPECTRUM_TILT);
}

/**
 * The playing row's bars (`bars` levels, low first) on the display's scale: the display's bands,
 * folded (see foldBands); `null` as readSpectrum.
 */
export function readRowSpectrum(bars: number): number[] | null {
  const levels = readSpectrum(DISPLAY_BANDS);
  return levels ? foldBands(levels, bars) : null;
}

/** The spectrum's raw levels and their rate, for a frame that follows this one (lib/mirror.ts). */
export function spectrumBins(): { bins: Uint8Array; rate: number } | null {
  if (native && audio === native) {
    const heard = native.spectrum();
    return heard ? { bins: Uint8Array.from(heard.bins), rate: heard.rate } : null;
  }
  if (!analyser || !bins || !context || audio !== embedded) return null;
  analyser.getByteFrequencyData(bins);
  return { bins: bins.slice(), rate: context.sampleRate };
}

function release(): void {
  media?.release();
  media = null;
}

let refreshing = false;

/**
 * Opens the loaded track's file again, at the same second and playing if it
 * was, when it changed since it was opened: the browser stops reading a file
 * once it is rewritten (a save, another program), and the element then waits
 * for ever, without an error. Nothing when it did not change, unless `force`
 * (the file was renamed: the old one is gone).
 */
async function refresh(force = false): Promise<void> {
  const key = loadedKey;
  const target = loaded;
  const opened = media;
  if (!audio || !key || !target || !opened || refreshing) {
    return;
  }
  const root = $toRaw(library).roots.find((item) => item.id === target.rootId);
  if (!root) {
    return;
  }
  refreshing = true;
  try {
    if (!force && !(await opened.changed())) {
      return;
    }
    const next = await root.source.openMedia(target.relativePath);
    if (loadedKey !== key || media !== opened) {
      next.release();
      return;
    }
    const position = audio.currentTime;
    const playing = !audio.paused;
    media = next;
    setSource(next, key);
    audio.currentTime = position;
    opened.release();
    if (playing) {
      await audio.play();
    }
  } catch (error) {
    if (loadedKey === key) {
      playback.error = error instanceof Error ? error.message : t("playback.loadFailed");
    }
  } finally {
    refreshing = false;
  }
}

/**
 * Gives the loaded track's media to the element that is to play it: the native player for a
 * desktop folder's track (unless the embedded output is chosen), else the embedded element.
 */
/**
 * What the loaded track's audio is (codec, rate, depth or bitrate), read from the start of its
 * file once it is loaded: the display shows it with the song (the faceplate's format). `key` is
 * the track it was read for; `info` stays null until it is read, or when it cannot be.
 */
export const stream = $reactive({ key: null as string | null, info: null as StreamInfo | null });

/** The most a file is read for it: an MP3's tag with a large cover in front of its audio. */
const STREAM_HEAD_MAX = 16 * 1024 * 1024;

/** Reads the start of the track at `url`, as much as streamInfo needs, and keeps what it says. */
async function learnStream(key: string, url: string): Promise<void> {
  stream.key = key;
  stream.info = null;
  try {
    const reader = (await fetch(url)).body?.getReader();
    if (!reader) return;
    const chunks: Uint8Array[] = [];
    let length = 0;
    let need = 10;
    while (length < need) {
      const { done, value } = await reader.read();
      if (done || !value) break;
      chunks.push(value);
      length += value.length;
      if (need === 10 && length >= 10) need = Math.min(STREAM_HEAD_MAX, streamInfoNeeds(join(chunks, length)));
    }
    void reader.cancel().catch(() => undefined);
    if (stream.key === key) stream.info = streamInfo(join(chunks, length));
  } catch {
    // Not readable from here (a phone's file:// URL): the native player says what it plays.
  }
}

function join(chunks: Uint8Array[], length: number): Uint8Array {
  if (chunks.length === 1) return chunks[0];
  const all = new Uint8Array(length);
  let at = 0;
  for (const chunk of chunks) {
    all.set(chunk, at);
    at += chunk.length;
  }
  return all;
}

function setSource(opened: MediaHandle, key: string): void {
  const target = phone ?? (native && opened.native && output.kind !== "embedded" ? native : embedded);
  if (!target) return;
  if (audio !== target && audio) {
    const was = audio;
    audio = target;
    was.pause();
    was.removeAttribute("src");
  }
  audio = target;
  if (target === phone) {
    phone.open(songOf(opened, key));
  } else if (target === native && opened.native) {
    native.open({ ...opened.native, key });
  } else if (embedded) {
    embedded.src = opened.url;
  }
  output.sounding = null;
  if (stream.key !== key) void learnStream(key, opened.url);
}

/** A track as the phone's player takes it: its media URL, and what the lock screen shows. */
function songOf(opened: MediaHandle, key: string): PhoneSong {
  const [rootId, ...rest] = key.split(":");
  const trackId = rest.join(":");
  const track = trackIn(
    $toRaw(library).roots.find((root) => root.id === rootId),
    trackId
  );
  const metadata = track?.metadata;
  return {
    key,
    // A file of the phone's own folders (E6b-D9) is read by the player itself; a server's by its URL.
    url: opened.native ? fileUrl(opened.native.root, opened.native.path) : opened.url,
    title: metadata?.title || track?.name || trackId.split("/").pop() || trackId,
    artist: metadata?.artist ?? "",
    album: metadata?.album ?? "",
    // The phone's player takes the picture whole (lib/covers.ts keeps it once, by reference).
    cover: coverDataUrlNow(metadata?.coverDataUrl ?? null)
  };
}

/** The queue's tracks after the loaded one, up to `count`, opened: what a native player is handed ahead. */
async function openAhead(count: number): Promise<Ahead[] | null> {
  const { queue, index } = $toRaw(playback);
  const roots = $toRaw(library).roots;
  const items = queue ? upcomingIndices(index, queue.items.length, playMode(), queuedCount({ queue, index })).slice(0, count).map((at) => queue.items[at]) : [];
  const opened = await Promise.all(
    items.map(async (item): Promise<Ahead | null> => {
      const root = roots.find((one) => one.id === item.rootId);
      const track = trackIn(root, item.trackId);
      if (!root || !track) return null;
      const media = await root.source.openMedia(track.relativePath).catch(() => null);
      return media ? { key: keyOf(item), rootId: item.rootId, relativePath: track.relativePath, lastModified: track.lastModified, media } : null;
    })
  );
  // The queue moved on meanwhile: what was opened is no longer what follows.
  if ($toRaw(playback).queue !== queue || $toRaw(playback).index !== index) return null;
  // Up to the first that could not be opened: the queue stops there, and the page takes it up.
  const end = opened.indexOf(null);
  return (end < 0 ? opened : opened.slice(0, end)) as Ahead[];
}

/**
 * Tells the native player the tracks after the loaded one, so it goes on by itself: the desktop's
 * the next one (gapless), when it is a file it can open too; the phone's up to PHONE_AHEAD of them.
 */
async function sendNext(): Promise<void> {
  if (phone && audio === phone) {
    const ahead = await openAhead(PHONE_AHEAD);
    if (!ahead || audio !== phone) return;
    upcoming = ahead;
    phone.setUpcoming(ahead.map((one) => songOf(one.media, one.key)));
    return;
  }
  if (embedded && audio === embedded) {
    // As it always was, nothing is loaded ahead.
    if (preferences.transition === "normal") {
      upcoming = [];
      embedded.setNext(null);
      return;
    }
    const [ahead] = (await openAhead(1)) ?? [];
    if (audio !== embedded) return;
    // A queue of one repeating: the same song again, which the loaded element plays (`ended`).
    if (!ahead || ahead.key === loadedKey) {
      upcoming = [];
      embedded.setNext(null);
      return;
    }
    if (upcoming[0]?.key === ahead.key) {
      ahead.media.release();
      return;
    }
    upcoming[0]?.media.release();
    upcoming = [ahead];
    embedded.setNext({ url: ahead.media.url, key: ahead.key });
    return;
  }
  if (!native) return;
  const { queue, index } = $toRaw(playback);
  const after = queue ? upcomingIndices(index, queue.items.length, playMode(), queuedCount({ queue, index }))[0] : undefined;
  const item = after === undefined ? undefined : queue?.items[after];
  const root = item ? $toRaw(library).roots.find((one) => one.id === item.rootId) : undefined;
  const track = item ? trackIn(root, item.trackId) : undefined;
  if (audio !== native || !item || !root || !track) {
    upcoming = [];
    native.setNext(null);
    return;
  }
  const key = keyOf(item);
  if (upcoming[0]?.key === key) return;
  const media = await root.source.openMedia(track.relativePath).catch(() => null);
  if (!media?.native || audio !== native) return;
  upcoming = [{ key, rootId: item.rootId, relativePath: track.relativePath, lastModified: track.lastModified, media }];
  native.setNext({ ...media.native, key });
}

/** Loads and plays the current track, unless it is the one already loaded. */
async function load(current: NowPlaying | null): Promise<void> {
  const key = current?.key ?? null;
  // A frame that follows another one's player plays nothing itself (lib/mirror.ts).
  if (!audio || mirror.following) {
    return;
  }
  if (key === loadedKey) {
    // The same track, saved or found changed since: its file may be new.
    if (current && loaded && current.lastModified !== loaded.lastModified) {
      loaded.lastModified = current.lastModified;
      void refresh();
    }
    return;
  }
  loadedKey = key;
  loaded = current ? { rootId: current.rootId, relativePath: current.relativePath, lastModified: current.lastModified } : null;
  audio.pause();
  audio.removeAttribute("src");
  release();
  playback.position = 0;
  playback.duration = 0;
  playback.buffered = 0;
  playback.error = null;

  if (!current) {
    playback.loading = false;
    playback.playing = false;
    return;
  }

  playback.loading = true;
  try {
    const root = $toRaw(library).roots.find((item) => item.id === current.rootId);
    if (!root) {
      throw new Error(t("playback.folderGone"));
    }
    const opened = await root.source.openMedia(current.relativePath);
    if (loadedKey !== key) {
      opened.release();
      return;
    }
    media = opened;
    setSource(opened, current.key);
    void sendNext();
    const resume = resumeAt?.key === key ? resumeAt : null;
    resumeAt = null;
    if (resume) {
      // Back after a reload: at the same second, playing if it was.
      audio.currentTime = resume.position;
      playback.position = resume.position;
      if (resume.play) {
        try {
          await audio.play();
        } catch (error) {
          if (!(error instanceof DOMException && error.name === "NotAllowedError")) throw error;
          if (embedded && audio === embedded) resumeOnFirstInteraction(embedded);
        }
      }
      return;
    }
    if (startPaused === key) {
      startPaused = null;
      return;
    }
    await audio.play();
  } catch (error) {
    if (loadedKey === key && !interrupted(error)) {
      playback.error = error instanceof Error ? error.message : t("playback.loadFailed");
      playback.playing = false;
    }
  } finally {
    if (loadedKey === key) {
      playback.loading = false;
    }
  }
}

/** The element's events, heard only while it is the one playing the loaded track. */
function wire(element: TwinAudio | NativeAudio | PhoneAudio): void {
  element.addEventListener("play", () => {
    if (element !== audio) return;
    if (element === embedded) routeThroughAnalyser(embedded);
    playback.playing = true;
  });
  element.addEventListener("pause", () => {
    if (element !== audio) return;
    playback.playing = false;
  });
  element.addEventListener("ended", () => {
    if (element !== audio) return;
    // Repeating one (or the whole of a queue of one): the same track again, from its start.
    const total = $toRaw(playback).queue?.items.length ?? 0;
    const after = nextIndex(playback.index, total, playMode(), queuedCount(position()));
    if (after === playback.index && (playback.repeat === "one" || (playback.repeat === "all" && total > 0))) {
      element.currentTime = 0;
      void element.play().catch(() => undefined);
      return;
    }
    playback.playing = false;
    if (after !== playback.index) goTo(after);
  });
  element.addEventListener("timeupdate", () => {
    if (element !== audio) return;
    playback.position = element.currentTime;
    // A play of the family library's counts once (F3).
    if (loaded && countedFor !== loaded && countsAsPlayed(element.currentTime, element.duration)) {
      countedFor = loaded;
      played(loaded.rootId, loaded.relativePath);
    }
  });
  element.addEventListener("durationchange", () => {
    if (element !== audio) return;
    playback.duration = Number.isFinite(element.duration) ? element.duration : 0;
  });
  // How far the track is buffered (an element that reads it as it streams; a native player has none).
  if ("buffered" in element) {
    const buffer = () => {
      if (element !== audio) return;
      playback.buffered = bufferedTo(rangesOf(element.buffered), element.currentTime, element.duration);
    };
    for (const type of ["progress", "timeupdate", "durationchange", "seeked"] as const) element.addEventListener(type, buffer);
  }
  // Waiting for data for two seconds while it should play: the file may have
  // been rewritten by another program, which nothing here has noticed yet.
  let stalled: ReturnType<typeof setTimeout> | null = null;
  const settle = () => {
    if (stalled) clearTimeout(stalled);
    stalled = null;
  };
  element.addEventListener("waiting", () => {
    if (element !== audio) return;
    settle();
    stalled = setTimeout(() => {
      stalled = null;
      if (!element.paused && element.readyState < HTMLMediaElement.HAVE_FUTURE_DATA) {
        void refresh();
      }
    }, 2000);
  });
  for (const type of ["playing", "canplay", "pause", "emptied"] as const) {
    element.addEventListener(type, settle);
  }
}

/** A player's own events: what sounds, the next track started by itself, and a track it cannot play. */
function wireNative(element: NativeAudio | PhoneAudio | TwinAudio): void {
  element.addEventListener("started", (event) => {
    if (element === audio) {
      output.sounding = (event as CustomEvent<Sounding>).detail;
      // The native player plays again: what made an earlier song fall back is past.
      output.fallback = "";
    }
  });
  // The next track began by itself (gapless on the desktop; on a phone, perhaps in the background,
  // or from the lock screen): it is the loaded one now, and the queue moves on to it.
  element.addEventListener("advance", (event) => {
    const key = (event as CustomEvent<string>).detail;
    const { queue, index } = $toRaw(playback);
    const at = queue ? (upcomingIndices(index, queue.items.length, playMode(), queuedCount({ queue, index })).find((place) => keyOf(queue.items[place]) === key) ?? -1) : -1;
    const taken = upcoming.findIndex((one) => one.key === key);
    if (element !== audio || taken < 0 || at < 0) return;
    const next = upcoming[taken];
    upcoming = upcoming.slice(taken + 1);
    // The browser's song fading out still reads its media: released once it is let go.
    if (element === embedded) {
      const ending = media;
      media = null;
      embedded.whenEnded(() => ending?.release());
    } else {
      release();
    }
    media = next.media;
    loadedKey = key;
    loaded = { rootId: next.rootId, relativePath: next.relativePath, lastModified: next.lastModified };
    playback.position = 0;
    goTo(at);
    // The desktop's player has only the next one: it is given the one after. The phone's has the
    // rest, topped up once half of them are played (if the page can reach the instance now).
    if (element !== phone || upcoming.length < PHONE_AHEAD / 2) void sendNext();
  });
  // The native player could not play it (its format, the device): the embedded output takes over, where it was.
  element.addEventListener("fallback", (event) => {
    const { key, message } = (event as CustomEvent<{ key: string; message: string }>).detail;
    if (element !== audio || key !== loadedKey || !media || !embedded) return;
    const position = element.currentTime;
    const play = !element.paused;
    audio = embedded;
    element.removeAttribute("src");
    output.sounding = null;
    output.fallback = message;
    embedded.src = media.url;
    if (position > 0) embedded.currentTime = position;
    if (play) {
      void embedded.play().catch((error: unknown) => {
        if (!interrupted(error)) playback.error = error instanceof Error ? error.message : t("playback.loadFailed");
      });
    }
  });
}

/**
 * Plays the loaded track again in the output now chosen, from where it was and playing if it
 * was (the person switched between the embedded and the native output, or chose another device
 * while the embedded output was playing a song the native one could not open).
 */
function switchOutput(): void {
  if (phone) return;
  const current = $toRaw(nowPlaying).value;
  const target = native && output.kind !== "embedded" ? native : embedded;
  if (!audio || !current || !loadedKey || audio === target) return;
  resumeAt = { key: loadedKey, position: audio.currentTime, play: !audio.paused };
  loadedKey = null;
  void load(current);
}

if (embedded) {
  wire(embedded);
  wireNative(embedded);
  if (native) {
    wire(native);
    wireNative(native);
  }
  if (phone) {
    wire(phone);
    wireNative(phone);
  }
  // Once per change of the queue: a queue and its index are written together, in one $batch
  // (playQueue, apply, lib/mirror.ts), so the track is worked out once, never the old index's in
  // the new queue.
  nowPlaying.$on("value", () => void load($toRaw(nowPlaying).value), { immediate: true });
  if (native) {
    output.$on("kind", switchOutput);
    // Another device: the native player moves to it by itself, but a song the embedded output took
    // over (one the native player could not open) is given back to it, on that device.
    output.$on("device", switchOutput);
  }
  // The queue changed around the loaded track: the player's next ones may have too.
  let nextQueued = false;
  playback.$on("queue", () => {
    if (nextQueued) return;
    nextQueued = true;
    queueMicrotask(() => {
      nextQueued = false;
      void sendNext();
    });
  });
  // How one song follows another, told to each player (helpers/transition.ts); the browser's next
  // song is loaded ahead, or forgotten.
  const tellTransition = () => {
    const way = preferences.transition;
    const seconds = preferences.crossfadeSeconds;
    embedded.configure(way, seconds);
    native?.setTransition(way, seconds);
    if (phone) phone.setTransition(way, seconds);
    void sendNext();
  };
  tellTransition();
  preferences.$on("transition", tellTransition);
  preferences.$on("crossfadeSeconds", tellTransition);
}

/**
 * Plays `queue` from its `index`-th track; when that track is the one loaded
 * (paused, say, after it was added to an empty queue), it resumes.
 */
export function playQueue(queue: PlaybackQueue, index: number): void {
  startPaused = null;
  // One change: the track loads once, never the old index's in the new queue.
  $batch(() => {
    playback.queue = queue;
    playback.index = index;
  });
  if (mirror.following) {
    sendCommand("play");
    return;
  }
  const item = queue.items[index];
  if (audio && audio.src && audio.paused && item && keyOf(item) === loadedKey) {
    void audio.play().catch((error: unknown) => {
      if (!interrupted(error)) playback.error = error instanceof Error ? error.message : t("playback.loadFailed");
    });
  }
}

function position(): QueuePosition {
  const { queue, index } = $toRaw(playback);
  return { queue, index };
}

/**
 * Puts a new position in place; `paused`: its current track loads without
 * playing. A paused start still pending for the same current track stays
 * (two quick additions to an empty queue must not start the music).
 */
function apply(next: QueuePosition, paused = false): void {
  const item = next.queue?.items[next.index];
  const key = item ? keyOf(item) : null;
  if (paused && key) {
    startPaused = key;
  } else if (startPaused !== key) {
    startPaused = null;
  }
  $batch(() => {
    playback.queue = next.queue;
    playback.index = next.index;
  });
}

/**
 * Tracks to play right after the current one. With nothing queued they
 * become the queue, `sourceLabel` its name, and the first loads paused:
 * nothing starts by itself.
 */
export function playNext(items: QueueItem[], sourceLabel: string): void {
  const was = position();
  apply(playNextIn(was, items, sourceLabel), !was.queue);
}

/**
 * Tracks as the queue, suggested (as a disc played is, not queued on purpose), `sourceLabel` its
 * name, the first loaded paused: nothing starts by itself (the landing page's demo).
 */
export function cueTracks(items: QueueItem[], sourceLabel: string): void {
  if (items.length > 0) apply(replaceWith(items, 0, sourceLabel), true);
}

/** Tracks at the end of the queue; with nothing queued, as `playNext`. */
export function addToQueue(items: QueueItem[], sourceLabel: string): void {
  const was = position();
  apply(addTo(was, items, sourceLabel), !was.queue);
}

/** Removes the queue's `at`-th track; not the current one. */
export function removeFromQueue(at: number): void {
  apply(removeAt(position(), at));
}

/**
 * Moves the queue's `from`-th track to `to`; the current one keeps playing. `queued`, when given:
 * it is queued on purpose there, or suggested.
 */
export function moveInQueue(from: number, to: number, queued?: boolean): void {
  apply(moveTo(position(), from, to, queued));
}

/** The queue's `at`-th track (one after the current) queued on purpose, or suggested, where it is. */
export function markInQueue(at: number, queued: boolean): void {
  apply(markQueued(position(), at, queued));
}

/**
 * The queue's `at`-th track current, the queue put in order around it (helpers/queue.ts jumpTo):
 * the queue and the index written together, the queue only when it changed.
 */
function goTo(at: number): void {
  const was = position();
  const next = jumpTo(was, at);
  $batch(() => {
    if (next.queue !== was.queue) playback.queue = next.queue;
    if (next.index !== playback.index) playback.index = next.index;
  });
}

/**
 * A disc (a folder, a playlist) to play from its `at`-th track, waiting for the person's answer:
 * the queue holds tracks put there on purpose, and starting the disc would replace it.
 */
let waiting: { items: QueueItem[]; at: number; label: string } | null = null;
/** Saving the queue as a playlist, to replace it with the disc waiting once saved. */
let replaceOnSave = false;

/**
 * Plays `items` (a disc, a folder, a playlist) from the `at`-th, in place of the queue: that track
 * plays, the ones after it are suggested, the ones before it are left out. A queue holding tracks
 * put there on purpose is not replaced at once: the person is asked (views/replace-queue-dialog.html).
 */
export function playTracks(items: QueueItem[], at: number, label: string): void {
  if (at < 0 || at >= items.length) return;
  if (hasQueued(position())) {
    waiting = { items, at, label };
    replaceOnSave = false;
    ui.replaceQueue = true;
    return;
  }
  const next = replaceWith(items, at, label);
  if (next.queue) playQueue(next.queue, next.index);
}

/** The person's answer about the disc waiting: keep the queue, or replace it (once saved, or now); `null` changes nothing. */
export function answerReplace(choice: "keep" | "save" | "replace" | null): void {
  ui.replaceQueue = false;
  const disc = waiting;
  if (!disc || choice === null) {
    waiting = null;
    return;
  }
  if (choice === "save") {
    // Kept until the playlist is saved (queueSaved), or its dialog closed unsaved (queueNotSaved).
    replaceOnSave = true;
    return;
  }
  waiting = null;
  const next = choice === "keep" ? playFrom(position(), disc.items, disc.at, disc.label) : replaceWith(disc.items, disc.at, disc.label);
  if (next.queue) playQueue(next.queue, next.index);
}

/** The queue was saved as a playlist (lib/playlists.ts): a disc waiting for it now replaces it. */
export function queueSaved(): void {
  const disc = replaceOnSave ? waiting : null;
  replaceOnSave = false;
  waiting = null;
  if (!disc) return;
  const next = replaceWith(disc.items, disc.at, disc.label);
  if (next.queue) playQueue(next.queue, next.index);
}

/** The playlist dialog closed without saving: a disc waiting for it does not play. */
export function queueNotSaved(): void {
  if (!replaceOnSave) return;
  replaceOnSave = false;
  waiting = null;
}

/** Removes every track after the current one. */
export function clearUpcoming(): void {
  apply(clearAfterCurrent(position()));
}

/** Removes every track before the current one. */
export function clearPlayed(): void {
  apply(clearBeforeCurrent(position()));
}

/** Empties the queue, for a new one: the music stops. */
export function clearQueue(): void {
  apply({ queue: null, index: 0 });
}

/**
 * Follows tracks of `rootId` renamed (`renames`: old id to new id): the
 * queue keeps them, and the one loaded carries on from its new path, at the
 * same second. Call it in the same moment the library takes the new ids, so
 * the player never sees the track missing.
 */
export function followRename(rootId: string, renames: ReadonlyMap<string, string>): void {
  const queue = $toRaw(playback).queue;
  if (queue && queue.items.some((item) => item.rootId === rootId && renames.has(item.trackId))) {
    playback.queue = {
      ...queue,
      items: queue.items.map((item) => (item.rootId === rootId && renames.has(item.trackId) ? { rootId, trackId: renames.get(item.trackId) as string } : item))
    };
  }
  const trackId = loaded?.rootId === rootId && loadedKey ? loadedKey.slice(rootId.length + 1) : null;
  const renamed = trackId ? renames.get(trackId) : undefined;
  if (loaded && renamed) {
    loadedKey = keyOf({ rootId, trackId: renamed });
    loaded.relativePath = renamed;
    if (startPaused === keyOf({ rootId, trackId: trackId as string })) {
      startPaused = loadedKey;
    }
    void refresh(true);
  }
}

/** Plays the queue's `at`-th track; the current one pauses or resumes. */
export function playAt(at: number): void {
  const { queue, index } = $toRaw(playback);
  if (!queue || at < 0 || at >= queue.items.length) {
    return;
  }
  if (at === index) {
    togglePlay();
    return;
  }
  startPaused = null;
  goTo(at);
}

/**
 * Takes out of the queue the tracks `gone` matches (a closed root's, tracks
 * removed from the library). If the current one goes, the next one left
 * becomes current, playing if the music was.
 */
export function dropFromQueue(gone: (item: QueueItem) => boolean): void {
  const dropped = dropItems(position(), gone);
  if (dropped.queue === $toRaw(playback).queue && !dropped.currentGone) {
    return;
  }
  apply({ queue: dropped.queue, index: dropped.index }, dropped.currentGone && !$toRaw(playback).playing);
}

/** Pauses or resumes the loaded track. */
/** Moves the loaded track to `seconds` (the display's meter: a tap or a drag, its arrows), whatever plays it. */
export function seekTo(seconds: number): void {
  const duration = playback.duration;
  if (!audio || !loadedKey || !(duration > 0)) return;
  const at = Math.min(duration, Math.max(0, seconds));
  audio.currentTime = at;
  playback.position = at;
}

export function togglePlay(): void {
  if (mirror.following) {
    sendCommand("toggle");
    return;
  }
  if (!audio?.src) {
    // Still loading a track meant to start paused: it plays once loaded.
    startPaused = null;
    return;
  }
  if (Date.now() - resumedAt < 1000) {
    // This press already resumed the music (resumeOnFirstInteraction).
    return;
  }
  if (audio.paused) {
    void audio.play().catch((error: unknown) => {
      if (!interrupted(error)) playback.error = error instanceof Error ? error.message : t("playback.loadFailed");
    });
  } else {
    audio.pause();
  }
}

/** Plays the loaded track (or the one loading, once it is in): a following frame's play (lib/mirror.ts). */
export function resume(): void {
  startPaused = null;
  if (audio?.src && audio.paused) {
    void audio.play().catch((error: unknown) => {
      if (!interrupted(error)) playback.error = error instanceof Error ? error.message : t("playback.loadFailed");
    });
  }
}

/** A frame that was to follow another one plays by itself after all: the current track loads, paused. */
export function playHere(): void {
  const current = $toRaw(nowPlaying).value;
  if (current) startPaused = current.key;
  void load(current);
}

/**
 * The order the queue plays in now: repeat, and shuffle with its order, made again (the track
 * playing first) when the queue has changed under it.
 */
function playMode(): PlayMode {
  const total = $toRaw(playback).queue?.items.length ?? 0;
  if (playback.shuffle && !isOrderOf($toRaw(playback).order, total)) playback.order = shuffledOrder(total, playback.index);
  return { repeat: playback.repeat, shuffle: playback.shuffle, order: $toRaw(playback).order };
}

/** The keys' next and previous: a track always changes (repeating one, they go round as repeating all does). */
function keyMode(): PlayMode {
  const mode = playMode();
  return mode.repeat === "one" ? { ...mode, repeat: "all" } : mode;
}

export function next(): void {
  const total = $toRaw(playback).queue?.items.length ?? 0;
  goTo(nextIndex(playback.index, total, keyMode(), queuedCount(position())));
}

export function previous(): void {
  const total = $toRaw(playback).queue?.items.length ?? 0;
  goTo(previousIndex(playback.index, total, keyMode()));
}

/** Whether the next key has a track to go to, and the previous one. */
export function hasNext(): boolean {
  const total = playback.queue?.items.length ?? 0;
  return total > 0 && nextIndex(playback.index, total, keyMode(), queuedCount(position())) !== playback.index;
}
export function hasPrevious(): boolean {
  const total = playback.queue?.items.length ?? 0;
  return total > 0 && previousIndex(playback.index, total, keyMode()) !== playback.index;
}

/** The repeat key: off, this track, the whole queue. What a native player was handed ahead follows. */
export function turnRepeat(): void {
  playback.repeat = nextRepeat(playback.repeat);
  void sendNext();
}

/**
 * The shuffle key, an action (the owner, 2026-11-25): what is left in the queue mixed, all of it
 * queued now and the queue no longer named after its list (helpers/queue.ts `shuffleUpcoming`).
 * Each press mixes again; no mode is left on (`playback.shuffle` stays off, its order empty).
 */
export function shuffleQueue(): void {
  const next = shuffleUpcoming(position());
  $batch(() => {
    playback.shuffle = false;
    playback.order = [];
  });
  apply(next);
  void sendNext();
}

/** The music as it is now, for this tab to come back to after a reload. */
function savePlayback(): void {
  const { queue, index, playing } = $toRaw(playback);
  if (!queue) {
    writeSession(SESSION_KEYS.playback, "");
    return;
  }
  // A track still coming back after a reload is where it is coming back to.
  const position = resumeAt ? resumeAt.position : audio && audio.src ? audio.currentTime : $toRaw(playback).position;
  writeSession(SESSION_KEYS.playback, JSON.stringify({ queue, index, position, playing }));
}

/**
 * Comes back to the music saved before a reload, once the roots have
 * reopened: the same queue and track, at the same second, playing again if it
 * was (see load). Tracks of roots that did not reopen leave the queue; nothing
 * comes back when the current track's root did not.
 */
export function restorePlayback(): void {
  const saved = parsePlaybackState(readSession(SESSION_KEYS.playback));
  const back = saved && restoreQueue(saved, new Set($toRaw(library).roots.map((root) => root.id)));
  if (!saved || !back?.queue) {
    return;
  }
  resumeAt = { key: keyOf(back.queue.items[back.index]), position: saved.position, play: saved.playing };
  playQueue(back.queue, back.index);
}

/**
 * Keeps the music saved for this tab: when the queue, the track or the state
 * changes, every second while it plays, and when the page goes away. Start it
 * after restorePlayback, or it would save over what is to be restored.
 */
export function keepPlaybackSaved(): void {
  let last = 0;
  playback.$effect(() => {
    // Read, so the effect wakes on each.
    void playback.queue;
    void playback.index;
    void playback.playing;
    savePlayback();
  });
  for (const element of [embedded, native, phone]) {
    element?.addEventListener("timeupdate", () => {
      if (element === audio && Date.now() - last > 1000) {
        last = Date.now();
        savePlayback();
      }
    });
  }
  window.addEventListener("pagehide", savePlayback);
}
