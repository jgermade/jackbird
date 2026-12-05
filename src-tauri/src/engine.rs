//! The UI engine in the app's Rust process (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, D2
//! and P0): the same host as the Flutter app's (`jackbird-ui-engine-host`), started with the app. The
//! page sends what the person does (`engine_dispatch`), asks for every view model when it starts
//! (`engine_snapshot`), and gets every change as the `ui-engine://patch` event. Only the folder
//! dialog is the app's own: the host's effects run over `jackbird-core`.
//!
//! The library's engine (P2, step 7) runs here too (`library_input`): a desktop folder's effects
//! natively, every other root's handed to the page (`src/lib/ui-engine/library.ts`).

use crate::Roots;
use jackbird_api::Failure;
use jackbird_ui_engine::Patch;
use jackbird_ui_engine_host::library::{LibraryHost, Sent};
use jackbird_ui_engine_host::{Host, Platform};
use std::path::PathBuf;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, State};

/// The event the view models' changes go out as.
pub const PATCH_EVENT: &str = "ui-engine://patch";

/// What only the app can do for the host.
struct App(#[cfg_attr(mobile, allow(dead_code))] AppHandle);

impl Platform for App {
    /// The system's folder dialog. Phones have none: Android's folder picker joins in P2.
    fn pick_folder(&self) -> Result<Option<PathBuf>, String> {
        // The spike's unattended measure (`JACKBIRD_SPIKE_FOLDER`): this folder, with no dialog.
        if let Some(folder) = std::env::var_os("JACKBIRD_SPIKE_FOLDER") {
            return Ok(Some(folder.into()));
        }
        #[cfg(desktop)]
        {
            use tauri_plugin_dialog::DialogExt;
            let Some(picked) = self.0.dialog().file().blocking_pick_folder() else {
                return Ok(None);
            };
            picked.into_path().map(Some).map_err(|error| error.to_string())
        }
        #[cfg(mobile)]
        Err("a phone has no folder dialog yet (P2)".into())
    }
}

/// Starts the engine, its changes sent to every window.
pub fn start(app: &AppHandle) -> Host {
    let events = app.clone();
    Host::start(Arc::new(App(app.clone())), move |patches: Vec<Patch>| {
        let _ = events.emit(PATCH_EVENT, patches);
    })
}

/// Something the person did.
#[tauri::command]
pub fn engine_dispatch(host: State<'_, Host>, intent: String) -> Result<(), String> {
    host.dispatch(read(&intent)?);
    Ok(())
}

/// Every view model as it is, for a page that starts.
#[tauri::command]
pub async fn engine_snapshot(host: State<'_, Host>) -> Result<Vec<Patch>, ()> {
    let host = host.inner().clone();
    tauri::async_runtime::spawn_blocking(move || host.snapshot())
        .await
        .map_err(|_| ())
}

/// The event the library's outputs that native effects give go out as (P2, step 7).
pub const LIBRARY_EVENT: &str = "ui-engine://library";

/// Starts the library's engine, what its native effects give sent to every window.
pub fn start_library(app: &AppHandle) -> LibraryHost {
    let events = app.clone();
    LibraryHost::start(move |sent: Sent| {
        let _ = events.emit(LIBRARY_EVENT, sent);
    })
}

/// One input to the library's engine (an intent, or an effect the page ran), and what it gives at
/// once. Not `async`: the inputs are taken in the order they are sent.
#[tauri::command]
pub fn library_input(host: State<'_, LibraryHost>, input: String) -> Result<Sent, String> {
    Ok(host.input(read(&input)?))
}

/// An input as the page wrote it: its text, read here so its objects keep their keys' order (the
/// engine reads each `type` first, `crates/ui-engine/src/tag_first.rs`; a command's arguments
/// read as a JSON value would sort them).
fn read<T: serde::de::DeserializeOwned>(text: &str) -> Result<T, String> {
    serde_json::from_str(text).map_err(|error| error.to_string())
}

/// An empty library, for a page that starts.
#[tauri::command]
pub fn library_reset(host: State<'_, LibraryHost>) {
    host.reset();
}

/// A root's effects run natively: it is this open folder (opened by `pick_folder` or `open_root`).
#[tauri::command]
pub fn library_native(
    host: State<'_, LibraryHost>,
    roots: State<'_, Roots>,
    id: String,
    path: String,
) -> Result<(), Failure> {
    let root = crate::root_of(&roots, &path)?;
    host.native(id, root);
    Ok(())
}

/// Whether the folders' `.meta/` may be written (a listener may not: S3).
#[tauri::command]
pub fn library_may_write(host: State<'_, LibraryHost>, may: bool) {
    host.may_write(may);
}

/// The session's token the page keeps for a server (none: no session there): the requests the
/// engine makes of that server natively send it.
#[tauri::command]
pub fn library_token(host: State<'_, LibraryHost>, server: String, token: Option<String>) {
    host.token(&server, token);
}
