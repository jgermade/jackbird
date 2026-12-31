/**
 * What crosses between the page and the send module (`send.wasm`), as bytes: the page's side of
 * `crates/ipod-send/src/wire.rs` (RECORD/2026-12-23.ipod-web-writing.WIP.md, B2 and B3), held to
 * the same layout.
 *
 * Little-endian throughout. A text is its UTF-8's length (`u32`) then its bytes; a blob, the same;
 * a missing text or blob is the length `0xFFFFFFFF` alone. A list is its count (`u32`) then its
 * items. A value is a tag byte (0 `NULL`, 1 an `i64`, 2 an `f64`, 3 a text, 4 a blob) then its
 * bytes.
 */

/** A missing text or blob. */
const MISSING = 0xffffffff;

/** A value of the nanos' library: an integer is a `bigint` (pids are 64 bits), a real a `number`. */
export type LibraryValue = null | bigint | number | string | Uint8Array;

/** An iPod's drive as the send module reads it (`jackbird_ipod_send::Drive`). */
export type SendDrive = {
  /** `iPod_Control/Device/SysInfo`'s and `SysInfoExtended`'s text, null for one it lacks. */
  sysinfo: string | null;
  extended: string | null;
  /** `iPod_Control/iTunes/iTunesCDB`, `iTunesDB` and `iPod_Control/Artwork/ArtworkDB`, null for one it lacks. */
  cdb: Uint8Array | null;
  db: Uint8Array | null;
  artwork: Uint8Array | null;
  /** The files of `iPod_Control/Artwork/`, with their sizes. */
  images: [name: string, size: number][];
  /** The folders of `iPod_Control/Music/`, with their files' names. */
  music: [folder: string, files: string[]][];
};

/** A table of the library, as read: its columns, and its rows of as many values. */
export type LibraryTable = { name: string; columns: string[]; rows: LibraryValue[][] };

/** One of the library's files, as read. */
export type LibraryRows = { file: string; tables: LibraryTable[] };

/** One of the library's files to make: its pragmas, then each table's `CREATE` and rows (none for a table made empty). */
export type LibraryFile = {
  name: string;
  /** The name it is attached under for the post-process. */
  schema: string;
  pageSize: number;
  userVersion: bigint;
  tables: (LibraryTable & { create: string })[];
};

/** The library to make (`wire::write_library`): its five files, then the post-process. */
export type LibraryPlan = { files: LibraryFile[]; commands: { name: string; sql: string }[] };

/** Writes the wire's values into a buffer that grows. */
export class WireWriter {
  private bytes = new Uint8Array(256);
  private view = new DataView(this.bytes.buffer);
  private at = 0;

  private room(n: number): void {
    if (this.at + n <= this.bytes.length) return;
    const grown = new Uint8Array(Math.max(this.bytes.length * 2, this.at + n));
    grown.set(this.bytes.subarray(0, this.at));
    this.bytes = grown;
    this.view = new DataView(grown.buffer);
  }

  u32(n: number): this {
    this.room(4);
    this.view.setUint32(this.at, n, true);
    this.at += 4;
    return this;
  }

  i32(n: number): this {
    this.room(4);
    this.view.setInt32(this.at, n, true);
    this.at += 4;
    return this;
  }

  i64(n: bigint): this {
    this.room(8);
    this.view.setBigInt64(this.at, n, true);
    this.at += 8;
    return this;
  }

  u64(n: number): this {
    this.room(8);
    this.view.setBigUint64(this.at, BigInt(n), true);
    this.at += 8;
    return this;
  }

  private raw(bytes: Uint8Array): this {
    this.room(bytes.length);
    this.bytes.set(bytes, this.at);
    this.at += bytes.length;
    return this;
  }

  blob(bytes: Uint8Array): this {
    return this.u32(bytes.length).raw(bytes);
  }

  text(text: string): this {
    return this.blob(new TextEncoder().encode(text));
  }

  maybeBytes(bytes: Uint8Array | null): this {
    return bytes === null ? this.u32(MISSING) : this.blob(bytes);
  }

  maybeText(text: string | null): this {
    return text === null ? this.u32(MISSING) : this.text(text);
  }

  value(value: LibraryValue): this {
    this.room(1);
    if (value === null) this.bytes[this.at++] = 0;
    else if (typeof value === "bigint") {
      this.bytes[this.at++] = 1;
      this.i64(value);
    } else if (typeof value === "number") {
      this.bytes[this.at++] = 2;
      this.room(8);
      this.view.setFloat64(this.at, value, true);
      this.at += 8;
    } else if (typeof value === "string") {
      this.bytes[this.at++] = 3;
      this.text(value);
    } else {
      this.bytes[this.at++] = 4;
      this.blob(value);
    }
    return this;
  }

  /** What was written. */
  finish(): Uint8Array {
    return this.bytes.slice(0, this.at);
  }
}

/** Reads the wire's values; a read past the end throws. */
export class WireReader {
  private readonly bytes: Uint8Array;
  private readonly view: DataView;
  private at = 0;

  constructor(bytes: Uint8Array) {
    this.bytes = bytes;
    this.view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  }

  private take(n: number): number {
    if (this.at + n > this.bytes.length) throw new RangeError(`the answer ends at ${this.bytes.length} of ${this.at + n} bytes`);
    const at = this.at;
    this.at += n;
    return at;
  }

  u32(): number {
    return this.view.getUint32(this.take(4), true);
  }

  i64(): bigint {
    return this.view.getBigInt64(this.take(8), true);
  }

  maybeBytes(): Uint8Array | null {
    const length = this.u32();
    if (length === MISSING) return null;
    const at = this.take(length);
    return this.bytes.slice(at, at + length);
  }

  blob(): Uint8Array {
    const bytes = this.maybeBytes();
    if (bytes === null) throw new RangeError("a blob is missing");
    return bytes;
  }

  maybeText(): string | null {
    const bytes = this.maybeBytes();
    return bytes === null ? null : new TextDecoder("utf-8", { fatal: true, ignoreBOM: true }).decode(bytes);
  }

  text(): string {
    const text = this.maybeText();
    if (text === null) throw new RangeError("a text is missing");
    return text;
  }

  /** A count of items, bounded by what is left (each item takes a byte at least). */
  count(): number {
    const n = this.u32();
    if (n > this.bytes.length - this.at) throw new RangeError(`a list of ${n} items in ${this.bytes.length - this.at} bytes`);
    return n;
  }

  /** `count()` items, each read by `item`. */
  list<T>(item: () => T): T[] {
    return Array.from({ length: this.count() }, item);
  }

  value(): LibraryValue {
    const tag = this.bytes[this.take(1)];
    switch (tag) {
      case 0:
        return null;
      case 1:
        return this.i64();
      case 2:
        return this.view.getFloat64(this.take(8), true);
      case 3:
        return this.text();
      case 4:
        return this.blob();
      default:
        throw new RangeError(`a value's tag is ${tag}`);
    }
  }

  /** Whether every byte was read. */
  get done(): boolean {
    return this.at === this.bytes.length;
  }
}

/** A drive (`wire::write_drive`). */
export function writeDrive(w: WireWriter, drive: SendDrive): WireWriter {
  w.maybeText(drive.sysinfo).maybeText(drive.extended).maybeBytes(drive.cdb).maybeBytes(drive.db).maybeBytes(drive.artwork);
  w.u32(drive.images.length);
  for (const [name, size] of drive.images) w.text(name).u64(size);
  w.u32(drive.music.length);
  for (const [folder, files] of drive.music) {
    w.text(folder).u32(files.length);
    for (const file of files) w.text(file);
  }
  return w;
}

/** The library's rows, as the page's SQLite read them (`wire::write_rows`). */
export function writeRows(w: WireWriter, files: LibraryRows[]): WireWriter {
  w.u32(files.length);
  for (const file of files) {
    w.text(file.file).u32(file.tables.length);
    for (const table of file.tables) {
      w.text(table.name).u32(table.columns.length);
      for (const column of table.columns) w.text(column);
      w.u32(table.rows.length);
      for (const row of table.rows) {
        if (row.length !== table.columns.length) throw new RangeError(`a row of ${table.name} has ${row.length} values for ${table.columns.length} columns`);
        for (const value of row) w.value(value);
      }
    }
  }
  return w;
}

/** The library to make (`wire::write_library`'s reading). */
export function readLibrary(r: WireReader): LibraryPlan {
  const files = r.list(() => {
    const name = r.text();
    const schema = r.text();
    const pageSize = r.u32();
    const userVersion = r.i64();
    const tables = r.list(() => {
      const table = r.text();
      const create = r.text();
      const columns = r.list(() => r.text());
      const rows = r.list(() => columns.map(() => r.value()));
      return { name: table, create, columns, rows };
    });
    return { name, schema, pageSize, userVersion, tables };
  });
  const commands = r.list(() => ({ name: r.text(), sql: r.text() }));
  return { files, commands };
}
