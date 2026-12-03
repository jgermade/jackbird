//! The UI engine as the Flutter app reaches it (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md,
//! D2 and P0): the same native host as the desktop app's (`jackbird-ui-engine-host`). Flutter starts
//! it with a stream for the view models' changes and a function that asks the person for a folder
//! (its own dialog); then it sends what the person does. For P0 the wire crosses as its JSON, the
//! same as the webview's (`jackbird_ui_engine::wire`); typed Dart for it is P1's to decide.

use crate::frb_generated::StreamSink;
use flutter_rust_bridge::DartFnFuture;
use jackbird_ui_engine::Intent;
use jackbird_ui_engine_host::{Host, Platform};
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

static HOST: OnceLock<Host> = OnceLock::new();

/// Flutter's folder dialog, called from the host's thread and waited for there.
struct Flutter {
    pick: Box<dyn Fn() -> DartFnFuture<Option<String>> + Send + Sync>,
}

impl Platform for Flutter {
    fn pick_folder(&self) -> Result<Option<PathBuf>, String> {
        // The unattended measure (as the desktop app's): this folder, with no dialog.
        if let Some(folder) = std::env::var_os("JACKBIRD_SPIKE_FOLDER") {
            return Ok(Some(folder.into()));
        }
        Ok(flutter_rust_bridge::for_generated::futures::executor::block_on((self.pick)()).map(PathBuf::from))
    }
}

/// Starts the engine (once): every view model as it is goes to `patches` first, then every change
/// to them, each as the wire's JSON (an array of patches). `pick_folder` asks the person for a
/// folder: its path, or none.
pub fn start_engine(
    patches: StreamSink<String>,
    pick_folder: impl Fn() -> DartFnFuture<Option<String>> + Send + Sync + 'static,
) {
    let platform = Arc::new(Flutter {
        pick: Box::new(pick_folder),
    });
    let first = patches.clone();
    let host = HOST.get_or_init(|| {
        Host::start(platform, move |changed| {
            if let Ok(json) = serde_json::to_string(&changed) {
                let _ = patches.add(json);
            }
        })
    });
    if let Ok(json) = serde_json::to_string(&host.snapshot()) {
        let _ = first.add(json);
    }
}

/// Something the person did, as the wire's JSON (`Intent`).
pub fn dispatch(intent: String) -> Result<(), String> {
    let intent: Intent = serde_json::from_str(&intent).map_err(|error| error.to_string())?;
    HOST.get().ok_or("the engine is not started")?.dispatch(intent);
    Ok(())
}

/// Every view model as it is, as the wire's JSON (an array of patches).
pub fn snapshot() -> Result<String, String> {
    let host = HOST.get().ok_or("the engine is not started")?;
    serde_json::to_string(&host.snapshot()).map_err(|error| error.to_string())
}

/// flutter_rust_bridge's set-up, run when the library loads.
#[flutter_rust_bridge::frb(init)]
pub fn init_app() {
    flutter_rust_bridge::setup_default_user_utils();
}
