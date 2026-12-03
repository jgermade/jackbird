//! The UI engine in the app's Rust process (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, D2
//! and P0): the same host as the Flutter app's (`jackbird-ui-engine-host`), started with the app. The
//! page sends what the person does (`engine_dispatch`), asks for every view model when it starts
//! (`engine_snapshot`), and gets every change as the `ui-engine://patch` event. Only the folder
//! dialog is the app's own: the host's effects run over `jackbird-core`.

use jackbird_ui_engine::{Intent, Patch};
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
pub fn engine_dispatch(host: State<'_, Host>, intent: Intent) {
    host.dispatch(intent);
}

/// Every view model as it is, for a page that starts.
#[tauri::command]
pub async fn engine_snapshot(host: State<'_, Host>) -> Result<Vec<Patch>, ()> {
    let host = host.inner().clone();
    tauri::async_runtime::spawn_blocking(move || host.snapshot())
        .await
        .map_err(|_| ())
}
