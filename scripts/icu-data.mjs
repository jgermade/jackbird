// Writes crates/ui-engine/icu-data/: ICU4X's data for English and Spanish alone, which every
// icu_*_data crate in the build reads instead of its own (every locale) through ICU4X_DATA_DIR
// (.cargo/config.toml). Run it when the icu crates move to a new version:
//
//   cargo install icu4x-datagen --version "~<the icu crates' version>" --locked
//   node scripts/icu-data.mjs
//
// It downloads the sources the data crates were made from (the tags the tool was tested with) with
// curl, as icu4x-datagen's own download does not trust a proxy's certificate, and asks for every
// marker those crates carry: each crate's provider names all of its own, used or not.

import { execFileSync } from "node:child_process";
import {
  existsSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  rmSync,
} from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";

const root = new URL("..", import.meta.url).pathname;
const out = join(root, "crates/ui-engine/icu-data");
const sources = join(root, ".tmp/icu-sources");
const locales = ["en", "es"];
const crates = [
  "icu_collator_data",
  "icu_normalizer_data",
  "icu_properties_data",
  "icu_locale_fallback_data",
];
const cldr = "49.0.0";
const icuexport = "79.1rc";

const lock = readFileSync(join(root, "Cargo.lock"), "utf8");
const versionOf = (name) => {
  const found = lock.match(
    new RegExp(`name = "${name}"\\nversion = "([^"]+)"`),
  );
  if (!found) throw new Error(`${name} is not in Cargo.lock`);
  return found[1];
};

const tool = execFileSync("icu4x-datagen", ["--version"], { encoding: "utf8" })
  .trim()
  .split(" ")
  .pop();
const wanted = versionOf("icu_collator_data");
if (
  tool.split(".").slice(0, 2).join(".") !==
  wanted.split(".").slice(0, 2).join(".")
) {
  throw new Error(
    `icu4x-datagen ${tool} does not match the data crates (${wanted})`,
  );
}

const registry = join(
  process.env.CARGO_HOME ?? join(homedir(), ".cargo"),
  "registry/src",
);
const markers = crates.flatMap((name) => {
  const folder = `${name}-${versionOf(name)}`;
  const index = readdirSync(registry).find((dir) =>
    existsSync(join(registry, dir, folder)),
  );
  if (!index)
    throw new Error(`${folder} is not in Cargo's registry: build once first`);
  return readdirSync(join(registry, index, folder, "data"))
    .filter((file) => file.endsWith(".rs.data"))
    .map((file) =>
      file
        .replace(".rs.data", "")
        .split("_")
        .map((part) => part[0].toUpperCase() + part.slice(1))
        .join(""),
    );
});

mkdirSync(sources, { recursive: true });
const fetched = (name, url) => {
  const path = join(sources, name);
  if (!existsSync(path))
    execFileSync("curl", ["-sSfL", "-o", path, url], { stdio: "inherit" });
  return path;
};
const cldrZip = fetched(
  `cldr-${cldr}.zip`,
  `https://github.com/unicode-org/cldr-json/releases/download/${cldr}/cldr-${cldr}-json-full.zip`,
);
const icuZip = fetched(
  `icuexport-${icuexport}.zip`,
  `https://github.com/unicode-org/icu/releases/download/release-${icuexport}/icu4x-icuexportdata-${icuexport}.zip`,
);

rmSync(out, { recursive: true, force: true });
execFileSync(
  "icu4x-datagen",
  [
    "--format",
    "baked",
    "--markers",
    ...markers,
    "--locales",
    ...locales,
    "--cldr-root",
    cldrZip,
    "--icuexport-root",
    icuZip,
    "--out",
    out,
  ],
  { stdio: "inherit", env: { ...process.env, RUST_BACKTRACE: "0" } },
);
console.log(`${markers.length} markers for ${locales.join(", ")} in ${out}`);
