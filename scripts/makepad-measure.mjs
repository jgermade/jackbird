#!/usr/bin/env node
// The Makepad app and the Flutter app measured on a phone, on the same folder (RECORD/2026-12-03.jackbird-rust-ui-
// engine.WIP.md, M2 step 4): their sizes, a cold start, the first rows and the whole read, a scroll, and the memory.
// Run from a computer with the phone reachable by `adb`, as scripts/dac-check.mjs is.
//
//   node scripts/makepad-measure.mjs [--apps makepad,flutter] [--makepad <apk>] [--flutter <apk>] [--no-install]
//                                    [--branch <name>] [--folder <name>] [--runs <n>] [--out <dir>]
//                                    [--scan once|twice] [--bench [--under <path>]]
//
// - The APKs: given (`--makepad`, `--flutter`), or the newest successful runs' artifacts on the branch (makepad.yml's
//   `makepad-apk`, phone-release.yml's `phone-apk-flutter`, through `gh`), or those already installed
//   (`--no-install`, their APKs pulled from the phone for their sizes).
// - Their sizes: the APK; its part for the phone's ABI (arm64-v8a if the APK has not the phone's), without the
//   other ABIs' libraries; those libraries alone, and stripped alike (`llvm-strip --strip-all`, from Android's NDK
//   or the PATH; LLVM_STRIP names one); and what is installed on the phone (`du` of the app's code).
// - The folder: by default the 20,000 songs of scripts/make-measure-folder.mjs, pushed to
//   /sdcard/Music/jackbird-measure (once). With `--folder <name>`, a folder of the phone's Music already there.
// - Each app opens the folder once, by Android's picker: the script taps through it, in English or Spanish, or asks
//   the person at the terminal to do it. An app that has another folder open is not measured: the script says so.
// - Each run: the app stopped, then started with the measure in its launch intent (taken only with the key this
//   script leaves in `debug.jackbird.check`, as no app could). `am start -W` says Android's `TotalTime`. The app logs
//   `JACKBIRD-MEASURE drawn`, `firstRows` and `read …`, and its folder code `walked …` when it has listed every
//   folder (with how many, and the time it took by its own clock); their times are the phone's log's, from Android's
//   own line for the launch. Once read: `dumpsys meminfo` (total PSS, native heap, graphics), then five flings up
//   and down the middle of the screen, with the frames SurfaceFlinger presented for the app's layer in each (those
//   it still held from before the fling left out): how many; their intervals while the app drew (median, 95th
//   percentile, longest), and how many were longer than 1.5 refresh periods; and its pauses, intervals over
//   250 ms, when it drew nothing (the fling ended, or the app stalled). Then stopped.
// - Before the memory and the flings, the read's work behind it is waited for (up to 40 minutes): the Makepad app's
//   engine says when its scan starts and ends (`tagging`, `tagged` when every file's tags are read, `covered` when
//   their covers are; `summing`, `summed` for the checksums the verifier works out after), and the script waits
//   until none is under way for 8 s. The memory and the flings are then the app's at rest. The Flutter app says none
//   of these: it is waited for 8 s.
// - `--scan once` (the Makepad app alone): its engine reads each file's tags and cover in one pass, each file opened
//   once, instead of two (`twice`, the default), to time one against the other (RECORD/2026-12-03.jackbird-rust-ui-
//   engine.WIP.md, 2026-12-15).
// - `--runs` runs per state (2 by default): fresh (the folder's `.meta/` removed first), then from the `.meta/` the
//   app's fresh runs wrote. A song the app was playing is paused, so it does not play through the runs.
//
// - `--bench`: instead of the measures, the Makepad app times Android's document provider on the folder (at `--under`
//   in it), which it must have been granted (opened once, by a measure without `--bench`): listing folders one at a
//   time or eight at once, through the ContentResolver or one ContentProviderClient held, and opening files eight
//   at once in their sorted order or interleaved across their folders, or one at a time (`FolderBench.java`). It
//   opens no folder of its session meanwhile. Each way on folders and files of its own; nothing is written.
//
// The screen is kept on while it runs, then its timeout put back; the key is removed. Leave the phone unlocked.
// What it leaves: <out> (.tmp/makepad-measure/<time>/ by default) with report.json, each run's log and meminfo,
// and the tables printed at the end.

import { execFileSync, spawn } from "node:child_process";
import { randomBytes } from "node:crypto";
import { existsSync, mkdirSync, openSync, readFileSync, readdirSync, statSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { basename, dirname, join, resolve } from "node:path";
import { createInterface } from "node:readline/promises";
import { inflateRawSync } from "node:zlib";

const args = process.argv.slice(2);
const option = (name, fallback) => {
  const at = args.indexOf(`--${name}`);
  return at < 0 ? fallback : args[at + 1];
};
const flag = (name) => args.includes(`--${name}`);
if (flag("help")) {
  const lines = readFileSync(new URL(import.meta.url), "utf8").split("\n").slice(1);
  console.log(lines.slice(0, lines.findIndex((line) => !line.startsWith("//"))).join("\n"));
  process.exit(0);
}
const APPS = {
  makepad: {
    name: "makepad",
    id: "dev.germade.jackbird.makepad",
    activity: "dev.germade.jackbird.makepad/.MakepadApp",
    workflow: "makepad.yml",
    artifact: "makepad-apk",
  },
  flutter: {
    name: "flutter",
    id: "dev.germade.jackbird.flutter",
    activity: "dev.germade.jackbird.flutter/es.germade.jackbird.flutter.MainActivity",
    workflow: "phone-release.yml",
    artifact: "phone-apk-flutter",
  },
};
const bench = flag("bench");
const under = option("under", "").replace(/^\/+|\/+$/g, "");
const apps = option("apps", bench ? "makepad" : "makepad,flutter")
  .split(",")
  .map((name) => APPS[name.trim()] ?? fail(`--apps: makepad, flutter or both, not "${name}"`));
if (bench && (apps.length !== 1 || apps[0].name !== "makepad")) fail("--bench times the Makepad app's way to the provider: --apps makepad");
if (under && !bench) fail("--under goes with --bench");
const scan = option("scan", "twice");
if (scan !== "once" && scan !== "twice") fail(`--scan: once or twice, not "${scan}"`);
if (scan === "once" && apps.some((app) => app.name !== "makepad")) fail("--scan once: the Makepad app's engine alone, --apps makepad");
const runs = Number(option("runs", "2"));
const generated = option("folder") === undefined;
const folderName = option("folder", "jackbird-measure").replace(/^\/+|\/+$/g, "");
const phoneFolder = `/sdcard/Music/${folderName}`;
const noInstall = flag("no-install");

function say(text) {
  console.log(`makepad-measure: ${text}`);
}
function fail(text) {
  console.error(`makepad-measure: ${text}`);
  process.exit(2);
}
const run = (program, list, options = {}) => execFileSync(program, list, { encoding: "utf8", timeout: 600_000, maxBuffer: 1 << 26, ...options });
const adb = (...list) => run("adb", list);
/** A command for the phone's shell: one string, quoted with `quote` where it takes a name. */
const shell = (command, options) => run("adb", ["shell", command], options);
const quote = (text) => `'${text.replace(/'/g, "'\\''")}'`;
const sleep = (ms) => new Promise((done) => setTimeout(done, ms));
const escape = (text) => text.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
const median = (list) => (list.length ? [...list].sort((a, b) => a - b)[Math.floor((list.length - 1) / 2)] : null);
const percentile = (list, at) => (list.length ? [...list].sort((a, b) => a - b)[Math.min(list.length - 1, Math.ceil(at * list.length) - 1)] : null);

// What is needed, before anything is changed on the phone.
if (!Number.isInteger(runs) || runs < 1) fail("--runs: a whole number from 1");
try {
  if (adb("get-state").trim() !== "device") throw new Error("not ready");
} catch {
  fail("no phone through adb: wireless debugging, `adb pair <ip:port>`, then `adb connect <ip:port>`, or a USB cable (ANDROID_SERIAL picks one of several)");
}
const phone = {
  model: adb("shell", "getprop", "ro.product.model").trim(),
  android: adb("shell", "getprop", "ro.build.version.release").trim(),
  abi: adb("shell", "getprop", "ro.product.cpu.abi").trim(),
  build: adb("shell", "getprop", "ro.build.fingerprint").trim(),
};
say(`phone: ${phone.model}, Android ${phone.android}, ${phone.abi}`);
const user = adb("shell", "am", "get-current-user").trim();

const at = new Date().toISOString().replace(/[:.]/g, "-").slice(0, 19);
const out = resolve(option("out", join(".tmp/makepad-measure", at)));
mkdirSync(out, { recursive: true });

// What the phone gets back however this ends (done, failed, Ctrl-C).
const undo = [];
process.on("exit", () => {
  for (const back of undo.reverse()) {
    try {
      back();
    } catch {
      // Gone with the phone.
    }
  }
});
for (const signal of ["SIGINT", "SIGTERM"]) process.on(signal, () => process.exit(130));

// The screen kept on: an app behind the lock draws nothing to time.
const minutes = 30 + apps.length * runs * 2 * 12;
const screenOff = adb("shell", "settings", "get", "system", "screen_off_timeout").trim();
if (/^\d+$/.test(screenOff)) {
  undo.push(() => adb("shell", "settings", "put", "system", "screen_off_timeout", screenOff));
  adb("shell", "settings", "put", "system", "screen_off_timeout", String(Math.max(Number(screenOff), minutes * 60_000)));
}
const ui = "/data/local/tmp/jackbird-measure-ui.xml";
undo.push(() => adb("shell", "rm", "-f", ui));
undo.push(() => adb("shell", "setprop", "debug.jackbird.check", "''"));
const locked = () => /isKeyguardShowing=true|mDreamingLockscreen=true/.test(adb("shell", "dumpsys", "window"));
async function unlocked() {
  adb("shell", "input", "keyevent", "KEYCODE_WAKEUP");
  if (!locked()) return;
  say("the phone is locked: unlock it, and the measure goes on by itself");
  for (let step = 0; step < 600; step += 1) {
    await sleep(1000);
    if (!locked()) return say("unlocked");
  }
  fail("the phone was not unlocked in 10 minutes");
}
await unlocked();

/** Asks the person at the terminal; false when there is none (CI). */
async function ask(question) {
  if (!process.stdin.isTTY) return false;
  const terminal = createInterface({ input: process.stdin, output: process.stdout });
  const answer = await terminal.question(`makepad-measure: ${question} `);
  terminal.close();
  return answer;
}

// ---- The APKs, and their sizes.

/** A zip's entries (an APK's), from its central directory. */
function zipEntries(buffer) {
  const end = buffer.lastIndexOf(Buffer.from([0x50, 0x4b, 0x05, 0x06]));
  if (end < 0) throw new Error("not a zip");
  const entries = [];
  let at = buffer.readUInt32LE(end + 16);
  for (let left = buffer.readUInt16LE(end + 10); left > 0; left -= 1) {
    if (buffer.readUInt32LE(at) !== 0x02014b50) throw new Error("a zip's directory out of place");
    const nameLength = buffer.readUInt16LE(at + 28);
    entries.push({
      method: buffer.readUInt16LE(at + 10),
      compressed: buffer.readUInt32LE(at + 20),
      size: buffer.readUInt32LE(at + 24),
      local: buffer.readUInt32LE(at + 42),
      name: buffer.toString("utf8", at + 46, at + 46 + nameLength),
    });
    at += 46 + nameLength + buffer.readUInt16LE(at + 30) + buffer.readUInt16LE(at + 32);
  }
  return entries;
}
function entryBytes(buffer, entry) {
  const start = entry.local + 30 + buffer.readUInt16LE(entry.local + 26) + buffer.readUInt16LE(entry.local + 28);
  const data = buffer.subarray(start, start + entry.compressed);
  return entry.method === 0 ? data : inflateRawSync(data);
}

/** llvm-strip: LLVM_STRIP, an NDK's (Android's SDK, cargo-makepad's), or the PATH's; null if none. */
function findStrip() {
  const list = (folder) => {
    try {
      return readdirSync(folder).sort().reverse();
    } catch {
      return [];
    }
  };
  const ndks = [process.env.ANDROID_NDK_HOME, process.env.ANDROID_NDK_ROOT, process.env.ANDROID_NDK].filter(Boolean);
  const sdks = [process.env.ANDROID_HOME, process.env.ANDROID_SDK_ROOT, join(homedir(), "Library/Android/sdk"), join(homedir(), "Android/Sdk")];
  for (const sdk of sdks.filter(Boolean)) for (const version of list(join(sdk, "ndk"))) ndks.push(join(sdk, "ndk", version));
  for (const makepad of list(join(homedir(), ".makepad"))) {
    for (const version of list(join(homedir(), ".makepad", makepad, "ndk"))) ndks.push(join(homedir(), ".makepad", makepad, "ndk", version));
  }
  const found = [process.env.LLVM_STRIP].filter(Boolean);
  for (const ndk of ndks) {
    for (const host of list(join(ndk, "toolchains/llvm/prebuilt"))) found.push(join(ndk, "toolchains/llvm/prebuilt", host, "bin/llvm-strip"));
  }
  found.push("llvm-strip");
  return (
    found.find((tool) => {
      try {
        execFileSync(tool, ["--version"], { stdio: "ignore" });
        return true;
      } catch {
        return false;
      }
    }) ?? null
  );
}
const strip = findStrip();
say(strip ? `stripping with ${strip}` : "no llvm-strip (LLVM_STRIP, an NDK, or the PATH): the libraries are said unstripped");

/** An APK's sizes: whole, for one ABI, its libraries for that ABI, and those stripped. */
function sizes(app, apk) {
  const buffer = readFileSync(apk);
  const entries = zipEntries(buffer);
  const abiOf = (entry) => /^lib\/([^/]+)\//.exec(entry.name)?.[1];
  const abis = [...new Set(entries.map(abiOf).filter(Boolean))].sort();
  const abi = abis.includes(phone.abi) ? phone.abi : abis.includes("arm64-v8a") ? "arm64-v8a" : (abis[0] ?? null);
  const others = entries.filter((entry) => abiOf(entry) && abiOf(entry) !== abi).reduce((sum, entry) => sum + entry.compressed, 0);
  const libraries = entries.filter((entry) => abiOf(entry) === abi && entry.name.endsWith(".so"));
  const folder = join(out, "libraries", app.name);
  mkdirSync(folder, { recursive: true });
  let stripped = strip ? 0 : null;
  const each = {};
  for (const entry of libraries) {
    const path = join(folder, basename(entry.name));
    writeFileSync(path, entryBytes(buffer, entry));
    each[basename(entry.name)] = { bytes: entry.size, inApk: entry.compressed };
    if (strip) {
      try {
        run(strip, ["--strip-all", "-o", `${path}.stripped`, path]);
        each[basename(entry.name)].stripped = statSync(`${path}.stripped`).size;
        stripped += each[basename(entry.name)].stripped;
      } catch (error) {
        say(`${app.name}: ${basename(entry.name)} not stripped: ${error.message.split("\n")[0]}`);
        stripped = null;
      }
    }
  }
  if (!libraries.some((entry) => entryBytes(buffer, entry).includes("read tracks="))) {
    say(`${app.name}: its libraries have no "read tracks=": the APK may be older than the phone's measure`);
  }
  return {
    apk: buffer.length,
    abis,
    abi,
    forAbi: buffer.length - others,
    libraries: libraries.reduce((sum, entry) => sum + entry.size, 0),
    stripped,
    each,
  };
}

/** The app's code on the phone: its APKs' paths. */
const codePaths = (app) =>
  shell(`pm path --user ${user} ${app.id} || true`)
    .split("\n")
    .map((line) => line.trim().replace(/^package:/, ""))
    .filter(Boolean);

/** What the app takes on the phone: its code's folder (APK and libraries taken out of it), in bytes; null if unread. */
function installedSize(app) {
  const [base] = codePaths(app);
  if (!base) return null;
  try {
    // `oat/` (Android's compiled code) may not be readable: the rest is said.
    return Number(/^(\d+)/.exec(shell(`du -sk ${quote(dirname(base))} 2>/dev/null; true`))[1]) * 1024;
  } catch {
    return null;
  }
}

async function apkOf(app) {
  const given = option(app.name);
  if (given) return resolve(given);
  const branch = option("branch", run("git", ["branch", "--show-current"]).trim());
  const found = JSON.parse(
    run("gh", ["run", "list", "--workflow", app.workflow, "--branch", branch, "--status", "success", "--limit", "1", "--json", "databaseId,headSha,createdAt"])
  );
  if (found.length === 0) fail(`no successful ${app.workflow} run on ${branch}: --branch, --${app.name} <apk> or --no-install`);
  const id = String(found[0].databaseId);
  say(`${app.name}: the APK of ${app.workflow}'s run ${id} (${branch}, ${found[0].headSha.slice(0, 7)}, ${found[0].createdAt})`);
  const into = resolve(".tmp/makepad-measure/apk", `${app.name}-${id}`);
  if (!existsSync(into)) run("gh", ["run", "download", id, "-n", app.artifact, "-D", into]);
  const apks = readdirSync(into, { recursive: true }).filter((name) => String(name).endsWith(".apk"));
  if (apks.length === 0) fail(`no APK in run ${id}'s ${app.artifact}`);
  return join(into, String(apks[0]));
}

async function install(app, apk) {
  say(`${app.name}: installing ${apk}`);
  try {
    adb("install", "--user", user, "-r", apk);
  } catch (error) {
    if (!/INSTALL_FAILED_UPDATE_INCOMPATIBLE|signatures do not match/i.test(`${error.stderr ?? ""}${error.stdout ?? ""}${error.message}`)) throw error;
    // A build signed with another key does not replace the one installed: only by removing it, with its settings,
    // its session and its folders.
    const answer = await ask(`${app.id} on the phone is signed with another key. Uninstall it (its settings and folders go) and install this one? [y/N]`);
    if (!/^y(es)?$/i.test(String(answer).trim())) fail(`${app.id} is signed with another key: uninstall it, or measure the one installed with --no-install`);
    adb("uninstall", "--user", user, app.id);
    adb("install", "--user", user, apk);
  }
}

// ---- The folder.

const songsIn = () =>
  Number(shell(`find ${quote(phoneFolder)} -type f -not -path '*/.meta/*' -not -name .nomedia 2>/dev/null | wc -l`).trim()) || 0;
if (generated) {
  const local = resolve(".tmp/measure-20k");
  if (!existsSync(join(local, "Artist 199", "Album 09"))) {
    say("making the folder of 20,000 songs (scripts/make-measure-folder.mjs)");
    run("node", [resolve("scripts/make-measure-folder.mjs"), local], { stdio: "inherit" });
  }
  if (songsIn() !== 20_000) {
    // Pushed under a hidden name, then given a `.nomedia` and moved into place: Android's media library (and
    // the phone's other music apps) leave them out. The apps read every file, `.nomedia` or not.
    say(`pushing the 20,000 songs to ${phoneFolder} (once; a few minutes)`);
    const hidden = "/sdcard/Music/.jackbird-measure-push";
    shell(`rm -rf ${quote(phoneFolder)} ${hidden}`);
    run("adb", ["push", local, hidden], { timeout: 3_600_000, stdio: ["ignore", "ignore", "inherit"] });
    shell(`rm -rf ${hidden}/.meta && touch ${hidden}/.nomedia && mv ${hidden} ${quote(phoneFolder)}`);
  }
} else if (!shell(`ls -d ${quote(phoneFolder)} 2>/dev/null || true`).trim()) {
  fail(`no folder ${phoneFolder} on the phone`);
}
const folder = { path: phoneFolder, files: songsIn(), generated };
say(`the folder: ${phoneFolder}, ${folder.files} files`);

// ---- One app started with the measure, and what it says.

/** The app's process id, or "" when it is not up. */
function pid(app) {
  try {
    return adb("shell", "pidof", app.id).trim();
  } catch {
    return "";
  }
}
const stop = (app) => adb("shell", "am", "force-stop", "--user", user, app.id);

/** The app stopped, and its process seen gone: a launch onto a process still up is no cold start (and, for the
 * Flutter app, reaches the activity already shown, which takes no new check). */
async function stopped(app) {
  for (let attempt = 0; attempt < 10; attempt += 1) {
    stop(app);
    await sleep(500);
    if (!pid(app)) return;
    await sleep(500);
  }
  fail(`${app.name}: its process ${pid(app)} is still up after ten force-stops`);
}

/** Whether Android's media sessions say the app plays. */
function playing(app) {
  const sessions = adb("shell", "dumpsys", "media_session");
  const ours = sessions.split(/\n(?=\s*\S.*package=)/).find((part) => part.includes(`package=${app.id}`)) ?? "";
  return /state=PlaybackState \{state=(PLAYING|3)\b/.test(ours);
}
/** A song the app plays paused (its session asked), so the session it keeps says paused for the next start. */
async function paused(app) {
  if (!playing(app)) return false;
  adb("shell", "cmd", "media_session", "dispatch", "pause");
  for (let step = 0; step < 10 && playing(app); step += 1) await sleep(500);
  say(`${app.name}: it was playing a song; paused${playing(app) ? " (asked; the session still says playing)" : ""}`);
  await sleep(2000);
  return true;
}

/**
 * The app stopped, then started with `check` in its launch intent (taken only with the key left in
 * `debug.jackbird.check`), its log kept in <out>/<name>.log from just before: what `am start -W` said, the phone's
 * clock before it, the log's lines so far, and the log's reader (to be killed).
 */
async function launched(app, name, check) {
  await unlocked();
  await stopped(app);
  await sleep(500);
  adb("logcat", "-c");
  const logPath = join(out, `${name}.log`);
  const logger = spawn("adb", ["logcat", "-v", "epoch"], { stdio: ["ignore", openSync(logPath, "w"), "ignore"] });
  await sleep(1000);
  const key = randomBytes(16).toString("hex");
  adb("shell", "setprop", "debug.jackbird.check", key);
  const before = Number(shell("date +%s.%N").trim()) * 1000;
  const asked = Buffer.from(JSON.stringify(check)).toString("base64");
  const said = adb("shell", "am", "start", "-W", "--user", user, "-n", app.activity, "--es", "jackbird.check", asked, "--es", "jackbird.check.key", key);
  const launch = {
    totalTime: Number(/TotalTime: (\d+)/.exec(said)?.[1]) || null,
    waitTime: Number(/WaitTime: (\d+)/.exec(said)?.[1]) || null,
    state: /LaunchState: (\w+)/.exec(said)?.[1] ?? null,
  };
  const lines = () => readFileSync(logPath, "utf8").split("\n");
  return { launch, before, lines, logger };
}

/**
 * Waits until no scan of the engine's is under way (each `tagging` met by its `covered`, each `summing` by its
 * `summed`), and none has started or ended for 8 s: a scan that comes after another (the verifier's checksums, 3 s
 * after the tags) is waited for too. Whether that came before `until`.
 */
async function quiet(lines, until) {
  let seen = "";
  let calm = Date.now();
  while (Date.now() < until) {
    const said = lines().join("\n");
    const count = (point) => (said.match(new RegExp(`JACKBIRD-MEASURE ${point}\\b`, "g")) ?? []).length;
    const counts = ["tagging", "covered", "summing", "summed"].map(count);
    if (counts.join() !== seen) {
      seen = counts.join();
      calm = Date.now();
    }
    if (counts[0] <= counts[1] && counts[2] <= counts[3] && Date.now() - calm >= 8000) return true;
    await sleep(500);
  }
  return false;
}

/**
 * The app stopped, then started with the measure; waits for its last point, and with `settle` for its scans to end
 * (`quiet`). What `am start -W` said, the points' times from the launch, and what the app read. The app is left
 * running.
 */
async function started(app, name, settle = false) {
  const { launch, before, lines, logger } = await launched(app, name, { measure: true, ...(scan === "once" ? { scan } : {}) });
  const since = Date.now();
  const until = since + 11 * 60_000;
  let gone = false;
  let silent = false;
  while (Date.now() < until && !lines().some((line) => /JACKBIRD-MEASURE (read|error)\b/.test(line))) {
    await sleep(500);
    // An app built without the measure says nothing of it.
    if (Date.now() - since > 90_000 && !lines().some((line) => line.includes("JACKBIRD-MEASURE"))) {
      silent = true;
      break;
    }
    if (!pid(app)) {
      await sleep(1000);
      gone = !pid(app);
      if (gone) break;
    }
  }
  const read = lines().some((line) => /JACKBIRD-MEASURE read\b/.test(line));
  const settled = settle && read && !gone ? await quiet(lines, Date.now() + 40 * 60_000) : null;
  adb("shell", "setprop", "debug.jackbird.check", "''");
  await sleep(500);
  logger.kill();
  const log = lines();
  const time = (line) => Number(/^\s*(\d+\.\d+)/.exec(line)?.[1]) * 1000;
  const launchLine = log.find((line) => /ActivityTaskManager: START /.test(line) && line.includes(`cmp=${app.id}/`));
  const from = launchLine ? time(launchLine) : before;
  const points = {};
  const result = { launch, from: launchLine ? "Android's START line" : "the phone's clock before `am start`" };
  for (const line of log) {
    const found = /JACKBIRD-MEASURE (\w+)(?: (.*?))?\s*$/.exec(line);
    if (!found) continue;
    if (found[1] === "error") result.error = found[2];
    // The first of each: a folder walked again later (a rename, a save) is not the read's walk.
    else points[found[1]] ??= Math.round(time(line) - from);
    const walked = /^folders=(\d+) files=(\d+) ms=(\d+)$/.exec(found[1] === "walked" ? (found[2] ?? "") : "");
    if (walked && !result.walk) result.walk = { folders: Number(walked[1]), files: Number(walked[2]), ms: Number(walked[3]) };
    const reading = /^tracks=(\d+) roots=(\d+) label=(.*)$/.exec(found[1] === "read" ? (found[2] ?? "") : "");
    if (reading) Object.assign(result, { tracks: Number(reading[1]), roots: Number(reading[2]), label: reading[3] });
    const passes = /^passes=(\d)$/.exec(found[1] === "scan" ? (found[2] ?? "") : "");
    if (passes) result.passes = Number(passes[1]);
    // The engine's scan, by its own clock: the first of each (files, covers written or sent, ms since it started).
    if (["tagged", "covered", "summed"].includes(found[1])) {
      result.scan ??= {};
      result.scan[found[1]] ??= Object.fromEntries((found[2] ?? "").split(" ").map((pair) => pair.split("=")).map(([key, number]) => [key, Number(number)]));
    }
  }
  result.points = points;
  if (settled === false) result.unsettled = "its scans still under way after 40 minutes: the memory and the flings taken meanwhile";
  if (gone) result.error = "the app's process is gone";
  else if (silent && launch.state && launch.state !== "COLD") {
    result.error = `no measure in its log in 90 s: Android started it ${launch.state}, onto a process still up`;
  } else if (silent) result.error = "no measure in its log in 90 s: is its APK built from this branch?";
  else if (!points.read && !result.error) result.error = "no end in eleven minutes";
  return result;
}

/**
 * The document provider timed by the app (`--bench`): each way's line of `FolderBench.java`, as key and value pairs
 * (`first=`, the first error of a way of opening, is the rest of its line). Then the app is stopped.
 */
async function benched(app) {
  const { lines, logger } = await launched(app, `${app.name}-bench`, { bench: { folder: folderName, under } });
  const since = Date.now();
  const ended = () => lines().some((line) => /JACKBIRD-BENCH (done|error)\b/.test(line));
  let silent = false;
  while (Date.now() - since < 30 * 60_000 && !ended()) {
    await sleep(1000);
    if (Date.now() - since > 90_000 && !lines().some((line) => line.includes("JACKBIRD-BENCH"))) {
      silent = true;
      break;
    }
    if (!pid(app)) {
      await sleep(1000);
      if (!pid(app)) break;
    }
  }
  adb("shell", "setprop", "debug.jackbird.check", "''");
  await sleep(500);
  logger.kill();
  const result = { ways: [] };
  for (const line of lines()) {
    const found = /JACKBIRD-BENCH (\w+)(?: (.*?))?\s*$/.exec(line);
    if (!found) continue;
    const [, what, rest = ""] = found;
    if (what === "error") result.error = rest;
    else if (what === "done") result.done = true;
    else if (what === "folder") result.folder = rest;
    else {
      const firstAt = rest.indexOf(" first=");
      const way = { what };
      for (const pair of (firstAt < 0 ? rest : rest.slice(0, firstAt)).split(" ")) {
        const [key, value = ""] = pair.split("=");
        if (key) way[key] = /^\d+$/.test(value) ? Number(value) : value;
      }
      if (firstAt >= 0) way.first = rest.slice(firstAt + " first=".length);
      result.ways.push(way);
    }
  }
  if (!result.done && !result.error) {
    result.error = silent
      ? "no bench in its log in 90 s: is its APK built from this branch?"
      : pid(app)
        ? "no end in thirty minutes"
        : "the app's process is gone";
  }
  stop(app);
  return result;
}

/** The app's memory, once it has read: `dumpsys meminfo`'s App Summary, in KiB. */
function memory(app, name) {
  const text = adb("shell", "dumpsys", "meminfo", app.id);
  writeFileSync(join(out, `${name}.meminfo.txt`), text);
  const kib = (pattern) => {
    const found = pattern.exec(text);
    return found ? Number(found[1]) : null;
  };
  return {
    totalPss: kib(/TOTAL PSS:\s+(\d+)/) ?? kib(/^\s*TOTAL:?\s+(\d+)/m),
    totalRss: kib(/TOTAL RSS:\s+(\d+)/),
    nativeHeap: kib(/^\s*Native Heap:\s+(\d+)/m),
    graphics: kib(/^\s*Graphics:\s+(\d+)/m),
  };
}

/** The frames SurfaceFlinger presented for one layer, by their present times (ns), and its refresh period (ns). */
function presented(layer) {
  const lines = shell(`dumpsys SurfaceFlinger --latency ${quote(layer)}`).trim().split("\n");
  const frames = [];
  for (const line of lines.slice(1)) {
    const [, actual] = line.trim().split(/\s+/).map(Number);
    if (actual > 0 && actual < 1e18) frames.push(actual);
  }
  return { period: Number(lines[0]) || null, frames };
}

/** An interval longer than this is a pause: the app drew nothing (the fling ended, or it stalled). */
const PAUSE_MS = 250;

/**
 * Five flings, up and down the middle of the screen; the frames of the app's layer that drew the most of them (its
 * SurfaceView's, where the app draws with GL). The layer's history is short (about 127 frames), so it is read
 * every 400 ms while each fling runs, and cleared before each. The clear does not empty it on every phone (on the
 * Pixel 10, an interval came out longer than the fling's whole window), so the frames it still holds before the
 * swipe are read and left out.
 */
async function scroll(app, name) {
  const sizes = adb("shell", "wm", "size").match(/(\d+)x(\d+)/g) ?? [];
  const [width, height] = (sizes.at(-1) ?? "1080x2400").split("x").map(Number);
  const list = shell("dumpsys SurfaceFlinger --list");
  writeFileSync(join(out, `${name}.layers.txt`), list);
  // Android 15 lists them as `RequestedLayerState{<name> parentId=<n>}`; `--latency` takes the name.
  const named = list.split("\n").map((line) => /^RequestedLayerState\{(.*?)(?: parentId=\S*)?\}$/.exec(line.trim())?.[1] ?? line.trim());
  const layers = [...new Set(named)].filter((line) => line.includes(app.id) && !/^Background for/.test(line));
  const surfaces = layers.filter((line) => /SurfaceView/.test(line));
  const buffers = surfaces.filter((line) => /BLAST/.test(line));
  let candidates = buffers.length ? buffers : surfaces.length ? surfaces : layers;
  if (candidates.length === 0) return { error: "no layer of the app in SurfaceFlinger's list" };
  // The frames each drew before the flings (the start's, up to the history's length): the name is the one
  // SurfaceFlinger keeps frames by, even where a short folder has nothing to scroll.
  const before = Math.max(...candidates.map((layer) => presented(layer).frames.length));
  const intervals = [];
  let period = null;
  let frames = 0;
  for (let fling = 0; fling < 5; fling += 1) {
    const [from, to] = fling % 2 === 0 ? [0.68, 0.32] : [0.32, 0.68];
    shell("dumpsys SurfaceFlinger --latency-clear");
    const stale = new Map(candidates.map((layer) => [layer, new Set(presented(layer).frames)]));
    adb("shell", "input", "swipe", String(width >> 1), String(Math.round(height * from)), String(width >> 1), String(Math.round(height * to)), "120");
    const seen = new Map(candidates.map((layer) => [layer, new Set()]));
    for (let read = 0; read < 8; read += 1) {
      await sleep(400);
      for (const layer of candidates) {
        const said = presented(layer);
        if (said.period && (!period || said.period < period)) period = said.period;
        for (const frame of said.frames) if (!stale.get(layer).has(frame)) seen.get(layer).add(frame);
      }
    }
    // The layer that drew the most, kept for the next flings.
    const [layer, times] = [...seen].sort((a, b) => b[1].size - a[1].size)[0];
    candidates = [layer];
    const sorted = [...times].sort((a, b) => a - b);
    frames += sorted.length;
    for (let index = 1; index < sorted.length; index += 1) intervals.push((sorted[index] - sorted[index - 1]) / 1e6);
    if (fling === 0) say(`${app.name}: the layer timed: ${layer}`);
  }
  const periodMs = period ? period / 1e6 : null;
  const round = (ms) => (ms === null ? null : Math.round(ms * 100) / 100);
  const drawing = intervals.filter((ms) => ms <= PAUSE_MS);
  const pauses = intervals.filter((ms) => ms > PAUSE_MS);
  return {
    layer: candidates[0],
    before,
    period: round(periodMs),
    frames,
    median: round(median(drawing)),
    p95: round(percentile(drawing, 0.95)),
    longest: round(drawing.length ? Math.max(...drawing) : null),
    long: periodMs ? drawing.filter((ms) => ms > 1.5 * periodMs).length : null,
    pauses: pauses.length,
    longestPause: round(pauses.length ? Math.max(...pauses) : null),
  };
}

// ---- The folder opened in each app, once.

/** A node of the screen whose text or description matches, tapped at its middle. */
async function tap(pattern, tries = 5) {
  for (let attempt = 0; attempt < tries; attempt += 1) {
    try {
      adb("shell", "uiautomator", "dump", ui);
      const xml = adb("shell", "cat", ui);
      for (const node of xml.match(/<node [^>]*>/g) ?? []) {
        const decoded = (text) => text.replace(/&quot;/g, '"').replace(/&apos;/g, "'").replace(/&lt;/g, "<").replace(/&gt;/g, ">").replace(/&amp;/g, "&");
        const text = decoded(/ text="([^"]*)"/.exec(node)?.[1] ?? "");
        const description = decoded(/content-desc="([^"]*)"/.exec(node)?.[1] ?? "");
        const bounds = /bounds="\[(\d+),(\d+)\]\[(\d+),(\d+)\]"/.exec(node);
        if (bounds && (pattern.test(text) || pattern.test(description))) {
          adb("shell", "input", "tap", String((+bounds[1] + +bounds[3]) >> 1), String((+bounds[2] + +bounds[4]) >> 1));
          return true;
        }
      }
    } catch (error) {
      say(`the screen: ${error.message.split("\n")[0]}`);
    }
    await sleep(2000);
  }
  return false;
}

/** The folder opened in the app, which says it has none: through Android's picker, or by the person. */
async function grant(app) {
  say(`${app.name}: no folder open: ${folderName} is opened through Android's picker`);
  let granted = false;
  if (await tap(/^(Open folder|Abrir carpeta)$/)) {
    await sleep(3000);
    let there = await tap(/^(Music|Música)$/, 3);
    if (!there) {
      const storage = new RegExp(`^(${escape(phone.model)}|Internal storage|Almacenamiento interno|sdk_gphone.*)$`, "i");
      there = (await tap(/^(Show roots|Mostrar raíces)$/, 2)) && (await tap(storage, 3)) && (await tap(/^(Music|Música)$/, 3));
    }
    for (const part of folderName.split("/")) there = there && (await tap(new RegExp(`^${escape(part)}$`)));
    granted = there && (await tap(/^(use this folder|usar esta carpeta)$/i)) && (await tap(/^(allow|permitir)$/i));
  }
  if (!granted) {
    const answer = await ask(
      `open Music/${folderName} in ${app.id} on the phone (its "Open folder" key, then the folder, "Use this folder", "Allow"), then press Enter here:`
    );
    if (answer === false) fail(`${app.name}: the picker could not be driven to ${folderName}, and there is no person to ask`);
  }
  // The app keeps its session once it has the folder.
  await sleep(8000);
}

/** The app started once: the folder opened if it has none, the one measured if it has another said, music paused. */
async function prepare(app) {
  let first = await started(app, `${app.name}-prepare`);
  if (first.error === "no folder opened again") {
    await grant(app);
    first = await started(app, `${app.name}-prepare-again`);
  }
  if (first.error) fail(`${app.name}: ${first.error} (its log: ${join(out, `${app.name}-prepare.log`)})`);
  const name = folderName.split("/").at(-1);
  if (first.label === undefined) fail(`${app.name}: its measure says no folder's name: is its APK built from this branch?`);
  if (first.label !== name && !first.label.endsWith(`/${name}`) && !first.label.endsWith(`:${name}`)) {
    fail(`${app.name} has "${first.label}" open, not ${name}: open ${name} in it alone, or measure "${first.label}" with --folder`);
  }
  if (first.roots > 1) say(`${app.name}: ${first.roots} folders open; every one is read at start, so its times include the others'`);
  await paused(app);
  stop(app);
  return first;
}

// ---- The measures.

const report = { at: new Date().toISOString(), phone, folder, runs, scan, apps: {} };
for (const app of apps) {
  let apk = null;
  if (!noInstall) {
    apk = await apkOf(app);
    await install(app, apk);
  } else {
    const [base] = codePaths(app);
    if (!base) fail(`${app.id} is not installed`);
    apk = join(out, `${app.name}.apk`);
    adb("pull", base, apk);
  }
  report.apps[app.name] = { apk: basename(apk), sizes: { ...sizes(app, apk), installed: installedSize(app) }, runs: [] };
}
if (bench) {
  const [app] = apps;
  say(`${app.name}: timing the document provider on ${folderName}${under ? `/${under}` : ""}`);
  report.bench = await benched(app);
  writeFileSync(join(out, "report.json"), `${JSON.stringify(report, null, 2)}\n`);
  const each = (way) => {
    const count = way.what === "list" ? way.folders : way.what === "open" ? way.files : way.folders;
    return count ? (way.ms / count).toFixed(2) : "–";
  };
  console.log(`\n${phone.model}, Android ${phone.android}; ${report.bench.folder ?? phoneFolder}.\n`);
  console.log(
    [
      "| Way | Threads | Order | Through | Folders | Files | Rows | Failed | ms | ms per item (wall ÷ count) |",
      "| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |",
      ...report.bench.ways.map(
        (way) =>
          `| ${way.what} | ${way.threads ?? 1} | ${way.order ?? "–"} | ${way.via ?? "resolver"} | ${way.folders ?? "–"} | ${way.files ?? "–"} | ${way.rows ?? "–"} | ${way.failed ?? "–"} | ${way.ms} | ${each(way)} |`
      ),
    ].join("\n")
  );
  for (const way of report.bench.ways) if (way.first) say(`${way.what} ${way.order ?? ""} ${way.via ?? ""}: the first error: ${way.first}`);
  console.log(`\nmakepad-measure: ${join(out, "report.json")}`);
  if (report.bench.error) fail(`the bench: ${report.bench.error}`);
  process.exit(0);
}
for (const app of apps) {
  const first = await prepare(app);
  Object.assign(report.apps[app.name], { label: first.label, roots: first.roots });
}
let failed = false;
for (const app of apps) {
  for (const state of ["fresh", "from .meta/"]) {
    for (let one = 1; one <= runs; one += 1) {
      const name = `${app.name}-${state === "fresh" ? "fresh" : "meta"}-${one}`;
      const meta = `${phoneFolder}/.meta`;
      if (state === "fresh") shell(`rm -rf ${quote(meta)}`);
      const metaThere = shell(`test -d ${quote(meta)} && echo yes || echo no`).trim() === "yes";
      say(`${app.name}: ${state}, run ${one}`);
      const measured = { state, run: one, meta: metaThere, ...(await started(app, name, true)) };
      if (state === "fresh" && metaThere) measured.note = "its .meta/ could not be removed";
      if (!measured.error) {
        await sleep(2000);
        measured.memory = memory(app, name);
        measured.scroll = await scroll(app, name);
        if (!measured.scroll.error && measured.scroll.before + measured.scroll.frames === 0) {
          measured.scroll.error = "no frame of its layer, before the flings or in them: SurfaceFlinger may keep them by another name";
        }
        if (measured.scroll.error) failed = true;
        measured.playing = await paused(app);
      } else {
        failed = true;
      }
      stop(app);
      report.apps[app.name].runs.push(measured);
      const points = Object.entries(measured.points)
        .map(([point, ms]) => `${point} ${ms} ms`)
        .join(", ");
      const frames = measured.scroll ? `; frames ${measured.scroll.before} before the flings, ${measured.scroll.frames} in them` : "";
      say(`${app.name}: TotalTime ${measured.launch.totalTime} ms; ${points}${frames}${measured.error ? `; error: ${measured.error}` : ""}`);
      writeFileSync(join(out, "report.json"), `${JSON.stringify(report, null, 2)}\n`);
    }
  }
}

// ---- The tables, for the record.

const table = (head, rows) =>
  [`| ${head.join(" | ")} |`, `| ${head.map(() => "---").join(" | ")} |`, ...rows.map((row) => `| ${row.join(" | ")} |`)].join("\n");
const mb = (bytes) => (bytes === null || bytes === undefined ? "–" : `${(bytes / 1e6).toFixed(1)}`);
const mib = (kib) => (kib === null || kib === undefined ? "–" : `${(kib / 1024).toFixed(0)}`);
const seconds = (ms) => (ms === null || ms === undefined ? "–" : (ms / 1000).toFixed(2));
const value = (thing) => (thing === null || thing === undefined ? "–" : String(thing));
console.log(`\n${phone.model}, Android ${phone.android}; ${folder.path}, ${folder.files} files.\n`);
console.log(
  table(
    ["App", "APK (MB)", "ABIs", "APK for its ABI (MB)", "Libraries (MB)", "Stripped (MB)", "Installed (MB)"],
    apps.map((app) => {
      const { sizes: size } = report.apps[app.name];
      return [app.name, mb(size.apk), size.abis.join(", ") || "–", `${mb(size.forAbi)} (${size.abi ?? "none"})`, mb(size.libraries), mb(size.stripped), mb(size.installed)];
    })
  )
);
console.log("");
console.log(
  table(
    ["App", "State", "Run", "TotalTime (s)", "Drawn (s)", "First rows (s)", "Walked (s)", "Walk (folders, s)", "Read (s)", "Passes", "Tagged (s)", "Covered (s)", "Summed (s)", "Tracks", "PSS (MiB)", "Native heap (MiB)", "Graphics (MiB)", "Period (ms)", "Frames", "Median (ms)", "p95 (ms)", "Longest (ms)", "Over 1.5 periods", "Pauses", "Longest pause (ms)"],
    apps.flatMap((app) =>
      report.apps[app.name].runs.map((one) => [
        app.name,
        one.state,
        one.run,
        seconds(one.launch.totalTime),
        seconds(one.points.drawn),
        seconds(one.points.firstRows),
        seconds(one.points.walked),
        one.walk ? `${one.walk.folders}, ${seconds(one.walk.ms)}` : "–",
        seconds(one.points.read),
        value(one.passes),
        seconds(one.points.tagged),
        seconds(one.points.covered),
        seconds(one.points.summed),
        value(one.tracks),
        mib(one.memory?.totalPss),
        mib(one.memory?.nativeHeap),
        mib(one.memory?.graphics),
        value(one.scroll?.period),
        value(one.scroll?.frames),
        value(one.scroll?.median),
        value(one.scroll?.p95),
        value(one.scroll?.longest),
        value(one.scroll?.long),
        value(one.scroll?.pauses),
        value(one.scroll?.longestPause),
      ])
    )
  )
);
console.log(`\nmakepad-measure: ${join(out, "report.json")}`);
if (failed) {
  for (const app of apps) {
    for (const one of report.apps[app.name].runs) {
      if (one.error) say(`${app.name}, ${one.state} ${one.run}: ${one.error}`);
      if (one.scroll?.error) say(`${app.name}, ${one.state} ${one.run}: the scroll: ${one.scroll.error}`);
    }
  }
  process.exit(1);
}
