// Sending to an iPod from a browser, and taking songs off it (RECORD/2026-12-23.ipod-web-writing.WIP.md, B3): the drive
// picked with `readwrite`, what to write decided by the send module (lib/ipod-db/send.ts, the same
// core as the desktop app's `ipod-sync`), then written as the desktop's `Device::commit` writes it:
// the old databases kept in `iPod_Control/iTunes/.jackbird-backups/<when>/`, the songs copied into
// `Music/Fnn/`, the covers appended, a nano's library, the `ArtworkDB`, then the database written last. A failure
// undoes what was written. Two differences, for what File System Access can do: a database is
// replaced by writing it whole (Chrome writes a swap file and moves it in on `close`), its old
// bytes, as read, written to the backups first; and a song taken off is deleted once the databases
// no longer list it, rather than moved aside first.
//
// The nanos' library (`iTunes Library.itlp/`, SQLite) is read and made in memory by
// lib/ipod-db/library.ts, loaded for them alone (B4).

import { IPOD_ARTWORK } from "../../helpers/ipod.ts";
import type { IpodProgress } from "../../helpers/ipod-progress.ts";
import { LIBRARY_FILES, type LibrarySqlite } from "../ipod-db/library.ts";
import { stampOf, type Added, type IpodSend, type Removed, type Staged } from "../ipod-db/send.ts";
import type { LibraryPlan, SendDrive } from "../ipod-db/wire.ts";

const CONTROL = "iPod_Control";
const ITUNES = `${CONTROL}/iTunes`;
const LIBRARY = `${ITUNES}/iTunes Library.itlp`;
const BOOK = "Locations.itdb.cbk";
const MUSIC = `${CONTROL}/Music`;
const BACKUPS = `${ITUNES}/.jackbird-backups`;

/** An entry of a folder on the drive. */
export type DriveEntry = { name: string; folder: boolean; size: number };

/** A drive the page can write, by paths under its root with `/`. */
export type WritableDrive = {
  readonly name: string;
  /** A file; null when there is none. */
  file(path: string): Promise<Blob | null>;
  /** A folder's entries; none when it is not there. Their sizes only when asked (a look at each file). */
  entries(path: string, sizes?: boolean): Promise<DriveEntry[]>;
  /** Makes a folder, and those above it; false when it was there already. */
  makeFolder(path: string): Promise<boolean>;
  /** Writes a whole file, made or replaced, its folders made; `wrote` is told the bytes of each piece written of a `Blob`. */
  write(path: string, data: Blob | Uint8Array, wrote?: (bytes: number) => void): Promise<void>;
  /** Appends to a file, made when it is not there. */
  append(path: string, bytes: Uint8Array): Promise<void>;
  /** Cuts a file back to `size` bytes. */
  truncate(path: string, size: number): Promise<void>;
  /** Removes a file, or an empty folder; nothing when it is not there. */
  remove(path: string): Promise<void>;
};

const split = (path: string): { parent: string; name: string } => {
  const at = path.lastIndexOf("/");
  return { parent: path.slice(0, Math.max(at, 0)), name: path.slice(at + 1) };
};

type Iterable = { entries(): AsyncIterable<[string, FileSystemHandle]> };

/** A drive through a folder's handle granted `readwrite` (Chrome, Edge). */
export function handleWritableDrive(root: FileSystemDirectoryHandle): WritableDrive {
  const folder = async (path: string, create: boolean): Promise<FileSystemDirectoryHandle | null> => {
    let at = root;
    for (const part of path.split("/").filter(Boolean)) {
      try {
        at = await at.getDirectoryHandle(part, { create });
      } catch (error) {
        if (!create && error instanceof DOMException && (error.name === "NotFoundError" || error.name === "TypeMismatchError")) return null;
        throw error;
      }
    }
    return at;
  };
  const fileHandle = async (path: string, create: boolean): Promise<FileSystemFileHandle | null> => {
    const { parent, name } = split(path);
    const dir = await folder(parent, create);
    if (!dir) return null;
    try {
      return await dir.getFileHandle(name, { create });
    } catch (error) {
      if (!create && error instanceof DOMException && (error.name === "NotFoundError" || error.name === "TypeMismatchError")) return null;
      throw error;
    }
  };
  /** Writes through a writable stream, given up (the file left as it was) on a failure. */
  const writing = async (path: string, keep: boolean, run: (stream: FileSystemWritableFileStream) => Promise<void>): Promise<void> => {
    const handle = (await fileHandle(path, true))!;
    const stream = await handle.createWritable({ keepExistingData: keep });
    try {
      await run(stream);
    } catch (error) {
      await stream.abort().catch(() => undefined);
      throw error;
    }
    await stream.close();
  };
  return {
    name: root.name,
    file: async (path) => (await fileHandle(path, false))?.getFile() ?? null,
    async entries(path, sizes = false) {
      const dir = await folder(path, false);
      if (!dir) return [];
      const all: DriveEntry[] = [];
      for await (const [name, handle] of (dir as unknown as Iterable).entries()) {
        const size = sizes && handle.kind === "file" ? (await (handle as FileSystemFileHandle).getFile()).size : 0;
        all.push({ name, folder: handle.kind === "directory", size });
      }
      return all;
    },
    async makeFolder(path) {
      const there = (await folder(path, false)) !== null;
      if (!there) await folder(path, true);
      return !there;
    },
    write: (path, data, wrote) =>
      writing(path, false, async (stream) => {
        // A song streams in from its file; a database is written at once.
        if (data instanceof Uint8Array) await stream.write(data as Uint8Array<ArrayBuffer>);
        else
          for await (const chunk of data.stream() as unknown as AsyncIterable<Uint8Array<ArrayBuffer>>) {
            await stream.write(chunk);
            wrote?.(chunk.byteLength);
          }
      }),
    append: (path, bytes) =>
      writing(path, true, async (stream) => {
        const size = (await (await fileHandle(path, false))!.getFile()).size;
        await stream.write({ type: "write", position: size, data: bytes as Uint8Array<ArrayBuffer> });
      }),
    truncate: (path, size) => writing(path, true, (stream) => stream.truncate(size)),
    async remove(path) {
      const { parent, name } = split(path);
      const dir = await folder(parent, false);
      await dir?.removeEntry(name).catch((error: unknown) => {
        if (!(error instanceof DOMException && error.name === "NotFoundError")) throw error;
      });
    }
  };
}

const bytesOf = async (blob: Blob | null): Promise<Uint8Array | null> => (blob ? new Uint8Array(await blob.arrayBuffer()) : null);
const textOf = async (blob: Blob | null): Promise<string | null> => (blob ? blob.text() : null);

/**
 * Whether songs can be sent to an iPod from the browser: `yes`; `sysinfo`, one that has to be opened
 * in the desktop app first, which leaves its `SysInfoExtended` on it; `no`, any other.
 */
export type WebWriting = "yes" | "sysinfo" | "no";

/** Asks whether the iPod on `drive` can be written, loading the send module only when it may be. */
export async function webWriting(drive: WritableDrive, load: () => Promise<IpodSend>): Promise<WebWriting> {
  const [sysinfo, extended, cdb, db] = await Promise.all([
    drive.file(`${CONTROL}/Device/SysInfo`).then(textOf),
    drive.file(`${CONTROL}/Device/SysInfoExtended`).then(textOf),
    drive.file(`${ITUNES}/iTunesCDB`).then(bytesOf),
    drive.file(`${ITUNES}/iTunesDB`).then(bytesOf)
  ]);
  if (!cdb && !db) return "no";
  const answer = (await load()).writable({ sysinfo, extended, cdb, db, artwork: null, images: [], music: [] });
  if (answer.writable) return "yes";
  // `NO_SYSINFO`, crates/ipod-send/src/lib.rs: the words both apps tell this case by.
  return answer.reason.includes("no SysInfoExtended on the iPod yet") ? "sysinfo" : "no";
}

/** What the send module reads of a drive, as the desktop's `ipod_sync::open` reads it. */
export async function readSendDrive(drive: WritableDrive): Promise<SendDrive> {
  const [sysinfo, extended, cdb, db, artwork, images, folders] = await Promise.all([
    drive.file(`${CONTROL}/Device/SysInfo`).then(textOf),
    drive.file(`${CONTROL}/Device/SysInfoExtended`).then(textOf),
    drive.file(`${ITUNES}/iTunesCDB`).then(bytesOf),
    drive.file(`${ITUNES}/iTunesDB`).then(bytesOf),
    drive.file(`${IPOD_ARTWORK}/ArtworkDB`).then(bytesOf),
    drive.entries(IPOD_ARTWORK, true),
    drive.entries(MUSIC)
  ]);
  const music = await Promise.all(
    folders.filter((entry) => entry.folder).map(async (entry): Promise<[string, string[]]> => [entry.name, (await drive.entries(`${MUSIC}/${entry.name}`)).map((file) => file.name)])
  );
  return {
    sysinfo,
    extended,
    cdb,
    db,
    artwork,
    images: images.filter((entry) => !entry.folder).map((entry) => [entry.name, entry.size]),
    music
  };
}

/** A file of a nano's library to write, and the bytes it had; null for one it lacked. */
type LibraryFileBytes = { name: string; bytes: Uint8Array; old: Uint8Array | null };

/** How a rollback journal with changes to play back starts (SQLite's file format, "The Rollback Journal"). */
const JOURNAL = [0xd9, 0xd5, 0x05, 0xf9, 0x20, 0xa1, 0x63, 0xd7];

/**
 * A nano's library as it is: its five files, in order. One it lacks is left out, for the send module
 * to refuse. A journal left to play back is refused here: the file beside it is not whole, and it
 * would be played over the new one.
 */
export async function readLibraryFiles(drive: WritableDrive): Promise<{ name: string; bytes: Uint8Array }[]> {
  const files: { name: string; bytes: Uint8Array }[] = [];
  for (const name of LIBRARY_FILES) {
    const bytes = await drive.file(`${LIBRARY}/${name}`).then(bytesOf);
    if (bytes) files.push({ name, bytes });
    const journal = await drive.file(`${LIBRARY}/${name}-journal`).then((file) => bytesOf(file?.slice(0, JOURNAL.length) ?? null));
    if (journal && JOURNAL.every((byte, i) => journal[i] === byte)) throw new Error(`${name} was left half written (${name}-journal is beside it): jackbird leaves the iPod alone`);
  }
  return files;
}

/** The library `staged` asks for, made with SQLite, and its `Locations.itdb.cbk` signed by the send module. */
async function makeLibrary(drive: WritableDrive, send: IpodSend, sqlite: LibrarySqlite, plan: LibraryPlan, read: readonly { name: string; bytes: Uint8Array }[]): Promise<LibraryFileBytes[]> {
  const { files, failed } = sqlite.make(plan);
  const book = send.book(failed, files.get("Locations.itdb") ?? new Uint8Array());
  const old = new Map(read.map(({ name, bytes }) => [name, bytes]));
  return [
    ...[...files].map(([name, bytes]) => ({ name, bytes, old: old.get(name) ?? null })),
    { name: BOOK, bytes: book, old: await drive.file(`${LIBRARY}/${BOOK}`).then(bytesOf) }
  ];
}

/** A new folder of its own for one write's backups, named by the second it starts: `stamp`, else `stamp-2`, `stamp-3`… */
export async function claimBackups(drive: WritableDrive, stamp: number): Promise<string> {
  await drive.makeFolder(BACKUPS);
  for (let n = 1; n <= 100; n++) {
    const path = `${BACKUPS}/${n === 1 ? stamp : `${stamp}-${n}`}`;
    if (await drive.makeFolder(path)) return path;
  }
  throw new Error(`${BACKUPS}: no free name for this second's backups`);
}

/** Where a live file's old bytes are kept among a write's backups: as the desktop app keeps them. */
export const backupOf = (backups: string, live: string): string =>
  `${backups}/${live.startsWith(`${ITUNES}/`) ? live.slice(ITUNES.length + 1) : live.startsWith(`${CONTROL}/`) ? live.slice(CONTROL.length + 1) : live}`;

/** The AppleDouble file macOS may leave beside a file it was given on a FAT32 drive (`._name`). */
export const appleDoubleOf = (path: string): string => {
  const { parent, name } = split(path);
  return parent ? `${parent}/._${name}` : `._${name}`;
};

/** A song to send: its file, and its name for one with no title. */
export type SongFile = { file: Blob; name: string; lastModified: number };

/** Told where a write is; waited for at each song and step, so that the page can show it before what blocks it. */
export type TellProgress = (progress: IpodProgress) => void | Promise<void>;

/** A song sent: its name, where it went under `Music/`, and whether its cover went with it. */
export type WebSent = { name: string; to: string; cover: boolean; added: Added };

/** Writes what `staged` says, with a nano's `library` as made, in the desktop's order, undoing it all on a failure. Gives the backups' folder. */
export async function writeStaged(drive: WritableDrive, read: SendDrive, staged: Staged, songs: readonly SongFile[], now: number, library: readonly LibraryFileBytes[] = [], tell: TellProgress = () => undefined): Promise<string> {
  if (staged.library && library.length === 0) throw new Error("this iPod's library was not made");
  // What is replaced, in this order: a nano's library, the ArtworkDB, then the iTunesCDB or
  // iTunesDB; each with its old bytes.
  const targets: { live: string; bytes: Uint8Array; old: Uint8Array | null }[] = library.map(({ name, bytes, old }) => ({ live: `${LIBRARY}/${name}`, bytes, old }));
  if (staged.artwork) targets.push({ live: `${IPOD_ARTWORK}/ArtworkDB`, bytes: staged.artwork, old: read.artwork });
  const database = staged.database.name === "iTunesCDB" ? read.cdb : read.db;
  targets.push({ live: `${ITUNES}/${staged.database.name}`, bytes: staged.database.bytes, old: database });

  const backups = await claimBackups(drive, Math.floor(now / 1000));
  const copied: string[] = [];
  const grown: { file: string; was: number | null }[] = [];
  const swapped: { live: string; old: Uint8Array | null }[] = [];
  const sizes = new Map(read.images);
  const there = new Set(read.music.flatMap(([folder, files]) => files.map((file) => `${folder}/${file}`.toLowerCase())));
  try {
    // By the songs' sizes: how much is copied.
    const whole = staged.copies.reduce((sum, { file }) => sum + (songs[file]?.file.size ?? 0), 0) || 1;
    let bytes = 0;
    for (const [index, { file, place }] of staged.copies.entries()) {
      const song = songs[file];
      if (!song) throw new Error(`no song ${file} to copy to ${place}`);
      if (there.has(place.toLowerCase())) throw new Error(`${MUSIC}/${place} is already there`);
      copied.push(`${MUSIC}/${place}`);
      const now = (): IpodProgress => ({ step: "copy", at: index + 1, total: staged.copies.length, name: song.name, done: bytes / whole });
      const before = bytes;
      await tell(now());
      await drive.write(`${MUSIC}/${place}`, song.file, (more) => {
        bytes += more;
        void tell(now());
      });
      bytes = before + song.file.size;
    }
    await tell({ step: "finish", at: 0, total: 0, name: "", done: 0 });
    // The covers' pixels, appended to their files (cut back on a failure).
    for (const { file, bytes } of staged.appends) {
      const path = `${IPOD_ARTWORK}/${file}`;
      if (!grown.some((one) => one.file === path)) grown.push({ file: path, was: sizes.get(file) ?? null });
      await drive.append(path, bytes);
    }
    for (const target of targets) {
      if (target.old) await drive.write(backupOf(backups, target.live), target.old);
      swapped.push(target);
      await drive.write(target.live, target.bytes);
    }
  } catch (error) {
    for (const { live, old } of swapped.reverse()) {
      await (old ? drive.write(live, old) : drive.remove(live)).catch(() => undefined);
      // Put back, its copy among the backups is not needed.
      if (old) await drive.remove(backupOf(backups, live)).catch(() => undefined);
    }
    for (const { file, was } of grown.reverse()) await (was === null ? drive.remove(file) : drive.truncate(file, was)).catch(() => undefined);
    for (const path of copied) await drive.remove(path).catch(() => undefined);
    await removeFolderIfEmpty(drive, backups);
    throw error;
  }
  // The songs taken off, now that the databases no longer list them; one left behind is only space.
  for (const place of staged.removals) await drive.remove(`${MUSIC}/${place}`).catch(() => undefined);
  // On a FAT32 drive, the AppleDouble files macOS may have left beside what this write made.
  const written = [...copied, ...grown.map((one) => one.file), ...targets.map((one) => one.live), ...targets.filter((one) => one.old).map((one) => backupOf(backups, one.live))];
  for (const path of [...written, IPOD_ARTWORK, backups, BACKUPS]) await drive.remove(appleDoubleOf(path)).catch(() => undefined);
  return backups;
}

/** Removes a folder and the folders under it that are empty; one holding a file is kept. */
async function removeFolderIfEmpty(drive: WritableDrive, path: string): Promise<void> {
  const entries = await drive.entries(path).catch(() => []);
  for (const entry of entries) if (entry.folder) await removeFolderIfEmpty(drive, `${path}/${entry.name}`);
  if ((await drive.entries(path).catch(() => [])).length === 0) await drive.remove(path).catch(() => undefined);
}

/** A song's file name without its extension. */
const stemOf = (name: string): string | null => {
  const base = name.slice(name.lastIndexOf("/") + 1);
  const dot = base.lastIndexOf(".");
  return (dot > 0 ? base.slice(0, dot) : base) || null;
};

type WriteOptions = { now?: number; random?: (bytes: Uint8Array) => Uint8Array; tell?: TellProgress };

/**
 * One write to the iPod on `drive` with the send module: read, checked, changed in memory
 * (`change`), then written (`writeStaged`). `loadSqlite` is asked for a nano alone. A change that
 * fails stops it before anything is written, as in the desktop app.
 */
async function writeWebIpod<T>(
  drive: WritableDrive,
  send: IpodSend,
  songs: readonly SongFile[],
  loadSqlite: () => Promise<LibrarySqlite>,
  options: WriteOptions,
  change: (now: number) => Promise<T>
): Promise<{ changed: T; backups: string }> {
  const now = options.now ?? Date.now();
  const random = options.random ?? ((bytes) => crypto.getRandomValues(bytes));
  const read = await readSendDrive(drive);
  const writable = send.writable(read);
  if (!writable.writable) throw new Error(writable.reason);
  const sqlite = read.cdb ? await loadSqlite() : null;
  const library = sqlite ? await readLibraryFiles(drive) : [];
  try {
    send.open(read, sqlite?.read(library) ?? [], random(new Uint8Array(4096)));
    const changed = await change(now);
    const staged = send.stage();
    const made = sqlite && staged.library ? await makeLibrary(drive, send, sqlite, staged.library, library) : [];
    return { changed, backups: await writeStaged(drive, read, staged, songs, now, made, options.tell) };
  } finally {
    if (!send.broken) send.close();
  }
}

/** Sends songs to the iPod on `drive`: all of them, or none. */
export async function sendToWebIpod(
  drive: WritableDrive,
  send: IpodSend,
  songs: readonly SongFile[],
  loadSqlite: () => Promise<LibrarySqlite>,
  options: WriteOptions & { playlist?: string | null } = {}
): Promise<{ sent: WebSent[]; backups: string }> {
  const { changed, backups } = await writeWebIpod(drive, send, songs, loadSqlite, options, async (now) => {
    const sent: WebSent[] = [];
    for (const [index, song] of songs.entries()) {
      await options.tell?.({ step: "prepare", at: index + 1, total: songs.length, name: song.name, done: index / songs.length });
      const added = send.add({
        file: index,
        bytes: new Uint8Array(await song.file.arrayBuffer()),
        stem: stemOf(song.name),
        modified: stampOf(song.lastModified),
        now: stampOf(now),
        playlist: options.playlist ?? null
      });
      sent.push({ name: song.name, to: added.path, cover: added.artwork !== null, added });
    }
    return sent;
  });
  return { sent: changed, backups };
}

/** Takes songs off the iPod on `drive`, by their pids (as its listing gives them), and deletes their files: all of them, or none. */
export async function removeFromWebIpod(
  drive: WritableDrive,
  send: IpodSend,
  pids: readonly string[],
  loadSqlite: () => Promise<LibrarySqlite>,
  options: WriteOptions = {}
): Promise<{ removed: Removed[]; backups: string }> {
  const { changed, backups } = await writeWebIpod(drive, send, [], loadSqlite, options, async () => pids.map((pid) => send.remove(pid)));
  return { removed: changed, backups };
}
