#!/usr/bin/env node
// The folder the apps are timed on (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, P6 step 7 and M2 step 1):
// 20,000 mp3s, 200 artists' folders of 10 albums of 10 songs, each a copy of one fixture's mp3 (so they share their
// tags, and Details shows the whole folder as one album of 20,000 songs, as the folder P6 step 7 measured did), named
// after its artist, album and number (the search finds them by their names). The generator P6 used is gone; this
// makes a folder of the same shape, not of the same bytes.
//
//   node scripts/make-measure-folder.mjs .tmp/measure-20k
//   node scripts/make-measure-folder.mjs .tmp/bench --artists 40    # 4,000 songs in 441 folders, the same shape
//
// A folder already there is left as it is, but for its `.meta/`, which `scripts/measure-apps.mjs` handles.

import { copyFileSync, existsSync, mkdirSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const args = process.argv.slice(2);
const at = args.indexOf("--artists");
const artists = at < 0 ? 200 : Number(args[at + 1]);
const [folderArgument] = at < 0 ? args : args.filter((_, index) => index !== at && index !== at + 1);
if (!folderArgument || !Number.isInteger(artists) || artists < 1) {
  console.error("usage: node scripts/make-measure-folder.mjs <folder> [--artists <n>, 200 by default]");
  process.exit(2);
}
const folder = resolve(folderArgument);
const song = join(dirname(fileURLToPath(import.meta.url)), "..", "fixtures", "tags", "mp3-v24-padded.mp3");
const pad = (number, digits) => String(number).padStart(digits, "0");

let made = 0;
for (let artist = 0; artist < artists; artist += 1) {
  for (let album = 0; album < 10; album += 1) {
    const at = join(folder, `Artist ${pad(artist, 3)}`, `Album ${pad(album, 2)}`);
    mkdirSync(at, { recursive: true });
    for (let track = 1; track <= 10; track += 1) {
      const file = join(at, `Artist ${pad(artist, 3)} - Album ${pad(album, 2)} - ${pad(track, 2)}.mp3`);
      if (!existsSync(file)) {
        copyFileSync(song, file);
        made += 1;
      }
    }
  }
}
console.log(`${folder}: ${made} songs made, ${artists * 100} there`);
