//! jackbird's interface as logic and state, drawing nothing (RECORD/2026-12-03.
//! jackbird-rust-ui-engine.WIP.md). The same engine runs natively in the desktop app, Tauri's
//! phones and the Flutter app (`crates/ui-engine-host`), and as WebAssembly in the browser's page
//! (`crates/ui-engine-wasm`).
//!
//! It does no I/O, as the tag crates do none: an input comes in (something the person did, or an
//! effect finished), and the output says which effects a host must run (list a folder, read tags,
//! save them…) and which view models changed ([`library`]). Every interface draws those view models and
//! reports what the person does; none keeps state of its own. A test is a list of inputs, and the
//! requests and patches expected.

pub mod domain;
pub mod library;
mod tag_first;
pub mod text;
pub mod tree;
pub mod wire;

pub use wire::*;
