#!/usr/bin/env node
// The apps timed on a large folder (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, P6 step 7):
// the desktop app (`JACKBIRD_CHECK_MEASURE`, src/lib/sources/check.ts), the Flutter app
// (`JACKBIRD_MEASURE`, apps/flutter/lib/measure.dart) or the Makepad app (the same, M2 step 1:
// apps/makepad/src/measure.rs), each started on the folder with a home of its
// own (no session to restore), twice: the folder read fresh (its `.meta/` removed first), then
// again from the `.meta/` the first run wrote. Each report gets `start`: from launching the app to
// its first frame drawn.
//
//   node scripts/measure-apps.mjs desktop target/release/jackbird .tmp/measure-20k
//   node scripts/measure-apps.mjs flutter apps/flutter/build/linux/x64/release/bundle/jackbird .tmp/measure-20k
//   node scripts/measure-apps.mjs makepad apps/makepad/target/release/jackbird-makepad .tmp/measure-20k
//
// The folder is made by scripts/make-measure-folder.mjs.
//
// Under xvfb-run on a machine without a display. There, with no GPU, WebKitGTK's DMA-BUF renderer
// composites with GL on a software renderer: the desktop app's first frame took 2.8 s of it and a
// frame after a large read 1.3 s, whatever the page was doing. The desktop app is measured with that
// renderer off (`WEBKIT_DISABLE_DMABUF_RENDERER=0` in the environment keeps it on).

import { spawn } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

const [kind, binaryArgument, folderArgument, runsArgument] = process.argv.slice(2);
if (!["desktop", "flutter", "makepad"].includes(kind) || !binaryArgument || !folderArgument) {
  console.error("usage: node scripts/measure-apps.mjs desktop|flutter|makepad <app> <folder> [runs per state]");
  process.exit(2);
}
const binary = resolve(binaryArgument);
const folder = resolve(folderArgument);
const runs = Number(runsArgument ?? 2);

/** One run of the app on the folder; its report, with `start`. */
async function run() {
  const home = mkdtempSync(join(tmpdir(), "jackbird-measure-"));
  const report = join(home, "report.json");
  const variables =
    kind === "desktop"
      ? { JACKBIRD_CHECK_FOLDER: folder, JACKBIRD_CHECK_MEASURE: "1", WEBKIT_DISABLE_DMABUF_RENDERER: process.env.WEBKIT_DISABLE_DMABUF_RENDERER ?? "1" }
      : kind === "flutter"
        ? { JACKBIRD_LIBRARY_FOLDER: folder, JACKBIRD_MEASURE: "1", JACKBIRD_DATA_DIR: join(home, "data"), JACKBIRD_AUDIO: "capture" }
        : { JACKBIRD_LIBRARY_FOLDER: folder, JACKBIRD_MEASURE: "1", JACKBIRD_DATA_DIR: join(home, "data") };
  const launchedAt = Date.now();
  const app = spawn(binary, [], { env: { ...process.env, ...variables, HOME: home, XDG_DATA_HOME: join(home, "share"), XDG_CONFIG_HOME: join(home, "config"), JACKBIRD_CHECK_REPORT: report }, stdio: "ignore" });
  const timer = setTimeout(() => app.kill(), 1_800_000);
  await new Promise((done) => app.on("exit", done));
  clearTimeout(timer);
  const found = existsSync(report) ? JSON.parse(readFileSync(report, "utf8")) : { measure: { error: "no report in 30 minutes" } };
  rmSync(home, { recursive: true, force: true });
  const measure = found.measure ?? found;
  if (typeof measure.drawnAt === "number") measure.start = measure.drawnAt - launchedAt;
  delete measure.drawnAt;
  return measure;
}

for (const state of ["fresh", "from .meta/"]) {
  for (let one = 0; one < runs; one += 1) {
    // Fresh: every run reads the folder as if for the first time.
    if (state === "fresh") rmSync(join(folder, ".meta"), { recursive: true, force: true });
    console.log(JSON.stringify({ app: kind, state, ...(await run()) }));
  }
}
