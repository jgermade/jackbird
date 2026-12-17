//! jackbird's UI engine run natively (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, D2): the
//! same host for the desktop app, Tauri's phones and the Flutter app, which only draw.
//!
//! The library's engine lives on a thread of its own and owns the state ([`library::LibraryHost`]);
//! the shell hands it what the person did, and every change to the view models goes to the
//! shell's `publish` (Tauri's event, a flutter_rust_bridge stream). Its effects run on a few
//! workers over `jackbird-core` (a folder, read and written), `ureq` (a server's API, the lookup's
//! services) and the shell (whatever only the page or the app can do).

pub mod classify;
pub mod fetch;
#[cfg(feature = "ipod")]
pub mod ipod_root;
pub mod keeping;
pub mod library;
#[cfg(feature = "ipod")]
pub mod rockbox_root;
pub mod scan;
pub mod server_root;
pub mod service;
