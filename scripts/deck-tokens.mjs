#!/usr/bin/env node
// The Deck's tokens for Flutter (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, P1 step 7): reads
// theme/default/tokens.css, the only place each value is written, and writes
// apps/flutter/lib/deck/tokens.dart: the colours and shadows of both tones (Silver and Graphite), and
// the sizes, type and motion they share, and the rows' heights at each density (`html[data-density]`).
// Sizes stay in rem (the Dart side multiplies by the root: 18px, and from 420px wide down a share of
// the width, as the web's). A token Flutter cannot take
// (a gradient) is named at the end of the file, left out. It copies the codecs' marks
// (theme/default/marks/) to apps/flutter/assets/marks/ too.
//
//   node scripts/deck-tokens.mjs          writes the file
//   node scripts/deck-tokens.mjs --check  fails when it is stale (npm test)

import { mkdirSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const source = resolve(root, "theme/default/tokens.css");
const target = resolve(root, "apps/flutter/lib/deck/tokens.dart");
// The codecs' marks (CodecMark), copied: Flutter takes assets from its own package only.
const marks = resolve(root, "theme/default/marks");
const markCopies = resolve(root, "apps/flutter/assets/marks");

/** The custom properties of the first block whose selector is `selector` (and that sets `--mm-<holding>`), in order. */
function block(css, selector, holding = "") {
  const plain = css.replace(/\/\*[\s\S]*?\*\//g, "");
  for (let at = plain.indexOf(`${selector} {`); at >= 0; at = plain.indexOf(`${selector} {`, at + 1)) {
    if (at > 0 && !/\s/.test(plain[at - 1])) continue;
    const open = plain.indexOf("{", at);
    const body = plain.slice(open + 1, plain.indexOf("}", open));
    const tokens = new Map();
    for (const match of body.matchAll(/--mm-([\w-]+):\s*([^;]+);/g)) tokens.set(match[1], match[2].trim());
    if (!holding || tokens.has(holding)) return tokens;
  }
  throw new Error(`tokens.css: no ${selector} block${holding ? ` with --mm-${holding}` : ""}`);
}

/** `chassis-hi` → `chassisHi`. */
const camel = (name) => name.replace(/-(\w)/g, (_, c) => c.toUpperCase());

/** A value with its `var(--mm-x)`s resolved in `tokens`. */
function resolved(value, tokens) {
  return value.replace(/var\(--mm-([\w-]+)\)/g, (_, name) => {
    if (!tokens.has(name)) throw new Error(`tokens.css: var(--mm-${name}) is not a token`);
    return resolved(tokens.get(name), tokens);
  });
}

const NAMED = { black: "#000000", white: "#ffffff", transparent: "rgba(0,0,0,0)" };

/** A CSS colour as Dart's `Color(0xAARRGGBB)`, or null. */
function color(value) {
  const text = NAMED[value] ?? value;
  let hex = /^#([0-9a-f]{3}|[0-9a-f]{6})$/i.exec(text)?.[1];
  if (hex) {
    if (hex.length === 3) hex = [...hex].map((c) => c + c).join("");
    return `Color(0xFF${hex.toUpperCase()})`;
  }
  const rgba = /^rgba?\(\s*(\d+),\s*(\d+),\s*(\d+)(?:,\s*([\d.]+))?\s*\)$/.exec(text);
  if (rgba) {
    const alpha = Math.round(Number(rgba[4] ?? 1) * 255);
    const part = (n) => Number(n).toString(16).padStart(2, "0").toUpperCase();
    return `Color(0x${part(alpha)}${part(rgba[1])}${part(rgba[2])}${part(rgba[3])})`;
  }
  return null;
}

/** A length as logical pixels (px) or rem, for a shadow. */
function length(text) {
  const match = /^(-?[\d.]+)(px|rem|em)?$/.exec(text);
  if (!match) return null;
  return match[2] === "rem" || match[2] === "em" ? Number(match[1]) * 18 : Number(match[1]);
}

/** A `box-shadow` or `text-shadow` list as `DeckShadow`s, or null when it is not one. */
function shadows(value) {
  if (value === "none") return [];
  const parts = value.split(/,(?![^(]*\))/).map((part) => part.trim());
  const out = [];
  for (const part of parts) {
    const words = part.match(/rgba?\([^)]*\)|\S+/g) ?? [];
    const inset = words[0] === "inset";
    if (inset) words.shift();
    const colour = color(words.at(-1) ?? "");
    const sizes = words.slice(0, -1).map(length);
    if (!colour || sizes.length < 2 || sizes.length > 4 || sizes.some((size) => size === null)) return null;
    const [x, y, blur = 0, spread = 0] = sizes;
    out.push(`DeckShadow(x: ${x}, y: ${y}, blur: ${blur}, spread: ${spread}, color: ${colour}${inset ? ", inset: true" : ""})`);
  }
  return out;
}

function dart(css) {
  const silver = block(css, ':root, [data-tone="light"]');
  const graphite = new Map([...silver, ...block(css, ':root[data-theme="dark"], [data-tone="dark"]')]);
  // The rows' heights: `:root` holds the default density's (helpers/density.ts, DEFAULT_DENSITY),
  // `html[data-density="…"]` the others'. The first block of each, the plain one (the rounded ones
  // under `@supports` follow it).
  const ROW_NAMES = ["row", "row-two", "row-queue"];
  const densities = [["comfortable", block(css, ":root", "row")]];
  const plain = css.replace(/\/\*[\s\S]*?\*\//g, "");
  for (const [, name] of plain.matchAll(/(?:^|\s)html\[data-density="(\w+)"\] \{/g)) {
    if (!densities.some(([known]) => known === name)) densities.push([name, block(css, `html[data-density="${name}"]`)]);
  }
  const heights = densities.map(([name, tokens]) => [
    name,
    ROW_NAMES.map((row) => {
      if (!tokens.has(row)) throw new Error(`tokens.css: no --mm-${row} for the ${name} density`);
      return [camel(row), Number.parseFloat(tokens.get(row))];
    })
  ]);
  const colours = [];
  const shadowed = [];
  const sizes = [];
  const pixels = [];
  const fonts = [];
  const weights = [];
  const numbers = [];
  const durations = [];
  const curves = [];
  const skipped = [];
  for (const [name, raw] of silver) {
    const light = resolved(raw, silver);
    const dark = resolved(graphite.get(name), graphite);
    const id = camel(name);
    if (color(light) && color(dark)) colours.push([id, color(light), color(dark)]);
    else if (shadows(light) && shadows(dark)) shadowed.push([id, shadows(light), shadows(dark)]);
    else if (/^[\d.]+rem$/.test(light)) sizes.push([id, Number.parseFloat(light)]);
    else if (/^[\d.]+px$/.test(light)) pixels.push([id, Number.parseFloat(light)]);
    else if (/^[\d.]+ms$/.test(light)) durations.push([id, Number.parseFloat(light)]);
    else if (/^cubic-bezier\(/.test(light)) curves.push([id, light.slice(13, -1).split(",").map(Number)]);
    else if (name.startsWith("font-")) fonts.push([id, /^"([^"]+)"/.exec(light)?.[1]]);
    else if (name.startsWith("weight-")) weights.push([id, Number(light)]);
    else if (/^[\d.]+%$/.test(light)) numbers.push([id, Number.parseFloat(light), "a share, in percent"]);
    else if (/^[\d.]+em$/.test(light)) numbers.push([id, Number.parseFloat(light), "in em"]);
    else if (/^[\d.]+$/.test(light)) numbers.push([id, Number(light), "a factor"]);
    else skipped.push(name);
  }
  const lines = [
    "// GENERATED by scripts/deck-tokens.mjs from theme/default/tokens.css: do not edit, run",
    "// `node scripts/deck-tokens.mjs` (npm test fails when this file is stale).",
    "// dart format off",
    "// ignore_for_file: constant_identifier_names",
    "",
    "import 'package:flutter/animation.dart';",
    "import 'package:flutter/painting.dart';",
    "",
    "/// A shadow as the CSS writes it: inset ones are drawn inside the box (`DeckInset`).",
    "class DeckShadow {",
    "  const DeckShadow({required this.x, required this.y, required this.blur, required this.spread, required this.color, this.inset = false});",
    "  final double x;",
    "  final double y;",
    "  final double blur;",
    "  final double spread;",
    "  final Color color;",
    "  final bool inset;",
    "",
    "  /// As Flutter's own (an outer shadow).",
    "  BoxShadow get box => BoxShadow(offset: Offset(x, y), blurRadius: blur, spreadRadius: spread, color: color);",
    "}",
    "",
    "/// A tone's colours and shadows: Silver (light) and Graphite (dark), the same roles.",
    "class DeckTone {",
    "  const DeckTone({",
    ...colours.map(([id]) => `    required this.${id},`),
    ...shadowed.map(([id]) => `    required this.${id},`),
    "  });",
    "",
    ...colours.map(([id]) => `  final Color ${id};`),
    ...shadowed.map(([id]) => `  final List<DeckShadow> ${id};`),
    "",
    ...[
      ["silver", 1],
      ["graphite", 2]
    ].flatMap(([tone, at]) => [
      `  static const ${tone} = DeckTone(`,
      ...colours.map((one) => `    ${one[0]}: ${one[at]},`),
      ...shadowed.map((one) => `    ${one[0]}: [${one[at].join(", ")}],`),
      "  );",
      ""
    ]),
    "}",
    "",
    "/// Sizes in rem: times the root (`DeckRoot`) for logical pixels.",
    "abstract final class DeckRem {",
    ...sizes.map(([id, value]) => `  static const double ${id} = ${value};`),
    "}",
    "",
    "/// How tall the lists' rows are, in rem, at a density (Preferences' rows): a tree row (one line),",
    "/// a songs view row (a line under its title) and a queue row (its cover beside two lines).",
    "class DeckRows {",
    `  const DeckRows({${ROW_NAMES.map((row) => `required this.${camel(row)}`).join(", ")}});`,
    ...ROW_NAMES.map((row) => `  final double ${camel(row)};`),
    "",
    ...heights.map(
      ([name, rows]) => `  static const ${name} = DeckRows(${rows.map(([id, value]) => `${id}: ${value}`).join(", ")});`
    ),
    "}",
    "",
    "/// Sizes that stay in logical pixels (hairlines).",
    "abstract final class DeckPx {",
    ...pixels.map(([id, value]) => `  static const double ${id} = ${value};`),
    "}",
    "",
    "/// Type: the families (as pubspec.yaml names them), weights and the rest.",
    "abstract final class DeckType {",
    ...fonts.map(([id, family]) => `  static const String ${id} = '${family}';`),
    ...weights.map(([id, value]) => `  static const FontWeight ${id} = FontWeight.w${value};`),
    ...numbers.map(([id, value, unit]) => `  /// ${unit[0].toUpperCase()}${unit.slice(1)}.\n  static const double ${id} = ${value};`),
    "}",
    "",
    "/// Motion: the times and the curve.",
    "abstract final class DeckMotion {",
    ...durations.map(([id, ms]) => `  static const Duration ${id} = Duration(milliseconds: ${ms});`),
    ...curves.map(([id, [a, b, c, d]]) => `  static const Cubic ${id} = Cubic(${a}, ${b}, ${c}, ${d});`),
    "}",
    "",
    `// Left out (no Flutter equivalent drawn from a token): ${skipped.map((name) => `--mm-${name}`).join(", ") || "none"}.`,
    ""
  ];
  return lines.join("\n");
}

const read = (path) => {
  try {
    return readFileSync(path, "utf8");
  } catch {
    return null;
  }
};
const outputs = new Map([[target, dart(readFileSync(source, "utf8"))]]);
for (const name of readdirSync(marks).filter((name) => name.endsWith(".svg")).sort()) {
  outputs.set(resolve(markCopies, name), readFileSync(resolve(marks, name), "utf8"));
}
if (process.argv.includes("--check")) {
  const stale = [...outputs].filter(([path, text]) => read(path) !== text).map(([path]) => path.slice(root.length + 1));
  if (stale.length > 0) {
    console.error(`stale: ${stale.join(", ")}: run node scripts/deck-tokens.mjs`);
    process.exit(1);
  }
  console.log("deck-tokens: up to date");
} else {
  mkdirSync(markCopies, { recursive: true });
  for (const [path, text] of outputs) writeFileSync(path, text);
  console.log(`deck-tokens: wrote ${[...outputs.keys()].map((path) => path.slice(root.length + 1)).join(", ")}`);
}
