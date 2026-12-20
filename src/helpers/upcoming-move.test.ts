import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { upcomingMove, upcomingNudge } from "./upcoming-move.ts";

const q = { state: "queued" };
const s = { state: "suggested" };
const list = [q, q, s, s, s];

describe("upcomingMove", () => {
  it("takes a queued song anywhere", () => {
    assert.deepEqual(upcomingMove(list, 0, 1), { to: 1 });
    assert.deepEqual(upcomingMove(list, 1, 3), { to: 3 });
    assert.equal(upcomingMove(list, 1, 1), null);
  });
  it("queues a suggested song taken up among the queued ones", () => {
    assert.deepEqual(upcomingMove(list, 4, 0), { to: 0, queued: true });
    assert.deepEqual(upcomingMove(list, 4, 2), { to: 2, queued: true });
    assert.deepEqual(upcomingMove(list, 2, 2), { to: 2, queued: true });
  });
  it("leaves the suggested songs in their order", () => {
    assert.equal(upcomingMove(list, 4, 3), null);
    assert.equal(upcomingMove(list, 2, 4), null);
  });
  it("with nothing queued, a suggested song goes first, queued", () => {
    assert.deepEqual(upcomingMove([s, s, s], 2, 0), { to: 0, queued: true });
    assert.equal(upcomingMove([s, s, s], 2, 1), null);
  });
  it("names no place out of the list", () => {
    assert.equal(upcomingMove(list, -1, 0), null);
    assert.equal(upcomingMove(list, 0, 5), null);
    assert.equal(upcomingMove([q, q], 0, 1)?.to, 1);
  });
});

describe("upcomingNudge", () => {
  it("moves a queued song a place", () => {
    assert.deepEqual(upcomingNudge(list, 1, -1), { to: 0 });
    assert.equal(upcomingNudge(list, 0, -1), null);
  });
  it("takes a suggested song up to right after the queued ones, never down", () => {
    assert.deepEqual(upcomingNudge(list, 4, -1), { to: 2, queued: true });
    assert.deepEqual(upcomingNudge(list, 2, -1), { to: 2, queued: true });
    assert.equal(upcomingNudge(list, 2, 1), null);
  });
});
