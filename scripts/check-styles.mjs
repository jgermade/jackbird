#!/usr/bin/env node
// Fails on a scoped style that jq79 would lose. jq79 scopes a component's
// styles by parsing them into a CSSOM sheet and writing the rules back out as
// text, and Chromium serializes a shorthand that holds a `var()` and is then
// partly overridden in the same block as empty longhands
// (`border-top-style: ;`): the shorthand is gone. So in a block, a shorthand
// with `var()` must not be followed by one of its own longhands; write the
// longhands instead. See RECORD/2026-11-04.github-actions-workflows.WIP.md
// (11:36).
//
// Checks the `<style>` blocks of every `.html` jq79 component and view
// under src/ and theme/ (the pages, `index.html`, are plain HTML, not
// scoped).
//
// Also fails on a `:hover` rule outside `@media (hover: hover)`, in those
// blocks and in theme/'s stylesheets: a touch screen has no hover, and keeps
// a tapped element "hovered" until the next tap. See
// RECORD/2026-11-04.github-actions-workflows.WIP.md (22:00, W2).
//
// And, in Colibrí's files (theme/colibri/, src/views/colibri/), on a length off its grid: every
// rem in a padding, margin, gap, inset or size a whole number of quarter rems (--mm-space-1); one
// under a quarter is a hairline (a track), drawing and not spacing. See theme/colibri/tokens.css
// and RECORD/2026-12-15.colibri-theme.WIP.md.

import { readFileSync, readdirSync, statSync } from "node:fs";
import { dirname, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");

// Each shorthand and a test for its longhands. `border-radius`,
// `outline-offset` and the like are not longhands of `border` or `outline`.
const SIDES = ["top", "right", "bottom", "left", "block", "block-start", "block-end", "inline", "inline-start", "inline-end"];
const isBorderPart = (prop) => /^border-/.test(prop) && !/radius|collapse|spacing/.test(prop);
const SHORTHANDS = {
  font: (prop) => prop.startsWith("font-") || prop === "line-height",
  border: isBorderPart,
  ...Object.fromEntries(SIDES.map((side) => [`border-${side}`, (prop) => prop.startsWith(`border-${side}-`) && isBorderPart(prop)])),
  "border-width": (prop) => /^border-.+-width$/.test(prop),
  "border-style": (prop) => /^border-.+-style$/.test(prop),
  "border-color": (prop) => /^border-.+-color$/.test(prop),
  "border-radius": (prop) => /^border-.+-radius$/.test(prop),
  background: (prop) => prop.startsWith("background-"),
  margin: (prop) => prop.startsWith("margin-"),
  padding: (prop) => prop.startsWith("padding-"),
  inset: (prop) => ["top", "right", "bottom", "left"].includes(prop) || prop.startsWith("inset-"),
  outline: (prop) => ["outline-color", "outline-style", "outline-width"].includes(prop),
  transition: (prop) => prop.startsWith("transition-"),
  animation: (prop) => prop.startsWith("animation-"),
  flex: (prop) => ["flex-grow", "flex-shrink", "flex-basis"].includes(prop),
  "grid-template": (prop) => prop.startsWith("grid-template-"),
  gap: (prop) => prop === "row-gap" || prop === "column-gap",
  "list-style": (prop) => prop.startsWith("list-style-"),
  "text-decoration": (prop) => prop.startsWith("text-decoration-"),
  columns: (prop) => prop === "column-width" || prop === "column-count",
  overflow: (prop) => prop === "overflow-x" || prop === "overflow-y"
};

function* htmlFiles(dir, extension = ".html") {
  for (const name of readdirSync(dir)) {
    const path = join(dir, name);
    if (statSync(path).isDirectory()) {
      yield* htmlFiles(path, extension);
    } else if (name.endsWith(extension) && name !== "index.html") {
      yield path;
    }
  }
}

const HOVER_MEDIA = /^@media\b[^{]*\(\s*hover\s*:\s*hover\s*\)/;

/** Every rule's selector that holds `:hover` with no `@media (hover: hover)` around it. */
function* hoversOutsideMedia(css) {
  const text = css.replace(/\/\*[\s\S]*?\*\//g, "");
  const open = [];
  let prelude = "";
  for (const char of text) {
    if (char === "{") {
      const selector = prelude.trim().replace(/\s+/g, " ");
      if (selector.includes(":hover") && !open.some((outer) => HOVER_MEDIA.test(outer))) yield selector;
      open.push(selector);
      prelude = "";
    } else if (char === "}") {
      open.pop();
      prelude = "";
    } else if (char === ";") {
      prelude = "";
    } else {
      prelude += char;
    }
  }
}

/** Every innermost `selector { declarations }` block of a style text, comments removed. */
function* blocks(css) {
  const text = css.replace(/\/\*[\s\S]*?\*\//g, "");
  for (const match of text.matchAll(/([^{}]*)\{([^{}]*)\}/g)) {
    const declarations = match[2]
      .split(";")
      .map((part) => part.trim())
      .filter((part) => part.includes(":"))
      .map((part) => {
        const at = part.indexOf(":");
        return { prop: part.slice(0, at).trim().toLowerCase(), value: part.slice(at + 1).trim() };
      });
    yield { selector: match[1].trim().replace(/\s+/g, " "), declarations };
  }
}

const problems = [];
for (const base of ["src", "theme"]) {
  for (const file of htmlFiles(join(root, base))) {
    const source = readFileSync(file, "utf8");
    for (const style of source.matchAll(/<style[^>]*>([\s\S]*?)<\/style>/g)) {
      for (const { selector, declarations } of blocks(style[1])) {
        declarations.forEach((shorthand, index) => {
          const isLonghand = SHORTHANDS[shorthand.prop];
          if (!isLonghand || !shorthand.value.includes("var(")) return;
          for (const later of declarations.slice(index + 1)) {
            if (isLonghand(later.prop)) {
              problems.push(`${relative(root, file)}: ${selector} { ${shorthand.prop}: ${shorthand.value}; … ${later.prop}: ${later.value} }`);
            }
          }
        });
      }
    }
  }
}

const hovers = [];
for (const base of ["src", "theme"]) {
  for (const file of htmlFiles(join(root, base))) {
    for (const style of readFileSync(file, "utf8").matchAll(/<style[^>]*>([\s\S]*?)<\/style>/g)) {
      for (const selector of hoversOutsideMedia(style[1])) hovers.push(`${relative(root, file)}: ${selector}`);
    }
  }
}
for (const file of htmlFiles(join(root, "theme"), ".css")) {
  for (const selector of hoversOutsideMedia(readFileSync(file, "utf8"))) hovers.push(`${relative(root, file)}: ${selector}`);
}

// Colibrí's grid: the lengths of spacing and sizes, in rem, whole quarters (or under one: a hairline).
const GRID_PROPS = /^(padding|margin|gap|row-gap|column-gap|inset|top|right|bottom|left|width|height|min-width|min-height|max-width|max-height)(-|$)/;
const offGrid = [];
const gridFiles = [...htmlFiles(join(root, "theme/colibri")), ...htmlFiles(join(root, "src/views/colibri")), join(root, "theme/colibri/tokens.css")];
for (const file of gridFiles) {
  const source = readFileSync(file, "utf8");
  const styles = file.endsWith(".css") ? [source] : [...source.matchAll(/<style[^>]*>([\s\S]*?)<\/style>/g)].map((match) => match[1]);
  for (const css of styles) {
    for (const { selector, declarations } of blocks(css)) {
      for (const { prop, value } of declarations) {
        const isSpace = GRID_PROPS.test(prop) || /^--mm-(space|control)-/.test(prop);
        if (!isSpace) continue;
        for (const [, number] of value.matchAll(/(-?\d*\.?\d+)rem/g)) {
          const rem = Math.abs(Number(number));
          if (rem >= 0.25 && Math.abs(rem * 4 - Math.round(rem * 4)) > 1e-6) offGrid.push(`${relative(root, file)}: ${selector} { ${prop}: ${value} }`);
        }
      }
    }
  }
}

if (problems.length > 0) {
  console.error("A shorthand with var() is overridden by its own longhand in the same block; jq79's scoping would drop it. Write the longhands:");
  for (const problem of problems) console.error(`  ${problem}`);
}
if (hovers.length > 0) {
  console.error("A :hover rule outside @media (hover: hover); touch screens must not get hover states:");
  for (const hover of hovers) console.error(`  ${hover}`);
}
if (offGrid.length > 0) {
  console.error("A length off Colibrí's grid (whole quarters of a rem, theme/colibri/tokens.css):");
  for (const length of offGrid) console.error(`  ${length}`);
}
if (problems.length > 0 || hovers.length > 0 || offGrid.length > 0) process.exit(1);
console.log("Style check passed: no var() shorthand overridden in its own block, every :hover inside @media (hover: hover), Colibrí's lengths on its grid.");
