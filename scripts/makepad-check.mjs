// The check of the Makepad app (apps/makepad/) in Android's emulator (.github/workflows/makepad.yml;
// RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md: M1, M2 steps 1 and 2). The container that builds the app has no
// emulator, so this is where the APK is first seen to start, and to play. It is driven as phone-check.mjs drives the
// other apps: the screen read with uiautomator (Makepad's activity describes its widgets to it), each key tapped at
// its middle.
//
// 1. The app starts, and stays up.
// 2. "Open folder", then Android's picker: Music, jackbird-check (six FLACs of fixtures/tags, and in `long/` six
//    copies of fixtures/audio's 20 s of silence, pushed before), "Use this folder", "Allow". The library's engine
//    reads it through the app's Java (its tags through the files' descriptors, its `.meta/` written into it), and
//    the app's log says its songs and rows.
// 3. A row tapped: its level entered, or Details shown (the log says which).
// 4. A song of Details played: "Files", the folder `long`, its first song. The player (AAudio, through
//    crates/audio's phone output) plays it: the app's log says so, and Android's media session (Playing.java) says
//    it plays, with the song's title.
// 5. Paused and played again from the notification (its key, or failing that a media key dispatched to the
//    session): the thread of Rust's that waits for the session's keys answers, and the player follows.
// 6. The task removed from the recent apps (a swipe, as a person does it): the Activity is destroyed, the app runs on
//    without one in the same process, and the music with it: the session still plays, and the player goes on.
// 7. Opened again: a new Activity takes up the same process, and draws.
//
// A step the screen could not be driven through is said "not checked", not failed: only the app's death, or a
// key, a folder or a song that reached the app without an answer, fail the check.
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
/** The app's process id, or "" when it is not up (`pidof` fails then). */
function pid() {
  try {
    return adb("shell", "pidof", id).trim();
  } catch {
    return "";
  }
}
const alive = () => pid() !== "";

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
/** The log so far kept in a file of its own, and cleared: what is looked for next is said after now. */
function mark(name) {
  writeFileSync(`${shots}/logcat-${name}.txt`, log());
  adb("logcat", "-c");
}

/** What Android's media sessions say of the app's: whether it plays, and the title it shows. */
function session(name) {
  const sessions = adb("shell", "dumpsys", "media_session");
  writeFileSync(`${shots}/media_session-${name}.txt`, sessions);
  const ours = sessions.split(/\n(?=\s*\S.*package=)/).find((part) => part.includes(`package=${id}`)) ?? "";
  return {
    playing: /state=PlaybackState \{state=(PLAYING|3)\b/.test(ours),
    paused: /state=PlaybackState \{state=(PAUSED|2)\b/.test(ours),
    title: /description=([^,\n]*)/.exec(ours)?.[1]?.trim() ?? "",
  };
}

/** A key of the notification's tapped (its media controls), or failing that the media key dispatched to the session. */
async function notificationKey(key, name) {
  adb("shell", "cmd", "statusbar", "expand-notifications");
  await sleep(3000);
  shot(`${name}-notification`);
  const label = key === "play" ? /^play$/i : /^pause$/i;
  if (!(await tap(label, 3))) {
    console.log(`makepad-check: the notification's ${key} key not found; dispatched to the session`);
    adb("shell", "cmd", "media_session", "dispatch", key);
  }
  await sleep(2000);
  adb("shell", "cmd", "statusbar", "collapse");
}

/** Waits, up to two minutes, for the phone's shared storage to take a file: it is mounted a while after boot. */
async function storageReady() {
  for (let attempt = 1; attempt <= 40; attempt += 1) {
    try {
      adb("shell", "mkdir", "-p", `/sdcard/Music/${folder}/long`);
      adb("shell", "touch", `/sdcard/Music/${folder}/.ready`);
      adb("shell", "rm", `/sdcard/Music/${folder}/.ready`);
      if (attempt > 1) console.log(`makepad-check: the phone's storage takes files (try ${attempt})`);
      return;
    } catch (error) {
      console.log(`makepad-check: the phone's storage takes no file yet: ${error.message.split("\n")[0]}`);
    }
    await sleep(3000);
  }
  throw new Error("the phone's storage took no file in two minutes");
}

// A few FLACs of the fixtures (every one of them is read whole on a computer), in a folder of the phone's; and in
// `long/` six songs of 20 s of silence, which play long enough to be paused, and to go on while the task is removed.
await storageReady();
const songs = readdirSync("fixtures/tags").filter((name) => /\.flac$/i.test(name)).sort().slice(0, 6);
for (const name of songs) adb("push", `fixtures/tags/${name}`, `/sdcard/Music/${folder}/`);
const long = [1, 2, 3, 4, 5, 6].map((at) => `silence-20s-${at}.flac`);
for (const name of long) adb("push", "fixtures/audio/silence-20s.flac", `/sdcard/Music/${folder}/long/${name}`);
const tracks = songs.length + long.length;

adb("install", "-r", apk);
adb("logcat", "-c");
adb("shell", "am", "start", "-W", "-n", `${id}/.MakepadApp`);
await sleep(15_000);
shot("1-started");
if (alive()) result("the app starts", "passed");
else result("the app starts", "failed", "its process is gone");

// A folder of the phone.
let read = null;
if (alive() && (await tap(/^Open folder$/))) {
  await sleep(4000);
  shot("2-picker");
  // The picker may open elsewhere: the phone's storage is then chosen in its list of places.
  if (!(await tap(/^Music$/, 3))) {
    (await tap(/^Show roots$/, 2)) && (await tap(/sdk_gphone|Android SDK|Internal storage/i, 3)) && (await tap(/^Music$/, 3));
  }
  const granted = (await tap(new RegExp(`^${folder}$`), 5)) && (await tap(/^use this folder$/i, 5)) && (await tap(/^allow$/i, 5));
  shot("3-picked");
  if (granted) {
    read = await logged(new RegExp(`jackbird: ${folder}: ${tracks} tracks?, \\d+ rows`), 60_000);
    shot("4-read");
    if (read) result("a folder of the phone read by the library's engine", "passed", read);
    else result("a folder of the phone read by the library's engine", "failed", "the app's log says nothing of it");
    // A row tapped: a group of the fixtures' (their album artists), entered, or shown in Details.
    if (read && (await tap(/^(Album Artist|Unknown artist|Artist|One)$/, 3))) {
      const moved = await logged(new RegExp(`jackbird: ${folder}: .*(1 levels open|details shown)`), 20_000);
      shot("5-row-tapped");
      if (moved) result("a row tapped", "passed", moved);
      else result("a row tapped", "failed", "the app's log says nothing of it");
    } else if (read) {
      result("a row tapped", "not checked", "no row was found on the screen");
    }
  } else {
    result("a folder of the phone read by the library's engine", "not checked", "the picker could not be driven to the folder");
  }
} else {
  result("a folder of the phone read by the library's engine", "not checked", "its key was not found on the screen");
}

// A song of Details played: the Files view, the folder `long`, its first song.
let played = false;
if (read) {
  mark("5-library");
  let reached = await tap(/^(▪ )?Files$/, 3);
  if (reached) {
    await sleep(3000);
    reached = (await tap(/^long$/, 5)) && Boolean(await logged(new RegExp(`jackbird: ${folder}: .*details shown`)));
  }
  reached = reached && (await tap(/^silence-20s-1\.flac$/, 5));
  if (reached) {
    const heard = await logged(/jackbird: the player: silence-20s-1\.flac, playing true/, 30_000);
    await sleep(3000);
    shot("6-playing");
    const said = session("playing");
    played = Boolean(heard && said.playing);
    if (played) result("a song of Details played", "passed", `${heard}; the session: playing "${said.title}"`);
    else result("a song of Details played", "failed", heard ? `the session: ${JSON.stringify(said)}` : "the app's log says nothing of it");
    if (heard && !said.playing) {
      const failed = log().split("\n").filter((line) => /jackbird|aaudio|AAudio/.test(line) && /fail|error|refus/i.test(line));
      console.log(`makepad-check: what the log says of the player:\n${failed.slice(-20).join("\n")}`);
    }
  } else {
    result("a song of Details played", "not checked", "the song was not found on the screen");
  }
}

// Paused and played again from the notification.
if (played) {
  mark("6-played");
  await notificationKey("pause", "7");
  const paused = await logged(/jackbird: the player: silence-20s-\d\.flac, playing false/);
  const pausedSession = session("paused");
  const keys = log().split("\n").filter((line) => /jackbird: the session: (play|pause)/.test(line));
  mark("7-paused");
  await notificationKey("play", "8");
  const again = await logged(/jackbird: the player: silence-20s-\d\.flac, playing true/);
  keys.push(...log().split("\n").filter((line) => /jackbird: the session: (play|pause)/.test(line)));
  if (paused && again && pausedSession.paused) result("paused and played again from the notification", "passed", keys.map((line) => line.trim().replace(/^.*jackbird: /, "")).join("; "));
  else result("paused and played again from the notification", "failed", `paused: ${paused ?? "no"}; the session paused: ${pausedSession.paused}; again: ${again ?? "no"}`);
}

/**
 * The app's task removed from the recent apps: its card flung up, as a person does it, from the home screen each time
 * (up to three times); failing that, `am stack remove` (what the recent apps call). How it was removed, or null.
 */
async function removeTask() {
  const [width, height] = /(\d+)x(\d+)/.exec(adb("shell", "wm", "size")).slice(1).map(Number);
  for (let attempt = 1; attempt <= 3; attempt += 1) {
    adb("shell", "input", "keyevent", "KEYCODE_HOME");
    await sleep(1500);
    adb("shell", "input", "keyevent", "KEYCODE_APP_SWITCH");
    await sleep(3000);
    shot(`9-recents-${attempt}`);
    // A fling from the card's middle to the top of the screen.
    adb("shell", "input", "swipe", String(width >> 1), String(height >> 1), String(width >> 1), "0", "80");
    if (await logged(/jackbird: the Activity is gone/, 8000)) return `a swipe (${attempt})`;
  }
  adb("shell", "input", "keyevent", "KEYCODE_HOME");
  const task = new RegExp(`Task\\{\\w+ #(\\d+) [^}]*A=\\d+:${id.replace(/\./g, "\\.")}`).exec(adb("shell", "dumpsys", "activity", "activities"))?.[1];
  if (!task) return null;
  try {
    adb("shell", "am", "stack", "remove", task);
  } catch (error) {
    console.log(`makepad-check: am stack remove ${task}: ${error.message}`);
  }
  return (await logged(/jackbird: the Activity is gone/, 8000)) ? `am stack remove ${task}` : null;
}

// The task removed from the recent apps, as a person does it: the music plays on.
if (played && alive()) {
  const before = pid();
  mark("8-played-again");
  const how = await removeTask();
  adb("shell", "input", "keyevent", "KEYCODE_HOME");
  const gone = how && (await logged(/jackbird: the Activity is gone; the music plays on/));
  // Past the end of a song: the player has gone on to the next with no Activity.
  await sleep(25_000);
  shot("10-removed");
  const said = session("removed");
  const next = log().split("\n").filter((line) => /jackbird: the player: silence-20s-[2-6]\.flac, playing true/.test(line));
  const after = pid();
  writeFileSync(`${shots}/activities-removed.txt`, adb("shell", "dumpsys", "activity", "activities"));
  if (!gone) result("the task removed, the music plays on", "not checked", `the Activity was not destroyed, by a swipe or by am; process ${before} → ${after || "gone"}`);
  else if (after === before && said.playing && next.length > 0) result("the task removed, the music plays on", "passed", `by ${how}: ${gone}; process ${after}; the session: playing "${said.title}"; ${next.at(-1).trim().replace(/^.*jackbird: /, "")}`);
  else result("the task removed, the music plays on", "failed", `process ${before} → ${after || "gone"}; the session: ${JSON.stringify(said)}; songs since: ${next.length}`);

  // Opened again: the same process takes up a new Activity, and draws.
  if (gone && alive()) {
    mark("10-removed");
    adb("shell", "am", "start", "-W", "-n", `${id}/.MakepadApp`);
    const back = await logged(/jackbird: an Activity again/);
    await sleep(5000);
    shot("11-opened-again");
    const now = pid();
    if (back && now === before) result("opened again in the same process", "passed", `${back}; process ${now}`);
    else result("opened again in the same process", "failed", `${back ?? "the app's log says nothing of it"}; process ${before} → ${now || "gone"}`);
  }
}

// Opened again at the next start, from the session the engine kept, and read again.
if (read) {
  adb("shell", "am", "force-stop", id);
  await sleep(2000);
  mark("11-before-the-next-start");
  adb("shell", "am", "start", "-W", "-n", `${id}/.MakepadApp`);
  const again = await logged(/jackbird: 1 folders opened again/, 30_000);
  const reread = again && (await logged(new RegExp(`jackbird: ${folder}: ${tracks} tracks?`), 60_000));
  shot("12-started-again");
  if (again && reread) result("the folder opened again at the next start", "passed", `${again} / ${reread}`);
  else result("the folder opened again at the next start", "failed", again ?? "the app's log says nothing of it");
}

if (!alive()) result("the app stays up", "failed", "its process is gone");
writeFileSync(`${shots}/logcat.txt`, log());
writeFileSync(`${shots}/crash.txt`, adb("logcat", "-d", "-b", "crash"));

const table = ["| Step | Outcome | Detail |", "| --- | --- | --- |", ...results.map(({ step, outcome, detail }) => `| ${step} | ${outcome} | ${detail.replace(/\|/g, "\\|")} |`)];
if (process.env.GITHUB_STEP_SUMMARY) appendFileSync(process.env.GITHUB_STEP_SUMMARY, `## The Makepad app in the emulator\n\n${table.join("\n")}\n`);
console.log(table.join("\n"));
process.exit(results.some(({ outcome }) => outcome === "failed") ? 1 : 0);
