/**
 * The nanos' library (`iPod_Control/iTunes/iTunes Library.itlp/`, five SQLite files) read and made
 * in the page: what `crates/ipod-sqlite` does with `rusqlite` in the desktop app, with SQLite's own
 * WebAssembly build (RECORD/2026-12-23.ipod-web-writing.WIP.md, B0 and B4). Everything is in
 * memory: the files come and go as bytes. No rule of the library is here: the send module
 * (`./send.ts`) takes the rows and says what to make. Loaded only to send to a nano.
 */

import type { Database, Sqlite3Static } from "@sqlite.org/sqlite-wasm";
import type { LibraryPlan, LibraryRows, LibraryTable, LibraryValue } from "./wire.ts";

/** The library's files, by name. */
export const LIBRARY_FILES = ["Library.itdb", "Locations.itdb", "Dynamic.itdb", "Extras.itdb", "Genius.itdb"] as const;

/** A library made: its files, and the commands of its post-process that failed, with SQLite's message. */
export type LibraryMade = { files: Map<string, Uint8Array>; failed: { name: string; message: string }[] };

export type LibrarySqlite = {
  /** Every table's rows of each file, in the order given. */
  read(files: readonly { name: string; bytes: Uint8Array }[]): LibraryRows[];
  /** Makes the files a plan says, then runs its post-process across them. */
  make(plan: LibraryPlan): LibraryMade;
};

const quoted = (name: string): string => `"${name.replaceAll('"', '""')}"`;

/** The library's work over a loaded SQLite. */
export function librarySqliteOf(sqlite3: Sqlite3Static): LibrarySqlite {
  const { capi, wasm } = sqlite3;
  // Pids are 64 bits: without BigInt they would be rounded.
  if (!sqlite3.config.bigIntEnabled) throw new Error("this browser's SQLite has no 64-bit integers");
  // SQLite's bytes may move when its memory grows, and are its own: always copied out.
  const decoder = new TextDecoder("utf-8", { ignoreBOM: true });

  /** A column of the current row, by the type it is stored as. */
  const valueAt = (stmt: number, column: number): LibraryValue => {
    const bytes = (): Uint8Array => {
      const at = capi.sqlite3_column_blob(stmt, column);
      const length = capi.sqlite3_column_bytes(stmt, column);
      return length ? wasm.heap8u().slice(Number(at), Number(at) + length) : new Uint8Array();
    };
    switch (capi.sqlite3_column_type(stmt, column)) {
      case capi.SQLITE_NULL:
        return null;
      case capi.SQLITE_INTEGER:
        return BigInt(capi.sqlite3_column_int64(stmt, column));
      case capi.SQLITE_FLOAT:
        return capi.sqlite3_column_double(stmt, column);
      case capi.SQLITE_TEXT:
        return decoder.decode(bytes());
      default:
        return bytes();
    }
  };

  /** Binds a value as its own type: a real stays one, whole or not. */
  const bind = (db: Database, stmt: number, index: number, value: LibraryValue): void => {
    let rc: number = capi.SQLITE_OK;
    // Texts and blobs are copied into SQLite's memory by their length (a NUL inside is kept), for it
    // to free. `bind_null` gives no code, and cannot fail here.
    if (value === null) capi.sqlite3_bind_null(stmt, index);
    else if (typeof value === "bigint") rc = capi.sqlite3_bind_int64(stmt, index, value);
    else if (typeof value === "number") rc = capi.sqlite3_bind_double(stmt, index, value);
    else if (typeof value === "string") {
      // As its own `Stmt.bind` does: given a JavaScript string, 3.54.1's `sqlite3_bind_text` throws.
      const [at, length] = wasm.allocCString(value, true);
      rc = capi.sqlite3_bind_text(stmt, index, at, length, capi.SQLITE_WASM_DEALLOC);
    } else rc = capi.sqlite3_bind_blob(stmt, index, value, value.length, capi.SQLITE_WASM_DEALLOC);
    if (rc !== capi.SQLITE_OK) throw new Error(capi.sqlite3_errmsg(db.pointer!));
  };

  const rowsOf = (db: Database, name: string): LibraryTable => {
    const stmt = db.prepare(`SELECT * FROM ${quoted(name)} ORDER BY rowid`);
    try {
      const columns = stmt.getColumnNames();
      const rows: LibraryValue[][] = [];
      while (stmt.step()) rows.push(columns.map((_, column) => valueAt(stmt.pointer as number, column)));
      return { name, columns, rows };
    } finally {
      stmt.finalize();
    }
  };

  const readFile = (name: string, bytes: Uint8Array): LibraryRows => {
    const db = new sqlite3.oo1.DB(":memory:");
    try {
      const at = wasm.allocFromTypedArray(bytes);
      // SQLite frees the bytes, now or when it closes.
      const rc = capi.sqlite3_deserialize(db.pointer!, "main", at, bytes.length, bytes.length, capi.SQLITE_DESERIALIZE_FREEONCLOSE | capi.SQLITE_DESERIALIZE_READONLY);
      db.checkRc(rc);
      const tables = db.selectValues("SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite\\_%' ESCAPE '\\' ORDER BY rowid") as string[];
      return { file: name, tables: tables.map((table) => rowsOf(db, table)) };
    } catch (error) {
      throw new Error(`${name}: ${error instanceof Error ? error.message : String(error)}`);
    } finally {
      db.close();
    }
  };

  const fill = (db: Database, file: LibraryPlan["files"][number]): void => {
    // Before the first table, or they do not take.
    db.exec(`PRAGMA page_size = ${file.pageSize}; PRAGMA auto_vacuum = FULL; PRAGMA user_version = ${file.userVersion};`);
    db.transaction(() => {
      for (const table of file.tables) {
        db.exec(table.create);
        if (table.rows.length === 0) continue;
        const insert = db.prepare(`INSERT INTO ${quoted(table.name)} (${table.columns.map(quoted).join(", ")}) VALUES (${table.columns.map(() => "?").join(", ")})`);
        try {
          for (const row of table.rows) {
            row.forEach((value, i) => bind(db, insert.pointer as number, i + 1, value));
            insert.stepReset();
          }
        } finally {
          insert.finalize();
        }
      }
    });
  };

  let made = 0;
  return {
    read: (files) => files.map(({ name, bytes }) => readFile(name, bytes)),
    make(plan) {
      // Each file a database of its own in memory, under a name its library can attach it by while
      // it is open; never the name of an earlier one's.
      const run = ++made;
      const place = (name: string): string => `file:/jackbird-${run}/${name}?vfs=memdb`;
      const open: Database[] = [];
      try {
        for (const file of plan.files) {
          const db = new sqlite3.oo1.DB(place(file.name), "c");
          open.push(db);
          try {
            fill(db, file);
          } catch (error) {
            throw new Error(`${file.name}: ${error instanceof Error ? error.message : String(error)}`);
          }
        }
        const [library] = open;
        if (!library) throw new Error("a library with no files");
        const others = plan.files.slice(1);
        for (const file of others) library.exec({ sql: `ATTACH DATABASE ? AS ${quoted(file.schema)}`, bind: [place(file.name)] });
        const failed: LibraryMade["failed"] = [];
        library.transaction(() => {
          for (const { name, sql } of plan.commands) {
            try {
              library.exec(sql);
            } catch {
              // SQLite's own words: the exception's has a prefix.
              failed.push({ name, message: capi.sqlite3_errmsg(library.pointer!) });
            }
          }
        });
        for (const file of others) library.exec(`DETACH DATABASE ${quoted(file.schema)}`);
        return { files: new Map(plan.files.map((file, i) => [file.name, capi.sqlite3_js_db_export(open[i])])), failed };
      } finally {
        for (const db of open.reverse()) db.close();
      }
    }
  };
}

let loaded: Promise<LibrarySqlite> | null = null;

/** SQLite, loaded with its WebAssembly once; asked again after a failure to load. */
export function loadLibrarySqlite(): Promise<LibrarySqlite> {
  loaded ??= import("@sqlite.org/sqlite-wasm")
    .then(async ({ default: init }) => librarySqliteOf(await init()))
    .catch((error: unknown) => {
      loaded = null;
      throw error;
    });
  return loaded;
}
