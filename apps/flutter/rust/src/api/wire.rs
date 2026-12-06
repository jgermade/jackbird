//! The wire's text as Dart sees it (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, P1):
//! flutter_rust_bridge's mirror of `jackbird_ui_engine::Text`, from which it generates the Dart
//! class. The bridge cannot read the engine's crate for it: it makes every type with fields from
//! another crate opaque. It cannot drift: the generated code builds and takes apart the type field
//! by field, so a field that differs from the engine's fails to compile. (P0's slice mirrored the
//! old engine's intents and view models here too; they went with it in P6. The library's are
//! `library_wire.rs`.)

#![allow(dead_code, non_camel_case_types, missing_docs)]

use flutter_rust_bridge::frb;
use std::collections::HashMap;

pub use jackbird_ui_engine::Text;

/// A text by its key in the catalogues, and its parameters.
#[frb(mirror(Text))]
pub struct _Text {
    /// The key (`locales/en.json`).
    pub key: String,
    /// The count, for a counted text (its `.one` and `.other` forms).
    pub n: Option<u32>,
    /// The `{placeholders}`.
    pub params: HashMap<String, String>,
    /// The `{placeholders}` filled with texts of their own, said first.
    pub texts: HashMap<String, Text>,
}
