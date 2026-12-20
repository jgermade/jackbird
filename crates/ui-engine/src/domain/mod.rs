//! The interface's pure rules, ported from `src/helpers/` (RECORD/2026-12-03.
//! jackbird-rust-ui-engine.WIP.md, P1): one module per helper, under the same name, each checked
//! against the TypeScript by the shared fixtures (`fixtures/helpers/`, D7). Nothing here does I/O
//! or keeps state; the engine (P2 on) builds on them.

pub mod albums;
pub mod alike;
pub mod bpm;
pub mod cover;
pub mod drop;
pub mod duplicates;
pub mod filters;
pub mod folders;
pub mod follow;
pub mod format;
pub mod formats;
pub mod ipod;
pub mod js;
pub mod levels;
pub mod lists;
pub mod lookup;
pub mod m3u;
pub mod machine;
pub mod meta_in;
pub mod metadata;
pub mod namediff;
pub mod order;
pub mod output;
pub mod playlists;
pub mod plays;
pub mod quarantine;
pub mod queue;
pub mod radio;
pub mod rename;
pub mod roles;
pub mod samples;
pub mod scope;
pub mod search;
pub mod selection;
pub mod session;
pub mod shown_views;
pub mod snapshot;
pub mod spectrum;
pub mod split;
pub mod stream_info;
pub mod suggest;
pub mod track_facts;
pub mod track_id;
pub mod tracks;
pub mod transition;
pub mod tree;
pub mod types;
pub mod version;
pub mod views;
