#!/usr/bin/env node
// The family library's unattended check (F1): starts the built service with a
// home of its own (two songs in Music, one more elsewhere to upload) and a
// local SMTP sink, sets sign-in up through the console's key (email, an
// editor and a listener, the owner's address confirmed by its code), and
// drives Chromium (Playwright) as the three would. The owner imports Music
// from the machine and shares it with everyone; the editor opens it from
// "Shared with me" and uploads a song of their own; the owner retitles one; the
// listener opens the owner's music, sees the new title, plays the song, and
// downloads it carrying the title. The files on the machine are unchanged.
// (Each person's music, shared: RECORD, 2026-11-13 03:33.)
// Exits non-zero on the first thing missing.
//
//   node scripts/library-check.cjs target/release/jackbird-service
//
// See RECORD/2026-08-11.musikmatch-rust-migration.WIP.md (F1).

const { spawn } = require("node:child_process");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const { chromium } = require("playwright");

const binary = path.resolve(process.argv[2] ?? "target/release/jackbird-service");
const { freePort } = require("./free-port.cjs");
// Free on both loopbacks (scripts/free-port.cjs), not picked at random.
const port = freePort();
const smtpPort = freePort();
const home = fs.mkdtempSync(path.join(os.tmpdir(), "jackbird-library-check-"));
const music = path.join(home, "Music");
const elsewhere = path.join(home, "Elsewhere");
fs.mkdirSync(music);
fs.mkdirSync(elsewhere);
const fixtures = path.resolve("fixtures/tags");
for (const name of ["mp3-v24-padded.mp3", "flac-full.flac"]) fs.copyFileSync(path.join(fixtures, name), path.join(music, name));
fs.copyFileSync(path.join(fixtures, "mp3-v24-ape.mp3"), path.join(elsewhere, "ape.mp3"));
const config = path.join(home, "service.json");
const mailbox = path.join(home, "mail.jsonl");
const base = `http://localhost:${port}/`;
const pages = [];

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

const start = () => spawn(binary, ["--port", String(port)], { env, stdio: ["ignore", "inherit", "inherit"] });

async function ready() {
  for (let step = 0; step < 100; step += 1) {
    try {
      if ((await fetch(`${base}api/info`)).ok) return;
    } catch {}
    await wait(100);
  }
  fail("the service did not start");
}

/** The emails sent so far: the whole lines of the mailbox (the SMTP sink may be writing one). */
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

/** The service, as an owner, through the console's key. */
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

async function person(browser, email) {
  const context = await browser.newContext({ viewport: { width: 1440, height: 900 } });
  const page = await context.newPage();
  pages.push(page);
  page.on("pageerror", (error) => console.log("pageerror:", error.message));
  await page.goto(base);
  const sent = mails().length;
  await page.locator("#signin-email").fill(email);
  await page.getByRole("button", { name: "Send me a code" }).click();
  // The code's six cells send it once full (theme/default/components/code-input.html): no key to press.
  await page.locator("#signin-code").fill(await codeFor(email, sent));
  await page.getByRole("dialog", { name: "Sign in" }).waitFor({ state: "hidden", timeout: 15000 });
  return page;
}

async function addMusic(page) {
  await page.getByRole("button", { name: "Add music" }).first().click();
  await page.getByRole("dialog", { name: "Add music" }).waitFor();
}

/** Opens the owner's music, shared with one, from "Shared with me". */
async function openShared(page) {
  await page.getByRole("button", { name: "Open", exact: true }).first().click();
  await page.getByRole("button", { name: "Owner's music", exact: true }).click();
  await page.getByRole("button", { name: "Close Owner's music" }).waitFor({ timeout: 15000 });
  // Its songs in Details: Files (Albums by artist, its first view, shows all its artists as a grid
  // since 2026-12-17).
  await page.getByRole("button", { name: "Files", exact: true }).first().click();
}

async function retitle(page, from, to) {
  // Its songs in Details (Albums by artist, the first view, shows all its artists as a grid).
  await page.getByRole("button", { name: "Files", exact: true }).first().click();
  await page.getByRole("button", { name: `More for ${from}` }).first().click();
  await page.getByRole("menuitem", { name: "Edit tags…" }).first().click();
  await page.getByLabel("Title", { exact: true }).fill(to);
  await page.getByRole("button", { name: "Save changes" }).click();
}

async function report(page) {
  const shown = page.getByText(/\d+ added, \d+ already there/);
  await shown.waitFor({ timeout: 60000 });
  return shown.innerText();
}

(async () => {
  const sink = spawn(process.execPath, [path.resolve("scripts/smtp-sink.mjs"), String(smtpPort), mailbox], { stdio: "inherit" });
  let service = start();
  const browser = await chromium.launch({ args: ["--autoplay-policy=no-user-gesture-required"] });
  try {
    await ready();
    // ── Sign-in, set up from the console.
    await console_("POST", "smtp", { host: "127.0.0.1", port: smtpPort, security: "none", from: "jackbird@example.com" });
    await console_("POST", "people", { name: "Luis", email: "editor@example.com", role: "editor" });
    await console_("POST", "people", { name: "Kids", email: "kids@example.com", role: "listener" });
    const owners = (await console_("GET", "people")).filter((one) => one.role === "owner");
    const sent = mails().length;
    const attempt = await console_("POST", "setup/email", { email: "owner@example.com", person: owners[0].id });
    await console_("POST", "setup/code", { attempt: attempt.attempt, code: await codeFor("owner@example.com", sent) });
    console.log("sign-in on, an editor and a listener invited");

    // ── The owner imports Music from the machine.
    const owner = await person(browser, "owner@example.com");
    await addMusic(owner);
    await owner.getByRole("button", { name: "Import a folder of the server…" }).click();
    await owner.getByRole("button", { name: /^Music/ }).click();
    await owner.getByRole("button", { name: "Open this folder" }).click();
    const imported = await report(owner);
    console.log("owner imported Music:", imported);
    if (!/^2 added/.test(imported)) fail(`the import said ${imported}`);
    await owner.getByRole("dialog", { name: "Add music" }).getByRole("button", { name: "Close" }).click();

    // ── The owner shares their music with everyone.
    await owner.getByRole("button", { name: "Open preferences" }).first().click();
    await owner.getByRole("tab", { name: "Sharing", exact: true }).click();
    await owner.getByRole("radio", { name: /^With everyone/ }).click();
    for (let step = 0; step < 50; step += 1) {
      if (await owner.evaluate(async () => (await (await fetch("/api/library/shares")).json()).everyone)) break;
      await wait(100);
    }
    await owner.keyboard.press("Escape");
    console.log("owner shared their music with everyone");

    // ── The editor opens it, shared with them, and uploads a song of their own.
    const editor = await person(browser, "editor@example.com");
    await openShared(editor);
    await editor.getByText("Before").first().waitFor({ timeout: 30000 });
    // Uploads go to one's own music, so the key is not offered over someone else's: the editor
    // goes to a tab of their own (or, with none, leaves the owner's music a moment) to upload.
    if ((await editor.getByRole("button", { name: "Add music" }).count()) > 0) fail("uploading is offered over the owner's music");
    const ownTab = editor.locator("header").getByRole("tab").filter({ hasNotText: "Owner's music" });
    const leftShared = (await ownTab.count()) === 0;
    if (leftShared) await editor.getByRole("button", { name: "Close Owner's music" }).click();
    else await ownTab.first().click();
    await addMusic(editor);
    await editor.locator('input[type="file"][multiple]').setInputFiles(path.join(elsewhere, "ape.mp3"));
    const uploaded = await report(editor);
    console.log("editor uploaded a song:", uploaded, "(upload not offered over the owner's music)");
    if (!/^1 added/.test(uploaded)) fail(`the upload said ${uploaded}`);
    await editor.getByRole("dialog", { name: "Add music" }).getByRole("button", { name: "Close" }).click();
    if (leftShared) await openShared(editor);
    else await editor.locator("header").getByRole("tab", { name: /Owner's music/ }).first().click();
    await editor.getByText("Before").first().waitFor({ timeout: 30000 });

    // ── "Add to my collection" (2026-12-17) in place of "Add to playlist…" there: the song joins
    // the editor's own music (the same stored file), and a word says so.
    // The first click can land while the upload's word is going (it takes it away): again if so.
    const more = editor.locator('button[aria-label="More for Before"]:visible').first();
    for (let tries = 0; tries < 3 && (await editor.getByRole("menuitem").count()) === 0; tries += 1) {
      await more.click();
      await wait(800);
    }
    await editor.screenshot({ path: path.join(home, "adopt-menu.png") });
    if ((await editor.getByRole("menuitem", { name: "Add to playlist…" }).count()) > 0) fail("a list is offered over the owner's music");
    await editor.getByRole("menuitem", { name: "Add to my collection" }).click();
    await editor.getByText("Added to your collection").first().waitFor({ timeout: 15000 });
    const mine = await editor.evaluate(async () => (await (await fetch("/api/library/walk")).json()).map((entry) => entry.path));
    // Their upload, and now the owner's song.
    if (mine.filter((one) => /\.(mp3|flac)$/.test(one)).length < 2) fail(`not in the editor's own music: ${mine}`);
    console.log("editor added a song of the owner's music to their own collection");

    // ── Its owner retitles a song, for everyone.
    await retitle(owner, "Before", "Retitled by the owner");
    await owner.screenshot({ path: path.join(home, "edit.png") });
    await owner.getByText("Retitled by the owner").first().waitFor({ timeout: 15000 });
    console.log("owner retitled a song");

    // ── The listener opens the owner's music, sees it, plays it, and downloads it with the title.
    const listener = await person(browser, "kids@example.com");
    await openShared(listener);
    await listener.getByText("Retitled by the owner").first().waitFor({ timeout: 30000 });
    const listenerMore = listener.locator('button[aria-label="More for Retitled by the owner"]:visible').first();
    for (let tries = 0; tries < 3 && (await listener.getByRole("menuitem").count()) === 0; tries += 1) {
      await listenerMore.click();
      await wait(800);
    }
    await listener.getByRole("menuitem", { name: "Info…" }).first().waitFor();
    if ((await listener.getByRole("menuitem", { name: /Add to (playlist|my collection)/ }).count()) > 0) fail("a listener is offered adding");
    await listener.keyboard.press("Escape");
    const served = [];
    listener.on("response", (response) => {
      if (response.url().includes("/api/library/media?")) served.push(response.status());
    });
    await listener.getByText("Retitled by the owner", { exact: true }).first().click();
    await wait(1500);
    if (!served.some((status) => status === 200 || status === 206)) fail(`the song was not served: ${served}`);
    // The tab says what plays: "Title - Artist" (the owner, 2026-12-17).
    const tab = await listener.title();
    if (!/^.+ - .+$/.test(tab) || tab === "jackbird") fail(`the tab's title is ${tab}`);
    console.log("the tab's title:", tab);
    await listener.getByRole("button", { name: "More for Retitled by the owner" }).first().click();
    await listener.getByRole("menuitem", { name: "Info…" }).first().click();
    const link = listener.getByRole("link", { name: "Download" });
    await link.waitFor({ timeout: 15000 });
    const carried = await listener.evaluate(async (href) => {
      const bytes = new Uint8Array(await (await fetch(href)).arrayBuffer());
      const text = new TextDecoder("latin1").decode(bytes.slice(0, 65536));
      return [bytes.length, text.includes("Retitled by the owner") || new TextDecoder("utf-16le").decode(bytes.slice(0, 65536)).includes("Retitled by the owner")];
    }, await link.getAttribute("href"));
    console.log("listener played it (", served.join(" "), ") and downloaded", carried[0], "bytes carrying the title:", carried[1]);
    if (!carried[1]) fail("the download does not carry the family's title");

    // ── F3: the listener's own title; the editor still sees the family's.
    await listener.keyboard.press("Escape");
    await listener.getByRole("button", { name: "More for Retitled by the owner" }).first().click();
    await listener.getByRole("menuitem", { name: "Edit tags…" }).first().click();
    await listener.getByText("Saved for you only").waitFor();
    await listener.getByLabel("Title", { exact: true }).fill("The kids' title");
    await listener.screenshot({ path: path.join(home, "edit-own.png") });
    await listener.getByRole("button", { name: "Save changes" }).click();
    await listener.getByText("The kids' title").first().waitFor({ timeout: 15000 });
    await editor.reload();
    await editor.getByText("Retitled by the owner").first().waitFor({ timeout: 30000 });
    if ((await editor.getByText("The kids' title").count()) > 0) fail("the editor sees the listener's own title");
    console.log("listener titled the song for themselves; the editor still sees the family's");

    // Their favourite and their play, in their own playlists.
    await listener.getByRole("button", { name: "More for The kids' title" }).first().click();
    await listener.getByRole("menuitem", { name: "Add to favourites" }).click();
    await listener.getByText("The kids' title", { exact: true }).first().click();
    await wait(2500);
    // In the owner's music, as each looks at it: what they did there.
    const shelf = await listener.evaluate(async () => (await (await fetch("/api/library/shelves")).json())[0].shelf);
    const own = await listener.evaluate(async (shelf) => {
      const read = async (path) => (await fetch(`/api/library/read?path=${encodeURIComponent(path)}&shelf=${shelf}`)).text();
      return [await read("My playlists/Favourites.m3u"), await read("My playlists/Recently played.m3u")];
    }, shelf);
    console.log("listener's favourites and plays:", JSON.stringify(own));
    if (!/\.(flac|mp3)\n/.test(own[0])) fail("no favourite");
    if (own[1].trim() === "#EXTM3U") fail("no play counted");
    const theirs = await editor.evaluate(async (shelf) => (await fetch(`/api/library/read?path=My%20playlists%2FFavourites.m3u&shelf=${shelf}`)).text(), shelf);
    if (theirs.trim() !== "#EXTM3U") fail("the editor sees the listener's favourites");

    // The family's version: its card.
    await listener.getByRole("button", { name: "Open preferences" }).first().click();
    await listener.getByRole("tab", { name: "Sharing", exact: true }).click();
    await Promise.all([listener.waitForEvent("load"), listener.getByRole("radio", { name: /^Family.s/ }).click()]);
    await listener.getByText("Retitled by the owner").first().waitFor({ timeout: 30000 });
    console.log("listener switched to the family's version");

    // ── The files on the machine were never written.
    for (const name of ["mp3-v24-padded.mp3", "flac-full.flac"]) {
      if (!fs.readFileSync(path.join(music, name)).equals(fs.readFileSync(path.join(fixtures, name)))) fail(`${name} was written`);
    }
    console.log("the files on the machine are as they were");

    // ── F4: an edit on an old version is refused and shown (the owner, in two windows).
    await owner.reload();
    await owner.getByText("Retitled by the owner").first().waitFor({ timeout: 30000 });
    const elsewhereWindow = await owner.context().newPage();
    pages.push(elsewhereWindow);
    await elsewhereWindow.goto(base);
    await elsewhereWindow.getByText("Retitled by the owner").first().waitFor({ timeout: 30000 });
    await retitle(elsewhereWindow, "Retitled by the owner", "Second edit by the owner");
    await elsewhereWindow.getByText("Second edit by the owner").first().waitFor({ timeout: 15000 });
    await owner.getByRole("button", { name: "More for Retitled by the owner" }).first().click();
    await owner.getByRole("menuitem", { name: "Edit tags…" }).first().click();
    await owner.getByLabel("Title", { exact: true }).fill("The owner's, on an old version");
    await owner.getByRole("button", { name: "Save changes" }).click();
    await owner.getByText(/changed since you opened it/).first().waitFor({ timeout: 15000 });
    const shown = await owner.getByLabel("Title", { exact: true }).inputValue();
    console.log("owner's save on an old version refused; the form shows:", shown);
    if (shown !== "Second edit by the owner") fail(`the form shows ${shown}`);
    await owner.getByRole("button", { name: "Cancel" }).first().click();

    // ── F4: deleted into the trash, restored by the owner.
    const deleted = await editor.evaluate(async () => (await fetch("/api/library/delete?path=ape.mp3", { method: "POST" })).status);
    if (deleted !== 204) fail(`the delete answered ${deleted}`);
    await owner.getByRole("button", { name: "Open preferences" }).first().click();
    await owner.getByRole("tab", { name: "Server", exact: true }).click();
    // The trash and the backups: keys of the server's head, each over the details (2026-11-25).
    await owner.getByRole("button", { name: "Trash", exact: true }).click();
    // The server's trash shows the catalogue's place, by the convention (2026-12-17).
    await owner.getByText(/03 - Before\.mp3$/).first().waitFor({ timeout: 15000 });
    await owner.getByRole("button", { name: "Restore" }).first().click();
    await owner.getByText("The trash is empty.").first().waitFor({ timeout: 15000 });
    // Back in the editor's own music, where it was.
    const back = await editor.evaluate(async () => (await (await fetch("/api/library/walk")).json()).some((entry) => entry.path === "ape.mp3"));
    if (!back) fail("the song did not come back from the trash");
    console.log("a song deleted into the trash and restored");
    await owner.keyboard.press("Escape");
    await owner.getByRole("button", { name: "Backups", exact: true }).click();
    await owner.getByRole("button", { name: "Take one now" }).click();
    await owner.getByText("Snapshot taken.").waitFor({ timeout: 15000 });
    await owner.keyboard.press("Escape");
    await owner.keyboard.press("Escape");

    // ── F4: away from home with restic (where it is installed): backed up, wiped, restored.
    const restic = require("node:child_process").spawnSync("restic", ["version"], { encoding: "utf8" });
    if (restic.status === 0) {
      const libraryFolder = path.join(env.XDG_DATA_HOME, "jackbird", "library");
      const repository = path.join(home, "restic");
      const run = (...args) => {
        const done = require("node:child_process").spawnSync("restic", ["-r", repository, ...args], {
          encoding: "utf8",
          env: { ...process.env, RESTIC_PASSWORD: "check" }
        });
        if (done.status !== 0) fail(`restic ${args[0]}: ${done.stderr}`);
        return done.stdout;
      };
      run("init");
      service.kill();
      await new Promise((resolve) => service.on("exit", resolve));
      run("backup", "--quiet", libraryFolder);
      fs.rmSync(libraryFolder, { recursive: true, force: true });
      run("restore", "latest", "--target", "/");
      service = start();
      await ready();
      await listener.reload();
      await listener.getByText("Second edit by the owner").first().waitFor({ timeout: 30000 });
      console.log("the library backed up with restic, wiped, restored and seen again");
    } else {
      console.log("restic is not installed here: its part is skipped");
    }

    // ── Each one's names (2026-12-17): the listener renames a song of the owner's music, for
    // themselves alone; the owner still finds it where it was.
    // The owner's names before: the listener sees the owner's music by the convention instead.
    const before = await owner.evaluate(async () => (await (await fetch("/api/library/walk")).json()).map((entry) => entry.path));
    await listener.reload();
    await listener.getByText("Second edit by the owner").first().waitFor({ timeout: 30000 });
    const renameKey = listener.locator('button[aria-label="More for Second edit by the owner"]:visible').first();
    for (let tries = 0; tries < 3 && (await listener.getByRole("menuitem").count()) === 0; tries += 1) {
      await renameKey.click();
      await wait(800);
    }
    await listener.getByRole("menuitem", { name: "Rename…" }).first().click();
    await listener.locator("#rename-pattern").fill("Kids/%title%");
    await listener.getByRole("button", { name: "Rename 1 file" }).click();
    await listener.getByText("1 file renamed.").first().waitFor({ timeout: 15000 });
    const after = await listener.evaluate(async (shelf) => (await (await fetch(`/api/library/walk?shelf=${shelf}`)).json()).map((entry) => entry.path), shelf);
    const ownerNames = await owner.evaluate(async () => (await (await fetch("/api/library/walk")).json()).map((entry) => entry.path));
    // The pattern names the song's last folders: "Kids/" in place of the album's.
    if (!after.some((one) => /(^|\/)Kids\/Second edit by the owner\.(flac|mp3)$/.test(one))) fail(`the listener's name is not theirs: ${after}`);
    if (ownerNames.some((one) => one.includes("Kids/"))) fail("the owner sees the listener's name");
    if (!before.every((one) => ownerNames.includes(one) || one.startsWith("My playlists"))) fail(`the owner's names changed: ${ownerNames}`);
    console.log("the listener renamed a song for themselves; the owner's names are as they were");

    // ── A restart: the library is as it was.
    service.kill();
    await new Promise((resolve) => service.on("exit", resolve));
    service = start();
    await ready();
    await listener.reload();
    await listener.getByText("Second edit by the owner").first().waitFor({ timeout: 30000 });
    await listener.screenshot({ path: path.join(home, "library.png") });
    console.log("library-check: ok", path.join(home, "library.png"));
  } catch (error) {
    for (const [at, open] of pages.entries()) {
      const shown = await open.locator(".failure").allInnerTexts().catch(() => []);
      if (shown.length > 0) console.error(`library-check: page ${at} says:`, shown.join(" | "));
      await open.screenshot({ path: path.join(home, `failed-${at}.png`) }).catch(() => undefined);
    }
    console.error("library-check: screenshots in", home);
    throw error;
  } finally {
    await browser.close();
    service.kill();
    sink.kill();
  }
})().catch((error) => {
  console.error("library-check:", error.message);
  process.exit(1);
});
