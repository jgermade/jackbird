// What is playing: the queue, the position in it, whether audio runs, and
// where in the track it is. lib/player.ts drives the audio and writes here.

import { $reactive } from "jq79";
import type { Repeat } from "./ui-engine/library-wire";
import type { PlaybackQueue } from "../types";

export const playback = $reactive({
  queue: null as PlaybackQueue | null,
  index: 0,
  playing: false,
  /** Seconds into the current track, and its length (0 until known). */
  position: 0,
  duration: 0,
  /** The second the buffer reaches, while the track streams (0 when unknown; the length when whole). */
  buffered: 0,
  /** The track comes from a server and the page's element reads it: its buffer is shown even once whole. */
  streams: false,
  loading: false,
  error: null as string | null,
  /** Repeat: off, the whole queue, or one track (the engine's: crates/ui-engine/src/domain/order.rs). */
  repeat: "off" as Repeat
});
