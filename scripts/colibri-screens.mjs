#!/usr/bin/env node
// Colibrí's demo (theme/colibri/, on Vite's dev server) in pictures, to show its design system to
// the owner (RECORD/2026-12-15.colibri-theme.WIP.md): each section of the demo at a desktop's
// width (1280) and a phone's (390), in both tones, saved to
// .tmp/colibri-screens/<section>-<width>-<tone>.png at twice the pixels.
//
//   node scripts/colibri-screens.mjs                 every section
//   node scripts/colibri-screens.mjs screens shared  only those (an h2's id without `h-`)

import { mkdirSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";
import { createServer } from "vite";

// Playwright is not a dependency of the project: the one installed beside Node (`require` finds it).
const { chromium } = createRequire(import.meta.url)("playwright");

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const out = resolve(root, ".tmp/colibri-screens");
mkdirSync(out, { recursive: true });

// The demo's sections, by their heading's id (`h-<name>`).
const SECTIONS = ["rules", "colours", "type", "shape", "components", "shared", "screens", "glass"];
const asked = process.argv.slice(2);
const unknown = asked.filter((name) => !SECTIONS.includes(name));
if (unknown.length > 0) {
  console.error(`colibri-screens: no section ${unknown.join(", ")}; there are ${SECTIONS.join(", ")}`);
  process.exit(1);
}
const sections = asked.length > 0 ? asked : SECTIONS;

const server = await createServer({ root, configFile: resolve(root, "vite.config.ts"), server: { port: 8668, strictPort: true }, logLevel: "error" });
await server.listen();
const browser = await chromium.launch();
const errors = [];
try {
  for (const width of [1280, 390]) {
    for (const tone of ["light", "dark"]) {
      const page = await browser.newPage({ viewport: { width, height: 900 }, deviceScaleFactor: 2, colorScheme: tone });
      page.on("pageerror", (error) => errors.push(`${width} ${tone}: ${error.message}`));
      // The demo's own tone key (demo.html, TONE_KEY), so the page opens in the tone asked.
      await page.addInitScript((dark) => localStorage.setItem("jackbird.colibri-demo.tone", dark ? "dark" : "light"), tone === "dark");
      await page.goto("http://localhost:8668/theme/colibri/", { waitUntil: "networkidle" });
      await page.evaluate(() => document.fonts.ready);
      // Rows out of view are not painted (`content-visibility: auto`): a section taller than the
      // window would come out blank below the fold.
      await page.addStyleTag({ content: "* { content-visibility: visible !important; }" });
      for (const name of sections) {
        const section = page.locator("section", { has: page.locator(`h2#h-${name}`) }).first();
        await section.scrollIntoViewIfNeeded();
        await page.waitForTimeout(200);
        // A clip of the page, not the element's own picture: the latter came out stale with the
        // demo's moving parts (the spectra, the bird).
        // fullPage's clip is in the page's coordinates, the box in the window's.
        const box = await section.boundingBox();
        if (!box) continue;
        const { x, y } = await page.evaluate(() => ({ x: window.scrollX, y: window.scrollY }));
        const clip = { x: box.x + x, y: box.y + y, width: box.width, height: box.height };
        await page.screenshot({ path: resolve(out, `${name}-${width}-${tone}.png`), fullPage: true, clip, animations: "disabled" });
      }
      await page.close();
    }
  }
} finally {
  await browser.close();
  await server.close();
}
if (errors.length > 0) {
  console.error(`colibri-screens: the page threw\n  ${errors.join("\n  ")}`);
  process.exit(1);
}
console.log(`colibri-screens: wrote ${out}`);
