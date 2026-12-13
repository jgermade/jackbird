//! The app's player as Dart reaches it (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, P6 step
//! 3): it follows the engine's queue by itself (`crate::playing`, fed by the library's bridge);
//! the app asks where it is, to draw the display, and sends the keys the engine does not decide:
//! play or pause, and the meter's seconds.
//!
//! The output is Preferences' (P7 step 8d): shared or exclusive, on a device or the system's
//! default; the bridge tells the player as the engine sends the preferences
//! (`Playing::configure`), and the app lists the devices each can use and says how the song
//! sounding reaches its device.
//!
//! While it plays, the display draws its spectrum: the player's bins made into the display's bands
//! as the page makes them (`domain/spectrum.rs`, P7 step 8c); the phone's player's are the ones
//! its plugin last gave (P7 step 9c).
//!
//! It plays to the system's default output, shared (the `device` feature, as the desktop app);
//! `JACKBIRD_AUDIO=capture` plays to no device, at a device's pace (the checks, on machines
//! without sound). On Android it plays in the phone's own player (`crate::api::phone`).

use crate::api::library::bridge;
use crate::api::library_wire::{OutputKind, PeakFall};
use flutter_rust_bridge::frb;
#[cfg(not(target_os = "android"))]
use jackbird_audio::{Capture, CaptureOutput, DeviceOutput, Output, Outputs, Settings};
use jackbird_ui_engine::domain::output::{PcmFormat, describe_format, format_rate};
use jackbird_ui_engine::domain::spectrum::{
    SPECTRUM_DECIBELS, SPECTRUM_RANGE, SPECTRUM_TILT, peak_motion, spectrum_bands,
};
#[cfg(not(target_os = "android"))]
use std::sync::{Arc, Mutex};

/// The outputs the player opens: the device's, or the checks' capture.
#[cfg(not(target_os = "android"))]
pub(crate) fn outputs() -> Outputs {
    if std::env::var("JACKBIRD_AUDIO").as_deref() == Ok("capture") {
        // What it took is not kept: nothing reads it.
        Box::new(|_: &Settings| {
            Box::new(CaptureOutput::new(Arc::new(Mutex::new(Capture::default())), None, 1)) as Box<dyn Output>
        })
    } else {
        Box::new(|settings: &Settings| Box::new(DeviceOutput::new(settings)) as Box<dyn Output>)
    }
}

/// Where the player is.
pub struct PlayerStatus {
    /// The track loaded (`root:track`).
    pub key: Option<String>,
    /// Whether it plays.
    pub playing: bool,
    /// Seconds into it.
    pub position: f64,
    /// Its length in seconds (0 while unknown).
    pub duration: f64,
    /// Its codec as decoded ("FLAC", "MP3"…), once it sounds.
    pub codec: Option<String>,
    /// Its rate (Hz) and depth (bits), once it sounds; 0 before.
    pub rate: u32,
    pub bits: u32,
    /// Why it cannot be played.
    pub failed: Option<String>,
}

/// Where the player is now (none before the library starts).
#[frb(sync)]
pub fn player_status() -> Option<PlayerStatus> {
    let now = bridge().ok()?.playing.now();
    Some(PlayerStatus {
        key: now.key,
        playing: now.playing,
        position: now.position,
        duration: now.duration,
        codec: now.codec,
        rate: now.rate,
        bits: now.bits,
        failed: now.failed,
    })
}

/// The play key (and the media keys'): pauses or resumes the track loaded; with none loaded yet,
/// it plays once it is.
pub fn player_toggle() -> Result<(), String> {
    let bridge = bridge()?;
    for intent in bridge.playing.toggle() {
        bridge.tell(intent);
    }
    Ok(())
}

/// The meter: the track loaded moved to `seconds`.
pub fn player_seek(seconds: f64) -> Result<(), String> {
    bridge()?.playing.seek(seconds);
    Ok(())
}

/// The display's spectrum: `bands` levels from 0 to 1, low first, as the page draws them (40 Hz to
/// 16 kHz, spaced as hearing is, lifted 3 dB an octave); none while nothing sounds (on the phone,
/// until its plugin has given some: `crate::api::phone::phone_spectrum`).
#[frb(sync)]
pub fn player_spectrum(bands: u32) -> Option<Vec<f64>> {
    let (bins, rate) = bridge().ok()?.playing.spectrum()?;
    Some(spectrum_bands(
        &bins,
        bands as usize,
        f64::from(rate),
        SPECTRUM_RANGE,
        SPECTRUM_TILT,
        SPECTRUM_DECIBELS,
    ))
}

/// Whether this player gives a spectrum: every one does now, the phone's too (P7 step 9c).
#[frb(sync)]
pub fn player_has_spectrum() -> bool {
    true
}

/// How the display spectrum's peaks move: held `hold_ms` at the highest their column reached,
/// then falling `speed` of the height a second.
pub struct PeakMotion {
    pub hold_ms: f64,
    pub speed: f64,
}

/// How a fall (Preferences' "Peaks' fall") moves the peaks; none for none (no peaks drawn).
#[frb(sync)]
pub fn peak_motion_of(fall: PeakFall) -> Option<PeakMotion> {
    peak_motion(fall).map(|motion| PeakMotion {
        hold_ms: motion.hold,
        speed: motion.speed,
    })
}

/// A device the output chosen can use.
pub struct OutputDevice {
    /// What the preferences keep of it (`outputDevice`).
    pub id: String,
    /// Its name, as the system gives it.
    pub name: String,
    /// Whether it is the system's default.
    pub default: bool,
}

/// The devices `kind` can use (`domain/output.rs`'s `devices_for`): those that take its mode. None
/// on Android, whose player has one way only.
pub fn output_devices(kind: OutputKind) -> Vec<OutputDevice> {
    #[cfg(not(target_os = "android"))]
    {
        use jackbird_ui_engine::domain::output::{DeviceInfo, OutputMode, devices_for};
        let found: Vec<DeviceInfo> = jackbird_audio::devices()
            .into_iter()
            .map(|device| DeviceInfo {
                id: device.id,
                name: device.name,
                default: device.default,
                modes: device
                    .modes
                    .into_iter()
                    .map(|mode| match mode {
                        jackbird_audio::Mode::Shared => OutputMode::Shared,
                        jackbird_audio::Mode::Exclusive => OutputMode::Exclusive,
                    })
                    .collect(),
            })
            .collect();
        devices_for(kind, &found)
            .into_iter()
            .map(|device| OutputDevice {
                id: device.id,
                name: device.name,
                default: device.default,
            })
            .collect()
    }
    #[cfg(target_os = "android")]
    {
        let _ = kind;
        Vec::new()
    }
}

/// How the song sounding reaches its device, in the words' parts (`output.now`: "Now: {format} →
/// {device} · {rate} · {fidelity}").
pub struct OutputNow {
    /// The song's format: "FLAC 24 bit · 96 kHz".
    pub format: String,
    /// The device's name.
    pub device: String,
    /// The rate the device runs at: "96 kHz".
    pub rate: String,
    /// How faithful the way is: "bit-perfect", "mixer" or "converted"; on the phone, "volume" and
    /// "silent" (a DAC that does not answer) too (`output.fidelity.*`).
    pub fidelity: String,
    /// Whether the system says the device is a DAC of one's own.
    pub dac: bool,
}

/// How the song sounding reaches its device; none before it sounds there (the phone's player says
/// it with what the song sounds as: its own output or a USB DAC, P7 step 9c).
#[frb(sync)]
pub fn player_sounding() -> Option<OutputNow> {
    let now = bridge().ok()?.playing.now();
    let route = now.route?;
    let format = PcmFormat {
        rate: f64::from(now.rate),
        channels: 0,
        bits: i32::try_from(now.bits).unwrap_or(0),
    };
    Some(OutputNow {
        format: describe_format(now.codec.as_deref()?, format),
        device: route.device,
        rate: format_rate(f64::from(route.rate)),
        fidelity: route.fidelity.to_string(),
        dac: route.dac,
    })
}
