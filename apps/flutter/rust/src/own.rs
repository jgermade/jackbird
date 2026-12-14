//! jackbird's own player on an Android phone (M0, RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md,
//! 2026-12-07 22:40): `jackbird-audio`'s `Player`, as the desktop plays, through its phone output
//! (AAudio, `crates/aaudio`) in place of Media3's. Preferences' "jackbird's own player" switches
//! to it (`jackbird_playing::Switched`); "Bit-perfect to a USB DAC" is its exclusive mode.
//!
//! What it asks Android goes as a folder's asks go (`crate::tree`): the USB DAC's mixer, set for a
//! song's format, is a `PhoneCall::Mixer` the player's thread waits for (`phone_mixer_answered`),
//! and a song in a folder from Android's picker is opened by the plugin and its descriptor handed
//! over. The phone's volume comes back as `phone_gain`, applied here while a song goes bit-perfect
//! (Android leaves the volume to the DAC then).

use crate::api::phone::{PhoneCall, PhoneMixer, send};
use jackbird_audio::phone::{Gain, Mixer, MixerAnswer, PhoneOutput};
use jackbird_audio::{DeviceSample, Mode, Output, Player, Settings, Source, Transition as Way};
use jackbird_playing::{Hear, Sound, Sounding, heard_of, sounding_of};
use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

/// How long the mixer's answer is waited for: Android answers at once; past this, the song goes
/// through Android's mixer.
const ANSWER: Duration = Duration::from_secs(5);

fn held<T>(lock: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// The mixer's calls waiting for an answer, by id.
fn waiting() -> &'static Mutex<HashMap<u64, Sender<PhoneMixer>>> {
    static WAITING: OnceLock<Mutex<HashMap<u64, Sender<PhoneMixer>>>> = OnceLock::new();
    WAITING.get_or_init(Mutex::default)
}

/// The mixer's answer to the call `id`, given to the player's thread waiting for it.
pub(crate) fn answered(id: u64, answer: PhoneMixer) {
    if let Some(waiter) = held(waiting()).remove(&id) {
        let _ = waiter.send(answer);
    }
}

/// The gain the phone's volume asks for, which the output applies while a song goes bit-perfect.
fn gain() -> &'static Gain {
    static GAIN: OnceLock<Gain> = OnceLock::new();
    GAIN.get_or_init(Gain::new)
}

/// The phone's volume, as the plugin says it (0–1).
pub(crate) fn gain_given(given: f64) {
    gain().set(given as f32);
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
fn named(name_given: &str, asked: &[DeviceSample]) -> Option<DeviceSample> {
    asked.iter().copied().find(|&sample| name(sample) == name_given)
}

/// Android's mixer, asked through the plugin; what the DAC offers kept from its last answer.
struct Asked {
    send: fn(PhoneCall),
    wait: Duration,
    offered: Mutex<String>,
}

impl Mixer for Asked {
    fn prepare(&self, rate: u32, channels: u16, samples: &[DeviceSample]) -> MixerAnswer {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let (waiter, answer) = channel();
        held(waiting()).insert(id, waiter);
        (self.send)(PhoneCall::Mixer {
            id,
            rate,
            channels,
            samples: samples.iter().map(|&sample| name(sample).to_string()).collect(),
        });
        let Ok(answer) = answer.recv_timeout(self.wait) else {
            held(waiting()).remove(&id);
            return MixerAnswer {
                device: "Android".into(),
                ..MixerAnswer::default()
            };
        };
        held(&self.offered).clone_from(&answer.offered);
        MixerAnswer {
            taken: answer.taken.as_deref().and_then(|taken| named(taken, samples)),
            device: if answer.device.is_empty() {
                "Android".into()
            } else {
                answer.device
            },
            device_id: (answer.device_id >= 0).then_some(answer.device_id),
            usb: answer.usb,
        }
    }
}

/// Opens a song's file: a `content://` address (a folder from Android's picker) through the
/// plugin, else from its path.
fn open(path: &Path) -> Result<Source, String> {
    let address = path.to_string_lossy();
    if !address.starts_with("content://") {
        return Source::open(path);
    }
    let file = crate::tree::open_address(&address).map_err(|error| error.to_string())?;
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
        // Bit-perfect but for the phone's volume, below its top (as the phone's player says it).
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

/// jackbird's own player as a sound, telling what it hears to `hear`: shared (through Android's
/// mixer) until told bit-perfect. What its stream opens, and its underruns, go to logcat from
/// here on (`crates/audio`'s phone output says them through the `log` crate).
pub(crate) fn sound(hear: Hear) -> Box<dyn Sound> {
    flutter_rust_bridge::setup_log_to_console(log::LevelFilter::Info);
    let mixer = Arc::new(Asked {
        send,
        wait: ANSWER,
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
