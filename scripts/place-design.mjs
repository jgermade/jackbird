// Puts the design systems (each theme's specimen sheet, built with the app at
// demo/theme/<theme>/: Deck's, default, and Colibrí's, colibri) at the site's theme/<theme>/,
// beside the landing page's own theme files: their pages, their links to the build's assets
// pointed into demo/ (its scripts and styles stay where the build put them, so they find their
// chunks as they do there).
//
//   node scripts/place-design.mjs <site>      (after the build is copied to <site>/demo)
//
// See RECORD/2026-11-03.deck-design-system.WIP.md (2026-11-13 18:45) and
// RECORD/2026-12-15.colibri-theme.WIP.md (2026-12-16 06:20).

import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";

const site = resolve(process.argv[2] ?? "site");
for (const theme of ["default", "colibri"]) {
  const from = join(site, `demo/theme/${theme}/index.html`);
  // Releases before Colibrí's (deploy.yml puts older ones together too) have Deck's alone.
  if (theme !== "default" && !existsSync(from)) {
    console.log(`No ${theme} design system in this build.`);
    continue;
  }
  const page = readFileSync(from, "utf8");
  // From theme/<theme>/, the build's assets are ../../demo/assets/ (they were ../../assets/).
  const placed = page.replaceAll('"../../assets/', '"../../demo/assets/');
  if (placed === page) throw new Error(`place-design: ${theme}'s page links no ../../assets/: has the build changed?`);
  mkdirSync(join(site, `theme/${theme}`), { recursive: true });
  writeFileSync(join(site, `theme/${theme}/index.html`), placed);
  console.log(`Design system in ${join(site, `theme/${theme}/`)}`);
}
