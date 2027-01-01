/**
 * What an output device takes, as the Sound settings show it (views/preferences-dialog.html): its
 * rates and sample depths in a table, and the one it is at now marked. See
 * RECORD/2026-11-03.deck-design-system.WIP.md (2026-12-15 16:00 UTC).
 */

import type { DeviceInfo, PcmFormat, Route } from "./output.ts";

/**
 * What a device takes, as a table: its rates (rows, lowest first), its depths (columns, lowest
 * first), whether it takes each pair, and the one it is at now: the row of `rate`, and the cell of
 * `bits` there when known.
 */
export type FormatTable = { rates: number[]; bits: number[]; takes: (rate: number, bits: number) => boolean; at: { rate: number; bits: number | null } | null };

/** The depth of a device's sample format, in bits; null for floats (CoreAudio's own, not the DAC's) or one not known. */
export function sampleBits(sample: string): number | null {
  const bits = /^(?:i(\d+)(?:high)?|(\d+)-bit)$/.exec(sample.trim().toLowerCase());
  const depth = Number(bits?.[1] ?? bits?.[2]);
  return Number.isFinite(depth) && depth > 0 ? depth : null;
}

/**
 * The table of what `device` takes, and where it is now: what it says it is set to, else the route
 * playing to it (its rate, and its sample's depth when that is the device's own); null when it says
 * nothing it takes.
 */
export function formatTable(device: DeviceInfo | undefined, route: Route | null): FormatTable | null {
  const formats = device?.formats ?? [];
  if (!device || formats.length === 0) return null;
  const rates = [...new Set(formats.map((one) => one.rate))].sort((a, b) => a - b);
  const bits = [...new Set(formats.map((one) => one.bits))].sort((a, b) => a - b);
  const taken = new Set(formats.map((one) => `${one.rate}/${one.bits}`));
  const playing = route && route.device.trim() === device.name.trim() ? { rate: route.rate, bits: sampleBits(route.sample) } : null;
  const at = device.now ? { rate: device.now.rate, bits: device.now.bits } : playing;
  return { rates, bits, takes: (rate, depth) => taken.has(`${rate}/${depth}`), at: at && rates.includes(at.rate) ? at : null };
}

/**
 * The USB DAC on a phone as a device of the table: what Android says it takes bit-perfect
 * (`output.offered`, BitPerfect.kt's "24-bit/96.0, 16-bit/44.1, …": the sample and the rate in kHz).
 * Floats are left out: Android's own, not the DAC's. Undefined when it says nothing of any depth.
 */
export function offeredDevice(offered: string, name: string): DeviceInfo | undefined {
  const formats = offered
    .split(",")
    .map((one) => /^\s*(.+?)\s*\/\s*([\d.]+)\s*$/.exec(one))
    .map((parts) => (parts ? { bits: sampleBits(parts[1]), rate: Math.round(Number(parts[2]) * 1000) } : null))
    .filter((one): one is { bits: number; rate: number } => !!one && one.bits !== null && one.rate > 0);
  return formats.length ? { id: name, name, default: true, modes: ["exclusive"], formats } : undefined;
}

/**
 * A song of fewer bits than the device takes it at, going bit-perfect (but for the phone's volume):
 * its bits and the device's, which carry them whole. Null when they are the same, when the song has
 * no depth of its own (a lossy one), or when it goes converted or through a mixer.
 */
export function carriedWhole(sounding: { codec: string; format: PcmFormat; route: Route } | null): { song: number; device: number } | null {
  if (!sounding || !["FLAC", "ALAC"].includes(sounding.codec)) return null;
  const { format, route } = sounding;
  if (route.fidelity !== "bit-perfect" && route.fidelity !== "volume") return null;
  const device = sampleBits(route.sample);
  return device !== null && format.bits > 0 && format.bits < device ? { song: format.bits, device } : null;
}
