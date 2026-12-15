#!/usr/bin/env node
// Songs dropped with the drop's dialog open, checked unattended (RECORD/2026-11-03.deck-design-system.WIP.md,
// 2026-12-15 15:00 UTC): starts the built service (sign-in on, its owner signed in), imports a small Music,
// and drives Chromium (Playwright), dropping files made here (a DataTransfer of Files, the events the
// browser sends): on the panes, the dialog lists them; on the open dialog, the placeholder goes over it
// and the new songs join its list, a tag typed kept; on its report, a drop begins anew; a disk found
// full is said once, the songs after not tried. Exits non-zero if any check fails.
//
//   node scripts/drop-on-dialog-check.cjs target/release/jackbird-service
//
// Needs the release service built with the page (`npm run build`, then `cargo build --release -p
// jackbird-service`) and Playwright with its Chromium (`npm i --no-save playwright`, `npx playwright
// install chromium`). A real drag from the desktop is the hand check.
//
// Its home (the service's data and the songs) goes once done; KEEP=1 keeps it, SHOTS=<folder> keeps the
// screenshots elsewhere.

const { spawn } = require("node:child_process");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const { chromium } = require("playwright");

const repo = path.resolve(__dirname, "..");
const binary = path.resolve(process.argv[2] ?? "target/release/jackbird-service");
const { freePort } = require(path.join(repo, "scripts/free-port.cjs"));
const port = freePort();
const smtpPort = freePort();
const home = fs.mkdtempSync(path.join(os.tmpdir(), "jackbird-drop-on-dialog-"));
const music = path.join(home, "Music");
fs.mkdirSync(music);
const ARTISTS = 2;
const ALBUMS = Number(process.env.ALBUMS ?? 2);
const SONGS = Number(process.env.SONGS ?? 1);
const VARIED = (process.env.VARIED ?? "on") !== "";
// The fixture's MPEG frames without its own tag, under a tag of ours: each song its artist, album, title.
const raw = fs.readFileSync(path.join(repo, "fixtures/tags/mp3-v24-padded.mp3"));
const tagSize = (b) => (b.toString("latin1", 0, 3) === "ID3" ? 10 + ((b[6] << 21) | (b[7] << 14) | (b[8] << 7) | b[9]) + (b[5] & 0x10 ? 10 : 0) : 0);
const audio = raw.subarray(tagSize(raw));
const frame = (id, text) => {
  const data = Buffer.concat([Buffer.from([0]), Buffer.from(text, "latin1")]);
  const header = Buffer.alloc(10);
  header.write(id, 0, "latin1");
  header.writeUInt32BE(data.length, 4);
  return Buffer.concat([header, data]);
};
const tagged = (tags) => {
  const frames = Buffer.concat(Object.entries(tags).map(([id, text]) => frame(id, text)));
  const size = frames.length;
  const header = Buffer.from([0x49, 0x44, 0x33, 3, 0, 0, (size >> 21) & 0x7f, (size >> 14) & 0x7f, (size >> 7) & 0x7f, size & 0x7f]);
  // Each its own audio (the library keeps one of the same sound under other tags): a different tail.
  return Buffer.concat([header, frames, audio, Buffer.from(JSON.stringify(tags).repeat(64))]);
};
let total = 0;
for (let a = 0; a < ARTISTS; a += 1) {
  const artist = `Artist ${String(a).padStart(4, "0")}`;
  for (let b = 0; b < ALBUMS; b += 1) {
    const album = `Album ${b} of ${artist}`;
    const at = path.join(music, artist, album);
    fs.mkdirSync(at, { recursive: true });
    const songs = VARIED ? 1 + ((a * 7 + b * 3) % 12) : SONGS;
    for (let s = 0; s < songs; s += 1) {
      const disc = VARIED && a % 10 === 0 ? (s % 2) + 1 : 1;
      const title = VARIED && a % 13 === 0 ? `A much longer album title that wraps over two lines or three, ${b}` : album;
      fs.writeFileSync(path.join(at, `${String(s + 1).padStart(2, "0")} Song.mp3`), tagged({ TPE1: artist, TALB: title, TIT2: `Song ${s + 1}`, TRCK: String(s + 1), TPOS: String(disc), TYER: String(1990 + b) }));
      total += 1;
    }
  }
}
const config = path.join(home, "service.json");
const mailbox = path.join(home, "mail.jsonl");
const base = `http://localhost:${port}/`;

const fail = (why) => {
  throw new Error(why);
};
const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const env = {
  ...process.env,
  HOME: home,
  USERPROFILE: home,
  XDG_DATA_HOME: path.join(home, "data"),
  LOCALAPPDATA: path.join(home, "data"),
  JACKBIRD_SERVICE_CONFIG: config
};

async function ready() {
  for (let step = 0; step < 100; step += 1) {
    try {
      if ((await fetch(`${base}api/info`)).ok) return;
    } catch {}
    await wait(100);
  }
  fail("the service did not start");
}
const mails = () => {
  const text = fs.existsSync(mailbox) ? fs.readFileSync(mailbox, "utf8") : "";
  return text.slice(0, text.lastIndexOf("\n") + 1).split("\n").filter(Boolean).map((line) => JSON.parse(line));
};
async function codeFor(to, after) {
  for (let step = 0; step < 300; step += 1) {
    const found = mails().slice(after).reverse().find((mail) => mail.to.includes(to) && /^\d{6} /.test(mail.subject));
    if (found) return found.subject.slice(0, 6);
    await wait(100);
  }
  fail(`no code reached ${to}`);
}
async function console_(method, route, body) {
  const key = fs.readFileSync(path.join(home, "service.key"), "utf8");
  const response = await fetch(`${base}api/${route}`, {
    method,
    headers: { authorization: `Console ${key}`, "content-type": "application/json" },
    body: body === undefined ? undefined : JSON.stringify(body)
  });
  const answer = await response.json().catch(() => null);
  if (!response.ok) fail(`${route}: ${JSON.stringify(answer)}`);
  return answer;
}


(async () => {
  const sink = spawn(process.execPath, [path.join(repo, "scripts/smtp-sink.mjs"), String(smtpPort), mailbox], { stdio: "ignore" });
  const service = spawn(binary, ["--port", String(port)], { env, stdio: ["ignore", "ignore", "inherit"] });
  const browser = await chromium.launch();
  const shots = process.env.SHOTS ?? home;
  const checks = [];
  const check = (what, ok, detail = "") => {
    checks.push(ok);
    console.log(`${ok ? "ok  " : "FAIL"} ${what}${detail ? ` (${detail})` : ""}`);
  };
  try {
    await ready();
    await console_("POST", "smtp", { host: "127.0.0.1", port: smtpPort, security: "none", from: "jackbird@example.com" });
    const owners = (await console_("GET", "people")).filter((one) => one.role === "owner");
    let sent = mails().length;
    const attempt = await console_("POST", "setup/email", { email: "owner@example.com", person: owners[0].id });
    await console_("POST", "setup/code", { attempt: attempt.attempt, code: await codeFor("owner@example.com", sent) });

    const context = await browser.newContext({ viewport: { width: 1440, height: 900 } });
    const page = await context.newPage();
    page.on("pageerror", (error) => console.log("pageerror:", error.message));
    await page.goto(base);
    sent = mails().length;
    await page.locator("#signin-email").fill("owner@example.com");
    await page.getByRole("button", { name: "Send me a code" }).click();
    await page.locator("#signin-code").fill(await codeFor("owner@example.com", sent));
    await page.getByRole("dialog", { name: "Sign in" }).waitFor({ state: "hidden", timeout: 15000 });
    await page.getByRole("button", { name: "Add music" }).first().click();
    await page.getByRole("dialog", { name: "Add music" }).waitFor();
    await page.getByRole("button", { name: "Import a folder of the server…" }).click();
    await page.getByRole("button", { name: /^Music/ }).click();
    await page.getByRole("button", { name: "Open this folder" }).click();
    await page.getByText(/\d+ added, \d+ already there/).waitFor({ timeout: 600000 });
    console.log("import:", await page.getByText(/\d+ added, \d+ already there/).textContent());
    await page.getByRole("dialog", { name: "Add music" }).getByRole("button", { name: "Close" }).click();
    for (let step = 0; ; step += 1) {
      const foot = (await page.locator(".server-foot").textContent().catch(() => "")) ?? "";
      if (step % 10 === 0) console.log("foot:", foot.replace(/\s+/g, " ").trim());
      if (foot.replace(/[,.\s]/g, "").includes(`${total}tracks`) || foot.replace(/[,.\s]/g, "").includes(`${total}songs`)) break;
      if (step > 300) fail("not all read");
      await wait(2000);
    }

    const results = [];
    page.on("pageerror", (error) => check(`no page error: ${error.message}`, false));
    const check = (what, ok, detail = "") => {
      results.push(ok);
      console.log(`${ok ? "ok  " : "FAIL"} ${what}${detail ? ` (${detail})` : ""}`);
    };
    // Songs to drop, made here: each its own sound and tags; one without an album.
    const song = (tags) => tagged(tags).toString("base64");
    const files = {
      first: [
        { name: "Drop One.mp3", bytes: song({ TPE1: "Dropper", TALB: "Dropped", TIT2: "One", TRCK: "1", TYER: "2020" }) },
        { name: "No Album.mp3", bytes: song({ TPE1: "Dropper", TIT2: "Lacking", TRCK: "2", TYER: "2020" }) }
      ],
      more: [{ name: "Drop Two.mp3", bytes: song({ TPE1: "Dropper", TALB: "Dropped", TIT2: "Two", TRCK: "3", TYER: "2020" }) }],
      anew: [{ name: "Drop Three.mp3", bytes: song({ TPE1: "Dropper", TALB: "Again", TIT2: "Three", TRCK: "1", TYER: "2021" }) }]
    };
    // A drag of files onto what `selector` names, as the browser sends it: enter, over, drop.
    const dropOn = (selector, list, { drop = true } = {}) =>
      page.evaluate(
        async ({ selector, list, drop }) => {
          const target = document.querySelector(selector);
          const transfer = new DataTransfer();
          for (const one of list) {
            const bytes = Uint8Array.from(atob(one.bytes), (c) => c.charCodeAt(0));
            transfer.items.add(new File([bytes], one.name, { type: "audio/mpeg" }));
          }
          const send = (type) => target.dispatchEvent(new DragEvent(type, { bubbles: true, cancelable: true, composed: true, dataTransfer: transfer }));
          send("dragenter");
          send("dragover");
          await new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)));
          const zone = document.querySelector(".drop-zone");
          const seen = { zone: !!zone, lifted: !!zone?.matches(".lifted:popover-open"), effect: transfer.dropEffect };
          if (drop) send("drop");
          else send("dragleave");
          return seen;
        },
        { selector, list, drop }
      );
    const dialog = page.locator("dialog.modal[open]").filter({ hasText: /Add to/ });
    const listed = () => dialog.locator(".from").allTextContents();
    const waitFor = async (what, test) => {
      for (let step = 0; step < 100; step += 1) {
        if (await test()) return true;
        await wait(100);
      }
      console.log(`  (waited in vain for ${what})`);
      return false;
    };

    // Dropped on the panes: the dialog lists them.
    let seen = await dropOn(".panes", files.first);
    check("on the panes, the placeholder shows in place", seen.zone && !seen.lifted, JSON.stringify(seen));
    await waitFor("the first list", async () => (await dialog.getByText("2 songs dropped").count()) > 0);
    check("the dialog lists the two", (await dialog.getByText("2 songs dropped").count()) === 1, JSON.stringify(await listed()));
    // The album the second lacks, typed.
    const input = dialog.locator("label.tag", { hasText: "Album" }).locator("input");
    await input.fill("Typed Album");
    await input.dispatchEvent("change");
    await waitFor("the typed album", async () => (await dialog.locator(".to", { hasText: "Typed Album" }).count()) > 0);
    check("a tag typed moves its song", (await dialog.locator(".to", { hasText: "Typed Album" }).count()) === 1);

    // A drag that leaves: the placeholder over the dialog, then gone; the list as it was.
    seen = await dropOn("dialog.modal[open]", files.more, { drop: false });
    await page.screenshot({ path: path.join(shots, "over-dialog.png") });
    check("over the open dialog, the placeholder goes over it", seen.zone && seen.lifted, JSON.stringify(seen));
    await wait(300);
    check("left without a drop: gone", (await page.locator(".drop-zone").count()) === 0);

    // Dropped on the dialog's list: they join it, the tag typed kept.
    await dropOn("dialog.modal[open]", [...files.more, ...files.first.slice(0, 1)]);
    await waitFor("three listed", async () => (await dialog.getByText("3 songs dropped").count()) > 0);
    check("dropped on its list, the new one joins it", (await dialog.getByText("3 songs dropped").count()) === 1, JSON.stringify(await listed()));
    check("a file dropped again is listed once", (await dialog.locator(".from", { hasText: "Drop One.mp3" }).count()) === 1);
    check("the tag typed is kept", (await dialog.locator(".to", { hasText: "Typed Album" }).count()) === 1);

    // Added: the report; dropped on it, a drop anew.
    await dialog.getByRole("button", { name: "Add 3 songs" }).click();
    await waitFor("the report", async () => (await dialog.getByText("3 songs added.").count()) > 0);
    check("the three added", (await dialog.getByText("3 songs added.").count()) === 1);
    seen = await dropOn("dialog.modal[open]", files.anew);
    check("over the report, the placeholder goes over it", seen.lifted, JSON.stringify(seen));
    await waitFor("the new list", async () => (await dialog.getByText("1 song dropped").count()) > 0);
    check("dropped on the report, a drop anew", (await dialog.getByText("1 song dropped").count()) === 1 && JSON.stringify(await listed()).includes("Drop Three"), JSON.stringify(await listed()));
    // A disk with no room left: said once, which disk, the songs under it; the songs after the first
    // not tried. The server's answer to each upload made a full disk's (the route, not a disk filled).
    await dropOn("dialog.modal[open]", files.more.concat(files.first.slice(0, 1)));
    await waitFor("three listed", async () => (await dialog.getByText("3 songs dropped").count()) > 0);
    let uploads = 0;
    await page.route("**/api/library/upload**", (route) => {
      uploads += 1;
      return route.fulfill({ status: 500, contentType: "application/json", body: JSON.stringify({ code: "io", message: "Dropper/2021 - Again/01 Three.mp3: No space left on device (os error 28)" }) });
    });
    await dialog.getByRole("button", { name: "Add 3 songs" }).click();
    await waitFor("the report", async () => (await dialog.locator(".failure .why").count()) > 0);
    const report = await dialog.locator(".failure").evaluate((box) => ({ whys: [...box.querySelectorAll(".why")].map((one) => one.textContent.trim()), songs: [...box.querySelectorAll("li")].map((one) => one.textContent.trim()) }));
    await page.screenshot({ path: path.join(shots, "no-space.png") });
    check("a full disk: its reason once, the songs under it", report.whys.length === 1 && /No room left on the disk/.test(report.whys[0]) && report.songs.length === 3 && !report.songs.some((one) => one.includes("os error")), JSON.stringify(report));
    check("the songs after the first not tried", uploads === 1, `uploads ${uploads}`);
    await page.unroute("**/api/library/upload**");
    if (!results.every(Boolean)) process.exitCode = 1;
    console.log(results.every(Boolean) ? "ALL OK" : `${results.filter((ok) => !ok).length} FAILED`);
  } finally {
    await browser.close();
    const gone = new Promise((resolve) => (service.exitCode !== null ? resolve() : service.once("exit", resolve)));
    service.kill();
    sink.kill();
    await Promise.race([gone, wait(5000)]);
    // Its home goes (a library of songs, some 100 MB), unless kept to look into (KEEP).
    if (process.env.KEEP) console.log(`kept: ${home}`);
    else fs.rmSync(home, { recursive: true, force: true });
  }
})().catch((error) => {
  console.error(error);
  process.exit(1);
});
