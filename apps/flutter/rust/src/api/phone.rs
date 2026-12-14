//! The phone's player as Dart reaches it (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, P6
//! step 6): on Android, Dart listens to [`phone_calls`] before the library starts and hands each
//! call to the app's plugin (`android/app/src/main/kotlin/…/PlayerChannel.kt`, over
//! `crates/player/android/core`'s `PhonePlayer`), and gives back what the plugin says
//! ([`phone_heard`]). Elsewhere nothing listens, and the desktop's player plays (`crate::playing`).
//!
//! jackbird's own player (`crate::own`, M0) asks the plugin too: for the USB DAC's mixer, set to
//! a song's format ([`PhoneCall::Mixer`], answered with [`phone_mixer_answered`]); the phone's
//! volume comes back as [`phone_gain`].

use crate::frb_generated::StreamSink;
use crate::phone::Phone;
use jackbird_playing::{Hear, Sound};
use std::sync::{Arc, Mutex, OnceLock};

/// A song as the phone's player takes it.
#[derive(Clone, Debug, PartialEq)]
pub struct PhoneSong {
    /// The app's key for it (`root:track`).
    pub key: String,
    /// Where it is: a file's path, or a `content://` address.
    pub url: String,
    /// What the notification and the lock screen show: its title, artist and album (empty: none),
    /// and its cover as a data URL.
    pub title: String,
    pub artist: String,
    pub album: String,
    pub cover: Option<String>,
}

/// What the phone's player is asked to do.
#[derive(Clone, Debug, PartialEq)]
pub enum PhoneCall {
    /// A queue anew: the first song loaded at `at` (seconds), playing or not, and the ones after it.
    SetQueue {
        songs: Vec<PhoneSong>,
        at: f64,
        play: bool,
    },
    /// The songs after the one playing, in place of those it had.
    SetUpcoming {
        songs: Vec<PhoneSong>,
    },
    Play,
    Pause,
    Seek {
        seconds: f64,
    },
    /// Stops and empties the queue.
    Stop,
    /// The crossfade's length in seconds (0: none).
    SetTransition {
        crossfade: f64,
    },
    /// Bit-perfect to a USB DAC, or Android's mixer (Preferences' "Bit-perfect to a USB DAC",
    /// P7 step 9c): from the next song, or at once for the one playing.
    SetOutput {
        bit_perfect: bool,
    },
    /// Something asked of a folder the person chose in Android's picker (`crate::tree`): its
    /// answer is given back with `id` ([`phone_answered`]).
    Folder {
        id: u64,
        ask: FolderAsk,
    },
    /// jackbird's own player's (`crate::own`, M0): the USB DAC's mixer set for a song of `rate`
    /// and `channels` to the first of `samples` it takes bit-perfect (by name, best first:
    /// "16-bit", "24-bit", "32-bit", "float"), or Android's own mixer again (`samples` empty, or
    /// none taken). Its answer is given back with `id` ([`phone_mixer_answered`]).
    Mixer {
        id: u64,
        rate: u32,
        channels: u16,
        samples: Vec<String>,
    },
}

/// What the USB DAC's mixer took for jackbird's own player (`BitPerfect.mixerFor`).
#[derive(Clone, Debug, PartialEq)]
pub struct PhoneMixer {
    /// The sample it takes the song in bit-perfect, by name; none: through Android's mixer.
    pub taken: Option<String>,
    /// The device's name: the USB DAC's, else "Android" (the phone's own output).
    pub device: String,
    /// The USB DAC's id (-1: none).
    pub device_id: i32,
    /// Whether a USB DAC is connected.
    pub usb: bool,
    /// The formats it takes bit-perfect ("": none said).
    pub offered: String,
}

/// What a phone's folder is asked: one of `Folders.kt`'s calls, on `tree` (its `content://`
/// address), a path in it (`path`, and `to` for a move), the bytes written (`data`), and whether
/// a file opened is for writing too.
#[derive(Clone, Debug, PartialEq)]
pub struct FolderAsk {
    /// `check`, `walk`, `list`, `stat`, `read`, `write`, `delete`, `rename`, `mkdir`, `open`,
    /// `beside`, `replace` or `address`.
    pub method: String,
    pub tree: String,
    pub path: String,
    pub to: String,
    pub data: Option<Vec<u8>>,
    pub write: bool,
}

/// A phone's folder's answer: why not (and whether nothing was there), or what it gave.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FolderAnswer {
    pub error: Option<String>,
    /// Nothing at the path (with `error`), or nothing there (`stat`).
    pub missing: bool,
    /// What `walk`, `list` and `stat` found (`stat`: one, or none).
    pub entries: Vec<FolderEntry>,
    /// What `read` read.
    pub data: Option<Vec<u8>>,
    /// The folder's name (`check`), the file made beside (`beside`), the address (`address`).
    pub text: Option<String>,
    /// The descriptor `open` and `beside` opened, given up for Rust alone (-1: none).
    pub fd: i32,
}

/// One of a phone's folder's entries.
#[derive(Clone, Debug, PartialEq)]
pub struct FolderEntry {
    pub path: String,
    pub name: String,
    pub folder: bool,
    pub size: u64,
    pub mtime: u64,
}

/// What the phone's player says.
#[derive(Clone, Debug, PartialEq)]
pub enum PhoneEvent {
    /// Where it is (its song, whether it plays, the second, the song's length when known).
    State {
        key: Option<String>,
        playing: bool,
        position: f64,
        duration: Option<f64>,
    },
    /// The next song started by itself (or from the notification's ⏭).
    Advance { key: Option<String> },
    /// The last song ended.
    Ended { key: Option<String> },
    /// A song could not be played.
    Failed { key: Option<String>, message: String },
    /// What a song sounds as: its codec, rate and depth; how it reaches the device, when said;
    /// and the formats the USB DAC takes bit-perfect ("": none said).
    Sounding {
        key: String,
        codec: String,
        rate: u32,
        bits: u32,
        route: Option<PhoneRoute>,
        offered: String,
    },
}

/// How a song reaches the device on the phone (PhonePlayer's `route`).
#[derive(Clone, Debug, PartialEq)]
pub struct PhoneRoute {
    /// The device's name: "Android" for the phone's own output, else the USB DAC's.
    pub device: String,
    /// The rate the device runs at.
    pub rate: u32,
    /// How faithful the way is: "bit-perfect", "volume" (bit-perfect but for the phone's volume,
    /// below its top) or "mixer" (Android's).
    pub fidelity: String,
}

/// Where the calls go: Dart's listener, once it listens; until then they wait (the library may
/// start before Dart's call to listen has arrived).
struct Calls {
    sink: Option<StreamSink<PhoneCall>>,
    waiting: Vec<PhoneCall>,
}

static CALLS: Mutex<Calls> = Mutex::new(Calls {
    sink: None,
    waiting: Vec::new(),
});

fn calls() -> std::sync::MutexGuard<'static, Calls> {
    CALLS.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// The phone's player, once the library has started with it.
static PHONE: OnceLock<Arc<Phone>> = OnceLock::new();

/// The phone's player's calls, from now on (Android's app listens before the library starts).
pub fn phone_calls(sink: StreamSink<PhoneCall>) {
    let mut calls = calls();
    for call in std::mem::take(&mut calls.waiting) {
        let _ = sink.add(call);
    }
    calls.sink = Some(sink);
}

/// Whether Dart listens for the phone's player's calls: the library then plays through it (on
/// the desktop, a check's way to drive it; Android always plays through it).
#[cfg(not(target_os = "android"))]
pub(crate) fn listened() -> bool {
    calls().sink.is_some()
}

/// A phone's folder's answer to the call `id`.
pub fn phone_answered(id: u64, answer: FolderAnswer) {
    crate::tree::answered(id, answer);
}

/// The mixer's answer to jackbird's own player's call `id`.
pub fn phone_mixer_answered(id: u64, answer: PhoneMixer) {
    #[cfg(target_os = "android")]
    crate::own::answered(id, answer);
    #[cfg(not(target_os = "android"))]
    let _ = (id, answer);
}

/// The gain the phone's volume asks for while a song goes bit-perfect (0–1; 1 at its top), for
/// jackbird's own player to apply (Android leaves the volume to the DAC then).
#[flutter_rust_bridge::frb(sync)]
pub fn phone_gain(gain: f64) {
    #[cfg(target_os = "android")]
    crate::own::gain_given(gain);
    #[cfg(not(target_os = "android"))]
    let _ = gain;
}

/// Sends a call to the phone (waiting until Dart listens).
pub(crate) fn send(call: PhoneCall) {
    let mut calls = calls();
    match &calls.sink {
        Some(sink) => {
            let _ = sink.add(call);
        }
        None => calls.waiting.push(call),
    }
}

/// What the phone's player said.
pub fn phone_heard(event: PhoneEvent) {
    if let Some(phone) = PHONE.get() {
        phone.heard(event);
    }
}

/// The spectrum the phone's player gave when asked (`bins` 0–255, low first; none while nothing is
/// heard) and its `rate` (0: the one given before): the player's spectrum from now on.
#[flutter_rust_bridge::frb(sync)]
pub fn phone_spectrum(bins: Option<Vec<u8>>, rate: u32) {
    if let Some(phone) = PHONE.get() {
        phone.spectrum_given(bins, rate);
    }
}

/// The formats the USB DAC takes bit-perfect, as the player sounding was told last ("": none
/// said, or no DAC): Preferences' "Your DAC takes …".
#[flutter_rust_bridge::frb(sync)]
pub fn phone_offered() -> String {
    crate::api::library::dac_offers()
}

/// The phone's player as the library's sound, telling what it hears to `hear`; its songs
/// described by the library's tracks (`describe_song`).
pub(crate) fn sound(hear: Hear) -> Box<dyn Sound> {
    let phone = Arc::new(Phone::new(
        Box::new(send),
        hear,
        Box::new(crate::api::library::describe_song),
    ));
    let _ = PHONE.set(Arc::clone(&phone));
    Box::new(phone)
}

/// The phone's player, and jackbird's own beside it (`crate::own`, M0), as the library's sound:
/// the phone's sounds until Preferences' "jackbird's own player" is on.
#[cfg(target_os = "android")]
pub(crate) fn switched(hear: Hear) -> Box<dyn Sound> {
    Box::new(jackbird_playing::Switched::new(sound, crate::own::sound, hear))
}
