import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { RENAME_FIELDS, RENAME_PRESETS, completeField, fieldQuery, fieldsFor, fillPattern, readTags, safeName } from "./rename.ts";

const track = (relativePath: string, metadata: Partial<{ title: string; artist: string; album: string; year: string; genre: string; trackNumber: string }> = {}) => ({
  id: relativePath,
  name: relativePath.split("/").pop() ?? relativePath,
  relativePath,
  metadata: { title: "", artist: "", album: "", year: "", genre: "", trackNumber: "", discNumber: "", albumArtist: "", compilation: "", composer: "", comment: "", lyrics: "", bpm: "", coverDataUrl: null, ...metadata }
});

const soWhat = track("Jazz/Kind of Blue/01 so what.mp3", { title: "So What", artist: "Miles Davis", album: "Kind of Blue", year: "1959", genre: "Jazz", trackNumber: "1/5" });

describe("fillPattern", () => {
  it("puts each field's value in its place", () => {
    assert.equal(fillPattern("%track% - %title%", soWhat), "01 - So What");
    assert.equal(fillPattern("%artist% - %album% (%year%) %genre%", soWhat), "Miles Davis - Kind of Blue (1959) Jazz");
    assert.equal(fillPattern("%filename% [%disc%]", soWhat), "01 so what [1]");
    assert.equal(fillPattern("%album_artist% - %album%", { ...soWhat, metadata: { ...soWhat.metadata, albumArtist: "Miles Davis Sextet" } }), "Miles Davis Sextet - Kind of Blue");
    assert.equal(fillPattern("%ALBUM_ARTIST%", soWhat), "");
  });

  it("puts the first of several genres", () => {
    const two = { ...soWhat, metadata: { ...soWhat.metadata, genre: "Cool Jazz; Modal Jazz" } };
    assert.equal(fillPattern("%genre%/%album%", two), "Cool Jazz/Kind of Blue");
    assert.equal(fillPattern("%genre%", { ...soWhat, metadata: { ...soWhat.metadata, genre: " ; Bebop" } }), "Bebop");
  });

  it("pads the track number to the width it is given, and reads fields in any case", () => {
    assert.equal(fillPattern("%TRACK%", soWhat, 3), "001");
    assert.equal(fillPattern("%Title%", soWhat), "So What");
  });

  it("leaves an unknown field as typed, and an empty one empty", () => {
    assert.equal(fillPattern("%mood% %title%", soWhat), "%mood% So What");
    assert.equal(fillPattern("%track% - %title%", track("a.mp3")), " - ");
  });

  it("reads the disc from the folder", () => {
    assert.equal(fillPattern("%disc%-%track%", track("Album/Disc 2/a.mp3", { trackNumber: "4" })), "2-04");
  });
});

describe("safeName", () => {
  it("replaces what a file name cannot hold, and trims", () => {
    assert.equal(safeName(' AC/DC: "Back" <In> Black? * | \\ '), 'AC_DC_ _Back_ _In_ Black_ _ _ _');
    assert.equal(safeName("tab\there\u0000"), "tab_here_");
    assert.equal(safeName("Trailing dots... "), "Trailing dots");
    assert.equal(safeName("  "), "");
  });
});

describe("the fields and the presets", () => {
  it("offers them", () => {
    assert.ok(RENAME_FIELDS.includes("title"));
    assert.equal(RENAME_PRESETS[0], "%track% - %title%");
  });
});

describe("readTags: tags from a file's name", () => {
  it("reads a pattern's fields from the name, without its extension", () => {
    assert.deepEqual(readTags("%track% - %title%", track("Album/03 - So What.mp3")), { trackNumber: "3", title: "So What" });
    assert.deepEqual(readTags("%track%. %artist% - %title%", track("Album/7. Miles Davis - Blue in Green.flac")), {
      trackNumber: "7",
      artist: "Miles Davis",
      title: "Blue in Green"
    });
  });

  it("keeps the total a track had, and takes the text between the fields as it is", () => {
    assert.deepEqual(readTags("%track% - %title%", track("A/03 - Song.mp3", { trackNumber: "1/12" })), { trackNumber: "3/12", title: "Song" });
    assert.deepEqual(readTags("[%year%] (%album%) %title%", track("x/[1959] (Kind of Blue) So What.mp3")), { year: "1959", album: "Kind of Blue", title: "So What" });
    assert.deepEqual(readTags("%album_artist%/%album%/%title%", track("Miles Davis Sextet/Kind of Blue/So What.mp3")), { albumArtist: "Miles Davis Sextet", album: "Kind of Blue", title: "So What" });
  });

  it("reads the parent folders a pattern names with /, from the end of the path", () => {
    assert.deepEqual(readTags("%artist%/%album%/%track% - %title%", track("Music/Miles Davis/Kind of Blue/01 - So What.mp3")), {
      artist: "Miles Davis",
      album: "Kind of Blue",
      trackNumber: "1",
      title: "So What"
    });
    // Fewer folders than the pattern asks for: no match.
    assert.equal(readTags("%artist%/%album%/%title%", track("So What.mp3")), null);
  });

  it("does not match a name of another shape; digits fields take digits alone", () => {
    assert.equal(readTags("%track% - %title%", track("So What.mp3")), null);
    assert.equal(readTags("%track% - %title%", track("one - So What.mp3")), null);
    assert.equal(readTags("", track("01 - So What.mp3")), null);
  });

  it("reads nothing from %filename% or an unknown %word%", () => {
    assert.deepEqual(readTags("%filename%", track("So What.mp3")), {});
    assert.deepEqual(readTags("%foo% - %title%", track("x - So What.mp3")), { title: "So What" });
  });
});

describe("typing a field: fieldQuery, fieldsFor, completeField", () => {
  it("knows a field is being typed after an opening %, not after a closing one", () => {
    assert.deepEqual(fieldQuery("%", 1), { start: 0, query: "" });
    assert.deepEqual(fieldQuery("%track% - %ti", 13), { start: 10, query: "ti" });
    assert.equal(fieldQuery("%track%", 7), null);
    assert.equal(fieldQuery("%track% - ", 10), null);
    assert.equal(fieldQuery("100% sure", 9), null);
    assert.equal(fieldQuery("no field", 8), null);
  });

  it("offers the fields that begin with what is typed", () => {
    assert.deepEqual(fieldsFor(""), [...RENAME_FIELDS]);
    assert.deepEqual(fieldsFor("t"), ["title", "track"]);
    assert.deepEqual(fieldsFor("AR"), ["artist"]);
    assert.deepEqual(fieldsFor("al"), ["album", "album_artist"]);
    assert.deepEqual(fieldsFor("x"), []);
  });

  it("completes the field being typed, the caret after it", () => {
    assert.deepEqual(completeField("%track% - %ti", 13, "title"), { value: "%track% - %title%", caret: 17 });
    // Typed in the middle: the rest of a name and its closing % are replaced too.
    assert.deepEqual(completeField("%ar% - x", 3, "artist"), { value: "%artist% - x", caret: 8 });
    assert.deepEqual(completeField("%album_a", 8, "album_artist"), { value: "%album_artist%", caret: 14 });
    assert.deepEqual(completeField("plain", 5, "title"), { value: "plain", caret: 5 });
  });
});

describe("the composer and the comment in patterns", () => {
  it("fills them, and reads them back from a name", () => {
    const piece = track("Classical/Bolero.mp3", { title: "Boléro", composer: "Ravel" } as never);
    assert.equal(fillPattern("%composer% - %title%", piece), "Ravel - Boléro");
    assert.deepEqual(readTags("%composer% - %title%", track("x/Ravel - Boléro.mp3")), { composer: "Ravel", title: "Boléro" });
  });
});
