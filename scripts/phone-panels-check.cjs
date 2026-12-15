#!/usr/bin/env node
// A phone's levels as panels side by side, checked unattended (RECORD/2026-11-03.deck-design-system.WIP.md,
// 2026-12-15 08:50 UTC): starts the built service (sign-in on, its owner signed in), imports a Music of
// 40 folders, each with two of two folders of songs, and drives Chromium (Playwright) at a phone's size
// in the Files view: entering adds a page and slides to it, a page left keeps its scroll and is inert,
// a bar's ‹, a swipe and the browser's back go back to a page as it was, the folder left is framed, the
// pages left stay ahead and a swipe forward enters them again (until another folder is entered), a
// reload draws every page with each one's folder entered in view, a folder with nothing to enter goes
// to Details, and a computer's size has one tree. Exits non-zero if any check fails.
//
//   node scripts/phone-panels-check.cjs target/release/jackbird-service
//
// Needs the release service built with the page (`npm run build`, then `cargo build --release -p
// jackbird-service`) and Playwright with its Chromium (`npm i --no-save playwright`, `npx playwright
// install chromium`). The swipe is the row scrolled by script, not a finger: the hand check is on a phone.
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
const home = fs.mkdtempSync(path.join(os.tmpdir(), "jackbird-phone-panels-"));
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
    await page.getByText(/\d+ added, \d+ already there/).waitFor({ timeout: 120000 });
    await page.getByRole("dialog", { name: "Add music" }).getByRole("button", { name: "Close" }).click();
    await page.locator(".server-foot").getByText(/320 tracks/).waitFor({ timeout: 180000 });

    // A phone's size.
    await page.setViewportSize({ width: 390, height: 844 });
    await page.locator(".pages.paging").waitFor({ timeout: 15000 });
    const state = () =>
      page.evaluate(() => {
        const pager = document.querySelector(".pages.paging");
        const pages = [...pager.querySelectorAll(":scope > .page")];
        return {
          width: pager.clientWidth,
          left: Math.round(pager.scrollLeft),
          at: Math.round(pager.scrollLeft / pager.clientWidth),
          open: pages.findIndex((one) => one.classList.contains("current")),
          pages: pages.map((one) => ({ top: Math.round(one.scrollTop), inert: one.inert, current: one.classList.contains("current"), bars: one.querySelectorAll(".level").length, rows: one.querySelectorAll(":scope > .tree > [role=treeitem], :scope > .tree > * > [role=treeitem]").length }))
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
    const current = page.locator(".pages.paging > .page.current");
    const tapRow = (label) => current.locator(':scope > .tree > [role="treeitem"], :scope > .tree > * > [role="treeitem"]').filter({ hasText: new RegExp(`^\\s*${label}(\\s|$)`) }).first().click();

    await page.getByRole("button", { name: "Files", exact: true }).click();
    let now = await settled();
    check("one page with nothing open", now.pages.length === 1, JSON.stringify(now.pages));
    // The library keeps the folder imported, "Music": the folders are under it (page 1).
    await tapRow("Music");
    now = await settled();
    check("entering Music: two pages, at the second", now.pages.length === 2 && now.at === 1, JSON.stringify(now));
    const top = () => page.evaluate(() => document.querySelectorAll(".pages.paging > .page")[1].scrollTop);
    await page.evaluate(() => (document.querySelector(".pages.paging > .page.current").scrollTop = 600));
    const startTop = await top();
    await tapRow("F20");
    now = await settled();
    await page.screenshot({ path: path.join(shots, "panels-1.png") });
    check("entering adds a page and slides to it", now.pages.length === 3 && now.at === 2, JSON.stringify(now));
    check("the page left keeps its scroll, inert", now.pages[1].top === startTop && startTop > 0 && now.pages[1].inert && !now.pages[1].current, JSON.stringify(now.pages[1]));
    check("the page in view has two bars", now.pages[2].bars === 2 && now.pages[2].current && !now.pages[2].inert);
    await tapRow("A");
    now = await settled();
    await page.screenshot({ path: path.join(shots, "panels-2.png") });
    check("another level: four pages, the last in view with three bars", now.pages.length === 4 && now.at === 3 && now.pages[3].bars === 3, JSON.stringify(now));
    // The second bar's ‹ (F20's): back to Music's page.
    await current.locator(".level").nth(1).locator(".back").click();
    now = await settled();
    await page.screenshot({ path: path.join(shots, "panels-3.png") });
    check("a bar's ‹ goes back to the page that lists it, the two left still ahead", now.pages.length === 4 && now.at === 1 && now.open === 1 && now.pages[2].inert && now.pages[3].inert, JSON.stringify(now));
    check("that page is where it was left", now.pages[1].top === startTop, `scrollTop ${now.pages[1].top}, was ${startTop}`);
    const framed = await current.locator('[role="treeitem"].current', { hasText: "F20" }).count();
    check("the folder left is framed", framed === 1);
    // A swipe forward (the row scrolled by hand to the page at its right): F20 entered again, its page
    // as it was; another, and A too.
    const swipeTo = (at) =>
      page.evaluate((at) => {
        const pager = document.querySelector(".pages.paging");
        pager.scrollTo({ left: at * pager.clientWidth, behavior: "smooth" });
      }, at);
    await swipeTo(2);
    now = await settled();
    check("a swipe forward enters the level ahead again", now.pages.length === 4 && now.at === 2 && now.open === 2 && now.pages[2].bars === 2 && !now.pages[2].inert && now.pages[3].inert, JSON.stringify(now));
    await swipeTo(3);
    now = await settled();
    check("and the next one: three bars, nothing ahead", now.pages.length === 4 && now.at === 3 && now.open === 3 && now.pages[3].bars === 3, JSON.stringify(now));
    // A swipe back two pages: both left, still ahead, Music's page as it was.
    await swipeTo(1);
    now = await settled();
    check("a swipe back leaves the level, its page as it was", now.pages.length === 4 && now.at === 1 && now.open === 1 && now.pages[1].top === startTop, JSON.stringify(now));
    // Another folder entered: nothing ahead any more.
    await tapRow("F21");
    now = await settled();
    check("another folder entered: the pages ahead go", now.pages.length === 3 && now.at === 2 && now.open === 2, JSON.stringify(now));
    await swipeTo(1);
    await settled();
    // Two levels, then the last bar's ‹: back to F20's page, as it was.
    await tapRow("F20");
    await settled();
    await tapRow("B");
    now = await settled();
    const keptTop = now.pages[2].top;
    await current.locator(".level").nth(2).locator(".back").click();
    now = await settled();
    check("the last bar's ‹ goes back one page, as it was", now.pages.length === 4 && now.at === 2 && now.open === 2 && now.pages[2].top === keptTop && now.pages[1].top === startTop, JSON.stringify(now));
    // The browser's back (Android's) leaves the last level.
    await page.goBack();
    now = await settled();
    check("the browser's back leaves the last level", now.pages.length === 4 && now.at === 1 && now.open === 1, JSON.stringify(now));
    // A reload with levels open: every page there, the row at the last, each page showing its folder entered.
    await page.evaluate(() => (document.querySelector(".pages.paging > .page.current").scrollTop = 0));
    await tapRow("F33");
    await settled();
    await tapRow("A");
    await settled();
    await page.reload();
    await page.locator(".pages.paging > .page:nth-child(4)").waitFor({ timeout: 30000 });
    now = await settled();
    await page.screenshot({ path: path.join(shots, "panels-4.png") });
    const shown = await page.evaluate(() => {
      const music = document.querySelectorAll(".pages.paging > .page")[1];
      const row = [...music.querySelectorAll('[role="treeitem"]')].find((one) => one.textContent.includes("F33"));
      const box = music.getBoundingClientRect();
      const at = row.getBoundingClientRect();
      return at.top >= box.top && at.bottom <= box.bottom;
    });
    check("restored: four pages, the last in view, Music's showing F33", now.pages.length === 4 && now.at === 3 && shown, JSON.stringify(now));
    // A folder with no other in it (the songs out of the tree): to Details, no page added.
    await tapRow("X");
    await wait(1200);
    now = await settled();
    const library = await page.evaluate(() => {
      const box = document.querySelector(".pages.paging").getBoundingClientRect();
      return { left: Math.round(box.left), right: Math.round(box.right) };
    });
    check("a folder with nothing to enter goes to Details", now.pages.length === 4 && (library.right <= 0 || library.left >= 390), JSON.stringify(library));
    await page.screenshot({ path: path.join(shots, "panels-5.png") });
    // A computer again: one tree.
    await page.setViewportSize({ width: 1440, height: 900 });
    await wait(500);
    const tree = await page.evaluate(() => ({ paging: !!document.querySelector(".pages.paging"), pages: document.querySelectorAll(".pages > .page").length }));
    check("a computer: one page, no paging", !tree.paging && tree.pages === 1, JSON.stringify(tree));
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
