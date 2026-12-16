#!/usr/bin/env node
// Colibrí's phone, its panes checked unattended (RECORD/2026-12-15.colibri-theme.WIP.md, 2026-12-17): the
// same service and Music as phone-panels-check.cjs (40 folders, each with two of two folders of songs),
// signed in and imported in Colibrí's look, then at a phone's size. My music shows the catalogues as
// cards; one opens the library's panes at the catalogue's list, with no screen header: the list's own top
// (the logo, the catalogue picker, Preferences; My music's tab again goes back to the cards); a row of
// the list turns the panes to the sheet, the top going with the list (the sheet's trail says where one
// is); folders are entered in the sheet (the trail and an "up" row), not as pages; the trail's ‹ and a
// swipe go back to the list; a reload keeps the sheet and its folder. The list's levels are pages, as
// Deck's: a group entered adds one (its levels stacked over it, each with its ‹), a ‹ or a swipe goes
// back, a swipe forward enters again, a level's row opens it in the sheet.
// Exits non-zero if any check fails.
//
//   node scripts/colibri-phone-check.cjs target/release/jackbird-service
//
// Needs what phone-panels-check.cjs needs (the release service built with the page, Playwright's
// Chromium). The swipe is the row scrolled by script, not a finger. KEEP=1 keeps its home, SHOTS=<folder>
// the screenshots elsewhere.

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
const home = fs.mkdtempSync(path.join(os.tmpdir(), "jackbird-colibri-phone-"));
const music = path.join(home, "Music");
fs.mkdirSync(music);
const fixtures = path.join(repo, "fixtures/tags");
const songs = ["mp3-v24-padded.mp3", "flac-full.flac"];
for (let folder = 0; folder < 40; folder += 1) {
  for (const sub of ["A/X", "A/Y", "B/X", "B/Y"]) {
    const at = path.join(music, `F${String(folder).padStart(2, "0")}`, sub);
    fs.mkdirSync(at, { recursive: true });
    for (const name of songs) {
      // Each copy its own bytes (the library keeps one of the same song): a different tail.
      const bytes = fs.readFileSync(path.join(fixtures, "mp3-v24-padded.mp3"));
      fs.writeFileSync(path.join(at, name.replace(/\.flac$/, ".mp3")), Buffer.concat([bytes, Buffer.from(`${folder}-${sub}-${name}`.repeat(64))]));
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
    // Colibrí's look from the first page (as details-window-check.cjs with LOOK=colibri).
    await context.addInitScript(() => localStorage.setItem("jackbird.look", "colibri"));
    const page = await context.newPage();
    page.on("pageerror", (error) => console.log("pageerror:", error.message));
    await page.goto(base);
    sent = mails().length;
    await page.locator("#signin-email").fill("owner@example.com");
    await page.getByRole("button", { name: "Send me a code" }).click();
    await page.locator("#signin-code").fill(await codeFor("owner@example.com", sent));
    await page.getByRole("dialog", { name: "Sign in" }).waitFor({ state: "hidden", timeout: 15000 });
    // Colibrí's desktop: "Add music" is in the sidebar's catalogue dropdown.
    await page.locator(".sidebar .top .face").click();
    await page.getByRole("button", { name: "Add music" }).first().click();
    await page.getByRole("dialog", { name: "Add music" }).waitFor();
    await page.getByRole("button", { name: "Import a folder of the server…" }).click();
    await page.getByRole("button", { name: /^Music/ }).click();
    await page.getByRole("button", { name: "Open this folder" }).click();
    await page.getByText(/\d+ added, \d+ already there/).waitFor({ timeout: 120000 });
    await page.getByRole("dialog", { name: "Add music" }).getByRole("button", { name: "Close" }).click();
    await page.locator(".source-foot, .server-foot").getByText(/320 (tracks|songs)/).first().waitFor({ timeout: 180000 });

    // Colibrí, at a phone's size.
    await page.setViewportSize({ width: 390, height: 844 });
    await page.locator(".colibri-phone").waitFor({ timeout: 30000 });
    const state = () =>
      page.evaluate(() => {
        // The screen's header (none in a catalogue on My music: the list's own top holds the picker).
        const head = document.querySelector(".colibri-phone > .head");
        const top = document.querySelector(".colibri-phone .tree-pane .top");
        const panes = document.querySelector(".colibri-phone .work .panes");
        const sheet = document.querySelector(".colibri-phone .sheet-pane .sheet");
        return {
          header: head ? Math.round(head.getBoundingClientRect().height) : 0,
          picker: !!top?.querySelector(".picker"),
          // The list's top on the screen (its pane in view), not slid away with it.
          topInView: !!top && top.getBoundingClientRect().left >= 0 && top.getBoundingClientRect().right <= innerWidth + 1,
          cards: document.querySelectorAll(".colibri-phone c79-catalogue-card").length,
          panes: panes ? Math.round(panes.scrollLeft / panes.clientWidth) : null,
          steps: sheet ? sheet.querySelectorAll(".trail > .step:not(.view-step)").length : 0,
          here: sheet?.querySelector(".trail .here")?.textContent.trim() ?? "",
          folders: sheet ? sheet.querySelectorAll("c79-folder-row").length : 0
        };
      });
    const settled = async () => {
      let last = "";
      for (let step = 0; step < 40; step += 1) {
        await wait(150);
        const now = JSON.stringify(await state());
        if (now === last) return JSON.parse(now);
        last = now;
      }
      return JSON.parse(last);
    };
    const swipeTo = (at) =>
      page.evaluate((at) => {
        const panes = document.querySelector(".colibri-phone .work .panes");
        panes.scrollTo({ left: at * panes.clientWidth, behavior: "smooth" });
      }, at).then(() => wait(600)); // the pane in view is taken on scrollend, a moment after the scroll stops
    // A folder of the sheet opened, and the sheet come to show it (its trail ends with it).
    const shows = (name) => page.waitForFunction((name) => document.querySelector(".colibri-phone .sheet-pane .sheet .trail .here")?.textContent.trim() === name, name, { timeout: 10000 }).catch(() => {});
    const folder = async (name) => {
      await page.locator(".sheet-pane c79-folder-row").filter({ hasText: new RegExp(`^\\s*${name}(\\s|$)`) }).first().locator("button").first().click();
      await shows(name);
    };

    let now = await settled();
    check("My music: the catalogues as cards under the screen's header", now.cards >= 1 && now.header > 0 && !now.picker && now.panes === null, JSON.stringify(now));
    await page.locator("c79-catalogue-card").first().click();
    now = await settled();
    check("a card opens the panes at the list: no screen header, the list's top (logo, picker, Preferences) in view", now.panes === 0 && now.header === 0 && now.picker && now.topInView, JSON.stringify(now));
    await page.screenshot({ path: path.join(shots, "colibri-phone-1.png") });
    // The view as Files (the list's Segmented), then its whole row (the first NavRow).
    await page.locator(".colibri-phone .catalogue").getByRole("tab", { name: "Files", exact: true }).click();
    await settled();
    await page.locator(".colibri-phone .catalogue .page.current > c79-nav-row").first().locator("button").first().click();
    now = await settled();
    check("the list's row turns to the sheet; the list's top goes with the list", now.panes === 1 && now.header === 0 && !now.topInView, JSON.stringify(now));
    await folder("Music");
    now = await settled();
    check("a folder is entered in the sheet: its trail grows, its folders listed", now.panes === 1 && now.here === "Music" && now.folders >= 40, JSON.stringify(now));
    const musicSteps = now.steps;
    await folder("F20");
    now = await settled();
    check("and another: one step more", now.panes === 1 && now.here === "F20" && now.steps === musicSteps + 1, JSON.stringify(now));
    await page.screenshot({ path: path.join(shots, "colibri-phone-2.png") });
    await page.locator(".sheet-pane c79-folder-row").first().locator("button").first().click();
    now = await settled();
    check("the up row goes back one level, still in the sheet", now.panes === 1 && now.here === "Music" && now.steps === musicSteps, JSON.stringify(now));
    await folder("F20");
    await settled();
    await page.locator(".sheet-pane .trail").getByRole("button", { name: "Music", exact: true }).click();
    now = await settled();
    check("a step of the trail goes back to it", now.here === "Music" && now.steps === musicSteps, JSON.stringify(now));
    await page.locator(".sheet-pane .trail .back").click();
    now = await settled();
    check("the trail's ‹ goes back to the list, its top back", now.panes === 0 && now.topInView, JSON.stringify(now));
    await swipeTo(1);
    now = await settled();
    check("a swipe to the sheet: the sheet as it was", now.panes === 1 && !now.topInView && now.here === "Music", JSON.stringify(now));
    await swipeTo(0);
    now = await settled();
    check("a swipe back to the list: its top back", now.panes === 0 && now.topInView, JSON.stringify(now));
    await swipeTo(1);
    await settled();
    await folder("F33");
    await settled();
    await page.reload();
    await page.locator(".colibri-phone").waitFor({ timeout: 30000 });
    await wait(1500);
    now = await settled();
    check("a reload keeps the sheet and its folder", now.panes === 1 && now.here === "F33" && !now.topInView, JSON.stringify(now));
    await page.screenshot({ path: path.join(shots, "colibri-phone-3.png") });
    await swipeTo(0);
    await settled();
    // The list's levels, as Deck's: a group entered adds a page at the right, the levels open stacked
    // over it, each with its ‹.
    const levels = () =>
      page.evaluate(() => {
        const pager = document.querySelector(".colibri-phone .tree-pane .pages");
        const pages = [...pager.querySelectorAll(":scope > .page")];
        const panes = document.querySelector(".colibri-phone .work .panes");
        return {
          panes: Math.round(panes.scrollLeft / panes.clientWidth),
          at: Math.round(pager.scrollLeft / pager.clientWidth),
          pages: pages.length,
          current: pages.findIndex((one) => one.classList.contains("current")),
          bars: pages.map((one) => one.querySelectorAll(".level").length),
          rows: pages.map((one) => one.querySelectorAll(".nav-list c79-nav-row").length),
          inert: pages.map((one) => one.inert)
        };
      });
    // A ‹ slides back and the levels are left once the slide comes to rest (scrollend): a moment.
    const levelsSettled = async () => {
      await wait(700);
      let last = "";
      for (let step = 0; step < 40; step += 1) {
        await wait(150);
        const now = JSON.stringify(await levels());
        if (now === last) return JSON.parse(now);
        last = now;
      }
      return JSON.parse(last);
    };
    const enter = (name) =>
      page.locator(".colibri-phone .tree-pane .page.current .nav-list c79-nav-row").filter({ hasText: new RegExp(`^\\s*${name}(\\s|$)`) }).first().locator("button").first().click();
    // The list follows the sheet: F33 is open in it, so its levels are (Music, F33).
    let deep = await levelsSettled();
    check("the list followed the sheet: Music and F33 open, the last page in view", deep.at === 2 && deep.current === 2 && deep.bars[2] === 2, JSON.stringify(deep));
    // The first level's ‹: back to the top page.
    await page.locator(".colibri-phone .tree-pane .page.current .level").first().locator(".back").click();
    deep = await levelsSettled();
    check("the first level's ‹: the top page, the levels left ahead", deep.at === 0 && deep.current === 0 && deep.rows[0] >= 1, JSON.stringify(deep));
    await page.screenshot({ path: path.join(shots, "colibri-phone-library.png") });
    await enter("Music");
    deep = await levelsSettled();
    check("Music entered: a second page in view, its level over it, its folders listed", deep.at === 1 && deep.current === 1 && deep.bars[1] === 1 && deep.rows[1] >= 20 && deep.inert[0], JSON.stringify(deep));
    now = await settled();
    check("still the list in view (the sheet not taken)", now.panes === 0, JSON.stringify(now));
    await enter("F20");
    deep = await levelsSettled();
    check("F20 entered (another than the one ahead): a third page, two levels over it, nothing ahead", deep.pages === 3 && deep.at === 2 && deep.bars[2] === 2, JSON.stringify(deep));
    await page.screenshot({ path: path.join(shots, "colibri-phone-sublevel.png") });
    await page.locator(".colibri-phone .tree-pane .page.current .level").nth(1).locator(".back").click();
    deep = await levelsSettled();
    check("the last level's ‹ goes back a page, the one left still ahead", deep.at === 1 && deep.current === 1 && deep.pages === 3 && deep.inert[2], JSON.stringify(deep));
    await page.evaluate(() => {
      const pager = document.querySelector(".colibri-phone .tree-pane .pages");
      pager.scrollTo({ left: 2 * pager.clientWidth, behavior: "smooth" });
    });
    await wait(600);
    deep = await levelsSettled();
    check("a swipe forward enters it again", deep.at === 2 && deep.current === 2 && deep.bars[2] === 2, JSON.stringify(deep));
    // A level's row opens it in the sheet.
    await page.locator(".colibri-phone .tree-pane .page.current .level").nth(1).locator("c79-nav-row button").first().click();
    now = await settled();
    check("a level's row shows it in the sheet", now.panes === 1 && now.here === "F20", JSON.stringify(now));
    await page.screenshot({ path: path.join(shots, "colibri-phone-details.png") });
    await swipeTo(0);
    await settled();
    // My music's tab again: back to the cards.
    await page.locator(".colibri-phone c79-tab-bar button").first().click();
    now = await settled();
    check("My music's tab again goes back to the cards", now.cards >= 1 && now.panes === null, JSON.stringify(now));
    console.log(checks.every(Boolean) ? "all checks passed" : "some checks failed");
    if (!checks.every(Boolean)) process.exitCode = 1;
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
  process.exitCode = 1;
});

