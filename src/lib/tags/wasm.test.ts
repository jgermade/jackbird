// The shared fixtures (fixtures/tags/, made by make.mjs and make-m4a.mjs) against the built
// module (src/lib/tags/engine.wasm, scripts/build-wasm.mjs, which `npm test`
// runs first), as the app drives it (./engine.ts): what reading each gives,
// its layout and audio region, and what saving a new title gives. The same
// expectations `cargo test` checks natively.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { describe, it } from "node:test";
import { fileURLToPath } from "node:url";
import {
  ID_FIELDS,
  WIRE_FIELDS,
  type WireEdit,
} from "../../helpers/tagwire.ts";
import { layoutOf, readBlob, readOf, writeOf } from "./engine.ts";
import { TagError } from "./error.ts";
import { instantiate, type Engine } from "./wasm.ts";

type Case = {
  name: string;
  file: string;
  format: "mp3" | "flac" | "mp4";
  fields: Record<string, string>;
  cover: { file: string; mime: string; sha1: string } | null;
  write: string;
  region: { start: number; end: number; sha1: string };
  size: number;
};

const fixtures = new URL("../../../fixtures/tags/", import.meta.url);
const casesIn = (name: string): Case[] =>
  JSON.parse(readFileSync(new URL(name, fixtures), "utf8")).cases;
// MP3 and FLAC, then MPEG-4 audio (RECORD/2026-11-28.aac-m4a.WIP.md, A3).
const cases: Case[] = [...casesIn("cases.json"), ...casesIn("cases-m4a.json")];
const bytesOf = (name: string) =>
  new Uint8Array(readFileSync(new URL(name, fixtures)));
const sha1 = (bytes: Uint8Array) =>
  createHash("sha1").update(bytes).digest("hex");
const engine: Engine = await instantiate(
  readFileSync(fileURLToPath(new URL("./engine.wasm", import.meta.url))),
);
const keep = { keep: true } as const;
const NO_IDS = Object.fromEntries(ID_FIELDS.map((id) => [id, ""]));
/** A case's fields on the wire: the key, style and ReplayGain fields (`cargo test` checks them) are
 *  not on it. */
const wired = (fields: Record<string, string>) =>
  Object.fromEntries(
    Object.entries({ ...NO_IDS, ...fields }).filter(([name]) =>
      (WIRE_FIELDS as readonly string[]).includes(name),
    ),
  );

// The engine as the app drives it, on whole files.
const read = (bytes: Uint8Array) =>
  readOf(engine, bytes, layoutOf(engine, bytes));
const write = (bytes: Uint8Array, edit: WireEdit) =>
  writeOf(engine, bytes, layoutOf(engine, bytes), edit);
const region = (bytes: Uint8Array) => layoutOf(engine, bytes).audio;

describe("the tag engine as wasm, on the fixtures", () => {
  it("has every case", () => {
    assert.ok(cases.length >= 26 + 14);
    assert.equal(cases.filter((one) => one.format === "mp4").length, 14);
  });

  for (const fixture of cases) {
    describe(fixture.name, () => {
      const bytes = bytesOf(fixture.file);

      it("reads as cases.json says", () => {
        assert.equal(bytes.length, fixture.size);
        const layout = layoutOf(engine, bytes);
        assert.equal(layout.format, fixture.format);
        const tags = read(bytes);
        assert.equal(tags.format, fixture.format);
        // cases.json names the ids a file has; the engine gives every field, the others empty.
        assert.deepEqual(tags.fields, wired(fixture.fields));
        if (fixture.cover) {
          assert.equal(tags.cover?.mime, fixture.cover.mime);
          assert.equal(sha1(tags.cover!.data), fixture.cover.sha1);
        } else {
          assert.equal(tags.cover, null);
        }
      });

      it("reads the same from a Blob, its head and tail only", async () => {
        const tags = await readBlob(engine, new Blob([bytes]));
        assert.equal(tags?.format, fixture.format);
        assert.deepEqual(tags?.fields, wired(fixture.fields));
        assert.equal(
          tags?.cover ? sha1(tags.cover.data) : null,
          fixture.cover?.sha1 ?? null,
        );
      });

      it("has its audio region", () => {
        const { start, end } = region(bytes);
        assert.deepEqual(
          { start, end },
          { start: fixture.region.start, end: fixture.region.end },
        );
        assert.equal(sha1(bytes.subarray(start, end)), fixture.region.sha1);
      });

      it(`saves a new title: ${fixture.write}`, () => {
        const save = () =>
          write(bytes, { fields: { title: "New title" }, cover: keep });
        if (fixture.write !== "ok") {
          assert.throws(
            save,
            (error: unknown) =>
              error instanceof TagError && error.code === fixture.write,
          );
          return;
        }
        const out = save();
        const back = read(out);
        assert.deepEqual(
          back.fields,
          wired({ ...fixture.fields, title: "New title" }),
        );
        const after = region(out);
        assert.equal(
          sha1(out.subarray(after.start, after.end)),
          fixture.region.sha1,
        );
      });
    });
  }
});

describe("the tag engine as wasm", () => {
  const mp3 = bytesOf(cases.find((one) => one.name === "mp3-v23-padded")!.file);

  it("gives the same bytes back for an edit that changes nothing", () => {
    assert.deepEqual(write(mp3, { fields: {}, cover: keep }), mp3);
  });

  it("sets and removes the cover", () => {
    const cover = {
      mime: "image/png",
      data: Uint8Array.of(0x89, 0x50, 0x4e, 0x47, 1, 2, 3),
    };
    const set = write(mp3, { fields: {}, cover: { set: cover } });
    assert.deepEqual(read(set).cover, cover);
    let file = set;
    while (read(file).cover) {
      file = write(file, { fields: {}, cover: { remove: true } });
    }
    assert.equal(read(file).fields.title, "Before");
  });

  it("refuses a year the tag cannot hold, by its code", () => {
    assert.throws(
      () => write(mp3, { fields: { year: "c. 1959" }, cover: keep }),
      (error: unknown) =>
        error instanceof TagError &&
        error.code === "invalid-year" &&
        /c\. 1959/.test(error.message),
    );
  });

  it("reads nothing from a Blob that is not MP3 or FLAC", async () => {
    assert.equal(
      await readBlob(
        engine,
        new Blob([new TextEncoder().encode("not audio at all")]),
      ),
      null,
    );
  });

  it("gives no format for what is not MP3 or FLAC, and refuses to read it", () => {
    const other = Uint8Array.of(1, 2, 3);
    assert.deepEqual(layoutOf(engine, other), {
      format: null,
      tags: { start: 0, end: 0 },
      audio: { start: 0, end: 3 },
    });
    assert.throws(
      () => read(other),
      (error: unknown) =>
        error instanceof TagError && error.code === "not-supported",
    );
  });

  it("never hands the module a file's audio, however large", () => {
    const large = new Uint8Array(mp3.length + 32 * 1024 * 1024);
    large.set(mp3);
    let largest = 0;
    const watched: Engine = {
      layout: (head, tail, length) => (
        (largest = Math.max(largest, head.length + tail.length)),
        engine.layout(head, tail, length)
      ),
      read: (head, layout) => (
        (largest = Math.max(largest, head.length)),
        engine.read(head, layout)
      ),
      write: (head, layout, edit) => (
        (largest = Math.max(largest, head.length)),
        engine.write(head, layout, edit)
      ),
      get broken() {
        return engine.broken;
      },
    };
    const layout = layoutOf(watched, large);
    assert.equal(readOf(watched, large, layout).fields.title, "Before");
    const out = writeOf(watched, large, layout, {
      fields: { title: "Big" },
      cover: keep,
    });
    assert.equal(out.length, large.length);
    assert.deepEqual(
      out.subarray(layout.tags.end),
      large.subarray(layout.tags.end),
    );
    assert.ok(
      largest <= 64 * 1024 + 160,
      `the module was given ${largest} bytes`,
    );
  });

  it("follows a head that has to grow, past a large cover", () => {
    const cover = { mime: "image/jpeg", data: new Uint8Array(300_000).fill(7) };
    const covered = write(mp3, { fields: {}, cover: { set: cover } });
    const layout = layoutOf(engine, covered);
    assert.ok(layout.tags.end > 300_000);
    assert.deepEqual(read(covered).cover, cover);
  });

  it("saves an .m4a's tags and cover with its audio in place, and its head alone goes to the module", () => {
    const m4a = bytesOf(
      cases.find((one) => one.name === "m4a-faststart-padded")!.file,
    );
    const cover = {
      mime: "image/png",
      data: Uint8Array.of(0x89, 0x50, 0x4e, 0x47, 1, 2, 3),
    };
    const layout = layoutOf(engine, m4a);
    const out = write(m4a, {
      fields: { title: "Nuevo", artist: "Ölgaard", track: "7/9" },
      cover: { set: cover },
    });
    // The room after ilst took it: the same length, the audio where it was.
    assert.equal(out.length, m4a.length);
    assert.deepEqual(
      out.subarray(layout.tags.end),
      m4a.subarray(layout.tags.end),
    );
    const back = read(out);
    assert.deepEqual(
      [
        back.fields.title,
        back.fields.artist,
        back.fields.track,
        back.fields.album,
      ],
      ["Nuevo", "Ölgaard", "7/9", "Album"],
    );
    assert.deepEqual(back.cover, cover);
    assert.equal(back.format, "mp4");
    assert.ok(
      layout.tags.end < m4a.length,
      "the module is given the head, not the audio",
    );
  });

  it("reads and saves an .m4a whose tags follow its audio from what follows it, never the audio", async () => {
    const fixture = cases.find(
      (one) => one.name === "m4a-made-by-ffmpeg-long",
    )!;
    const m4a = bytesOf(fixture.file);
    const { start, end } = fixture.region;
    // A Blob that records the slices read of it.
    const slices: [number, number][] = [];
    const blob = new Blob([m4a]);
    const watched = {
      size: blob.size,
      slice: (from: number, to: number) => (
        slices.push([from, to]),
        blob.slice(from, to)
      ),
    } as unknown as Blob;
    const tags = await readBlob(engine, watched);
    assert.equal(tags?.fields.title, "Long");
    // The last bytes, the first head (64 KiB of the audio's 120 KB), then all that follows the audio.
    assert.deepEqual(slices, [
      [m4a.length - 160, m4a.length],
      [0, 64 * 1024],
      [end, m4a.length],
    ]);
    assert.ok(end - start > 64 * 1024);

    let largest = 0;
    const counting: Engine = {
      layout: engine.layout,
      read: (head, layout) => (
        (largest = Math.max(largest, head.length)),
        engine.read(head, layout)
      ),
      write: (head, layout, edit) => (
        (largest = Math.max(largest, head.length)),
        engine.write(head, layout, edit)
      ),
      get broken() {
        return engine.broken;
      },
    };
    const layout = layoutOf(engine, m4a);
    assert.deepEqual(layout.tags, { start: end, end: m4a.length });
    assert.equal(readOf(counting, m4a, layout).fields.album, "Album");
    const out = writeOf(counting, m4a, layout, {
      fields: { title: "Saved after the audio" },
      cover: keep,
    });
    assert.equal(
      largest,
      m4a.length - end,
      "the module is given what follows the audio, not the audio",
    );
    assert.deepEqual(out.subarray(0, end), m4a.subarray(0, end));
    assert.equal(read(out).fields.title, "Saved after the audio");
  });

  it("refuses an .m4a track number that is not a number, by its code", () => {
    const m4a = bytesOf(
      cases.find((one) => one.name === "m4a-faststart-padded")!.file,
    );
    assert.throws(
      () => write(m4a, { fields: { track: "three" }, cover: keep }),
      (error: unknown) =>
        error instanceof TagError && error.code === "refused-fields",
    );
  });

  it("refuses a splice that does not replace the tags it was given", () => {
    const layout = layoutOf(engine, mp3);
    const lying: Engine = {
      ...engine,
      layout: engine.layout,
      read: engine.read,
      write: (head, at, edit) => ({
        ...engine.write(head, at, edit),
        replace: { start: 0, end: 1 },
      }),
      broken: false,
    };
    assert.throws(
      () =>
        writeOf(lying, mp3, layout, { fields: { title: "X" }, cover: keep }),
      (error: unknown) =>
        error instanceof TagError && error.code === "refused-audio",
    );
  });
});
