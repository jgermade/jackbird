// What JSON cannot carry (NaN); the rest is in fixtures/helpers/split.json.
import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { SPLIT, clampSplit } from "./split.ts";

describe("clampSplit", () => {
  it("starts from the initial width for one that is not a number", () => {
    assert.equal(clampSplit(Number.NaN, 70), SPLIT.initial);
  });
});
