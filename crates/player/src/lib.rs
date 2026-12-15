//! jackbird's native side on the phones (E6b, RECORD/2026-08-11.musikmatch-rust-migration.WIP.md,
//! 2026-11-11 and after), on Android: Media3's ExoPlayer in a `MediaSessionService` (`android/`),
//! which keeps a queue playing with the app in the background, with its notification and the lock
//! screen's controls; bit-perfect output to a USB DAC; and the folders the person chose in Android's
//! folder picker. The page calls the Kotlin plugin's commands directly (`plugin:jackbird-player|…`).
//! Rust asks it for one thing the page may not: a file of those folders, opened, its descriptor
//! handed over (`open_file`). On the desktop, which has E5's output, and on iOS (E6b's last step), it
//! registers nothing.

use tauri::plugin::{Builder, TauriPlugin};
use tauri::{AppHandle, Runtime};

/// The Kotlin plugin, as Rust reaches it (Android).
#[cfg(target_os = "android")]
struct Plugin<R: Runtime>(tauri::plugin::PluginHandle<R>);

/// The plugin, as the app registers it on a phone.
pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("jackbird-player")
        .setup(|_app, api| {
            #[cfg(target_os = "android")]
            {
                use tauri::Manager;
                let handle = api.register_android_plugin("es.germade.jackbird.player", "PlayerPlugin")?;
                _app.manage(Plugin(handle));
            }
            #[cfg(not(target_os = "android"))]
            let _ = api;
            Ok(())
        })
        .build()
}

/// Calls one of the Kotlin plugin's commands from Rust (`run_mobile_plugin`), blocking until it
/// answers; those Rust alone calls are not among the plugin's permissions, so the page cannot.
#[cfg(target_os = "android")]
fn call<R: Runtime, T: serde::de::DeserializeOwned>(
    app: &AppHandle<R>,
    command: &str,
    args: serde_json::Value,
) -> Result<T, String> {
    use tauri::Manager;
    let plugin = app.try_state::<Plugin<R>>().ok_or("the phone's plugin is not there")?;
    plugin
        .0
        .run_mobile_plugin::<T>(command, args)
        .map_err(|error| error.to_string())
}

/// Opens a file of a folder the person chose (its tree's `content://` address and its path in it),
/// for reading or for writing its tags in place, and gives its descriptor's number: the caller owns
/// the descriptor from then on, and closes it. Android only; blocks until the plugin answers.
pub fn open_file<R: Runtime>(app: &AppHandle<R>, tree: &str, path: &str, write: bool) -> Result<i32, String> {
    #[cfg(target_os = "android")]
    {
        #[derive(serde::Deserialize)]
        struct Opened {
            fd: i32,
        }
        call::<R, Opened>(
            app,
            "folderDetach",
            serde_json::json!({ "tree": tree, "path": path, "write": write }),
        )
        .map(|opened| opened.fd)
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = (app, tree, path, write);
        Err("only on Android".into())
    }
}

/// A new, empty file beside `path` in its folder, for a save whose tags no longer fit (E6b-D9's
/// second part), opened for reading and writing: its path in the tree and its descriptor's number,
/// which the caller owns from then on. Android only.
pub fn open_beside<R: Runtime>(app: &AppHandle<R>, tree: &str, path: &str) -> Result<(String, i32), String> {
    #[cfg(target_os = "android")]
    {
        #[derive(serde::Deserialize)]
        struct Made {
            path: String,
            fd: i32,
        }
        call::<R, Made>(app, "folderBeside", serde_json::json!({ "tree": tree, "path": path }))
            .map(|made| (made.path, made.fd))
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = (app, tree, path);
        Err("only on Android".into())
    }
}

/// Puts the file at `from` (written beside, checked) in the place of the one at `to`. Android only.
pub fn replace_file<R: Runtime>(app: &AppHandle<R>, tree: &str, from: &str, to: &str) -> Result<(), String> {
    #[cfg(target_os = "android")]
    {
        call::<R, serde_json::Value>(
            app,
            "folderReplace",
            serde_json::json!({ "tree": tree, "from": from, "to": to }),
        )
        .map(|_| ())
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = (app, tree, from, to);
        Err("only on Android".into())
    }
}

/// Removes a file of the folder (a file written beside that is not wanted after all). Android only.
pub fn remove_file<R: Runtime>(app: &AppHandle<R>, tree: &str, path: &str) -> Result<(), String> {
    #[cfg(target_os = "android")]
    {
        call::<R, serde_json::Value>(app, "folderDelete", serde_json::json!({ "tree": tree, "path": path })).map(|_| ())
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = (app, tree, path);
        Err("only on Android".into())
    }
}

/// Android's answer to jackbird's own player asking for the USB DAC's mixer ([`mixer`]).
#[derive(Clone, Debug, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Mixed {
    /// The sample taken, by name (`"16-bit"`, `"24-bit"`, `"32-bit"`, `"float"`); none: the song goes
    /// through Android's mixer.
    pub taken: Option<String>,
    /// The device's name ("Android" for the phone's own output).
    pub device: String,
    /// Its id, for the stream to open on (-1: none).
    pub device_id: i32,
    /// Whether it is a USB DAC.
    pub usb: bool,
    /// What it offers bit-perfect, as people read it (empty: none, or no DAC).
    pub offered: String,
}

/// Asks Android for the USB DAC's mixer in the first of `samples` (by name, best first) it offers
/// bit-perfect at `rate` and `channels`; with none, Android's own mixer again (jackbird's own player,
/// M0). Android only; blocks until the plugin answers.
pub fn mixer<R: Runtime>(app: &AppHandle<R>, rate: u32, channels: u16, samples: &[&str]) -> Result<Mixed, String> {
    #[cfg(target_os = "android")]
    {
        call::<R, Mixed>(
            app,
            "mixer",
            serde_json::json!({ "rate": rate, "channels": channels, "samples": samples }),
        )
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = (app, rate, channels, samples);
        Err("only on Android".into())
    }
}

/// The gain jackbird's own player applies while a song goes bit-perfect: the phone's media volume
/// on the DAC (1 at its top). Android only.
pub fn gain<R: Runtime>(app: &AppHandle<R>) -> Result<f32, String> {
    #[cfg(target_os = "android")]
    {
        #[derive(serde::Deserialize)]
        struct Gain {
            gain: f32,
        }
        call::<R, Gain>(app, "gain", serde_json::json!({})).map(|answer| answer.gain)
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = app;
        Err("only on Android".into())
    }
}
