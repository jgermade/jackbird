#!/usr/bin/env node
// Records a helper's shared fixture (fixtures/helpers/<module>.json, RECORD/2026-12-03.
// jackbird-rust-ui-engine.WIP.md, D7) from its TypeScript tests: they run with the module's exported
// functions wrapped, and every call they make whose arguments and result JSON can carry is kept,
// under the name of the test that made it, with the result the TypeScript gave. A call JSON cannot
// carry (a closure, NaN, a Set, a class) is not kept, and the script says which functions had one:
// those cases stay in the module's .test.ts. Calls the module makes to itself are not kept.
//
//   node scripts/record-fixtures.mjs <module> [<module>…]
//
// It writes the fixture whole: the cases added by hand to one are lost, so record before adding.

import { register } from "node:module";
import { writeFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { run } from "node:test";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const modules = process.argv.slice(2);
if (modules.length === 0) {
  console.error("usage: node scripts/record-fixtures.mjs <module> [<module>…]");
  process.exit(2);
}

// The hooks: each module named is loaded with its exported functions wrapped by `globalThis.__record`;
// `node:test` is loaded through a shim that names the test running (`globalThis.__test`).
const hooks = `
const targets = new Set(${JSON.stringify(modules.map((name) => pathToFileURL(resolve(root, "src/helpers", `${name}.ts`)).href))});
export async function resolve(specifier, context, next) {
  if (specifier === "node:test" && !context.parentURL?.startsWith("data:")) {
    return { url: "data:text/javascript," + encodeURIComponent(${JSON.stringify(SHIM())}), shortCircuit: true };
  }
  return next(specifier, context);
}
export async function load(url, context, next) {
  const loaded = await next(url, context);
  if (!targets.has(url)) return loaded;
  const module = url.split("/").pop().replace(/\\.ts$/, "");
  let source = String(loaded.source);
  const names = [];
  source = source.replace(/^export (async )?function (\\w+)/gm, (_, async, name) => {
    names.push(name);
    return (async ?? "") + "function " + name;
  });
  source += "\\nexport { " + names.map((name) => "__wrapped_" + name + " as " + name).join(", ") + " };\\n";
  source += names.map((name) => "const __wrapped_" + name + " = globalThis.__record(" + JSON.stringify(module) + ", " + JSON.stringify(name) + ", " + name + ");").join("\\n");
  return { ...loaded, source };
}
`;

function SHIM() {
  return `
import * as real from "node:test";
const named = (make) => (name, ...rest) => {
  const body = rest.find((part) => typeof part === "function");
  if (!body) return make(name, ...rest);
  const options = rest.find((part) => typeof part === "object");
  const wrapped = function (...args) {
    const before = globalThis.__test;
    globalThis.__test = [before && before.suite, name].filter(Boolean).join(": ");
    try { return body.apply(this, args); } finally { globalThis.__test = before; }
  };
  return options ? make(name, options, wrapped) : make(name, wrapped);
};
const suite = (make) => (name, ...rest) => {
  const body = rest.find((part) => typeof part === "function");
  const options = rest.find((part) => typeof part === "object");
  const wrapped = function (...args) {
    const before = globalThis.__test;
    globalThis.__test = { suite: [before && before.suite, name].filter(Boolean).join(": ") };
    try { return body.apply(this, args); } finally { globalThis.__test = before; }
  };
  return options ? make(name, options, wrapped) : make(name, wrapped);
};
export const it = named(real.it);
export const test = named(real.test);
export const describe = suite(real.describe);
export const before = real.before, after = real.after, beforeEach = real.beforeEach, afterEach = real.afterEach, mock = real.mock;
export default real.default;
`;
}

/** A value as JSON carries it, or `undefined` when it cannot be (a closure, NaN, a Set, a class…). */
function carried(value, inArray = false) {
  if (value === undefined) return inArray ? undefined : null;
  if (value === null || typeof value === "string" || typeof value === "boolean") return value;
  if (typeof value === "number") return Number.isFinite(value) && !Object.is(value, -0) ? value : undefined;
  if (value instanceof Uint8Array) return { $bytes: Buffer.from(value).toString("base64") };
  if (value instanceof Date) return Number.isNaN(value.getTime()) ? undefined : { $date: value.toISOString() };
  if (Array.isArray(value)) {
    const out = [];
    for (const item of value) {
      const kept = carried(item, true);
      if (kept === undefined) return undefined;
      out.push(kept);
    }
    return out;
  }
  if (typeof value === "object" && Object.getPrototypeOf(value) === Object.prototype) {
    const out = {};
    for (const [key, field] of Object.entries(value)) {
      if (field === undefined) continue;
      const kept = carried(field);
      if (kept === undefined) return undefined;
      out[key] = kept;
    }
    return out;
  }
  return undefined;
}

const cases = new Map(); // module → Map(name + fn → case)
const uncarried = new Map(); // module → Set(fn)
let depth = 0;

globalThis.__record = (module, fn, original) =>
  function (...args) {
    if (depth > 0) return original.apply(this, args);
    const given = carried(args);
    depth += 1;
    let result;
    let threw = false;
    try {
      result = original.apply(this, args);
    } catch (error) {
      threw = true;
      throw error;
    } finally {
      depth -= 1;
      const got = threw ? null : carried(result);
      const test = typeof globalThis.__test === "string" ? globalThis.__test : "";
      if (given === undefined || got === undefined || (result && typeof result.then === "function")) {
        if (!uncarried.has(module)) uncarried.set(module, new Set());
        uncarried.get(module).add(fn);
      } else {
        // Trailing `undefined`s are arguments left out.
        while (given.length > 0 && args[given.length - 1] === undefined) given.pop();
        if (!cases.has(module)) cases.set(module, new Map());
        const key = `${test}\u0000${fn}\u0000${threw}`;
        const byKey = cases.get(module);
        if (!byKey.has(key)) byKey.set(key, { name: test || "recorded", fn, ...(threw ? { throws: true } : {}), calls: [] });
        const calls = byKey.get(key).calls;
        const call = [given, got];
        if (!calls.some((one) => JSON.stringify(one) === JSON.stringify(call))) calls.push(call);
      }
    }
    return result;
  };

register("data:text/javascript," + encodeURIComponent(hooks), import.meta.url);

const files = modules.map((name) => resolve(root, "src/helpers", `${name}.test.ts`));
let failed = 0;
const stream = run({ files, isolation: "none" });
stream.on("test:fail", (event) => {
  if (event.details?.type !== "suite") {
    failed += 1;
    console.error(`failed: ${event.name}: ${event.details?.error?.message ?? ""}`);
  }
});
for await (const _ of stream);

if (failed > 0) {
  console.error(`record-fixtures: ${failed} tests failed; nothing written`);
  process.exit(1);
}
for (const module of modules) {
  const recorded = [...(cases.get(module)?.values() ?? [])];
  const path = resolve(root, "fixtures/helpers", `${module}.json`);
  writeFileSync(path, JSON.stringify({ module, cases: recorded }, null, 2) + "\n");
  const calls = recorded.reduce((total, one) => total + one.calls.length, 0);
  const left = [...(uncarried.get(module) ?? [])];
  console.log(`${module}: ${recorded.length} cases, ${calls} calls${left.length ? `; not carried by JSON, keep in the .test.ts: ${left.join(", ")}` : ""}`);
}
