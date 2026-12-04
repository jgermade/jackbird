# Shared fixtures of the helpers

The cases of the pure helpers that exist in both TypeScript (`src/helpers/`) and Rust
(`crates/ui-engine/src/domain/`) while the interface's logic moves to the UI engine
(RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, D7). Both suites run every file here:
`src/helpers/fixtures.test.ts` (`npm test`) and `crates/ui-engine/tests/fixtures.rs`
(`cargo test -p jackbird-ui-engine`), so the two languages cannot drift.

One file per module, named as it:

```json
{
  "module": "version",
  "cases": [
    { "name": "what it shows", "fn": "isNewerVersion", "calls": [[["0.1.10", "0.1.9"], true]] }
  ]
}
```

- `fn` is the TypeScript export's name; the Rust runner maps it to its function.
- `"throws": true` on a case: each call must throw in TypeScript and return an error in Rust
  (its expected value is `null`).
- Each call is `[arguments, expected]`. An argument left out (`undefined`, a default) is left off
  the end of the list; `null` is `null`. In a result, `undefined` and `null` are the same, and so
  are an object's field that is `null` and one that is missing, and 30 and 30.0.
- An argument `{ "$date": "2026-11-25T15:00:00Z" }` is that `Date` in TypeScript, its milliseconds
  since 1970 in Rust; `{ "$bytes": "<base64>" }` is those bytes (`Uint8Array`, `Vec<u8>`), at any
  depth (a cover's `data`); a result's bytes are written the same.
- `node scripts/record-fixtures.mjs <module>` writes a module's fixture from its TypeScript tests:
  every call JSON can carry, under its test's name, with the result the TypeScript gave.
- A function that takes a closure, a random source or a clock keeps its tests in each language,
  written the same (beside the module, as before).
- A function named here that a side lacks fails that side's runner.
- Once the engine has taken a helper over and its TypeScript is deleted, its cases move to
  `crates/ui-engine/tests/fixtures/<module>.json` (the same format), run only by the Rust runner
  (P2 step 8).
