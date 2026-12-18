#!/usr/bin/env node
// Details' albums drawn a window at a time, checked unattended (RECORD/2026-11-03.deck-design-system.WIP.md,
// 2026-12-15 14:20 UTC): starts the built service (sign-in on, its owner signed in), imports a Music of
// artists with albums of 1 to 12 songs (every tenth artist's in two discs, every thirteenth's titled long
// enough to wrap), and drives Chromium (Playwright) in Albums, at a computer's size and a phone's: the whole
// library listed with few albums drawn, nothing empty in view after a jump or a wheel, a wheel moving what
// is seen by its amount (the album at the top kept as the others are drawn), and a song chosen in the search
// drawn in view. Then, at a phone's size, the CPU four times slower, it times entering an artist in Albums
// by artist (printed, not checked). Exits non-zero if any check fails.
//
//   node scripts/details-window-check.cjs target/release/jackbird-service
//
// LOOK=colibri checks Colibrí's albums (src/views/colibri/albums.html) in its layouts instead of
// Deck's sheet: the same window, the search's song, and no timing of Deck's tree.
//
// ARTISTS (300), ALBUMS (2) and VARIED (on; "" for SONGS songs each, 1) shape the library. Needs the
// release service built with the page (`npm run build`, then `cargo build --release -p jackbird-service`)
// and Playwright with its Chromium (`npm i --no-save playwright`, `npx playwright install chromium`).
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
const home = fs.mkdtempSync(path.join(os.tmpdir(), "jackbird-details-window-"));
const music = path.join(home, "Music");
fs.mkdirSync(music);
const ARTISTS = Number(process.env.ARTISTS ?? 300);
const ALBUMS = Number(process.env.ALBUMS ?? 2);
const SONGS = Number(process.env.SONGS ?? 1);
const VARIED = (process.env.VARIED ?? "on") !== "";
const COLIBRI = process.env.LOOK === "colibri";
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
    if (COLIBRI) await context.addInitScript(() => localStorage.setItem("jackbird.look", "colibri"));
    const page = await context.newPage();
    page.on("pageerror", (error) => console.log("pageerror:", error.message));
    await page.goto(base);
    sent = mails().length;
    await page.locator("#signin-email").fill("owner@example.com");
    await page.getByRole("button", { name: "Send me a code" }).click();
    await page.locator("#signin-code").fill(await codeFor("owner@example.com", sent));
    await page.getByRole("dialog", { name: "Sign in" }).waitFor({ state: "hidden", timeout: 15000 });
    // Colibrí's desktop: "Add music" is in the sidebar's catalogue dropdown.
    if (COLIBRI) await page.locator(".sidebar .top .face").click();
    await page.getByRole("button", { name: "Add music" }).first().click();
    await page.getByRole("dialog", { name: "Add music" }).waitFor();
    await page.getByRole("button", { name: "Import a folder of the server…" }).click();
    await page.getByRole("button", { name: /^Music/ }).click();
    await page.getByRole("button", { name: "Open this folder" }).click();
    await page.getByText(/\d+ added, \d+ already there/).waitFor({ timeout: 600000 });
    console.log("import:", await page.getByText(/\d+ added, \d+ already there/).textContent());
    await page.getByRole("dialog", { name: "Add music" }).getByRole("button", { name: "Close" }).click();
    // Colibrí: the source's foot is at the end of Files' list only (2026-12-17).
    if (COLIBRI) await page.getByRole("tab", { name: "Files", exact: true }).first().click();
    for (let step = 0; ; step += 1) {
      const foot = (await page.locator(".server-foot, .source-foot").first().textContent().catch(() => "")) ?? "";
      if (step % 10 === 0) console.log("foot:", foot.replace(/\s+/g, " ").trim());
      if (foot.replace(/[,.\s]/g, "").includes(`${total}tracks`) || foot.replace(/[,.\s]/g, "").includes(`${total}songs`)) break;
      if (step > 300) fail("not all read");
      await wait(2000);
    }

    const results = [];
    const check = (what, ok, detail = "") => { results.push(ok); console.log(`${ok ? "ok  " : "FAIL"} ${what}${detail ? ` (${detail})` : ""}`); };
    // Colibrí's desktop: its views are the sidebar's Segmented, tabs of icons named by their label.
    // The whole library as album cards: Files with no folder chosen (in Albums, "All albums" is a
    // grid of covers since 2026-12-17).
    if (COLIBRI) await page.getByRole("tab", { name: "Files", exact: true }).click();
    else await page.getByRole("button", { name: "Files", exact: true }).click();
    await wait(2000);
    const sheet = page.locator(".sheet-pane");
    const look = () => page.evaluate(() => {
      const pane = document.querySelector(".sheet-pane");
      const view = pane.getBoundingClientRect();
      const slots = [...pane.querySelectorAll(".cards > .slot")];
      const drawn = slots.filter((slot) => slot.firstElementChild);
      const seen = slots.filter((slot) => { const box = slot.getBoundingClientRect(); return box.bottom > view.top && box.top < view.bottom; });
      const top = seen[0];
      return { slots: slots.length, drawn: drawn.length, seen: seen.length, empty: seen.filter((slot) => !slot.firstElementChild).length, topKey: top?.dataset.album, topAt: top ? Math.round(top.getBoundingClientRect().top - view.top) : null, scrollTop: Math.round(pane.scrollTop), height: pane.scrollHeight };
    });
    const settle = async () => { let last = ""; for (let step = 0; step < 30; step += 1) { await wait(120); const now = JSON.stringify(await look()); if (now === last) return JSON.parse(now); last = now; } return JSON.parse(last); };
    for (const size of [{ width: 1440, height: 900 }, { width: 390, height: 844 }]) {
      await page.setViewportSize(size);
      // Colibrí's phone opens on its catalogues' cards: the one open, then its panes.
      if (size.width < 700 && COLIBRI) { await wait(800); await page.locator("c79-catalogue-card").first().click(); await wait(800); }
      if (size.width < 700) { await page.evaluate(() => { const row = document.querySelector(".panes"); row.scrollTo({ left: row.clientWidth }); }); }
      await wait(1500);
      let now = await settle();
      check(`${size.width}: the whole library, few drawn`, now.slots > 500 && now.drawn < 60 && now.empty === 0, JSON.stringify(now));
      for (const fraction of [0.37, 0.81, 0.12, 0.55, 0.99]) {
        await page.evaluate((fraction) => { const pane = document.querySelector(".sheet-pane"); pane.scrollTop = fraction * (pane.scrollHeight - pane.clientHeight); }, fraction);
        const first = await look();
        now = await settle();
        if (now.empty) console.log("aw:", JSON.stringify(await page.evaluate(() => window.__aw)));
        check(`${size.width}: at ${fraction}, what is in view is drawn and stays`, now.empty === 0 && now.seen > 0 && now.drawn < 80, `jumped ${now.scrollTop - first.scrollTop}px; ${JSON.stringify(now)}`);
        // Small steps up and down, as a hand scrolls: the album at the top moves with the scroll and nothing else.
        for (const step of [-600, -600, -600, 900, 900]) {
          const before = await look();
          const topOf = (key) => page.evaluate((key) => { const pane = document.querySelector(".sheet-pane"); const slot = [...pane.querySelectorAll(".cards > .slot")].find((one) => one.dataset.album === key); return slot ? slot.getBoundingClientRect().top - pane.getBoundingClientRect().top : null; }, key);
          const was = await topOf(before.topKey);
          await sheet.hover();
          await page.mouse.wheel(0, step);
          const after = await settle();
          const now = await topOf(before.topKey);
          const moved = was - now;
          const edge = after.scrollTop === 0 || after.scrollTop >= after.height - size.height;
          check(`${size.width}: a wheel of ${step} moves what is seen by it`, Math.abs(moved - step) <= 2 || edge, `moved ${Math.round(moved)}; ${JSON.stringify(after)}`);
          check(`${size.width}: nothing empty in view after a wheel`, after.empty === 0, JSON.stringify(after));
        }
      }
    }
    // A song chosen in the search, its album far down: drawn, its row in view.
    await page.setViewportSize({ width: 1440, height: 900 });
    await wait(800);
    await page.evaluate(() => (document.querySelector(".sheet-pane").scrollTop = 0));
    await wait(800);
    // Colibrí's desktop: the sidebar's search key opens the field in the main area.
    if (COLIBRI) {
      await page.locator(".sidebar .top button[aria-label^='Search']").click();
      await page.locator(".results input").fill("Song 3");
    }
    else {
      await page.keyboard.press("/");
      await page.locator('input[type="search"]').fill("Song 3");
    }
    await wait(1200);
    const songs = page.locator(COLIBRI ? ".results c79-queue-row .queue-row" : '.results [role="option"]');
    console.log("results:", await songs.count());
    const last = songs.last();
    console.log("chosen:", (await last.textContent()).replace(/\s+/g, " ").trim());
    await last.click();
    await wait(700);
    const shown = await page.evaluate(() => {
      const pane = document.querySelector(".sheet-pane");
      const view = pane.getBoundingClientRect();
      const rows = [...pane.querySelectorAll("tr[data-track], .track-row")];
      const found = rows.find((row) => row.classList.contains("found")) ?? null;
      const box = found?.getBoundingClientRect();
      return { scope: [...pane.querySelectorAll(".crumb, .step")].map((one) => one.textContent.trim()).join(" › "), slots: pane.querySelectorAll(".cards > .slot").length, found: found ? (found.dataset.track ?? found.querySelector(".title")?.textContent.trim() ?? "") : null, inView: !!box && box.top >= view.top && box.bottom <= view.bottom, scrollTop: Math.round(pane.scrollTop) };
    });
    check("a song chosen in the search: its row drawn, in view", shown.found !== null && shown.inView, JSON.stringify(shown));
    // Colibrí's catalogue list (views/colibri/catalogue-list.html): the arrows move the focus along its
    // rows, a window of them drawn at a time: End reaches the last, drawn and in view; Home the
    // whole view's row.
    if (COLIBRI) {
      await page.keyboard.press("Escape");
      await wait(500);
      await page.locator('.list [data-key="@whole"]').focus();
      const focused = () => page.evaluate(() => {
        const one = document.activeElement;
        const list = document.querySelector(".list");
        const box = one?.getBoundingClientRect();
        const room = list?.getBoundingClientRect();
        return { key: one?.dataset?.key ?? null, label: one?.querySelector(".label")?.textContent.trim() ?? "", inView: !!box && !!room && box.top >= room.top - 1 && box.bottom <= room.bottom + 1, scrollTop: Math.round(list?.scrollTop ?? 0) };
      });
      await page.keyboard.press("ArrowDown");
      await wait(300);
      const second = await focused();
      check("the list's ↓: the focus on the first row", second.key !== null && second.key !== "@whole" && second.inView, JSON.stringify(second));
      await page.keyboard.press("End");
      await wait(800);
      const end = await focused();
      check("the list's End: the last row drawn, in focus and in view", end.key !== null && end.key !== "@whole" && end.inView && end.scrollTop > 0, JSON.stringify(end));
      await page.keyboard.press("ArrowUp");
      await wait(300);
      const up = await focused();
      check("the list's ↑ from the last: the row before it", up.key !== null && up.key !== end.key && up.inView, JSON.stringify(up));
      await page.keyboard.press("Home");
      await wait(800);
      const home = await focused();
      check("the list's Home: the whole view's row", home.key === "@whole" && home.inView, JSON.stringify(home));
    }
    // Albums by artist at a phone's size: entering an artist, timed (Deck's tree; not Colibrí's).
    if (COLIBRI) {
      if (!results.every(Boolean)) process.exitCode = 1;
      console.log(results.every(Boolean) ? "ALL OK" : `${results.filter((ok) => !ok).length} FAILED`);
      return;
    }
    await page.keyboard.press("Escape");
    await page.setViewportSize({ width: 390, height: 844 });
    await page.locator(".pages.paging").waitFor({ timeout: 15000 });
    await page.getByRole("button", { name: "Albums by artist", exact: true }).click();
    await wait(1500);
    const cdp = await context.newCDPSession(page);
    const rate = Number(process.env.THROTTLE ?? 4);
    await cdp.send("Emulation.setCPUThrottlingRate", { rate });
    // Enter an artist: from the tap to the page of their albums drawn, in view.
    const enter = (name) =>
      page.evaluate(
        (name) =>
          new Promise((resolve) => {
            const rows = [...document.querySelectorAll(".pages.paging > .page.current [role=treeitem]")];
            const row = rows.find((one) => one.textContent.includes(name));
            if (!row) return resolve({ error: `no ${name} among ${rows.length}` });
            const start = performance.now();
            (row.querySelector(".label, .title, button") ?? row).click();
            // Entered: the page in view the artist's, its bar naming them, its albums listed (a page
            // left before may still be ahead: the count of pages says nothing).
            const step = () => {
              const pages = [...document.querySelectorAll(".pages.paging > .page")];
              const current = document.querySelector(".pages.paging > .page.current");
              const bar = current?.querySelector(".level:last-child");
              if (current && bar?.textContent.includes(name) && current.querySelectorAll(":scope > .tree > [role=treeitem], :scope > .tree > * > [role=treeitem]").length > 0) {
                const drawn = performance.now() - start;
                const behind = pages[pages.indexOf(current) - 1];
                // The frame after: what was painted.
                requestAnimationFrame(() => resolve({ drawn: Math.round(drawn), painted: Math.round(performance.now() - start), rowsBehind: behind.querySelectorAll("[role=treeitem]").length }));
              } else requestAnimationFrame(step);
            };
            requestAnimationFrame(step);
          }),
        name
      );
    const leave = async () => {
      await page.locator(".pages.paging > .page.current .level .back").last().click();
      await wait(1500);
    };
    for (const name of ["Artist 0003", "Artist 0010", "Artist 0005"]) {
      const got = await enter(name);
      console.log(`entering ${name}, the CPU ${rate} times slower: ${JSON.stringify(got)}`);
      await wait(1500);
      await leave();
    }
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
