import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { queueSlot } from "./queue-slot.ts";

describe("queueSlot", () => {
  it("takes the gap nearest the pointer", () => {
    assert.deepEqual(queueSlot(100 + 40 * 1.4, 100, 40, 5), { slot: 1, line: 140 });
    assert.deepEqual(queueSlot(100 + 40 * 1.6, 100, 40, 5), { slot: 2, line: 180 });
  });
  it("goes before the first above the rows, after the last below them", () => {
    assert.deepEqual(queueSlot(20, 100, 40, 3), { slot: 0, line: 100 });
    assert.deepEqual(queueSlot(900, 100, 40, 3), { slot: 3, line: 220 });
  });
  it("with nothing queued, lands where the queued ones would start", () => {
    assert.deepEqual(queueSlot(500, 100, 40, 0), { slot: 0, line: 100 });
  });
  it("without a row height, after the last", () => {
    assert.deepEqual(queueSlot(0, 100, 0, 2), { slot: 2, line: 100 });
  });
});
