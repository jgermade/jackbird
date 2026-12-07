//! The app's player as Dart reaches it (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, P6 step
//! 3): it follows the engine's queue by itself (`crate::playing`, fed by the library's bridge);
//! the app asks where it is, to draw the display, and sends the keys the engine does not decide:
//! play or pause, and the meter's seconds.
//!
//! While it plays, the display draws its spectrum: the player's bins made into the display's bands
//! as the page makes them (`domain/spectrum.rs`, P7 step 8c); the phone's player gives none.
//!
//! It plays to the system's default output, shared (the `device` feature, as the desktop app);
//! `JACKBIRD_AUDIO=capture` plays to no device, at a device's pace (the checks, on machines
//! without sound). On Android it plays in the phone's own player (`crate::api::phone`).

use crate::api::library::bridge;
use crate::api::library_wire::PeakFall;
use flutter_rust_bridge::frb;
#[cfg(not(target_os = "android"))]
use jackbird_audio::{Capture, CaptureOutput, DeviceOutput, Output, Outputs, Settings};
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
/// 16 kHz, spaced as hearing is, lifted 3 dB an octave); none while nothing sounds, or where the
/// player gives no spectrum (the phone's).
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

/// Whether this player gives a spectrum: not the phone's (it shows the song's format instead).
#[frb(sync)]
pub fn player_has_spectrum() -> bool {
    cfg!(not(target_os = "android"))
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
