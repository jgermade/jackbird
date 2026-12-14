//! The phone's player as a [`Sound`] (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, P6 step 6):
//! on Android the songs play in Media3's player, in its media session's service (the notification's
//! and the lock screen's controls, the USB DAC's bit-perfect output), which
//! `crates/player/android/core`'s `PhonePlayer` drives for the Flutter app's plugin as for Tauri's.
//! What it is to do goes to Dart as `PhoneCall`s (`crate::api::phone::phone_calls`), which hands
//! them to the plugin; what the plugin says comes back as `PhoneEvent`s
//! (`crate::api::phone::phone_heard`).
//!
//! Media3 holds a queue: the song loaded is a queue of it and the one to follow it, which the
//! player goes on to by itself (without a gap, or crossfading: PlayerService), saying so
//! (`Advance`). Where it is, it says when it changes (`State`); in between, the position is
//! worked out from the time gone by while it plays.
//!
//! Bit-perfect to a USB DAC is the preferences' (P7 step 9c): the player is told when it changes,
//! and says how each song reaches the device (`Sounding`'s route), kept for the status.
//!
//! Its spectrum (P7 step 9c) is the plugin's (`Spectrum.kt`'s bins), asked by Dart as the display
//! draws (`lib/engine/phone.dart`'s `PhoneSpectrum`) and handed here: the last one given is the
//! player's, until it stops.

use crate::api::phone::{PhoneCall, PhoneEvent, PhoneRoute, PhoneSong};
use jackbird_playing::{Hear, Heard, Reaching, Sound, Sounding};
use jackbird_audio::Transition as Way;
use std::path::Path;
use std::sync::Mutex;
use std::time::Instant;

/// Sends a call to the phone's player.
pub type Calls = Box<dyn Fn(PhoneCall) + Send + Sync>;

/// A song as the library knows it (P7 step 9c): what the notification and the lock screen show.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Described {
    /// Its title (empty: none, the file's name shown instead), artist and album.
    pub title: String,
    pub artist: String,
    pub album: String,
    /// Its cover, as a data URL.
    pub cover: Option<String>,
}

/// How a song (its key, `root:track`) is described; none for one the library does not know.
pub type Describe = Box<dyn Fn(&str) -> Option<Described> + Send + Sync>;

#[derive(Default)]
struct Kept {
    /// The song loaded, as the player was last told or said.
    key: Option<String>,
    /// The one handed to follow it.
    next: Option<String>,
    /// Where it is, as the player said last, and when.
    sounding: Sounding,
    said: Option<Instant>,
    /// The spectrum last given (bins 0–255, low first) and the rate it was worked out at.
    bins: Option<Vec<u8>>,
    bins_rate: u32,
    /// The formats the USB DAC takes bit-perfect, as the player said last.
    offered: String,
}

/// The phone's player, driven by calls.
pub struct Phone {
    calls: Calls,
    hear: Hear,
    describe: Describe,
    kept: Mutex<Kept>,
}

fn held<T>(lock: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// A song's file's name, as its title when its tags have none: a server's song, played at its
/// address, by its path's.
fn file_name(file: &Path, key: &str) -> String {
    let url = file.to_string_lossy();
    let named = if url.starts_with("http://") || url.starts_with("https://") {
        let track = key.split_once(':').map_or(key, |(_, track)| track);
        Path::new(track.rsplit('/').next().unwrap_or(track)).file_stem()
    } else {
        file.file_stem()
    };
    named.map_or_else(|| key.to_string(), |stem| stem.to_string_lossy().into_owned())
}

/// How a song reaches the device, as the interface says it: the phone's own output is not a DAC
/// (the page's `soundingDac`); an unknown way, Android's mixer.
fn reaching(route: PhoneRoute) -> Reaching {
    Reaching {
        dac: route.device != "Android",
        device: route.device,
        rate: route.rate,
        fidelity: match route.fidelity.as_str() {
            "bit-perfect" => "bit-perfect",
            "volume" => "volume",
            _ => "mixer",
        },
    }
}

impl Phone {
    /// The phone's player, sent its calls by `calls`, telling what it hears to `hear`, its songs
    /// described by `describe`.
    pub fn new(calls: Calls, hear: Hear, describe: Describe) -> Phone {
        Phone {
            calls,
            hear,
            describe,
            kept: Mutex::new(Kept::default()),
        }
    }

    /// A song for the player: its tags as the library has them (as the page sends them), its
    /// file's name for a title when they have none.
    fn song(&self, file: &Path, key: &str) -> PhoneSong {
        let described = (self.describe)(key).unwrap_or_default();
        PhoneSong {
            key: key.to_string(),
            url: file.to_string_lossy().into_owned(),
            title: if described.title.trim().is_empty() {
                file_name(file, key)
            } else {
                described.title
            },
            artist: described.artist,
            album: described.album,
            cover: described.cover,
        }
    }

    /// What the player said.
    pub fn heard(&self, event: PhoneEvent) {
        let tell = {
            let mut kept = held(&self.kept);
            match event {
                PhoneEvent::State {
                    key,
                    playing,
                    position,
                    duration,
                } => {
                    if key.is_some() && key != kept.sounding.key {
                        // Another song: what it sounds as, and how, is told again.
                        kept.sounding.codec = None;
                        kept.sounding.rate = 0;
                        kept.sounding.bits = 0;
                        kept.sounding.route = None;
                    }
                    kept.sounding.key = key;
                    kept.sounding.playing = playing;
                    kept.sounding.position = position;
                    kept.sounding.duration = duration;
                    kept.said = Some(Instant::now());
                    None
                }
                PhoneEvent::Advance { key: Some(key) } if kept.key.as_ref() != Some(&key) => {
                    kept.key = Some(key.clone());
                    if kept.next.as_ref() == Some(&key) {
                        kept.next = None;
                    }
                    kept.sounding = Sounding {
                        key: Some(key.clone()),
                        playing: true,
                        ..Sounding::default()
                    };
                    kept.said = Some(Instant::now());
                    Some(Heard::Started { key })
                }
                PhoneEvent::Advance { .. } => None,
                PhoneEvent::Ended { key } => {
                    kept.sounding.playing = false;
                    key.or_else(|| kept.key.clone()).map(|key| Heard::Ended { key })
                }
                PhoneEvent::Failed { key, message } => {
                    kept.sounding.playing = false;
                    key.or_else(|| kept.key.clone())
                        .map(|key| Heard::Failed { key, message })
                }
                PhoneEvent::Sounding {
                    key,
                    codec,
                    rate,
                    bits,
                    route,
                    offered,
                } => {
                    if kept.sounding.key.as_ref() == Some(&key) {
                        kept.sounding.codec = Some(codec);
                        kept.sounding.rate = rate;
                        kept.sounding.bits = bits;
                        kept.sounding.route = route.map(reaching);
                    }
                    kept.offered = offered;
                    None
                }
            }
        };
        if let Some(heard) = tell {
            (self.hear)(heard);
        }
    }

    /// The formats the USB DAC takes bit-perfect, as the player said last ("": none said).
    pub fn offered(&self) -> String {
        held(&self.kept).offered.clone()
    }

    /// The spectrum the player gave: its bins, none while nothing is heard; the rate they were
    /// worked out at (0: the one given before).
    pub fn spectrum_given(&self, bins: Option<Vec<u8>>, rate: u32) {
        let mut kept = held(&self.kept);
        kept.bins = bins;
        if rate > 0 {
            kept.bins_rate = rate;
        }
    }
}

impl Sound for Phone {
    fn load(&self, file: &Path, key: &str, at: f64, play: bool) {
        {
            let mut kept = held(&self.kept);
            kept.key = Some(key.to_string());
            kept.next = None;
            kept.sounding = Sounding {
                key: Some(key.to_string()),
                position: at,
                ..Sounding::default()
            };
            kept.said = Some(Instant::now());
        }
        (self.calls)(PhoneCall::SetQueue {
            songs: vec![self.song(file, key)],
            at,
            play,
        });
    }

    fn set_next(&self, next: Option<(&Path, &str)>) {
        held(&self.kept).next = next.map(|(_, key)| key.to_string());
        (self.calls)(PhoneCall::SetUpcoming {
            songs: next.map(|(file, key)| self.song(file, key)).into_iter().collect(),
        });
    }

    fn play(&self) {
        (self.calls)(PhoneCall::Play);
    }

    fn pause(&self) {
        (self.calls)(PhoneCall::Pause);
    }

    fn stop(&self) {
        *held(&self.kept) = Kept::default();
        (self.calls)(PhoneCall::Stop);
    }

    fn seek(&self, seconds: f64) {
        {
            let mut kept = held(&self.kept);
            kept.sounding.position = seconds;
            kept.said = Some(Instant::now());
        }
        (self.calls)(PhoneCall::Seek { seconds });
    }

    fn set_transition(&self, way: Way) {
        let crossfade = match way {
            Way::Crossfade { seconds } => seconds,
            // Media3's own queue: the next song follows without a gap.
            Way::Normal | Way::Gapless => 0.0,
        };
        (self.calls)(PhoneCall::SetTransition { crossfade });
    }

    fn set_bit_perfect(&self, on: bool) {
        (self.calls)(PhoneCall::SetOutput { bit_perfect: on });
    }

    fn dac_offers(&self) -> String {
        self.offered()
    }

    fn streams(&self) -> bool {
        true
    }

    fn spectrum(&self) -> Option<(Vec<u8>, u32)> {
        let kept = held(&self.kept);
        let bins = kept.bins.clone()?;
        (kept.bins_rate > 0).then_some((bins, kept.bins_rate))
    }

    fn status(&self) -> Sounding {
        let kept = held(&self.kept);
        let mut sounding = kept.sounding.clone();
        if sounding.playing
            && let Some(said) = kept.said
        {
            sounding.position += said.elapsed().as_secs_f64();
            if let Some(duration) = sounding.duration {
                sounding.position = sounding.position.min(duration);
            }
        }
        sounding
    }
}

#[cfg(test)]
mod tests;
