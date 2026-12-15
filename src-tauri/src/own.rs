//! jackbird's own player on an Android phone (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md,
//! 2026-12-15): `jackbird-audio`'s `Player`, as the desktop app plays (`audio.rs`), through its phone
//! output (AAudio, `crates/aaudio`) in place of Media3's, as the Flutter app's own player does
//! (`apps/flutter/rust/src/own.rs`, M0). "Bit-perfect to a USB DAC" is its exclusive mode.
//!
//! - **The mixer**: before each opening, the output asks for the USB DAC's mixer in the song's
//!   format; the plugin asks Android (`BitPerfect.mixerFor`, the plugin's `mixer`, Rust alone).
//! - **The volume**: while a song goes bit-perfect Android applies none, so the output applies the
//!   phone's, read from the plugin (`gain`) a few times a second while it does.
//! - **The files**: a phone folder's song is opened by the plugin and its descriptor handed over
//!   (`open_file`, as its tags are read); a server's song is downloaded where the app keeps its
//!   cache and played from its file as it comes (`jackbird_audio::coming`).

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use jackbird_audio::phone::{Gain, Mixer, MixerAnswer, PhoneOutput};
use jackbird_audio::{DeviceSample, Mode, Output, Outputs, Settings, Source};
use tauri::{AppHandle, Manager};

/// How often the phone's volume is read while a song goes bit-perfect.
const VOLUME_EVERY: Duration = Duration::from_millis(300);
/// How many downloaded songs are kept (the one playing and those ahead are never let go).
const KEPT: usize = 6;

fn held<T>(lock: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// A sample's name, as the plugin's `BitPerfect.encodingOf` takes it.
fn name(sample: DeviceSample) -> &'static str {
    match sample {
        DeviceSample::I16 => "16-bit",
        DeviceSample::I24Packed | DeviceSample::I24 | DeviceSample::I24High => "24-bit",
        DeviceSample::I32 => "32-bit",
        DeviceSample::F32 => "float",
    }
}

/// The sample of a name the plugin gave, among those asked for.
fn named(given: &str, asked: &[DeviceSample]) -> Option<DeviceSample> {
    asked.iter().copied().find(|&sample| name(sample) == given)
}

/// Android's mixer, asked through the plugin; what the DAC offers kept from its last answer.
pub struct Asked {
    app: AppHandle,
    offered: Mutex<String>,
    /// Whether the last answer took a format for the DAC: the volume is then followed here.
    bit_perfect: AtomicBool,
}

impl Asked {
    /// What the USB DAC offers bit-perfect, as Android last said (empty: none, or no DAC).
    pub fn offered(&self) -> String {
        held(&self.offered).clone()
    }
}

impl Mixer for Asked {
    fn prepare(&self, rate: u32, channels: u16, samples: &[DeviceSample]) -> MixerAnswer {
        let names: Vec<&str> = samples.iter().map(|&sample| name(sample)).collect();
        let Ok(mixed) = tauri_plugin_jackbird_player::mixer(&self.app, rate, channels, &names) else {
            self.bit_perfect.store(false, Ordering::SeqCst);
            return MixerAnswer {
                device: "Android".into(),
                ..MixerAnswer::default()
            };
        };
        held(&self.offered).clone_from(&mixed.offered);
        let taken = mixed.taken.as_deref().and_then(|taken| named(taken, samples));
        self.bit_perfect.store(taken.is_some(), Ordering::SeqCst);
        MixerAnswer {
            taken,
            device: if mixed.device.is_empty() {
                "Android".into()
            } else {
                mixed.device
            },
            device_id: (mixed.device_id >= 0).then_some(mixed.device_id),
            usb: mixed.usb,
        }
    }
}

/// The phone's outputs for the player, its mixer asked through the plugin, and the volume followed
/// while a song goes bit-perfect.
pub fn outputs(app: &AppHandle) -> (Outputs, Arc<Asked>, Gain) {
    let asked = Arc::new(Asked {
        app: app.clone(),
        offered: Mutex::new(String::new()),
        bit_perfect: AtomicBool::new(false),
    });
    let gain = Gain::new();
    follow_volume(app.clone(), Arc::clone(&asked), gain.clone());
    let mixer: Arc<dyn Mixer> = Arc::clone(&asked) as Arc<dyn Mixer>;
    let given = gain.clone();
    let outputs: Outputs = Box::new(move |settings: &Settings| {
        Box::new(PhoneOutput::new(
            Arc::clone(&mixer),
            given.clone(),
            settings.mode == Mode::Exclusive,
        )) as Box<dyn Output>
    });
    (outputs, asked, gain)
}

/// Reads the phone's volume a few times a second while a song goes bit-perfect, for the output to
/// apply; otherwise Android applies it, and the gain is 1.
fn follow_volume(app: AppHandle, asked: Arc<Asked>, gain: Gain) {
    let _ = std::thread::Builder::new()
        .name("jackbird-volume".into())
        .spawn(move || {
            loop {
                if asked.bit_perfect.load(Ordering::SeqCst) {
                    if let Ok(given) = tauri_plugin_jackbird_player::gain(&app) {
                        gain.set(given);
                    }
                } else if gain.get() < 1.0 {
                    gain.set(1.0);
                }
                std::thread::sleep(VOLUME_EVERY);
            }
        });
}

/// A phone folder's song as the player knows it: its tree's `content://` address and its path in it.
pub fn in_tree(tree: &str, path: &str) -> PathBuf {
    PathBuf::from(format!("{tree}\n{path}"))
}

/// Opens a song's file: a phone folder's through the plugin, else from its path (a server's song
/// downloaded, perhaps still coming).
pub fn opener(app: &AppHandle) -> jackbird_audio::Open {
    let app = app.clone();
    Box::new(move |path: &Path| {
        let known = path.to_string_lossy();
        let Some((tree, inside)) = known
            .split_once('\n')
            .filter(|(tree, _)| tree.starts_with("content://"))
        else {
            return Source::open(path);
        };
        let fd = tauri_plugin_jackbird_player::open_file(&app, tree, inside, false)?;
        let file = jackbird_phone_fd::take(fd).map_err(|error| error.to_string())?;
        let extension = Path::new(inside).extension().and_then(|extension| extension.to_str());
        Source::from_file(file, extension)
    })
}

/// The songs downloaded or on their way, by the page's key: their files, newest last.
fn downloads() -> &'static Mutex<Vec<(String, PathBuf)>> {
    static DOWNLOADS: OnceLock<Mutex<Vec<(String, PathBuf)>>> = OnceLock::new();
    DOWNLOADS.get_or_init(Mutex::default)
}

/// The downloads going on, by file.
fn going() -> &'static Mutex<HashMap<PathBuf, ()>> {
    static GOING: OnceLock<Mutex<HashMap<PathBuf, ()>>> = OnceLock::new();
    GOING.get_or_init(Mutex::default)
}

/// The file a server's song (the page's `key`) is kept in.
fn kept_at(app: &AppHandle, key: &str, url: &str) -> Result<PathBuf, String> {
    let folder = app
        .path()
        .app_cache_dir()
        .map_err(|error| error.to_string())?
        .join("songs");
    std::fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    key.hash(&mut hasher);
    let name = format!("{:016x}", hasher.finish());
    Ok(match crate::audio::extension_of(url) {
        Some(extension) => folder.join(format!("{name}.{extension}")),
        None => folder.join(name),
    })
}

/// A server's song (`url`, the page's `key` for it), as a file the player opens: already here, or
/// downloading from now on and read as it comes (once the server has answered, so its length is
/// known). The oldest songs kept beyond [`KEPT`] are let go. Blocks until the server answers.
pub fn fetched(app: &AppHandle, url: &str, key: &str) -> Result<PathBuf, String> {
    let to = kept_at(app, key, url)?;
    {
        let mut kept = held(downloads());
        if let Some(at) = kept.iter().position(|(known, _)| known == key) {
            let entry = kept.remove(at);
            let here = entry.1.clone();
            kept.push(entry);
            if here.exists() || held(going()).contains_key(&here) {
                return Ok(here);
            }
        }
        kept.push((key.to_string(), to.clone()));
        while kept.len() > KEPT {
            let (_, old) = kept.remove(0);
            if !held(going()).contains_key(&old) {
                let _ = std::fs::remove_file(old);
            }
        }
    }
    let response = asked(url)?;
    let length = response
        .headers()
        .get("content-length")
        .and_then(|value| value.to_str().ok()?.parse::<u64>().ok());
    let file = std::fs::File::create(&to).map_err(|error| error.to_string())?;
    held(going()).insert(to.clone(), ());
    let arrival = jackbird_audio::coming(&to, length);
    let at = to.clone();
    let spawned = std::thread::Builder::new()
        .name("jackbird-download".into())
        .spawn(move || {
            let outcome = download(response, file, &arrival);
            if outcome.is_err() {
                let _ = std::fs::remove_file(&at);
            }
            held(going()).remove(&at);
            arrival.ended(outcome);
        });
    if let Err(error) = spawned {
        held(going()).remove(&to);
        return Err(error.to_string());
    }
    Ok(to)
}

/// The server's answer for `url`, its body still to read; why not, when it refuses.
fn asked(url: &str) -> Result<ureq::http::Response<ureq::Body>, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_connect(Some(Duration::from_secs(20)))
        .build()
        .into();
    let response = agent.get(url).call().map_err(|error| error.to_string())?;
    if !response.status().is_success() {
        return Err(response.status().to_string());
    }
    Ok(response)
}

/// The answer's body into `file`, telling `arrival` how much has come.
fn download(
    mut response: ureq::http::Response<ureq::Body>,
    mut file: std::fs::File,
    arrival: &jackbird_audio::Arrival,
) -> Result<(), String> {
    let mut body = response.body_mut().with_config().limit(u64::MAX).reader();
    let mut chunk = vec![0; 64 << 10];
    let mut written = 0u64;
    loop {
        let read = match body.read(&mut chunk) {
            Ok(0) => break,
            Ok(read) => read,
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error.to_string()),
        };
        file.write_all(&chunk[..read]).map_err(|error| error.to_string())?;
        written += read as u64;
        arrival.wrote(written);
    }
    file.flush().map_err(|error| error.to_string())
}
