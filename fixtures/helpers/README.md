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
- Each call is `[arguments, expected]`. `null` stands for `null` and `undefined` alike, and an
  object's field that is `null` or missing is the same.
- A function that takes a closure, a random source or a clock keeps its tests in each language,
  written the same (beside the module, as before).
- A function named here that a side lacks fails that side's runner.
