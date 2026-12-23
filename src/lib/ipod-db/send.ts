/**
 * Sending to an iPod as WebAssembly: the glue over `crates/ipod-send-wasm`'s exports, written by
 * hand as `./wasm.ts` is (RECORD/2026-12-23.ipod-web-writing.WIP.md, B2 and B3). One send at a
 * time lives in the module between calls: `writable`, `open`, `add` for each song, `remove`,
 * `stage` (what to write), `book` for a nano's library, then `close`. Requests and answers are
 * `./wire.ts`'s bytes, or JSON. The module is built by `scripts/build-wasm.mjs` into `./send.wasm`,
 * and is loaded only to send.
 */

import { readLibrary, WireReader, WireWriter, writeDrive, writeRows, type LibraryPlan, type LibraryRows, type SendDrive } from "./wire.ts";

type Exports = {
  memory: WebAssembly.Memory;
  send_input(length: number): number;
  send_writable(): number;
  send_open(): number;
  send_add(): number;
  send_remove(): number;
  send_stage(): number;
  send_book(): number;
  send_close(): number;
  send_output_ptr(): number;
  send_output_len(): number;
  send_release(): void;
};

/** A moment as the iPod keeps it: seconds since 1970, and the local offset from UTC then, in seconds. */
export type Stamp = { unix: number; offset: number };

/** A moment, from milliseconds since 1970, with this machine's offset then. */
export const stampOf = (ms: number): Stamp => ({ unix: Math.floor(ms / 1000), offset: -new Date(ms).getTimezoneOffset() * 60 });

/** Whether an iPod can be written, and why not. */
export type Writable = { writable: true } | { writable: false; reason: string };

/** An iPod opened to send to. */
export type Opened = {
  /** "signed": an `iTunesCDB` with a library (the nanos 5G to 7G); "plain": an `iTunesDB`. */
  kind: "signed" | "plain";
  signature: "hash72" | "hashAB" | "hash58" | "none";
  /** The cover sizes it shows. */
  formats: { id: number; width: number; height: number }[];
  /** How many songs it had. */
  songs: number;
};

/** A song to add: the page's index for its file, its bytes, and where it goes. */
export type SongToAdd = {
  file: number;
  bytes: Uint8Array;
  /** Its file's name without the extension, for a song with no title. */
  stem: string | null;
  /** When its file was last changed. */
  modified: Stamp;
  /** When it is added. */
  now: Stamp;
  /** A playlist it also goes in, by name; null for the master playlist alone. */
  playlist: string | null;
};

/** A song as added: where it goes under `iPod_Control/Music/`, its pid, and its cover's image (null for none). */
export type Added = { path: string; pid: string; title: string; artist: string; album: string; lengthMs: number; bitrate: number; artwork: number | null };

/** A song taken off, as the database had it. */
export type Removed = { title: string | null; path: string | null };

/** What to write. Places are under `iPod_Control/Music/`; image files under `iPod_Control/Artwork/`. */
export type Staged = {
  /** "iTunesCDB" or "iTunesDB", under `iPod_Control/iTunes/`. */
  database: { name: string; bytes: Uint8Array };
  /** The new `ArtworkDB`; null when it did not change. */
  artwork: Uint8Array | null;
  /** The nanos' library to make with the page's SQLite; null for an iPod with none. */
  library: LibraryPlan | null;
  /** The songs' files to copy: the page's index for each, and its place. */
  copies: { file: number; place: string }[];
  /** The places of the songs' files to delete. */
  removals: string[];
  /** The covers' pixels to append to the image files. */
  appends: { file: string; bytes: Uint8Array }[];
};

/** An error of the module: its message, or a trap (`broken`). */
export class IpodSendError extends Error {
  constructor(message: string) {
    super(message);
    this.name = "IpodSendError";
  }
}

/** What the module does. Once a call breaks it (`broken`), it is not used again. */
export type IpodSend = {
  writable(drive: SendDrive): Writable;
  /** Opens an iPod, in place of any open one: the drive, its library's rows (none for an `iTunesDB`), and random bytes. */
  open(drive: SendDrive, rows: LibraryRows[], random: Uint8Array): Opened;
  add(song: SongToAdd): Added;
  /** Takes a song off by its pid (a signed 64-bit number, in a string). */
  remove(pid: string): Removed;
  stage(): Staged;
  /** `Locations.itdb.cbk` for the `Locations.itdb` the page made from `stage`'s library, given the post-process's failures. */
  book(failed: { name: string; message: string }[], locations: Uint8Array): Uint8Array;
  close(): void;
  readonly broken: boolean;
};

/** The module over an instance of it. */
export function ipodSendOf(instance: WebAssembly.Instance): IpodSend {
  const exports = instance.exports as unknown as Exports;
  let broken = false;

  // One call: the request in, `run`, the answer out (a copy), or the error thrown.
  const call = (request: Uint8Array, run: () => number): Uint8Array => {
    if (broken) throw new IpodSendError("the iPod's send module stopped after an earlier failure");
    let status: number;
    let answer: Uint8Array;
    try {
      const at = exports.send_input(request.length);
      // The memory may have grown: its buffer is read after every call.
      new Uint8Array(exports.memory.buffer, at, request.length).set(request);
      status = run();
      answer = new Uint8Array(exports.memory.buffer, exports.send_output_ptr(), exports.send_output_len()).slice();
      exports.send_release();
    } catch (error) {
      // A trap (a panic, or out of memory) leaves the module in no known state.
      broken = true;
      throw new IpodSendError(`the iPod's send module failed: ${error instanceof Error ? error.message : String(error)}`);
    }
    if (status !== 0) throw new IpodSendError(new TextDecoder().decode(answer));
    return answer;
  };
  const json = <T>(answer: Uint8Array): T => JSON.parse(new TextDecoder().decode(answer)) as T;
  const none = new Uint8Array();

  return {
    writable: (drive) => json<Writable>(call(writeDrive(new WireWriter(), drive).finish(), exports.send_writable)),
    open(drive, rows, random) {
      const request = writeRows(writeDrive(new WireWriter(), drive), rows).blob(random).finish();
      return json<Opened>(call(request, exports.send_open));
    },
    add(song) {
      const w = new WireWriter().u32(song.file).maybeText(song.playlist);
      w.i64(BigInt(song.now.unix)).i32(song.now.offset).i64(BigInt(song.modified.unix)).i32(song.modified.offset);
      return json<Added>(call(w.maybeText(song.stem).blob(song.bytes).finish(), exports.send_add));
    },
    remove: (pid) => json<Removed>(call(new WireWriter().i64(BigInt(pid)).finish(), exports.send_remove)),
    stage() {
      const r = new WireReader(call(none, exports.send_stage));
      const database = { name: r.text(), bytes: r.blob() };
      const artwork = r.maybeBytes();
      const library = r.u32() === 1 ? readLibrary(r) : null;
      const copies = r.list(() => ({ file: r.u32(), place: r.text() }));
      const removals = r.list(() => r.text());
      const appends = r.list(() => ({ file: r.text(), bytes: r.blob() }));
      if (!r.done) throw new IpodSendError("the send module's answer is longer than expected");
      return { database, artwork, library, copies, removals, appends };
    },
    book(failed, locations) {
      const w = new WireWriter().u32(failed.length);
      for (const { name, message } of failed) w.text(name).text(message);
      return call(w.blob(locations).finish(), exports.send_book);
    },
    close() {
      call(none, exports.send_close);
    },
    get broken() {
      return broken;
    }
  };
}

/** The module from its bytes (tests, which read `send.wasm` from disk). */
export async function instantiate(module: BufferSource): Promise<IpodSend> {
  const { instance } = await WebAssembly.instantiate(module, {});
  return ipodSendOf(instance);
}

/** The module in the app: fetched next to this file, compiled while it downloads. */
export async function load(): Promise<IpodSend> {
  const url = new URL("./send.wasm", import.meta.url);
  const response = await fetch(url);
  if (!response.ok) throw new IpodSendError(`the iPod's send module could not be loaded (${response.status})`);
  try {
    const { instance } = await WebAssembly.instantiateStreaming(response.clone(), {});
    return ipodSendOf(instance);
  } catch {
    // A server that does not say application/wasm: compiled from the bytes instead.
    return instantiate(await response.arrayBuffer());
  }
}
