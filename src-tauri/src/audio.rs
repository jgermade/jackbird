//! The native output (E5, RECORD/2026-08-11.musikmatch-rust-migration.WIP.md, 2026-11-09 19:37
//! and after): `jackbird-audio`'s player behind commands, playing files of the open roots by their
//! path, and its events sent to the interface as `audio` events. The interface's side is
//! `src/lib/native-audio.ts`; on the desktop it falls back to the webview's `<audio>` for a song the
//! player cannot play.
//!
//! On an Android phone it is jackbird's own player (`own.rs`, through AAudio, bit-perfect to a USB
//! DAC), chosen in place of Media3's by "jackbird's own player": a phone folder's songs by their
//! tree and path, a server's by their URL, downloaded as they play; it falls back to Media3's.

use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};

use jackbird_api::{Failure, failure};
use jackbird_audio::{Player, Settings, Status, Transition};
use serde::Serialize;
use tauri::{AppHandle, Emitter, State};

use crate::Roots;

/// The player, made when the app starts (nothing is opened until a song plays); on a phone, its
/// mixer too, for what the DAC offers.
pub struct Audio {
    player: Player,
    /// The songs asked for, each by its turn: one that took long to come is let go when another
    /// was asked for since.
    turns: Mutex<Turns>,
    #[cfg(target_os = "android")]
    mixer: std::sync::Arc<crate::own::Asked>,
}

/// The turn of the last song asked for to play, and of the last one asked for to follow it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Turns {
    load: u64,
    next: u64,
}

impl Turns {
    /// A song to play is asked for, or the music stopped: what was asked to follow goes too.
    fn load(&mut self) -> Turns {
        self.load += 1;
        self.next()
    }

    /// A song to follow is asked for, or none is to.
    fn next(&mut self) -> Turns {
        self.next += 1;
        *self
    }
}

impl Audio {
    fn turns(&self) -> MutexGuard<'_, Turns> {
        self.turns.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A player whose events go to the interface.
    #[cfg(desktop)]
    pub fn start(app: AppHandle) -> Audio {
        use jackbird_audio::{DeviceOutput, Output};
        let outputs = Box::new(|settings: &Settings| Box::new(DeviceOutput::new(settings)) as Box<dyn Output>);
        Audio {
            player: Player::new(outputs, Settings::default(), move |event| {
                let _ = app.emit("audio", event);
            }),
            turns: Mutex::default(),
        }
    }

    /// The phone's own player, whose events go to the interface: a song bit-perfect but for the
    /// phone's volume (below its top) is said as "volume", as Media3's player says it.
    #[cfg(target_os = "android")]
    pub fn start(app: AppHandle) -> Audio {
        let (outputs, mixer, gain) = crate::own::outputs(&app);
        let open = crate::own::opener(&app);
        let player = Player::opening(
            outputs,
            Settings::default(),
            move |event| {
                let mut said = serde_json::to_value(&event).unwrap_or_default();
                if said["route"]["fidelity"] == "bit-perfect" && gain.get() < 1.0 {
                    said["route"]["fidelity"] = "volume".into();
                }
                let _ = app.emit("audio", said);
            },
            open,
        );
        Audio {
            player,
            turns: Mutex::default(),
            mixer,
        }
    }
}

/// A song's extension from its media URL: its `path`'s (a server's `…/media?…&path=…`), for the
/// decoder to know it; none when it has none.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub(crate) fn extension_of(url: &str) -> Option<String> {
    let query = url.split_once('?')?.1;
    let path = query.split('&').find_map(|pair| pair.strip_prefix("path="))?;
    let extension = path.rsplit_once('.')?.1;
    let extension: String = extension.chars().take_while(char::is_ascii_alphanumeric).collect();
    (!extension.is_empty() && extension.len() <= 5).then(|| extension.to_ascii_lowercase())
}

/// A file under a root: one the app opened, or a folder of its own service (S2), on this machine
/// too, which the app may open as it reopens its session's folders. On a phone, a folder from
/// Android's picker (its tree's `content://` address), opened by the plugin as it plays.
fn file(roots: &State<'_, Roots>, root: &str, path: &str) -> Result<PathBuf, Failure> {
    #[cfg(target_os = "android")]
    if root.starts_with("content://") {
        return Ok(crate::own::in_tree(root, path));
    }
    let root = match crate::root_of(roots, root) {
        Ok(root) => root,
        Err(_) => jackbird_core::Root::open(root).map_err(Failure::from)?,
    };
    root.resolve(path).map_err(Failure::from)
}

/// A song as the player opens it: a file of a root, or (on a phone) a server's song by its URL,
/// downloading from then on.
async fn song(
    app: &AppHandle,
    roots: &State<'_, Roots>,
    root: Option<String>,
    path: Option<String>,
    url: Option<String>,
    key: &str,
) -> Result<PathBuf, Failure> {
    if let (Some(root), Some(path)) = (root, path) {
        return file(roots, &root, &path);
    }
    let Some(url) = url else {
        return Err(failure("invalid", "neither a file nor an address"));
    };
    #[cfg(target_os = "android")]
    {
        let (app, key) = (app.clone(), key.to_string());
        tauri::async_runtime::spawn_blocking(move || crate::own::fetched(&app, &url, &key))
            .await
            .map_err(|error| failure("io", error.to_string()))?
            .map_err(|error| failure("io", error))
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = (app, url, key);
        Err(failure("invalid", "a song by its address plays only on a phone"))
    }
}

/// The devices to choose from.
#[cfg(desktop)]
#[tauri::command]
pub async fn audio_devices() -> Result<Vec<jackbird_audio::DeviceInfo>, Failure> {
    tauri::async_runtime::spawn_blocking(jackbird_audio::devices)
        .await
        .map_err(|error| failure("io", error.to_string()))
}

/// What the USB DAC offers bit-perfect, as Android last said (empty: none, no DAC, or not a phone).
#[tauri::command]
pub fn audio_offers(audio: State<'_, Audio>) -> String {
    #[cfg(target_os = "android")]
    return audio.mixer.offered();
    #[cfg(not(target_os = "android"))]
    {
        let _ = audio;
        String::new()
    }
}

/// The output's mode and device.
#[tauri::command]
pub fn audio_configure(audio: State<'_, Audio>, settings: Settings) {
    audio.player.configure(settings);
}

/// How one song follows another: as now, gapless, or crossfaded.
#[tauri::command]
pub fn audio_transition(audio: State<'_, Audio>, transition: Transition) {
    audio.player.set_transition(transition);
}

/// Plays a file of an open root (the interface's `key` for it) from `at` seconds, or loads it
/// paused; on a phone, a server's song by its `url`.
#[allow(clippy::too_many_arguments)]
#[tauri::command]
pub async fn audio_load(
    app: AppHandle,
    audio: State<'_, Audio>,
    roots: State<'_, Roots>,
    root: Option<String>,
    path: Option<String>,
    url: Option<String>,
    key: String,
    at: f64,
    play: bool,
) -> Result<(), Failure> {
    let turn = audio.turns().load();
    let file = song(&app, &roots, root, path, url, &key).await?;
    // Another song was asked for while this one came (a server's, slow to answer): that one plays.
    let turns = audio.turns();
    if turns.load == turn.load {
        audio.player.load(&file, &key, at, play);
    }
    Ok(())
}

/// The song after it (no key: the queue ends there).
#[tauri::command]
pub async fn audio_next(
    app: AppHandle,
    audio: State<'_, Audio>,
    roots: State<'_, Roots>,
    root: Option<String>,
    path: Option<String>,
    url: Option<String>,
    key: Option<String>,
) -> Result<(), Failure> {
    let turn = audio.turns().next();
    match key {
        Some(key) => {
            let file = song(&app, &roots, root, path, url, &key).await?;
            let turns = audio.turns();
            if *turns == turn {
                audio.player.set_next(Some((&file, &key)));
            }
        }
        None => audio.player.set_next(None),
    }
    Ok(())
}

#[tauri::command]
pub fn audio_play(audio: State<'_, Audio>) {
    audio.player.play();
}

#[tauri::command]
pub fn audio_pause(audio: State<'_, Audio>) {
    audio.player.pause();
}

#[tauri::command]
pub fn audio_seek(audio: State<'_, Audio>, seconds: f64) {
    audio.player.seek(seconds);
}

#[tauri::command]
pub fn audio_stop(audio: State<'_, Audio>) {
    audio.turns().load();
    audio.player.stop();
}

#[tauri::command]
pub fn audio_status(audio: State<'_, Audio>) -> Status {
    audio.player.status()
}

/// The spectrum's bins and the rate they were taken at.
#[derive(Serialize)]
pub struct SpectrumJson {
    bins: Vec<u8>,
    rate: u32,
}

#[tauri::command]
pub fn audio_spectrum(audio: State<'_, Audio>) -> Option<SpectrumJson> {
    audio.player.spectrum().map(|(bins, rate)| SpectrumJson { bins, rate })
}

#[cfg(test)]
mod tests {
    use super::{Turns, extension_of};

    #[test]
    fn a_song_slow_to_come_gives_its_turn_to_one_asked_for_since() {
        let mut turns = Turns::default();
        let (one, after_one) = (turns.load(), turns.next());
        assert_eq!((turns.load, turns), (one.load, after_one));
        // Another to follow: the one playing keeps its turn.
        turns.next();
        assert!(turns.load == one.load && turns != after_one);
        // Another to play, or a stop: neither does.
        let after = turns.next();
        turns.load();
        assert!(turns.load != one.load && turns != after);
    }

    #[test]
    fn a_songs_extension_is_its_paths() {
        assert_eq!(
            extension_of("https://a/api/media?root=r&path=Jazz%2FSo%20What.FLAC&t=x").as_deref(),
            Some("flac")
        );
        assert_eq!(
            extension_of("https://a/api/library/media?path=A%2FB.m4a").as_deref(),
            Some("m4a")
        );
        assert_eq!(
            extension_of("https://a/api/media?root=r&path=Jazz%2FNo%20extension"),
            None
        );
        assert_eq!(extension_of("https://a/song.mp3"), None);
    }
}
