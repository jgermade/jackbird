import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { carriedWhole, formatTable, offeredDevice, sampleBits } from "./format-table.ts";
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

describe("offeredDevice", () => {
  it("reads what Android says a USB DAC takes, floats left out", () => {
    const dac = offeredDevice("16-bit/44.1, 24-bit/96.0, float/48.0, 32-bit/384.0, 24-bit/44.1", "Qudelix-5K");
    assert.deepEqual(dac?.formats, [
      { bits: 16, rate: 44100 },
      { bits: 24, rate: 96000 },
      { bits: 32, rate: 384000 },
      { bits: 24, rate: 44100 }
    ]);
    const table = formatTable(dac, { device: "Qudelix-5K", mode: "exclusive", rate: 96000, sample: "24-bit", fidelity: "bit-perfect" });
    assert.deepEqual(table?.rates, [44100, 96000, 384000]);
    assert.deepEqual(table?.bits, [16, 24, 32]);
    assert.deepEqual(table?.at, { rate: 96000, bits: 24 });
  });
  it("is none with nothing said, or only floats", () => {
    assert.equal(offeredDevice("", "DAC"), undefined);
    assert.equal(offeredDevice("float/48.0", "DAC"), undefined);
  });
});

describe("carriedWhole", () => {
  const route = (sample: string, fidelity: Route["fidelity"]): Route => ({ device: "FiiO KA11", mode: "exclusive", rate: 192000, sample, fidelity });
  const of = (codec: string, bits: number, way: Route) => carriedWhole({ codec, format: { rate: 192000, channels: 2, bits }, route: way });

  it("a song's bits inside more of the device's, bit-perfect or but for the volume", () => {
    assert.deepEqual(of("FLAC", 24, route("i32", "bit-perfect")), { song: 24, device: 32 });
    assert.deepEqual(of("FLAC", 24, route("32-bit", "volume")), { song: 24, device: 32 });
  });

  it("nothing to say of the same bits, a lossy song, a mixer or nothing playing", () => {
    assert.equal(of("FLAC", 24, route("24-bit", "bit-perfect")), null);
    assert.equal(of("MP3", 16, route("i32", "bit-perfect")), null);
    assert.equal(of("FLAC", 16, route("i32", "mixer")), null);
    assert.equal(of("FLAC", 24, route("float", "bit-perfect")), null);
    assert.equal(carriedWhole(null), null);
  });
});
