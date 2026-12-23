// The page's side of the send module's wire (./wire.ts) against the Rust side's layout
// (crates/ipod-send/src/wire.rs): the same bytes for the same values. RECORD/2026-12-23.ipod-web-writing.WIP.md, B3.
import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { readLibrary, WireReader, WireWriter, writeDrive, writeRows } from "./wire.ts";

const hex = (bytes: Uint8Array): string => Buffer.from(bytes).toString("hex");

describe("the send module's wire", () => {
  it("writes numbers, texts, blobs and the missing mark little-endian", () => {
    const w = new WireWriter().u32(1).i32(-2).i64(-3n).u64(4).text("é").blob(new Uint8Array([9])).maybeText(null).maybeBytes(null);
    assert.equal(
      hex(w.finish()),
      "01000000" + "feffffff" + "fdffffffffffffff" + "0400000000000000" + "02000000c3a9" + "0100000009" + "ffffffff" + "ffffffff"
    );
  });

  it("writes and reads each kind of value", () => {
    const values = [null, -1n, 1.5, "a", new Uint8Array([1, 2])];
    const w = new WireWriter();
    for (const value of values) w.value(value);
    const bytes = w.finish();
    assert.equal(hex(bytes), "00" + "01ffffffffffffffff" + "02000000000000f83f" + "030100000061" + "04020000000102");
    const r = new WireReader(bytes);
    assert.deepEqual(
      values.map(() => r.value()),
      values
    );
    assert.equal(r.done, true);
    assert.throws(() => new WireReader(new Uint8Array([7])).value(), /tag is 7/);
  });

  it("grows past its first buffer", () => {
    const big = new Uint8Array(1000).fill(7);
    const bytes = new WireWriter().blob(big).blob(big).finish();
    const r = new WireReader(bytes);
    assert.deepEqual([r.blob(), r.blob()], [big, big]);
  });

  it("fails, and does not read past the end, on an answer cut short anywhere", () => {
    const bytes = new WireWriter().text("abc").blob(new Uint8Array(3)).u32(2).finish();
    for (let length = 0; length < bytes.length; length++) {
      const r = new WireReader(bytes.subarray(0, length));
      assert.throws(() => {
        r.text();
        r.blob();
        r.list(() => r.u32());
      }, RangeError);
    }
    assert.throws(() => new WireReader(new WireWriter().u32(5).finish()).count(), /5 items in 0 bytes/);
    assert.throws(() => new WireReader(new WireWriter().u32(0xffffffff).finish()).text(), /missing/);
    assert.throws(() => new WireReader(new WireWriter().u32(0xffffffff).finish()).blob(), /missing/);
  });

  it("writes a drive as the Rust side reads it", () => {
    const drive = writeDrive(new WireWriter(), {
      sysinfo: "S",
      extended: null,
      cdb: null,
      db: new Uint8Array([1]),
      artwork: null,
      images: [["F", 2]],
      music: [["F00", ["A.mp3"]]]
    }).finish();
    assert.equal(
      hex(drive),
      "0100000053" + "ffffffff" + "ffffffff" + "0100000001" + "ffffffff" + "01000000" + "0100000046" + "0200000000000000" + "01000000" + "03000000463030" + "01000000" + "05000000412e6d7033"
    );
  });

  it("writes rows, each as many values as columns", () => {
    const rows = writeRows(new WireWriter(), [{ file: "f", tables: [{ name: "t", columns: ["a"], rows: [[1n]] }] }]).finish();
    assert.equal(hex(rows), "01000000" + "0100000066" + "01000000" + "0100000074" + "01000000" + "0100000061" + "01000000" + "010100000000000000");
    assert.throws(() => writeRows(new WireWriter(), [{ file: "f", tables: [{ name: "t", columns: ["a"], rows: [[]] }] }]), /0 values for 1 columns/);
  });

  it("reads a library to make", () => {
    const w = new WireWriter().u32(1).text("Library.itdb").text("main").u32(4096).i64(26n).u32(2);
    w.text("t").text("CREATE TABLE t (a)").u32(1).text("a").u32(1).value(5n);
    w.text("e").text("CREATE TABLE e (b)").u32(0).u32(0);
    w.u32(1).text("fix").text("ALTER TABLE t ADD c");
    assert.deepEqual(readLibrary(new WireReader(w.finish())), {
      files: [
        {
          name: "Library.itdb",
          schema: "main",
          pageSize: 4096,
          userVersion: 26n,
          tables: [
            { name: "t", create: "CREATE TABLE t (a)", columns: ["a"], rows: [[5n]] },
            { name: "e", create: "CREATE TABLE e (b)", columns: [], rows: [] }
          ]
        }
      ],
      commands: [{ name: "fix", sql: "ALTER TABLE t ADD c" }]
    });
  });
});
