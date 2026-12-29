import assert from "node:assert/strict";
import test from "node:test";
import { replacedSizes } from "./samples.ts";

// parseSampleList's cases are the shared ones (fixtures/helpers/samples.json).

test("reads the sizes a track had before", () => {
  assert.deepEqual(replacedSizes({ label: "M", files: ["One.mp3"], replaces: { "One.mp3": [120, 340] } }), { "One.mp3": [120, 340] });
});

test("leaves out what is not a list of sizes", () => {
  assert.deepEqual(replacedSizes({ replaces: { "One.mp3": "120", "Two.mp3": [0], "Three.mp3": [1.5], "Four.mp3": [7] } }), { "Four.mp3": [7] });
  for (const value of [null, undefined, "x", {}, { replaces: null }, { replaces: 3 }]) assert.deepEqual(replacedSizes(value), {});
});
