/**
 * The tag engine on a whole file in memory, giving the module only the parts
 * it asks for (E2b of RECORD/2026-08-11.musikmatch-rust-migration.WIP.md,
 * 2026-11-08 03:10): the last bytes and a head that grow as `layout` asks,
 * then the tags alone, to read or to write. The audio never enters the
 * module. Over any `Engine`, so the tests drive it without the app's loader.
 *
 * The module reads and writes a file's bytes from where its tags start
 * (`layout.tags.start`): its first bytes, but for an MPEG-4 file whose tags
 * follow its audio, where they are the bytes after it
 * (RECORD/2026-11-28.aac-m4a.WIP.md, N).
 */
import { AUDIO_PROBE, FIRST_HEAD, TAIL_LEN, type WireEdit, type WireLayout, type WireLayoutAnswer, type WireTags } from "../../helpers/tagwire.ts";
import { TagError } from "./error.ts";
import type { Engine } from "./wasm.ts";

/** The bytes a read gives the module, from `tags.start`: the tags and, from the file's start, a little past the audio's start for its length and rates. */
const readRange = (layout: WireLayout, length: number): { start: number; end: number } =>
  layout.tags.start > 0 ? layout.tags : { start: 0, end: Math.min(length, Math.max(layout.tags.end, layout.audio.start + AUDIO_PROBE)) };

/**
 * How many steps a file's layout may take. Each head is at least twice the last
 * (a FLAC file with many large pictures would otherwise take one per block),
 * so even a 4 GB file is known in fewer: more is a file that keeps asking.
 */
const MAX_STEPS = 24;

/** A file whose layout keeps asking, or asks again for what it has. */
const notFound = (): TagError => new TagError("unreadable", "where its tags are cannot be found");

/** What follows an answer of `layout`: the layout, or the longer head or tail to give it. */
type Step = { known: WireLayout } | { head: number } | { tail: number };

/** The step after `answer`, given a head of `given` bytes and a tail of `tailLength`; a file that asks again for what it has is unreadable. */
function nextStep(answer: WireLayoutAnswer, given: number, tailLength: number, length: number): Step {
  if ("known" in answer) return answer;
  if ("needTail" in answer) {
    if (answer.needTail > tailLength && answer.needTail <= length) return { tail: answer.needTail };
  } else if (answer.needHead > given && answer.needHead <= length) {
    return { head: Math.min(length, Math.max(answer.needHead, given * 2)) };
  }
  throw notFound();
}

/** Where a file's tags and audio are. */
export function layoutOf(engine: Engine, bytes: Uint8Array): WireLayout {
  const length = bytes.length;
  let tail = bytes.subarray(Math.max(0, length - TAIL_LEN));
  let given = Math.min(FIRST_HEAD, length);
  for (let step = 0; step < MAX_STEPS; step += 1) {
    const next = nextStep(engine.layout(bytes.subarray(0, given), tail, length), given, tail.length, length);
    if ("known" in next) return next.known;
    if ("tail" in next) tail = bytes.subarray(length - next.tail);
    else given = next.head;
  }
  throw notFound();
}

/**
 * A file's tags from a `Blob` (a `File` on a drive), reading only its first and last bytes as
 * `layout` asks for them, never the audio: the web's iPod in its Rockbox library (W7,
 * RECORD/2026-11-14.ipod-sync.WIP.md), whose files are read over USB. Null for a file the engine
 * gives no format to.
 */
export async function readBlob(engine: Engine, blob: Blob): Promise<WireTags | null> {
  const length = blob.size;
  const bytesOf = async (start: number, end: number): Promise<Uint8Array> => new Uint8Array(await blob.slice(start, end).arrayBuffer());
  let tail = await bytesOf(Math.max(0, length - TAIL_LEN), length);
  let head = await bytesOf(0, Math.min(FIRST_HEAD, length));
  for (let step = 0; step < MAX_STEPS; step += 1) {
    const next = nextStep(engine.layout(head, tail, length), head.length, tail.length, length);
    if ("tail" in next) {
      tail = await bytesOf(length - next.tail, length);
    } else if ("head" in next) {
      head = await bytesOf(0, next.head);
    } else {
      const layout = next.known;
      if (!layout.format) return null;
      const { start, end } = readRange(layout, length);
      // The tags after the audio: the tail asked for holds them.
      if (start > 0) return engine.read(tail.subarray(tail.length - (length - start)), layout);
      if (head.length < end) head = await bytesOf(0, end);
      return engine.read(head.subarray(0, end), layout);
    }
  }
  throw notFound();
}

/** A file's tags, the module given only them. */
export function readOf(engine: Engine, bytes: Uint8Array, layout: WireLayout): WireTags {
  const { start, end } = readRange(layout, bytes.length);
  return engine.read(bytes.subarray(start, end), layout);
}

/** The file `edit` makes: the file's own bytes with the module's new tags in place of its old ones; the same bytes when nothing changes. */
export function writeOf(engine: Engine, bytes: Uint8Array, layout: WireLayout, edit: WireEdit): Uint8Array {
  const { start, end } = layout.tags;
  const tags = bytes.subarray(start, end);
  const splice = engine.write(tags, layout, edit);
  if (splice.replace.start !== start || splice.replace.end !== end) {
    throw new TagError("refused-audio", "the engine's splice does not replace the tags it was given");
  }
  if (splice.with.length === tags.length && splice.with.every((byte, at) => byte === tags[at])) {
    return bytes;
  }
  const out = new Uint8Array(bytes.length - tags.length + splice.with.length);
  out.set(bytes.subarray(0, start));
  out.set(splice.with, start);
  out.set(bytes.subarray(end), start + splice.with.length);
  return out;
}
