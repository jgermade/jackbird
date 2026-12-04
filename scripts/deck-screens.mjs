#!/usr/bin/env node
// The web's side of the Deck's comparison (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, P1
// step 7): the theme's demo (theme/default/, on Vite's dev server) at 1280×800, 400×800 and
// 360×740 in both tones, the parts the Flutter specimen draws (the faceplate's display, the library
// with its tabs, the codecs), each saved to .tmp/deck-screens/web-<size>-<tone>-<part>.png. The
// Flutter side is apps/flutter/test/goldens/ (`flutter test --update-goldens test/deck_test.dart`).
//
//   node scripts/deck-screens.mjs

import { mkdirSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";
import { createServer } from "vite";

// Playwright is not a dependency of the project: the one installed beside Node (`require` finds it).
const { chromium } = createRequire(import.meta.url)("playwright");

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const out = resolve(root, ".tmp/deck-screens");
mkdirSync(out, { recursive: true });

const server = await createServer({ root, configFile: resolve(root, "vite.config.ts"), server: { port: 8667, strictPort: true }, logLevel: "error" });
await server.listen();
const browser = await chromium.launch();
try {
  for (const [width, height] of [[1280, 800], [400, 800], [360, 740]]) {
    for (const tone of ["silver", "graphite"]) {
      const page = await browser.newPage({ viewport: { width, height }, deviceScaleFactor: 1 });
      await page.addInitScript((dark) => localStorage.setItem("mp3-manager.theme-demo", dark ? "dark" : "light"), tone === "graphite");
      await page.goto("http://localhost:8667/theme/default/", { waitUntil: "networkidle" });
      await page.evaluate(() => document.fonts.ready);
      // Rows out of view are not painted (`content-visibility: auto`): a part taller than the
      // window would come out blank below the fold.
      await page.addStyleTag({ content: "* { content-visibility: visible !important; }" });
      const parts = {
        display: page.locator(".fp-display").first(),
        library: page.locator(".app").first(),
        codecs: page.locator("section", { has: page.locator("h2#h-indicators") }).locator(".panel", { hasText: "Codecs" }).first()
      };
      for (const [name, part] of Object.entries(parts)) {
        await part.scrollIntoViewIfNeeded();
        await part.screenshot({ path: resolve(out, `web-${width}x${height}-${tone}-${name}.png`), animations: "disabled" });
      }
      await page.close();
    }
  }
} finally {
  await browser.close();
  await server.close();
}
console.log(`deck-screens: wrote ${out}`);
