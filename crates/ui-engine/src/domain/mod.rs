//! The interface's pure rules, ported from `src/helpers/` (RECORD/2026-12-03.
//! jackbird-rust-ui-engine.WIP.md, P1): one module per helper, under the same name, each checked
//! against the TypeScript by the shared fixtures (`fixtures/helpers/`, D7). Nothing here does I/O
//! or keeps state; the engine (P2 on) builds on them.

pub mod folders;
pub mod follow;
pub mod formats;
pub mod js;
pub mod levels;
pub mod meta_in;
pub mod metadata;
pub mod namediff;
pub mod order;
pub mod plays;
pub mod quarantine;
pub mod roles;
pub mod samples;
pub mod scope;
pub mod selection;
pub mod shown_views;
pub mod split;
pub mod stream_info;
pub mod track_id;
pub mod transition;
pub mod types;
pub mod version;
