import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { albumHeight, albumsBetween, albumTops, sizesFrom, type CardSizes } from "./album-window.ts";

const sizes: CardSizes = { card: 100, disc: 30, row: 36, least: 120 };

describe("albumHeight", () => {
  it("adds each disc's head and rows to the card", () => {
    assert.equal(albumHeight([10], sizes), 100 + 30 + 360);
    assert.equal(albumHeight([2, 3], sizes), 100 + 30 + 72 + 30 + 108);
  });

  it("is never less than a card's least, and a measure stands", () => {
    assert.equal(albumHeight([], sizes), 120);
    assert.equal(albumHeight([10], sizes, 512), 512);
    assert.equal(albumHeight([10], sizes, 0), 0);
  });
});

describe("albumTops", () => {
  it("puts each album after the one before and the gap", () => {
    assert.deepEqual(albumTops([100, 50, 20], 10), [0, 110, 170]);
    assert.deepEqual(albumTops([], 10), []);
  });
});

describe("albumsBetween", () => {
  const heights = [100, 100, 100, 100, 100];
  const tops = albumTops(heights, 10); // 0, 110, 220, 330, 440

  it("takes the albums with some part in the span", () => {
    assert.deepEqual(albumsBetween(tops, heights, 0, 50), [0, 1]);
    assert.deepEqual(albumsBetween(tops, heights, 105, 225), [1, 3]);
    assert.deepEqual(albumsBetween(tops, heights, 150, 300), [1, 3]);
  });

  it("leaves out an album that ends where the span starts, or starts where it ends", () => {
    assert.deepEqual(albumsBetween(tops, heights, 100, 110), [1, 1]);
    assert.deepEqual(albumsBetween(tops, heights, 99, 111), [0, 2]);
  });

  it("is empty past either end, and all of them for a span over all", () => {
    assert.deepEqual(albumsBetween(tops, heights, 1000, 2000), [5, 5]);
    assert.deepEqual(albumsBetween(tops, heights, -500, -100), [0, 0]);
    assert.deepEqual(albumsBetween(tops, heights, -100, 1000), [0, 5]);
    assert.deepEqual(albumsBetween([], [], 0, 100), [0, 0]);
  });
});

describe("sizesFrom", () => {
  it("takes the card's and a disc's own heights from the cards measured, the middle one of each", () => {
    const measured = sizesFrom(
      [
        { height: 100 + 30 + 360, discs: [{ height: 30 + 360, songs: 10 }] },
        { height: 104 + 28 + 72 + 32 + 108, discs: [{ height: 28 + 72, songs: 2 }, { height: 32 + 108, songs: 3 }] },
        { height: 400, discs: [{ height: 30, songs: 0 }] }
      ],
      36,
      sizes
    );
    assert.deepEqual(measured, { card: 104, disc: 30, row: 36, least: 344 });
  });

  it("keeps what it had with nothing measured, the row's height as now", () => {
    assert.deepEqual(sizesFrom([], 40, sizes), { ...sizes, row: 40 });
    assert.deepEqual(sizesFrom([{ height: 200, discs: [] }], 40, sizes), { ...sizes, row: 40 });
  });
});
