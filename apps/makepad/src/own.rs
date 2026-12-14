//! jackbird's own player on an Android phone (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, M2 step 2):
//! `jackbird-audio`'s `Player` through its phone output (AAudio, `crates/aaudio`), as the Flutter app's `own.rs`
//! plays (M0), without Media3. Bit-perfect to a USB DAC follows Preferences' "Bit-perfect to a USB DAC": the
//! output's exclusive mode.
//!
//! Before each song the output asks Android for the USB DAC's mixer: `BitPerfect.mixerFor`, called through JNI on
//! the player's own thread (no round trip through the interface). While a song goes bit-perfect Android applies no
//! volume: `Volume.java` follows the phone's, and its gain comes back with the session's keys (`gain`). A song of a
//! phone's folder is opened at its `content://` address by `Folders.detachAddress`.

use crate::android;
use jackbird_audio::phone::{Gain, Mixer, MixerAnswer, PhoneOutput};
use jackbird_audio::{DeviceSample, Mode, Output, Player, Settings, Source, Transition as Way};
use jackbird_playing::{Hear, Sound, Sounding, heard_of, sounding_of};
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};

fn held<T>(lock: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// The gain the phone's volume asks for, which the output applies while a song goes bit-perfect.
fn gain() -> &'static Gain {
    static GAIN: OnceLock<Gain> = OnceLock::new();
    GAIN.get_or_init(Gain::new)
}

/// The phone's volume, as `Volume.java` says it (0–1).
pub fn gain_given(given: f32) {
    gain().set(given);
}

/// A sample's name, as `BitPerfect.java` takes it.
fn name(sample: DeviceSample) -> &'static str {
    match sample {
        DeviceSample::I16 => "16-bit",
        DeviceSample::I24Packed | DeviceSample::I24 | DeviceSample::I24High => "24-bit",
        DeviceSample::I32 => "32-bit",
        DeviceSample::F32 => "float",
    }
}

/// Android's mixer, asked through `BitPerfect.java`; what the DAC offers kept from its last answer.
struct Asked {
    offered: Mutex<String>,
}

impl Mixer for Asked {
    fn prepare(&self, rate: u32, channels: u16, samples: &[DeviceSample]) -> MixerAnswer {
        let names: Vec<&str> = samples.iter().map(|&sample| name(sample)).collect();
        let answer = match android::mixer_for(rate, channels, &names) {
            Ok(answer) if answer.len() == 5 => answer,
            Ok(_) | Err(_) => {
                return MixerAnswer {
                    device: "Android".into(),
                    ..MixerAnswer::default()
                };
            }
        };
        held(&self.offered).clone_from(&answer[4]);
        MixerAnswer {
            taken: samples.iter().copied().find(|&sample| name(sample) == answer[0]),
            device: if answer[1].is_empty() {
                "Android".into()
            } else {
                answer[1].clone()
            },
            device_id: answer[2].parse().ok().filter(|id: &i32| *id >= 0),
            usb: answer[3] == "1",
        }
    }
}

/// Opens a song's file: a `content://` address (a phone's folder) through `Folders.java`, else from its path.
fn open(path: &Path) -> Result<Source, String> {
    let address = path.to_string_lossy();
    if !address.starts_with("content://") {
        return Source::open(path);
    }
    let file = android::open_address(&address)?;
    Source::from_file(file, path.extension().and_then(|extension| extension.to_str()))
}

/// jackbird's own player, as a sound.
struct Own {
    player: Player,
    mixer: Arc<Asked>,
}

impl Sound for Own {
    fn load(&self, file: &Path, key: &str, at: f64, play: bool) {
        self.player.load(file, key, at, play);
    }
    fn set_next(&self, next: Option<(&Path, &str)>) {
        self.player.set_next(next);
    }
    fn play(&self) {
        self.player.play();
    }
    fn pause(&self) {
        self.player.pause();
    }
    fn stop(&self) {
        self.player.stop();
    }
    fn seek(&self, seconds: f64) {
        self.player.seek(seconds);
    }
    fn set_transition(&self, way: Way) {
        self.player.set_transition(way);
    }
    fn status(&self) -> Sounding {
        let mut sounding = sounding_of(self.player.status());
        // Bit-perfect but for the phone's volume, below its top.
        if let Some(route) = &mut sounding.route
            && route.fidelity == "bit-perfect"
            && gain().get() < 1.0
        {
            route.fidelity = "volume";
        }
        sounding
    }
    fn spectrum(&self) -> Option<(Vec<u8>, u32)> {
        self.player.spectrum()
    }
    fn set_bit_perfect(&self, on: bool) {
        self.player.configure(Settings {
            mode: if on { Mode::Exclusive } else { Mode::Shared },
            device: None,
        });
    }
    fn dac_offers(&self) -> String {
        held(&self.mixer.offered).clone()
    }
}

/// `log`'s lines (what `crates/audio`'s phone output opens, its underruns) to logcat, as Makepad writes its own.
struct ToLogcat;

impl log::Log for ToLogcat {
    fn enabled(&self, metadata: &log::Metadata) -> bool {
        metadata.level() <= log::Level::Info
    }
    fn log(&self, record: &log::Record) {
        if self.enabled(record.metadata()) {
            makepad_widgets::log!("{}: {}", record.target(), record.args());
        }
    }
    fn flush(&self) {}
}

/// jackbird's own player as a sound, telling what it hears to `hear`: shared (through Android's mixer) until told
/// bit-perfect.
pub fn sound(hear: Hear) -> Box<dyn Sound> {
    static LOGGER: ToLogcat = ToLogcat;
    if log::set_logger(&LOGGER).is_ok() {
        log::set_max_level(log::LevelFilter::Info);
    }
    let mixer = Arc::new(Asked {
        offered: Mutex::new(String::new()),
    });
    let asked: Arc<dyn Mixer> = Arc::clone(&mixer) as Arc<dyn Mixer>;
    let outputs: jackbird_audio::Outputs = Box::new(move |settings: &Settings| {
        let output = PhoneOutput::new(Arc::clone(&asked), gain().clone(), settings.mode == Mode::Exclusive);
        Box::new(output) as Box<dyn Output>
    });
    let player = Player::opening(
        outputs,
        Settings::default(),
        move |event| {
            if let jackbird_audio::Event::Failed { key, message } = &event {
                log::warn!("jackbird-audio: the song failed: {message} ({key})");
            }
            hear(heard_of(event));
        },
        Box::new(open),
    );
    Box::new(Own { player, mixer })
}
