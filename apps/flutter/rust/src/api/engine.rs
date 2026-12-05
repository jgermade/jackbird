//! The UI engine as the Flutter app reaches it (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md,
//! D2 and P0): the same native host as the desktop app's (`jackbird-ui-engine-host`). Flutter starts
//! it with a stream for the view models' changes and a function that asks the person for a folder
//! (its own dialog); then it sends what the person does. The wire's types cross as they are
//! (`jackbird_ui_engine::wire`): flutter_rust_bridge generates their Dart classes from the engine's
//! crate itself, so no JSON crosses here (P1; the webview and the wasm keep the wire's JSON).

use crate::frb_generated::StreamSink;
use flutter_rust_bridge::DartFnFuture;
use jackbird_ui_engine::{Intent, Patch};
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
/// to them. `pick_folder` asks the person for a folder: its path, or none.
pub fn start_engine(
    patches: StreamSink<Vec<Patch>>,
    pick_folder: impl Fn() -> DartFnFuture<Option<String>> + Send + Sync + 'static,
) {
    let platform = Arc::new(Flutter {
        pick: Box::new(pick_folder),
    });
    let first = patches.clone();
    let host = HOST.get_or_init(|| {
        Host::start(platform, move |changed| {
            let _ = patches.add(changed);
        })
    });
    let _ = first.add(host.snapshot());
}

/// Something the person did.
pub fn dispatch(intent: Intent) -> Result<(), String> {
    HOST.get().ok_or("the engine is not started")?.dispatch(intent);
    Ok(())
}

/// Every view model as it is.
pub fn snapshot() -> Result<Vec<Patch>, String> {
    Ok(HOST.get().ok_or("the engine is not started")?.snapshot())
}

/// flutter_rust_bridge's set-up, run when the library loads.
#[flutter_rust_bridge::frb(init)]
pub fn init_app() {
    flutter_rust_bridge::setup_default_user_utils();
}
