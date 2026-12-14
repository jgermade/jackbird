#!/usr/bin/env node
// The folder the apps are timed on (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, P6 step 7 and M2 step 1):
// 20,000 mp3s, 200 artists' folders of 10 albums of 10 songs, each a copy of one fixture's mp3 (so they share their
// tags, and Details shows the whole folder as one album of 20,000 songs, as the folder P6 step 7 measured did), named
// after its artist, album and number (the search finds them by their names). The generator P6 used is gone; this
// makes a folder of the same shape, not of the same bytes.
//
//   node scripts/make-measure-folder.mjs .tmp/measure-20k
//
// A folder already there is left as it is, but for its `.meta/`, which `scripts/measure-apps.mjs` handles.

import { copyFileSync, existsSync, mkdirSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const [folderArgument] = process.argv.slice(2);
if (!folderArgument) {
  console.error("usage: node scripts/make-measure-folder.mjs <folder>");
  process.exit(2);
}
const folder = resolve(folderArgument);
const song = join(dirname(fileURLToPath(import.meta.url)), "..", "fixtures", "tags", "mp3-v24-padded.mp3");
const pad = (number, digits) => String(number).padStart(digits, "0");

let made = 0;
for (let artist = 0; artist < 200; artist += 1) {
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
console.log(`${folder}: ${made} songs made, 20000 there`);
