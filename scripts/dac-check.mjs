#!/usr/bin/env node
// M0's checks with a USB DAC, on a real phone, from this machine (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md,
// 2026-12-08 18:57): the Flutter app plays songs of several formats through jackbird's own player
// (crates/audio over AAudio) with bit-perfect asked, while this script reads what Android opened
// for each (`dumpsys media.audio_flinger`), what the stream opened and how often it ran dry (the
// app's log), and works the phone's volume. Then it judges what reached the DAC.
//
//   node scripts/dac-check.mjs [--apk path.apk | --run <id> | --branch <name> | --no-install]
//                              [--long <minutes>] [--long-format 24-192] [--seconds <s>] [--only-long]
//                              [--rounds <n>]
//
// Needs: the phone reachable by `adb` (the DAC takes its USB port: wireless debugging, `adb pair`
// then `adb connect`; ANDROID_SERIAL picks one of several), the DAC plugged into it, `ffmpeg`, `gh`
// (for the APK, unless --apk or --no-install), and jackbird-service built (built here if missing).
// The app is started with the check in its launch intent, which it takes only with a key this script
// leaves in a system property, as no app could (PlayerChannel.checkAsked). It is installed for the
// phone's current user alone (not a work profile), and the screen is kept on until the script ends:
// leave the phone unlocked, its power key alone. The songs are a quiet tone
// (about -39 dBFS), each format at its own pitch: safe at the top of the phone's volume.
//
// `--rounds` opens the DAC again and again instead: songs of four formats one after another, n times,
// to see one that stops answering. The screen is kept when the app first says so (silent.png).
//
// What it leaves: .tmp/dac-check/<time>/ with the report (report.json), the phone's log
// (phone.log) and Android's output threads read while each song sounded (flinger/).

import { execFile, execFileSync, spawn } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, openSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { randomBytes } from "node:crypto";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { promisify } from "node:util";

const execFileAsync = promisify(execFile);
const args = process.argv.slice(2);
const option = (name, fallback) => {
  const at = args.indexOf(`--${name}`);
  return at < 0 ? fallback : args[at + 1];
};
const flag = (name) => args.includes(`--${name}`);
if (flag("help")) {
  console.log(readFileSync(new URL(import.meta.url), "utf8").split("\n").slice(1, 25).join("\n"));
  process.exit(0);
}
const longMinutes = Number(option("long", "5"));
const longFormat = option("long-format", "24-96");
const seconds = Number(option("seconds", "5"));
// The minutes of one format alone: the DAC opened for nothing else before.
const onlyLong = flag("only-long");
// The formats gone round this many times, one song each, and nothing else.
const rounds = Number(option("rounds", "0"));
// A change of format drops a stream or two; more than these, and it goes on for ever.
const mostDrops = 100 + rounds * 4 * 3;
const volumeSeconds = 30;
const bundle = "dev.germade.jackbird.flutter";
const activity = `${bundle}/es.germade.jackbird.flutter.MainActivity`;

const say = (text) => console.log(`dac-check: ${text}`);
const fail = (text) => {
  console.error(`dac-check: ${text}`);
  process.exit(2);
};
const run = (program, list, options = {}) => execFileSync(program, list, { encoding: "utf8", timeout: 600_000, ...options });
const adb = (...list) => run("adb", list);
const has = (program) => {
  try {
    execFileSync(program, ["-version"], { stdio: "ignore" });
    return true;
  } catch (error) {
    return error.code !== "ENOENT";
  }
};
const sleep = (ms) => new Promise((done) => setTimeout(done, ms));

// What is needed, before anything is changed on the phone.
if (!has("ffmpeg")) fail("ffmpeg is needed for the songs (brew install ffmpeg)");
try {
  if (adb("get-state").trim() !== "device") throw new Error("not ready");
} catch {
  fail("no phone through adb: wireless debugging, `adb pair <ip:port>`, then `adb connect <ip:port>` (ANDROID_SERIAL picks one of several)");
}
say(`phone: ${adb("shell", "getprop", "ro.product.model").trim()}, Android ${adb("shell", "getprop", "ro.build.version.release").trim()}`);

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

// The screen on from before the app is installed until the end: behind the lock the app is in the
// background, where Android starts no service and may mute it (the DAC has the port it would charge by).
const minutes = 6 + (rounds ? (rounds * 4 * (seconds + 5)) / 60 : longMinutes * 1.5);
const screenOff = adb("shell", "settings", "get", "system", "screen_off_timeout").trim();
if (/^\d+$/.test(screenOff)) {
  undo.push(() => adb("shell", "settings", "put", "system", "screen_off_timeout", screenOff));
  adb("shell", "settings", "put", "system", "screen_off_timeout", String(Math.max(Number(screenOff), Math.ceil(minutes + 5) * 60_000)));
}
const locked = () => /isKeyguardShowing=true/.test(adb("shell", "dumpsys", "window"));
const unlocked = async () => {
  if (!locked()) return;
  say("the phone is locked: unlock it, and the check goes on by itself");
  for (let step = 0; step < 600; step += 1) {
    await sleep(1000);
    if (!locked()) return say("unlocked");
  }
  fail("the phone was not unlocked in 10 minutes");
};
await unlocked();

// The app's user: the person's own, not a work profile's.
const user = adb("shell", "am", "get-current-user").trim();

const at = new Date().toISOString().replace(/[:.]/g, "-").slice(0, 19);
const out = resolve(".tmp/dac-check", at);
mkdirSync(join(out, "flinger"), { recursive: true });

// The songs: a tone at about -39 dBFS, each format at its own pitch, made once in .tmp/dac-check/music.
const music = resolve(".tmp/dac-check/music");
mkdirSync(music, { recursive: true });
const formats = {
  "16-44": { rate: 44100, bits: 16, pitch: 440 },
  "16-48": { rate: 48000, bits: 16, pitch: 330 },
  "24-96": { rate: 96000, bits: 24, pitch: 550 },
  "24-192": { rate: 192000, bits: 24, pitch: 660 },
};
if (!formats[longFormat]) fail(`--long-format: one of ${Object.keys(formats).join(", ")}`);
const make = (name, pitch, rate, length, codec) => {
  const path = join(music, name);
  if (existsSync(path)) return name;
  run("ffmpeg", [
    "-hide_banner", "-loglevel", "error", "-y",
    "-f", "lavfi", "-i", `sine=frequency=${pitch}:sample_rate=${rate}:duration=${length}`,
    "-af", "volume=-18dB", "-ac", "2",
    ...codec,
    path,
  ]);
  return name;
};
const flac = (format, length, suffix = "") => {
  const { rate, bits, pitch } = formats[format];
  const depth = bits === 16 ? ["-sample_fmt", "s16"] : ["-sample_fmt", "s32", "-bits_per_raw_sample", "24"];
  return make(`tone-${format}${suffix}.flac`, pitch, rate, length, ["-c:a", "flac", ...depth]);
};
const songs = {
  "16-44": flac("16-44", 8),
  "16-48": flac("16-48", 8),
  "24-96": flac("24-96", 8),
  "24-192": flac("24-192", 8),
  mp3: make("tone-mp3-44.mp3", 494, 44100, 8, ["-c:a", "libmp3lame", "-b:a", "192k"]),
};
// The 24/96 FLAC after an ID3v2 tag of 1.5 MB (a big cover), as crates/audio/tests/decode.rs builds it.
songs.tagged = "tone-24-96-tagged.flac";
if (!existsSync(join(music, songs.tagged))) {
  const cover = Buffer.alloc(1_500_000);
  let seed = 0x2545f491;
  for (let index = 0; index < cover.length; index += 1) {
    seed ^= seed << 13;
    seed ^= seed >>> 17;
    seed ^= seed << 5;
    cover[index] = (seed >>> 0) % 255;
  }
  const picture = Buffer.concat([Buffer.from([0]), Buffer.from("image/jpeg\0"), Buffer.from([3, 0]), cover]);
  const header = Buffer.alloc(10);
  header.write("APIC");
  header.writeUInt32BE(picture.length, 4);
  const frame = Buffer.concat([header, picture]);
  const size = frame.length;
  const tag = Buffer.from([0x49, 0x44, 0x33, 3, 0, 0, (size >> 21) & 0x7f, (size >> 14) & 0x7f, (size >> 7) & 0x7f, size & 0x7f]);
  writeFileSync(join(music, songs.tagged), Buffer.concat([tag, frame, readFileSync(join(music, songs["24-96"]))]));
}
const volumeSong = flac("24-96", volumeSeconds + 15, "-long");
const longSongs = [];
for (let minute = 1; minute <= longMinutes; minute += 1) {
  longSongs.push(flac(longFormat, 60, `-minute-${String(minute).padStart(2, "0")}`));
}
// The folder the server opens: only this run's songs (the long part's minutes vary).
const folder = join(out, "music");
mkdirSync(folder);
for (const name of new Set([...Object.values(songs), volumeSong, ...longSongs])) {
  writeFileSync(join(folder, name), readFileSync(join(music, name)));
}

// What each song should reach the DAC as: its rate, and the sample its depth asks for (16-bit
// integers for 16 bits; 32-bit for 24, and for a lossy song, decoded at 24).
const expected = {
  [songs["16-44"]]: { rate: 44100, sample: "I16" },
  [songs["16-48"]]: { rate: 48000, sample: "I16" },
  [songs["24-96"]]: { rate: 96000, sample: "I32" },
  [songs["24-192"]]: { rate: 192000, sample: "I32" },
  [songs.mp3]: { rate: 44100, sample: "I32" },
  [songs.tagged]: { rate: 96000, sample: "I32" },
};
for (const name of longSongs) expected[name] = { rate: formats[longFormat].rate, sample: formats[longFormat].bits === 16 ? "I16" : "I32" };
// One by one: a 16-bit song after a 24-bit one must go at 16 again (Media3 kept the first's depth).
const formatsRound = [songs["16-44"], songs["24-192"], songs["16-48"], songs["24-96"]];
const each = rounds ? Array(rounds).fill(formatsRound).flat() : [songs["16-44"], songs["24-192"], songs["16-48"], songs["24-96"], songs.mp3, songs.tagged];
const queue = [songs["16-44"], songs["24-192"], songs.mp3, songs["24-96"], songs["16-48"]];

// The APK: given, or the newest phone-release's `phone-apk-flutter` on the branch (or run) named.
if (!flag("no-install")) {
  let apk = option("apk");
  if (!apk) {
    let id = option("run");
    const branch = option("branch", run("git", ["branch", "--show-current"]).trim());
    if (!id) {
      const runs = JSON.parse(
        run("gh", ["run", "list", "--workflow", "phone-release.yml", "--branch", branch, "--status", "success", "--limit", "1", "--json", "databaseId,headSha,createdAt"])
      );
      if (runs.length === 0) fail(`no successful phone-release run on ${branch}: --branch, --run or --apk`);
      id = String(runs[0].databaseId);
      say(`APK of phone-release run ${id} (${branch}, ${runs[0].headSha.slice(0, 7)}, ${runs[0].createdAt})`);
    }
    const into = resolve(".tmp/dac-check/apk", id);
    if (!existsSync(into)) run("gh", ["run", "download", id, "-n", "phone-apk-flutter", "-D", into]);
    const found = readdirSync(into, { recursive: true }).filter((name) => String(name).endsWith(".apk"));
    if (found.length === 0) fail(`no APK in run ${id}'s phone-apk-flutter`);
    apk = join(into, String(found[0]));
  }
  say(`installing ${apk}`);
  try {
    adb("install", "--user", user, "-r", apk);
  } catch (error) {
    // A build signed with a key of its own (no keystore in the secrets) does not replace another.
    if (!/INSTALL_FAILED_UPDATE_INCOMPATIBLE|signatures do not match/i.test(`${error.stderr ?? ""}${error.stdout ?? ""}${error.message}`)) throw error;
    say("signed with another key: jackbird uninstalled first (its settings go)");
    adb("uninstall", "--user", user, bundle);
    adb("install", "--user", user, apk);
  }
} else if (!adb("shell", `pm path --user ${user} ${bundle} || true`).trim()) fail(`${bundle} is not installed`);

// The service, on a home of its own, serving the songs; the phone reaches it and the receiver
// through `adb reverse`, at localhost as on this machine.
const service = resolve(process.env.JACKBIRD_SERVICE ?? "target/release/jackbird-service");
if (!existsSync(service)) {
  say("building jackbird-service (once)");
  run("cargo", ["build", "--release", "-p", "jackbird-service", "--locked"], { stdio: "inherit" });
}
const home = mkdtempSync(join(tmpdir(), "jackbird-dac-"));
const server = spawn(service, ["--port", "4646"], {
  env: { ...process.env, HOME: home, XDG_DATA_HOME: join(home, "data"), JACKBIRD_SERVICE_CONFIG: join(home, "service.json") },
  stdio: ["ignore", "ignore", "inherit"],
});
undo.push(() => server.kill());
for (let step = 0; step < 50; step += 1) {
  if (await fetch("http://127.0.0.1:4646/api/info").then((answer) => answer.ok, () => false)) break;
  await sleep(200);
}
for (const port of ["tcp:4646", "tcp:4700"]) {
  adb("reverse", port, port);
  undo.push(() => adb("reverse", "--remove", port));
}

// The phone's log, from now on.
const logPath = join(out, "phone.log");
adb("logcat", "-c");
const logger = spawn("adb", ["logcat", "-v", "time"], { stdio: ["ignore", openSync(logPath, "w"), "ignore"] });
undo.push(() => logger.kill());
const log = () => readFileSync(logPath, "utf8").split("\n");
const opened = (line) => {
  const found = /jackbird-audio: opened rate=(\d+) channels=(\d+) bits=(\d+) sample=(\w+) way=([\w-]+) device=(-?\d+) burst=(-?\d+) buffer=(-?\d+)\/(-?\d+)/.exec(line);
  return found && { rate: +found[1], channels: +found[2], bits: +found[3], sample: found[4], way: found[5], device: +found[6], burst: +found[7], buffer: `${found[8]}/${found[9]}` };
};
const lastOpened = () => {
  const lines = log();
  for (let index = lines.length - 1; index >= 0; index -= 1) {
    const found = opened(lines[index]);
    if (found) return found;
  }
  return null;
};

// Android's output threads: the USB one's type, rate and format, as `dumpsys` writes them (its words
// vary between versions: what is not found is said, not guessed).
const flinger = async (name) => {
  try {
    const { stdout } = await execFileAsync("adb", ["shell", "dumpsys", "media.audio_flinger"], { maxBuffer: 1 << 24, timeout: 20_000 });
    writeFileSync(join(out, "flinger", `${name.replace(/[^\w.-]/g, "_")}.txt`), stdout);
    const threads = stdout.split(/\n(?=Output thread )/).filter((block) => block.startsWith("Output thread") && /USB/.test(block));
    return threads.map((block) => ({
      type: /type \d+ \(([A-Z_]+)\)/.exec(block)?.[1] ?? null,
      rate: Number(/Sample rate: (\d+)/.exec(block)?.[1]) || null,
      format: /HAL format: (\S+)/.exec(block)?.[1] ?? /Format: (\S+)/.exec(block)?.[1] ?? null,
      standby: /Standby: (\w+)/.exec(block)?.[1] ?? null,
    }));
  } catch (error) {
    return [{ error: error.message }];
  }
};

// The phone's media volume: read, worked by its keys (Android 17 takes no other way from adb), and put
// back.
const mediaVolume = () => {
  const said = adb("shell", "cmd", "media_session", "volume", "--stream", "3", "--get");
  const found = /volume is (\d+) in range \[(\d+)\.\.(\d+)\]/.exec(said);
  return found ? { now: +found[1], max: +found[3] } : null;
};

// The receiver: the app's report and its moments, by phase.
const sounded = [];
const fidelities = [];
const volumeSteps = [];
const fidelityWaiters = [];
let report = null;
let heard = false;
let silentSeen = false;
let reported;
const reportedNow = new Promise((done) => (reported = done));
const waitFidelity = (wanted, ms) =>
  new Promise((done) => {
    if (fidelities.at(-1) === wanted) return done(true);
    const timer = setTimeout(() => done(false), ms);
    fidelityWaiters.push((fidelity) => {
      if (fidelity !== wanted) return false;
      clearTimeout(timer);
      done(true);
      return true;
    });
  });
const volumeTo = (wanted) => {
  for (let round = 0; round < 4; round += 1) {
    const now = mediaVolume()?.now;
    if (now === undefined || now === wanted) return;
    adb("shell", "input", "keyevent", ...Array(Math.abs(wanted - now)).fill(wanted > now ? "KEYCODE_VOLUME_UP" : "KEYCODE_VOLUME_DOWN"));
  }
};
const workVolume = async () => {
  const before = mediaVolume();
  if (!before) return volumeSteps.push({ error: "the media volume could not be read" });
  let worked = true;
  undo.push(() => worked && volumeTo(before.now));
  const step = async (what, action, wanted) => {
    action();
    const ok = await waitFidelity(wanted, 5000);
    volumeSteps.push({ what, wanted, said: fidelities.at(-1), volume: mediaVolume()?.now, ok });
  };
  await step(`top (${before.max})`, () => volumeTo(before.max), "bit-perfect");
  await step("one step down, by its key", () => adb("shell", "input", "keyevent", "KEYCODE_VOLUME_DOWN"), "volume");
  await step("one step up, by its key", () => adb("shell", "input", "keyevent", "KEYCODE_VOLUME_UP"), "bit-perfect");
  volumeTo(before.now);
  worked = false;
  say(`volume put back at ${mediaVolume()?.now} (it was ${before.now})`);
};
const receiver = createServer((request, response) => {
  let body = "";
  request.on("data", (chunk) => (body += chunk));
  request.on("end", async () => {
    response.writeHead(204).end();
    if (request.method !== "POST") return;
    const phase = new URL(request.url, "http://localhost").searchParams.get("phase") ?? "report";
    const said = JSON.parse(body || "{}");
    heard = true;
    if (phase === "step") return say(`app: ${said.step} ${said.detail === undefined ? "" : JSON.stringify(said.detail)}`);
    if (phase === "sounding") {
      // Read at once, while it sounds; the stream's opening after it, for the log comes a little late.
      const entry = { ...said, at: Date.now() };
      sounded.push(entry);
      if (said.route?.fidelity === "silent" && !silentSeen) {
        silentSeen = true;
        say(`song ${sounded.length}: the app says the DAC does not answer`);
        const { stdout } = await execFileAsync("adb", ["exec-out", "screencap", "-p"], { encoding: "buffer", maxBuffer: 64 << 20 });
        writeFileSync(join(out, "silent.png"), stdout);
      }
      entry.android = await flinger(`${sounded.length}-${said.part}-${said.name}`);
      await sleep(300);
      const stream = (entry.stream = lastOpened());
      const route = said.route ?? {};
      say(`${said.part}: ${said.name}: ${route.format} → ${route.device} · ${route.rate} · ${route.fidelity}; stream ${stream ? `${stream.rate} Hz ${stream.sample} ${stream.way}` : "not in the log"}; Android ${JSON.stringify(entry.android)}`);
      return;
    }
    if (phase === "volume") {
      fidelities.push(said.fidelity);
      say(`volume: the tone sounds (${said.fidelity}); working the volume`);
      void workVolume();
      return;
    }
    if (phase === "fidelity") {
      fidelities.push(said.fidelity);
      for (let index = fidelityWaiters.length - 1; index >= 0; index -= 1) if (fidelityWaiters[index](said.fidelity)) fidelityWaiters.splice(index, 1);
      return;
    }
    if (phase === "report") reported(said);
  });
});
// The app's connection kept between its messages: Node closes an idle one after 5 s, and a message
// sent as it does is lost.
receiver.keepAliveTimeout = 600_000;
receiver.listen(4700);

// The app, started with the check (base64 JSON in the launch intent).
const check = {
  address: "http://localhost:4646",
  folder,
  report: "http://localhost:4700/report",
  dac: rounds ? { seconds, each } : onlyLong ? { seconds, long: longSongs } : { seconds, each, volume: volumeSong, volumeSeconds, queue, crossfade: 2, long: longSongs },
};
say(rounds ? `starting the app: ${each.length} songs, each of another format` : onlyLong ? `starting the app: ${longMinutes} minutes of ${longFormat} alone` : `starting the app: ${each.length} songs one by one, the volume, a queue of ${queue.length} gapless and crossfaded, ${longMinutes} minutes of ${longFormat}`);
await unlocked();
// The key the app asks for, in the property while the app starts and no longer.
const key = randomBytes(16).toString("hex");
const forgetKey = () => adb("shell", "setprop debug.jackbird.check ''");
undo.push(forgetKey);
adb("shell", "setprop", "debug.jackbird.check", key);
adb("shell", "am", "start", "--user", user, "-S", "-n", activity, "--es", "jackbird.check", Buffer.from(JSON.stringify(check)).toString("base64"), "--es", "jackbird.check.key", key);
for (let step = 0; step < 120 && !heard; step += 1) {
  if (log().some((line) => /check: (refused|asked for, but debugging is off)/.test(line))) fail(`the app refused the check (an APK older than this script?); the log is ${logPath}`);
  await sleep(500);
}
if (!heard) fail(`the app said nothing in a minute; the log is ${logPath}`);
forgetKey();
// The stream dropped as it starts, over and over: more is not learnt by waiting for the end.
const drops = () => log().filter((line) => /jackbird-audio: (dropped as it started|the stream is gone|Disconnected)/.test(line)).length;
const looping = async () => {
  const until = Date.now() + minutes * 60_000;
  while (Date.now() < until) {
    await sleep(5000);
    if (drops() > mostDrops) return null;
  }
  return null;
};
report = await Promise.race([reportedNow, looping()]);
logger.kill();
server.kill();
if (!report) {
  writeFileSync(join(out, "report.json"), JSON.stringify({ sounded, volumeSteps }, null, 2));
  fail(`${drops() > mostDrops ? "the stream is dropped over and over" : `no report in ${minutes} minutes`} (${drops()} drops); the log is ${logPath}`);
}

// The streams the log says were opened and closed, with their underruns and gaps.
const streams = [];
for (const line of log()) {
  const open = opened(line);
  if (open) streams.push({ ...open, opened: line.slice(0, 18) });
  const closed = /jackbird-audio: closed seconds=([\d.]+) underruns=(-?\d+) gaps=(\d+) gap_frames=(\d+)/.exec(line);
  if (closed && streams.length > 0) Object.assign(streams.at(-1), { seconds: +closed[1], underruns: +closed[2], gaps: +closed[3], gapFrames: +closed[4] });
}
const warnings = log().filter((line) => /jackbird-audio: (playing|bit-perfect stream refused|the stream did not open|the stream is gone|the song failed)|bit-perfect \(own player\)/.test(line));

// The judgement.
const problems = [];
const notes = [];
if (report.error) problems.push(`the app: ${report.error}`);
if (!report.output?.usb) problems.push("no USB DAC connected (the app saw none)");
if (report.output && !report.output.bitPerfectPossible) problems.push("bit-perfect is not possible on this phone (Android 14 or later)");
const bitPerfect = (fidelity) => fidelity === "bit-perfect" || fidelity === "volume";
const judge = (part, song) => {
  const where = `${part}: ${song.name}`;
  if (song.error) return problems.push(`${where}: ${song.error}`);
  if (!(song.played > 0)) return problems.push(`${where}: not heard`);
  const seen = sounded.find((entry) => entry.part === part && entry.name === song.name && !entry.judged);
  if (!seen) return problems.push(`${where}: heard, but its route never said`);
  seen.judged = true;
  if (!bitPerfect(seen.route?.fidelity)) problems.push(`${where}: ${seen.route?.fidelity}, not bit-perfect (${seen.route?.format} → ${seen.route?.device} · ${seen.route?.rate})`);
  const want = expected[song.name];
  const stream = seen.stream;
  if (!stream) notes.push(`${where}: the stream's opening not in the log`);
  else if (want && (stream.rate !== want.rate || stream.sample !== want.sample || stream.way !== "bit-perfect")) {
    problems.push(`${where}: the stream opened ${stream.rate} Hz ${stream.sample} ${stream.way}, for ${want.rate} Hz ${want.sample} bit-perfect`);
  }
  const usb = (seen.android ?? []).filter((thread) => thread.standby === "no" || thread.standby === "false");
  if (usb.length === 0) notes.push(`${where}: Android's USB thread not found active in dumpsys (see flinger/)`);
  else if (want && !usb.some((thread) => thread.rate === want.rate)) problems.push(`${where}: Android's USB thread at ${usb.map((thread) => thread.rate).join(", ")} Hz, not ${want.rate}`);
};
for (const one of report.each ?? []) for (const song of one.songs ?? []) judge("each", song);
for (const part of ["gapless", "crossfade", "long"]) {
  const done = report[part];
  if (!done) continue;
  for (const song of done.songs ?? []) judge(part, song);
  if (done.failures?.length) problems.push(`${part}: ${done.failures.join("; ")}`);
}
if (report.output?.usb) {
  if (report.volume?.error) problems.push(`volume: ${report.volume.error}`);
  for (const step of volumeSteps) if (!step.ok) problems.push(`volume, ${step.what}: ${step.error ?? `"${step.said}", not "${step.wanted}"`}`);
  if (!onlyLong && !rounds && volumeSteps.length === 0) problems.push("volume: never worked (the app did not say the tone sounded)");
}

const summary = { report, sounded, volumeSteps, streams, warnings, problems, notes };
writeFileSync(join(out, "report.json"), JSON.stringify(summary, null, 2));
console.log("");
say(`DAC: ${report.output?.usb ?? "none"}`);
say("the streams (rate, sample, way, seconds, underruns, gaps):");
for (const stream of streams) {
  console.log(`  ${stream.opened}  ${stream.rate} Hz ${stream.channels} ch ${stream.sample} ${stream.way}, burst ${stream.burst}, buffer ${stream.buffer}: ${stream.seconds ?? "?"} s, ${stream.underruns ?? "?"} underruns, ${stream.gaps ?? "?"} gaps (${stream.gapFrames ?? "?"} frames)`);
}
for (const step of volumeSteps) say(`volume, ${step.what}: ${step.ok ? "ok" : "NO"} ("${step.said}", volume ${step.volume})`);
// How long Android took to open the DAC each time, by its own log (the Pixel's): over 1.5 s is a DAC
// that did not answer, whatever the app said of it.
const waits = { openings: 0, hung: 0, said: 0 };
let opening = null;
for (const line of readFileSync(logPath, "utf8").split("\n")) {
  const clock = /(\d\d):(\d\d):(\d\d\.\d+)/.exec(line);
  const now = clock ? Number(clock[1]) * 3600 + Number(clock[2]) * 60 + Number(clock[3]) : null;
  if (/open pcmC\d+D\d+p with/.test(line)) opening = now;
  else if (opening !== null && line.includes("USB Dev ID")) {
    waits.openings += 1;
    if (now - opening > 1.5) waits.hung += 1;
    opening = null;
  } else if (line.includes("jackbird-audio: the DAC does not answer")) waits.said += 1;
}
if (waits.openings) say(`Android opened the DAC ${waits.openings} times; it did not answer ${waits.hung}, and the app saw ${waits.said}`);
say(`streams dropped as they started, and opened again: ${drops()}`);
for (const note of notes) say(`note: ${note}`);
for (const line of warnings) say(`log: ${line}`);
say(`everything is in ${out}`);
if (problems.length > 0) {
  for (const problem of problems) console.error(`dac-check: PROBLEM: ${problem}`);
  process.exit(1);
}
say("ok: every song reached the DAC bit-perfect, at its own rate and depth");
process.exit(0);
