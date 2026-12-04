// What JSON cannot carry (NaN); the rest is in fixtures/helpers/plays.json.
import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { countsAsPlayed } from "./plays.ts";

describe("countsAsPlayed", () => {
  it("counts nothing without a duration or a position", () => {
    assert.equal(countsAsPlayed(10, Number.NaN), false);
    assert.equal(countsAsPlayed(Number.NaN, 100), false);
  });
});
