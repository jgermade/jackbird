#!/usr/bin/env node
// Makes the MPEG-4 audio fixtures of crates/audio (RECORD/2026-11-28.aac-m4a.WIP.md, A6): Apple
// Lossless at 24 bits and 96 kHz, and AAC at 44.1 kHz, from the tones `make.mjs` uses, and
// `cases-m4a.json`, which says what each must give. The format and the length come from how each
// file is built; ALAC's PCM MD5 from `ffmpeg`'s own decoder, never from the code under test. AAC is
// lossy and decoders round differently: its test checks its length and that it lines up with the
// tone it was made from (its encoder's delay trimmed). Apart from `make.mjs` so that making these
// again leaves its fixtures as they are (another `ffmpeg` encodes other bytes).
//
//   node fixtures/audio/make-m4a.mjs
//
// Needs `ffmpeg`. The files are committed, so the tests need neither.

import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const run = (...args) => execFileSync("ffmpeg", ["-hide_banner", "-loglevel", "error", "-y", ...args], { maxBuffer: 1 << 28 });
const bitexact = ["-fflags", "+bitexact", "-flags:a", "+bitexact", "-map_metadata", "-1", "-movflags", "+faststart"];
const tone = (left, right, rate, seconds) => ["-f", "lavfi", "-i", `aevalsrc=0.5*sin(${left}*2*PI*t)|0.5*sin(${right}*2*PI*t):s=${rate}:d=${seconds}`];

const files = [
  { name: "alac-24-96.m4a", rate: 96000, bits: 24, seconds: 0.25, left: 1000, right: 3000, codec: ["-c:a", "alac", "-sample_fmt", "s32p", "-bits_per_raw_sample", "24"], raw: "s24le" },
  { name: "aac-44.m4a", rate: 44100, bits: null, seconds: 0.25, left: 440, right: 660, codec: ["-c:a", "aac", "-b:a", "128k"], raw: null }
];

const cases = {};
for (const file of files) {
  const path = join(here, file.name);
  run(...tone(file.left, file.right, file.rate, file.seconds), "-ac", "2", ...file.codec, ...bitexact, path);
  const entry = { rate: file.rate, channels: 2, bits: file.bits, frames: Math.round(file.rate * file.seconds), left: file.left, right: file.right };
  if (file.raw) {
    const pcm = execFileSync("ffmpeg", ["-hide_banner", "-loglevel", "error", "-i", path, "-f", file.raw, "-"], { maxBuffer: 1 << 28 });
    entry.md5 = createHash("md5").update(pcm).digest("hex");
  }
  cases[file.name] = entry;
}
writeFileSync(join(here, "cases-m4a.json"), `${JSON.stringify(cases, null, 2)}\n`);
console.log(cases);
