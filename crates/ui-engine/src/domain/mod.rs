//! The interface's pure rules, ported from `src/helpers/` (RECORD/2026-12-03.
//! jackbird-rust-ui-engine.WIP.md, P1): one module per helper, under the same name, each checked
//! against the TypeScript by the shared fixtures (`fixtures/helpers/`, D7). Nothing here does I/O
//! or keeps state; the engine (P2 on) builds on them.

pub mod version;
