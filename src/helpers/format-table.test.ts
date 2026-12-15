import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { formatTable, sampleBits } from "./format-table.ts";
import type { DeviceInfo, Route } from "./output.ts";

const k3: DeviceInfo = {
  id: "k3",
  name: "FiiO K3 ",
  default: false,
  modes: ["shared", "exclusive"],
  formats: [
    { rate: 96000, bits: 32 },
    { rate: 44100, bits: 16 },
    { rate: 44100, bits: 32 },
    { rate: 96000, bits: 16 },
    { rate: 384000, bits: 32 }
  ]
};
const route = (sample: string, rate = 96000, device = "FiiO K3"): Route => ({ device, mode: "shared", rate, sample, fidelity: "bit-perfect" });

describe("sampleBits", () => {
  it("reads a device's own depth, and not a float's", () => {
    assert.equal(sampleBits("i16"), 16);
    assert.equal(sampleBits("i24high"), 24);
    assert.equal(sampleBits("24-bit"), 24);
    assert.equal(sampleBits("I32"), 32);
    assert.equal(sampleBits("f32"), null);
    assert.equal(sampleBits(""), null);
  });
});

describe("formatTable", () => {
  it("lays the rates and depths out lowest first, and which pairs it takes", () => {
    const table = formatTable(k3, null)!;
    assert.deepEqual(table.rates, [44100, 96000, 384000]);
    assert.deepEqual(table.bits, [16, 32]);
    assert.ok(table.takes(44100, 16) && table.takes(384000, 32));
    assert.ok(!table.takes(384000, 16));
    assert.equal(table.at, null);
  });

  it("marks where the route playing to it is: its rate, and its depth when the device's own", () => {
    assert.deepEqual(formatTable(k3, route("i16"))!.at, { rate: 96000, bits: 16 });
    assert.deepEqual(formatTable(k3, route("f32"))!.at, { rate: 96000, bits: null });
    assert.equal(formatTable(k3, route("i16", 96000, "Altavoces"))!.at, null);
    assert.equal(formatTable(k3, route("i16", 32000))!.at, null);
  });

  it("goes by what the device says it is at, when it says", () => {
    assert.deepEqual(formatTable({ ...k3, now: { rate: 44100, bits: 32 } }, route("f32"))!.at, { rate: 44100, bits: 32 });
  });

  it("is none for a device that says nothing it takes", () => {
    assert.equal(formatTable({ ...k3, formats: [] }, null), null);
    assert.equal(formatTable({ id: "x", name: "x", default: true, modes: ["shared"] }, null), null);
    assert.equal(formatTable(undefined, null), null);
  });
});
