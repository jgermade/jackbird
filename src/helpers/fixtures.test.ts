// The shared fixtures (fixtures/helpers/*.json, RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, D7):
// every case run against the TypeScript helper it names. crates/ui-engine/tests/fixtures.rs runs the
// same files against the Rust ones, so the two cannot drift. See fixtures/helpers/README.md.

import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { describe, it } from "node:test";

type Fixture = {
  module: string;
  cases: { name: string; fn: string; throws?: boolean; calls: [unknown[], unknown][] }[];
};

const folder = new URL("../../fixtures/helpers/", import.meta.url);

/** `undefined` as `null`, an object's `null` or missing fields alike (dropped), and bytes as `{ $bytes }`, as JSON has them. */
export function normal(value: unknown): unknown {
  if (value === undefined || value === null) return null;
  if (value instanceof Uint8Array) return { $bytes: Buffer.from(value).toString("base64") };
  if (Array.isArray(value)) return value.map(normal);
  if (typeof value === "object") {
    const out: Record<string, unknown> = {};
    for (const [key, field] of Object.entries(value)) {
      const kept = normal(field);
      if (kept !== null) out[key] = kept;
    }
    return out;
  }
  return value;
}

/** An argument as the function takes it, at any depth: `{ "$date": iso }` is that `Date`, `{ "$bytes": base64 }` those bytes. */
function argument(value: unknown): unknown {
  if (Array.isArray(value)) return value.map(argument);
  if (value === null || typeof value !== "object") return value;
  if (Object.keys(value).length === 1) {
    if ("$date" in value) return new Date(String((value as { $date: unknown }).$date));
    if ("$bytes" in value) return new Uint8Array(Buffer.from(String((value as { $bytes: unknown }).$bytes), "base64"));
  }
  return Object.fromEntries(Object.entries(value).map(([key, field]) => [key, argument(field)]));
}

const files = readdirSync(folder).filter((name) => name.endsWith(".json")).sort();

describe("the shared fixtures", () => {
  it("are there", () => assert.ok(files.length > 0));

  for (const file of files) {
    const fixture = JSON.parse(readFileSync(new URL(file, folder), "utf8")) as Fixture;
    describe(fixture.module, () => {
      it("is named as its file", () => assert.equal(`${fixture.module}.json`, file));
      for (const testCase of fixture.cases) {
        it(`${testCase.fn}: ${testCase.name}`, async () => {
          const module = (await import(`./${fixture.module}.ts`)) as Record<string, unknown>;
          const fn = module[testCase.fn];
          assert.equal(typeof fn, "function", `${fixture.module}.${testCase.fn} is not exported`);
          for (const [args, expected] of testCase.calls) {
            const call = () => (fn as (...args: unknown[]) => unknown)(...args.map(argument));
            const named = `${testCase.fn}(${JSON.stringify(args).slice(1, -1)})`;
            if (testCase.throws) assert.throws(call, named);
            else assert.deepEqual(normal(call()), normal(expected), named);
          }
        });
      }
    });
  }
});

describe("normal", () => {
  it("drops null and undefined fields, deeply", () => {
    assert.deepEqual(normal({ a: undefined, b: null, c: [undefined, { d: null, e: 1 }] }), { c: [null, { e: 1 }] });
  });

  it("writes bytes as the fixtures do", () => {
    assert.deepEqual(normal({ data: new Uint8Array([1, 2]) }), { data: { $bytes: "AQI=" } });
  });
});
