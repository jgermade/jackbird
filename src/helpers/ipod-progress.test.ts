import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { ipodShare, type IpodStep } from "./ipod-progress.ts";

const WEB: IpodStep[] = ["read", "prepare", "copy", "finish"];

describe("ipodShare", () => {
  it("goes through the steps in order, never back, and is not 100 until the write ends", () => {
    const shares = WEB.flatMap((step) => [0, 0.5, 1].map((done) => ipodShare(WEB, { step, done })));
    assert.deepEqual(shares, [0, 5, 10, 10, 15, 20, 20, 57, 95, 95, 97, 99]);
  });

  it("counts only the steps the write has", () => {
    assert.equal(ipodShare(["copy"], { step: "copy", done: 0.5 }), 50);
    assert.equal(ipodShare(["copy"], { step: "prepare", done: 1 }), 0);
    assert.equal(ipodShare([], { step: "copy", done: 1 }), 0);
  });

  it("keeps within the step", () => {
    assert.equal(ipodShare(["copy"], { step: "copy", done: -1 }), 0);
    assert.equal(ipodShare(["copy", "finish"], { step: "copy", done: 7 }), 93);
  });
});
