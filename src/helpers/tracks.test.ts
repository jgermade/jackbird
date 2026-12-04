import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { track } from "./fixtures.test-support.ts";
import { inferDiscNumber, trackNumberOrder } from "./tracks.ts";

describe("inferDiscNumber", () => {
  it("reads the disc from a CD or Disc folder, in any case and separator", () => {
    assert.equal(inferDiscNumber(track("Album/CD2/01.mp3")), 2);
    assert.equal(inferDiscNumber(track("Album/disc 3/01.mp3")), 3);
    assert.equal(inferDiscNumber(track("Album/Disc_10/01.mp3")), 10);
    assert.equal(inferDiscNumber(track("cd-4/01.mp3")), 4);
  });

  it("takes the disc tag first, its number before any total", () => {
    assert.equal(inferDiscNumber(track("Album/CD2/01.mp3", { discNumber: "3/4" })), 3);
    assert.equal(inferDiscNumber(track("Album/01.mp3", { discNumber: "2" })), 2);
    assert.equal(inferDiscNumber(track("Album/CD2/01.mp3", { discNumber: "0" })), 2);
    assert.equal(inferDiscNumber(track("Album/01.mp3", { discNumber: "x" })), 1);
  });

  it("is disc 1 when no folder names one", () => {
    assert.equal(inferDiscNumber(track("Album/01.mp3")), 1);
    assert.equal(inferDiscNumber(track("Album/cd2.mp3")), 1);
    assert.equal(inferDiscNumber(track("Album/CDs/01.mp3")), 1);
  });
});

describe("trackNumberOrder", () => {
  it("is the first number in the track number", () => {
    assert.equal(trackNumberOrder(track("a.mp3", { trackNumber: "07" })), 7);
    assert.equal(trackNumberOrder(track("a.mp3", { trackNumber: "3/12" })), 3);
    assert.equal(trackNumberOrder(track("a.mp3", { trackNumber: "Side B, 2" })), 2);
  });

  it("sorts a track without one last", () => {
    assert.equal(trackNumberOrder(track("a.mp3")), Number.POSITIVE_INFINITY);
  });
});
