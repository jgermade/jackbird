// The nanos' library in the page's SQLite (./library.ts), on files made by the desktop's writer
// (fixtures/ipod/web-nano/, crates/ipod-sync/tests/web_nano.rs). RECORD/2026-12-23.ipod-web-writing.WIP.md, B4.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { describe, it } from "node:test";
import { fileURLToPath } from "node:url";
import { LIBRARY_FILES, loadLibrarySqlite } from "./library.ts";
import type { LibraryPlan, LibraryRows, LibraryValue } from "./wire.ts";

const itlp = fileURLToPath(new URL("../../../fixtures/ipod/web-nano/iPod_Control/iTunes/iTunes Library.itlp", import.meta.url));
const sqlite = await loadLibrarySqlite();
const onDisk = LIBRARY_FILES.map((name) => ({ name, bytes: new Uint8Array(readFileSync(`${itlp}/${name}`)) }));
const column = (files: LibraryRows[], file: string, table: string, name: string): LibraryValue[] => {
  const one = files.find((f) => f.file === file)!.tables.find((t) => t.name === table)!;
  return one.rows.map((row) => row[one.columns.indexOf(name)]);
};
/** A plan of one file `t(v)` holding `values`, and an empty second one. */
const plan = (values: LibraryValue[], commands: LibraryPlan["commands"] = []): LibraryPlan => ({
  files: [
    { name: "A", schema: "main", pageSize: 4096, userVersion: 26n, tables: [{ name: "t", create: "CREATE TABLE t (v)", columns: ["v"], rows: values.map((v) => [v]) }] },
    { name: "B", schema: "other", pageSize: 1024, userVersion: 0n, tables: [{ name: "u", create: "CREATE TABLE u (w)", columns: [], rows: [] }] }
  ],
  commands
});

describe("the nanos' library in the page's SQLite", () => {
  it("reads the desktop's files: 64-bit pids, texts, blobs", () => {
    const files = sqlite.read(onDisk);
    assert.deepEqual(column(files, "Library.itdb", "item", "title"), ["First song", "Second song", 'Sin artista "ni año" 🎧']);
    const pids = column(files, "Library.itdb", "item", "pid") as bigint[];
    assert.ok(pids.some((pid) => pid > 2n ** 53n || pid < -(2n ** 53n)));
    assert.deepEqual(column(files, "Locations.itdb", "location", "item_pid"), pids);
    assert.deepEqual(
      new Set((column(files, "Extras.itdb", "chapter", "data") as Uint8Array[]).map((data) => data.join())),
      new Set(["0,1,0,255", ""])
    );
  });

  it("gives back every value as it was given, and each file's settings", () => {
    const values: LibraryValue[] = [null, 0n, -(2n ** 63n), 2n ** 63n - 1n, 44100, 0.5, "", "a\0b", "\uFEFFé🎧", new Uint8Array(), new Uint8Array([0, 255])];
    const { files, failed } = sqlite.make(plan(values));
    assert.deepEqual(failed, []);
    const read = sqlite.read([...files].map(([name, bytes]) => ({ name, bytes })));
    assert.deepEqual(column(read, "A", "t", "v"), values);
    // Page size at 16, auto_vacuum full (a largest root page at 52, not incremental at 64), user_version at 60.
    for (const [name, page, version] of [["A", 4096, 26], ["B", 1024, 0]] as const) {
      const bytes = files.get(name)!;
      const header = new DataView(bytes.buffer, bytes.byteOffset);
      assert.equal(header.getUint16(16), page);
      assert.notEqual(header.getUint32(52), 0);
      assert.equal(header.getUint32(64), 0);
      assert.equal(header.getUint32(60), version);
    }
  });

  it("runs the post-process across the files, a failure in SQLite's own words not stopping it", () => {
    const { files, failed } = sqlite.make(
      plan([1n], [
        { name: "Again", sql: "ALTER TABLE t ADD COLUMN v;" },
        { name: "None", sql: "UPDATE missing SET v = 1;" },
        { name: "Across", sql: "INSERT INTO u SELECT v + 1 FROM t;" }
      ])
    );
    assert.deepEqual(failed, [
      { name: "Again", message: "duplicate column name: v" },
      { name: "None", message: "no such table: missing" }
    ]);
    assert.deepEqual(column(sqlite.read([{ name: "B", bytes: files.get("B")! }]), "B", "u", "w"), [2n]);
  });

  it("says which file cannot be read, or made", () => {
    assert.throws(() => sqlite.read([{ name: "Library.itdb", bytes: new TextEncoder().encode("not a database, however long".repeat(40)) }]), /Library\.itdb: .*not a database/);
    const bad = plan([1n]);
    bad.files[1].tables[0].create = "CREATE nonsense";
    assert.throws(() => sqlite.make(bad), /^Error: B: /);
    // Nothing is left of it for the next.
    assert.equal(sqlite.make(plan([1n])).files.size, 2);
  });
});
