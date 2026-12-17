//! The library's engine in the app's Rust process (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md,
//! D2 and P2 step 7): the same host as the Flutter app's (`jackbird-ui-engine-host`), started with
//! the app. The page sends its inputs (`library_input`): a desktop folder's effects run natively,
//! every other root's are handed to the page (`src/lib/ui-engine/library.ts`), and what the native
//! effects give goes out as the `ui-engine://library` event.

use crate::Roots;
use jackbird_api::Failure;
use jackbird_ui_engine_host::library::{LibraryHost, Sent};
use tauri::{AppHandle, Emitter, State};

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

/// Whether the phone charges (the plugin's `charging`, as the page hears it; none: not known): a
/// phone classifies its folders' songs only while it charges, unless the person says otherwise.
#[tauri::command]
pub fn library_charging(host: State<'_, LibraryHost>, charging: Option<bool>) {
    host.charging(charging);
}

/// The session's token the page keeps for a server (none: no session there): the requests the
/// engine makes of that server natively send it.
#[tauri::command]
pub fn library_token(host: State<'_, LibraryHost>, server: String, token: Option<String>) {
    host.token(&server, token);
}
