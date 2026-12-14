// M1's check of the Makepad app (apps/makepad/) in Android's emulator (.github/workflows/makepad.yml;
// RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, 2026-12-14). The container that builds the app has no
// emulator, so this is where the APK is first seen to start. It is driven as phone-check.mjs drives the other
// apps: the screen read with uiautomator (Makepad's activity describes its widgets to it), each key tapped at its
// middle.
//
// 1. The app starts, and stays up.
// 2. "Controls in the notification" starts Playing.java; the notification's play key (or, failing that, a media
//    key dispatched to the session) reaches the thread of Rust's that waits for keys, which answers: Rust's log
//    says so, and the session says it is playing.
// 3. "Open folder", then Android's picker: Music, jackbird-check (six FLACs of fixtures/tags, pushed before), "Use
//    this folder", "Allow". Rust counts its songs and reads the first one through its descriptor.
//
// A step the screen could not be driven through is said "not checked", not failed: only the app's death, or a
// key or a folder that reached the app without an answer, fail the check.
//
//   node scripts/makepad-check.mjs <apk>

import { execFileSync } from "node:child_process";
import { appendFileSync, mkdirSync, readdirSync, writeFileSync } from "node:fs";

const [apk] = process.argv.slice(2);
if (!apk) throw new Error("usage: node scripts/makepad-check.mjs <apk>");
const id = "es.germade.jackbird.makepad";
const shots = process.env.MAKEPAD_SHOTS ?? "/tmp/jackbird-makepad-shots";
const folder = "jackbird-check";
mkdirSync(shots, { recursive: true });

const adb = (...args) => execFileSync("adb", args, { encoding: "utf8", timeout: 120_000 });
const sleep = (ms) => new Promise((done) => setTimeout(done, ms));
const log = () => adb("logcat", "-d");
const results = [];
function result(step, outcome, detail = "") {
  results.push({ step, outcome, detail });
  console.log(`makepad-check: ${step}: ${outcome}${detail ? ` (${detail})` : ""}`);
}
function shot(name) {
  try {
    writeFileSync(`${shots}/${name}.png`, execFileSync("adb", ["exec-out", "screencap", "-p"], { timeout: 60_000 }));
  } catch (error) {
    console.log(`makepad-check: no screenshot ${name}: ${error.message}`);
  }
}
/** Whether the app's process is up (`pidof` fails when it is not). */
function alive() {
  try {
    return adb("shell", "pidof", id).trim() !== "";
  } catch {
    return false;
  }
}

/** A node of the screen whose text or description matches, tapped at its middle; tries for about half a minute. */
async function tap(pattern, tries = 10) {
  for (let attempt = 0; attempt < tries; attempt += 1) {
    try {
      adb("shell", "uiautomator", "dump", "/sdcard/ui.xml");
      const xml = adb("shell", "cat", "/sdcard/ui.xml");
      for (const node of xml.match(/<node [^>]*>/g) ?? []) {
        const text = /text="([^"]*)"/.exec(node)?.[1] ?? "";
        const description = /content-desc="([^"]*)"/.exec(node)?.[1] ?? "";
        const bounds = /bounds="\[(\d+),(\d+)\]\[(\d+),(\d+)\]"/.exec(node);
        const said = pattern.test(text) ? text : pattern.test(description) ? description : null;
        if (bounds && said !== null) {
          const [x, y] = [(+bounds[1] + +bounds[3]) >> 1, (+bounds[2] + +bounds[4]) >> 1];
          console.log(`makepad-check: tapping "${said}" at ${x},${y}`);
          adb("shell", "input", "tap", String(x), String(y));
          return true;
        }
      }
    } catch (error) {
      console.log(`makepad-check: the screen: ${error.message}`);
    }
    await sleep(3000);
  }
  console.log(`makepad-check: no ${pattern} on the screen`);
  return false;
}

/** Waits for Rust's log to say something, for up to `ms`. */
async function logged(pattern, ms = 20_000) {
  for (const until = Date.now() + ms; Date.now() < until; await sleep(1000)) {
    const line = log().split("\n").find((line) => pattern.test(line));
    if (line) return line.trim();
  }
  return null;
}

// A few FLACs of the fixtures (every one of them is read whole on a computer), in a folder of the phone's.
adb("shell", "mkdir", "-p", `/sdcard/Music/${folder}`);
const songs = readdirSync("fixtures/tags").filter((name) => /\.flac$/i.test(name)).sort().slice(0, 6);
for (const name of songs) adb("push", `fixtures/tags/${name}`, `/sdcard/Music/${folder}/`);

adb("install", "-r", apk);
adb("logcat", "-c");
adb("shell", "am", "start", "-W", "-n", `${id}/.MakepadApp`);
await sleep(15_000);
shot("1-started");
if (alive()) result("the app starts", "passed");
else result("the app starts", "failed", "its process is gone");

// The notification.
if (alive() && (await tap(/^Controls in the notification$/))) {
  await sleep(3000);
  shot("2-notification-started");
  adb("shell", "cmd", "statusbar", "expand-notifications");
  await sleep(3000);
  shot("3-notification");
  let pressed = await tap(/^Play$/, 3);
  if (!pressed) {
    adb("shell", "cmd", "media_session", "dispatch", "play");
    pressed = true;
  }
  const answered = await logged(/the notification's key 1: play; playing: true; answered: Ok/);
  shot("4-play-pressed");
  adb("shell", "cmd", "statusbar", "collapse");
  const sessions = adb("shell", "dumpsys", "media_session");
  writeFileSync(`${shots}/media_session.txt`, sessions);
  const playing = new RegExp(`package=${id.replace(/\./g, "\\.")}[\\s\\S]*?state=PlaybackState \\{state=(PLAYING|3)`).test(sessions);
  if (answered && playing) result("the notification's key answered by Rust", "passed", answered);
  else if (pressed) result("the notification's key answered by Rust", "failed", answered ?? "Rust's log says nothing of it");
} else {
  result("the notification's key answered by Rust", "not checked", "its key was not found on the screen");
}

// A folder of the phone.
await sleep(2000);
if (alive() && (await tap(/^Open folder$/))) {
  await sleep(4000);
  shot("5-picker");
  // The picker may open elsewhere: the phone's storage is then chosen in its list of places.
  if (!(await tap(/^Music$/, 3))) {
    (await tap(/^Show roots$/, 2)) && (await tap(/sdk_gphone|Android SDK|Internal storage/i, 3)) && (await tap(/^Music$/, 3));
  }
  const granted = (await tap(new RegExp(`^${folder}$`), 5)) && (await tap(/^use this folder$/i, 5)) && (await tap(/^allow$/i, 5));
  shot("6-picked");
  if (granted) {
    const read = await logged(new RegExp(`${folder}: ${songs.length} tracks?`), 30_000);
    shot("7-read");
    if (read) result("a folder of the phone read by Rust", "passed", read);
    else result("a folder of the phone read by Rust", "failed", "Rust's log says nothing of it");
  } else {
    result("a folder of the phone read by Rust", "not checked", "the picker could not be driven to the folder");
  }
} else {
  result("a folder of the phone read by Rust", "not checked", "its key was not found on the screen");
}

if (!alive()) result("the app stays up", "failed", "its process is gone");
writeFileSync(`${shots}/logcat.txt`, log());
writeFileSync(`${shots}/crash.txt`, adb("logcat", "-d", "-b", "crash"));

const table = ["| Step | Outcome | Detail |", "| --- | --- | --- |", ...results.map(({ step, outcome, detail }) => `| ${step} | ${outcome} | ${detail.replace(/\|/g, "\\|")} |`)];
if (process.env.GITHUB_STEP_SUMMARY) appendFileSync(process.env.GITHUB_STEP_SUMMARY, `## The Makepad app in the emulator\n\n${table.join("\n")}\n`);
console.log(table.join("\n"));
process.exit(results.some(({ outcome }) => outcome === "failed") ? 1 : 0);
