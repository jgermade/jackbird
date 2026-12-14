# jackbird drawn with Makepad

M1's small app: a folder chosen with the system's picker, its songs counted by `crates/core`. A trial, beside the
web, desktop and Flutter apps; the plan is in
[the roadmap](../../ROADMAP/2026-12-03/jackbird-rust-ui-engine.md).

```sh
cd apps/makepad
cargo run
JACKBIRD_FOLDER=../../fixtures/tags cargo run   # a folder read as it starts
cargo test
```

It is a workspace of its own, so the repository's checks and `Cargo.lock` leave it out. Makepad comes from
[jackbird's fork](https://github.com/jgermade/makepad/tree/jackbird), by commit (`rev` in `Cargo.toml`): its `main` of
2026-12-02 and four pull requests it has open.
