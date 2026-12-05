import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { emptyMetadata } from "./metadata.ts";
import { DEFAULT_COMPILATION_PATTERN, DEFAULT_DROP_PATTERN, dropPath, tagsChanged, tidyTags } from "./drop.ts";

const song = (tags: Partial<ReturnType<typeof emptyMetadata>>) => ({ ...emptyMetadata(), ...tags });

describe("tidyTags", () => {
  it("trims, makes runs of spaces one and keeps a year's four digits", () => {
    const tidy = tidyTags(song({ title: "  Livin'   On A Prayer ", year: "1986-08-18", trackNumber: " 3/12 " }));
    assert.equal(tidy.title, "Livin' On A Prayer");
    assert.equal(tidy.year, "1986");
    assert.equal(tidy.trackNumber, "3/12");
    assert.ok(tagsChanged(song({ title: "  a" }), tidyTags(song({ title: "  a" }))));
    assert.ok(!tagsChanged(song({ title: "a" }), tidyTags(song({ title: "a" }))));
    // Beyond the text fields: what an iPod's database gives a copy, the compilation mark included.
    assert.ok(tagsChanged(song({}), song({ compilation: "1" })));
    assert.ok(tagsChanged(song({ lyrics: "la" }), song({ lyrics: "" })));
    assert.ok(!tagsChanged(song({ bpm: undefined }), song({ bpm: "" })));
  });
});

describe("dropPath", () => {
  it("lays a song out by the pattern, its extension kept", () => {
    const tags = song({ artist: "Bon Jovi", year: "1986", album: "Slippery When Wet", trackNumber: "3/12", title: "Livin' On A Prayer" });
    assert.equal(dropPath(DEFAULT_DROP_PATTERN, "x.FLAC", tags), "Bon Jovi/1986 - Slippery When Wet/03 Livin' On A Prayer.FLAC");
  });

  it("tidies a part a missing field leaves, and leaves out an empty one", () => {
    const tags = song({ artist: "Bon Jovi", album: "Greatest Hits", title: "Always" });
    assert.equal(dropPath(DEFAULT_DROP_PATTERN, "a.mp3", tags), "Bon Jovi/Greatest Hits/Always.mp3");
    assert.equal(dropPath("%artist%/%album% (%year%)/%title%", "a.mp3", song({ title: "T" })), "T.mp3");
  });

  it("lays a compilation out by its own pattern, the folder's name kept", () => {
    const tags = song({ artist: "Various", album: "Now 1", trackNumber: "7", title: "Hit", compilation: "1" });
    assert.equal(dropPath(DEFAULT_COMPILATION_PATTERN, "x.mp3", tags), "_compilations/Now 1/07 Hit.mp3");
  });

  it("makes each part safe, and falls back on the name with nothing left", () => {
    assert.equal(dropPath("%artist%/%title%", "a.mp3", song({ artist: "AC/DC", title: "What? Now" })), "AC_DC/What_ Now.mp3");
    assert.equal(dropPath("%title%", "orig.mp3", song({})), "orig.mp3");
  });
});

describe("the rest of the cases", () => {
  it("tidies the separators and brackets a missing field leaves", () => {
    assert.equal(dropPath("%artist% - - %album% [%year%] (%genre%)/%title%", "a.mp3", song({ artist: "A", album: "B", title: "T" })), "A - B/T.mp3");
    assert.equal(dropPath("%title%", "noext", song({ title: "T" })), "T");
  });

  it("keeps a year with no four digits as it is, and tidies a song with nothing to tidy", () => {
    assert.equal(tidyTags(song({ year: "86" })).year, "86");
    const odd = { ...song({}), comment: null } as unknown as ReturnType<typeof emptyMetadata>;
    assert.equal(tidyTags(odd).comment, "");
  });
});
