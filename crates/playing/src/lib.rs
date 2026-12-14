//! The app's player (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, P6 step 3; a crate of its own
//! since M2 step 2, shared by the Flutter app and the Makepad app): `jackbird-audio`'s `Player`
//! following the engine's queue, as `src/lib/player.ts` follows it with the desktop app's native
//! output. The engine says which track is current (`QueueView`), whether it starts paused (`cue`) or
//! where it comes back to (`resume`), and what follows (`upcoming`); this loads the current track,
//! hands the player the next one (it follows without a gap), and does what the engine asks
//! (`PlayerAct`). What the player says goes back as the page sends it: where it is
//! (`TrackProgress`, a few times a second while it plays), whether it plays (`Playing`), the next
//! track begun by itself (`QueueAdvanced`), the last one ended (`TrackEnded`).
//!
//! What the engine is told while its patches are delivered is returned (`follow`, `act`), for the
//! app to send once it has delivered them; what the player's thread hears is told at once.
//!
//! What sounds is a [`Sound`]: `jackbird-audio`'s `Player` on a computer. On Android, the Flutter
//! app's are the phone's own player (Media3, `apps/flutter/rust/src/phone.rs`; P6 step 6) and
//! jackbird's own through AAudio (`apps/flutter/rust/src/own.rs`, M0), behind a [`Switched`]
//! turned by Preferences' "jackbird's own player"; the Makepad app's is jackbird's own alone
//! (`apps/makepad/src/own.rs`).

use jackbird_audio::Transition as Way;
use jackbird_ui_engine::domain::output::{OutputKind, OutputMode, OutputSettings, settings_for};
use jackbird_ui_engine::domain::transition::Transition;
use jackbird_ui_engine::library::{Intent, PlayerAct, QueueView, key_of};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock, Weak};
use std::time::Duration;

/// Where a queue's track is, as a file of this device.
pub enum File {
    /// Here.
    Here(PathBuf),
    /// On its way (a server's song being downloaded): [`Playing::arrived`] or [`Playing::lost`]
    /// says when it is here, or why it will not be.
    Coming,
    /// Nowhere: its folder is not open.
    Missing,
}

/// A queue's track (`root`, `track`) as a file of this device.
pub type Files = Box<dyn Fn(&str, &str) -> File + Send + Sync>;

/// Sends the engine something the player said.
pub type Tell = Box<dyn Fn(Intent) + Send + Sync>;

/// What a sound says of its songs.
#[derive(Clone, Debug, PartialEq)]
pub enum Heard {
    /// A song started sounding: the one loaded, or the next one, by itself.
    Started {
        /// Its key (`root:track`).
        key: String,
    },
    /// The song ended and there is no next one.
    Ended {
        /// Its key.
        key: String,
    },
    /// A song could not be played; nothing plays.
    Failed {
        /// Its key.
        key: String,
        /// Why.
        message: String,
    },
}

/// Hears what a sound says, on whatever thread it says it.
pub type Hear = Box<dyn Fn(Heard) + Send + Sync>;

/// Where a sound is.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sounding {
    /// The song sounding.
    pub key: Option<String>,
    /// Whether it plays (not paused, not ended).
    pub playing: bool,
    /// Seconds into it.
    pub position: f64,
    /// Its length in seconds, when known.
    pub duration: Option<f64>,
    /// Its codec as decoded ("FLAC", "MP3"…).
    pub codec: Option<String>,
    /// Its rate (Hz), when known; 0 before.
    pub rate: u32,
    /// Its depth (bits), when known; 0 before.
    pub bits: u32,
    /// How it reaches the device, once it sounds there.
    pub route: Option<Reaching>,
}

/// How a song reaches the device (`jackbird-audio`'s `Route`), as the interface says it.
#[derive(Clone, Debug, PartialEq)]
pub struct Reaching {
    /// The device's name.
    pub device: String,
    /// The rate the device runs at.
    pub rate: u32,
    /// How faithful the way is: "bit-perfect", "mixer" or "converted"; on the phone, "volume" too
    /// (bit-perfect but for its volume), and "silent" (the DAC does not answer).
    pub fidelity: &'static str,
    /// Whether the system says the device is a DAC of one's own.
    pub dac: bool,
}

/// What plays the songs: a file loaded (at a second, playing or not), the one to follow it, and
/// the keys of a player.
pub trait Sound: Send + Sync {
    /// Loads `file` (the song `key`) at `at` seconds, playing or not.
    fn load(&self, file: &Path, key: &str, at: f64, play: bool);
    /// The song to follow the one loaded, or none.
    fn set_next(&self, next: Option<(&Path, &str)>);
    /// Plays the song loaded.
    fn play(&self);
    /// Pauses it.
    fn pause(&self);
    /// Stops, with nothing loaded.
    fn stop(&self);
    /// Moves the song loaded to `seconds`.
    fn seek(&self, seconds: f64);
    /// How one song follows another.
    fn set_transition(&self, way: Way);
    /// Where it is.
    fn status(&self) -> Sounding;
    /// The spectrum of what it sounds last (bins 0–255, low first) and the rate it plays at;
    /// none from a sound that gives none (the phone's player).
    fn spectrum(&self) -> Option<(Vec<u8>, u32)> {
        None
    }
    /// The output chosen (shared or exclusive, a device or the system's default); nothing for a
    /// sound that has one way only (the phone's player).
    fn configure(&self, _settings: &OutputSettings) {}
    /// Bit-perfect to a USB DAC or not (the phone's player); nothing for the desktop's.
    fn set_bit_perfect(&self, _on: bool) {}
    /// jackbird's own player in place of the phone's ([`Switched`]); nothing for a sound that has
    /// one player only.
    fn set_own_player(&self, _on: bool) {}
    /// The formats the USB DAC takes bit-perfect, as the sound was told last ("": none told, or
    /// a sound that is not told).
    fn dac_offers(&self) -> String {
        String::new()
    }
    /// Whether it plays a server's song from its address (the phone's player: Media3 streams it),
    /// rather than from a file (`jackbird-audio`'s, which reads it as it is downloaded).
    fn streams(&self) -> bool {
        false
    }
}

/// A sound shared (the phone's: also told what its player says).
impl<T: Sound + ?Sized> Sound for Arc<T> {
    fn load(&self, file: &Path, key: &str, at: f64, play: bool) {
        (**self).load(file, key, at, play);
    }
    fn set_next(&self, next: Option<(&Path, &str)>) {
        (**self).set_next(next);
    }
    fn play(&self) {
        (**self).play();
    }
    fn pause(&self) {
        (**self).pause();
    }
    fn stop(&self) {
        (**self).stop();
    }
    fn seek(&self, seconds: f64) {
        (**self).seek(seconds);
    }
    fn set_transition(&self, way: Way) {
        (**self).set_transition(way);
    }
    fn status(&self) -> Sounding {
        (**self).status()
    }
    fn spectrum(&self) -> Option<(Vec<u8>, u32)> {
        (**self).spectrum()
    }
    fn configure(&self, settings: &OutputSettings) {
        (**self).configure(settings);
    }
    fn set_bit_perfect(&self, on: bool) {
        (**self).set_bit_perfect(on);
    }
    fn set_own_player(&self, on: bool) {
        (**self).set_own_player(on);
    }
    fn dac_offers(&self) -> String {
        (**self).dac_offers()
    }
    fn streams(&self) -> bool {
        (**self).streams()
    }
}

/// What `jackbird-audio`'s player says, as a sound says it.
pub fn heard_of(event: jackbird_audio::Event) -> Heard {
    match event {
        jackbird_audio::Event::Started { key, .. } => Heard::Started { key },
        jackbird_audio::Event::Ended { key } => Heard::Ended { key },
        jackbird_audio::Event::Failed { key, message } => Heard::Failed { key, message },
    }
}

/// Where `jackbird-audio`'s player is, as a sound says it.
pub fn sounding_of(status: jackbird_audio::Status) -> Sounding {
    Sounding {
        key: status.key,
        playing: status.playing,
        position: status.position,
        duration: status.duration,
        codec: status.codec,
        rate: status.format.map_or(0, |format| format.rate),
        bits: status.format.map_or(0, |format| format.bits),
        route: status.route.map(|route| Reaching {
            device: route.device,
            rate: route.rate,
            fidelity: match route.fidelity {
                _ if route.silent => "silent",
                jackbird_audio::Fidelity::BitPerfect => "bit-perfect",
                jackbird_audio::Fidelity::Mixer => "mixer",
                jackbird_audio::Fidelity::Converted => "converted",
            },
            dac: route.dac,
        }),
    }
}

/// What [`Switched`] keeps of what its sounds were told, for the one switched to.
#[derive(Default)]
struct Given {
    /// The song loaded (its file and key).
    loaded: Option<(PathBuf, String)>,
    /// The one handed to follow it.
    next: Option<(PathBuf, String)>,
    /// Whether it was to play (not paused, not ended, not failed).
    playing: bool,
}

/// Two sounds, one of them sounding: on Android, the phone's player (Media3) and jackbird's own
/// (the Flutter app's `own.rs`, M0), switched by Preferences' "jackbird's own player". What they are told goes
/// to the one sounding; how songs follow, and bit-perfect or not, to both. The song loaded and
/// the one after it are kept: switched, the other sound loads them where the first was (the
/// second it said, playing if it was to), and the first stops. What the one not sounding says
/// is not heard.
pub struct Switched {
    /// The phone's and the own player's, in that order.
    sounds: [Box<dyn Sound>; 2],
    /// Whether the own player sounds.
    own: Arc<AtomicBool>,
    told: Arc<Mutex<Given>>,
}

impl Switched {
    /// The phone's sound and the own one, as `phone` and `own` make them (given what to tell
    /// they hear), telling `hear` what the one sounding hears; the phone's sounds first.
    pub fn new(
        phone: impl FnOnce(Hear) -> Box<dyn Sound>,
        own: impl FnOnce(Hear) -> Box<dyn Sound>,
        hear: Hear,
    ) -> Switched {
        let hear: Arc<Hear> = Arc::new(hear);
        let on = Arc::new(AtomicBool::new(false));
        let told = Arc::new(Mutex::new(Given::default()));
        let heard = |mine: bool| -> Hear {
            let (hear, on, told) = (Arc::clone(&hear), Arc::clone(&on), Arc::clone(&told));
            Box::new(move |event| {
                if on.load(Ordering::SeqCst) != mine {
                    return;
                }
                {
                    let mut told = held(&told);
                    let is = |song: &Option<(PathBuf, String)>, key: &String| {
                        song.as_ref().is_some_and(|(_, song)| song == key)
                    };
                    match &event {
                        // The next song began by itself: it is the one loaded now.
                        Heard::Started { key } if is(&told.next, key) => told.loaded = told.next.take(),
                        Heard::Ended { key } | Heard::Failed { key, .. } if is(&told.loaded, key) => {
                            told.playing = false;
                        }
                        _ => {}
                    }
                }
                hear(event);
            })
        };
        let sounds = [phone(heard(false)), own(heard(true))];
        Switched { sounds, own: on, told }
    }

    /// The sound sounding.
    fn sounding(&self) -> &dyn Sound {
        &*self.sounds[usize::from(self.own.load(Ordering::SeqCst))]
    }
}

impl Sound for Switched {
    fn load(&self, file: &Path, key: &str, at: f64, play: bool) {
        {
            let mut told = held(&self.told);
            told.loaded = Some((file.to_path_buf(), key.to_string()));
            told.next = None;
            told.playing = play;
        }
        self.sounding().load(file, key, at, play);
    }
    fn set_next(&self, next: Option<(&Path, &str)>) {
        held(&self.told).next = next.map(|(file, key)| (file.to_path_buf(), key.to_string()));
        self.sounding().set_next(next);
    }
    fn play(&self) {
        held(&self.told).playing = true;
        self.sounding().play();
    }
    fn pause(&self) {
        held(&self.told).playing = false;
        self.sounding().pause();
    }
    fn stop(&self) {
        *held(&self.told) = Given::default();
        self.sounding().stop();
    }
    fn seek(&self, seconds: f64) {
        self.sounding().seek(seconds);
    }
    fn set_transition(&self, way: Way) {
        for sound in &self.sounds {
            sound.set_transition(way);
        }
    }
    fn status(&self) -> Sounding {
        self.sounding().status()
    }
    fn spectrum(&self) -> Option<(Vec<u8>, u32)> {
        self.sounding().spectrum()
    }
    fn configure(&self, settings: &OutputSettings) {
        for sound in &self.sounds {
            sound.configure(settings);
        }
    }
    fn set_bit_perfect(&self, on: bool) {
        for sound in &self.sounds {
            sound.set_bit_perfect(on);
        }
    }
    fn set_own_player(&self, on: bool) {
        let was = self.sounding();
        if self.own.load(Ordering::SeqCst) == on {
            return;
        }
        let now = was.status();
        // From now on what the first says is not heard; it stops.
        self.own.store(on, Ordering::SeqCst);
        was.stop();
        let (loaded, next, playing) = {
            let told = held(&self.told);
            (told.loaded.clone(), told.next.clone(), told.playing)
        };
        let Some((file, key)) = loaded else { return };
        let at = if now.key.as_ref() == Some(&key) {
            now.position
        } else {
            0.0
        };
        let sound = self.sounding();
        sound.load(&file, &key, at, playing);
        if let Some((file, key)) = &next {
            sound.set_next(Some((file, key)));
        }
    }
    fn dac_offers(&self) -> String {
        self.sounding().dac_offers()
    }
    fn streams(&self) -> bool {
        self.sounding().streams()
    }
}

/// `jackbird-audio`'s player, as the desktop plays.
#[cfg(not(target_os = "android"))]
struct Device(jackbird_audio::Player);

#[cfg(not(target_os = "android"))]
impl Sound for Device {
    fn load(&self, file: &Path, key: &str, at: f64, play: bool) {
        self.0.load(file, key, at, play);
    }
    fn set_next(&self, next: Option<(&Path, &str)>) {
        self.0.set_next(next);
    }
    fn play(&self) {
        self.0.play();
    }
    fn pause(&self) {
        self.0.pause();
    }
    fn stop(&self) {
        self.0.stop();
    }
    fn seek(&self, seconds: f64) {
        self.0.seek(seconds);
    }
    fn set_transition(&self, way: Way) {
        self.0.set_transition(way);
    }
    fn status(&self) -> Sounding {
        sounding_of(self.0.status())
    }
    fn spectrum(&self) -> Option<(Vec<u8>, u32)> {
        self.0.spectrum()
    }
    fn configure(&self, settings: &OutputSettings) {
        self.0.configure(jackbird_audio::Settings {
            mode: match settings.mode {
                OutputMode::Shared => jackbird_audio::Mode::Shared,
                OutputMode::Exclusive => jackbird_audio::Mode::Exclusive,
            },
            device: settings.device.clone(),
        });
    }
}

/// How often the position is reported while the music plays.
const TICK: Duration = Duration::from_millis(250);

#[derive(Default)]
struct State {
    /// The queue, as the engine sent it last.
    view: QueueView,
    /// The track loaded (`root:track`).
    loaded: Option<String>,
    /// The track handed to follow it.
    next: Option<String>,
    /// Whether it plays, as the engine was told.
    playing: bool,
    /// Why the track loaded cannot be played.
    failed: Option<String>,
    /// The track loaded played to its end (the queue's last, not repeated).
    ended: bool,
    /// How one song follows another, as the player was told.
    sound: Option<(Transition, u64)>,
    /// The track loaded is on its way: where it is to start, and whether it is to play then.
    waiting: Option<(f64, bool)>,
    /// The output the player was told of last (none: as it started, shared on the system's
    /// default).
    output: Option<OutputSettings>,
    /// Bit-perfect to a USB DAC, as the player was told last (none: not told yet).
    bit_perfect: Option<bool>,
    /// jackbird's own player, as the player was told last (none: not told yet).
    own_player: Option<bool>,
}

/// Where the player is, as the app draws it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Now {
    /// The track loaded (`root:track`).
    pub key: Option<String>,
    /// Whether it plays.
    pub playing: bool,
    /// Seconds into it.
    pub position: f64,
    /// Its length in seconds (0 while unknown).
    pub duration: f64,
    /// Its codec, as the player decodes it ("FLAC", "MP3"…), once it sounds.
    pub codec: Option<String>,
    /// Its rate, once it sounds.
    pub rate: u32,
    /// Its depth, once it sounds.
    pub bits: u32,
    /// How it reaches the device, once it sounds there.
    pub route: Option<Reaching>,
    /// Why it cannot be played.
    pub failed: Option<String>,
}

/// The player and what it follows.
pub struct Playing {
    player: Box<dyn Sound>,
    state: Mutex<State>,
    files: Files,
    tell: Tell,
}

fn held<T>(lock: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// The key of the queue's `at`-th track.
fn key_at(view: &QueueView, at: u32) -> Option<String> {
    let items = &view.queue.as_ref()?.items;
    items.get(at as usize).map(key_of)
}

/// `root:track` split at the root (a root's id has no colon; a track's path may).
fn parts(key: &str) -> Option<(&str, &str)> {
    key.split_once(':')
}

impl Playing {
    /// A player that opens its outputs with `outputs` (`jackbird-audio`'s player), as
    /// [`Playing::with`] does.
    #[cfg(not(target_os = "android"))]
    pub fn start(outputs: jackbird_audio::Outputs, files: Files, tell: Tell) -> Arc<Playing> {
        use jackbird_audio::{Player, Settings};
        Playing::with(
            |hear| {
                Box::new(Device(Player::new(outputs, Settings::default(), move |event| {
                    hear(heard_of(event));
                })))
            },
            files,
            tell,
        )
    }

    /// A player whose sound `sound` makes (given what to tell it hears), which finds the queue's
    /// files with `files` and tells the engine with `tell`; it reports its position while it
    /// plays, on a thread of its own.
    pub fn with(sound: impl FnOnce(Hear) -> Box<dyn Sound>, files: Files, tell: Tell) -> Arc<Playing> {
        let later: Arc<OnceLock<Weak<Playing>>> = Arc::new(OnceLock::new());
        let heard = Arc::clone(&later);
        let player = sound(Box::new(move |event| {
            if let Some(playing) = heard.get().and_then(Weak::upgrade) {
                playing.heard(event);
            }
        }));
        let playing = Arc::new(Playing {
            player,
            state: Mutex::new(State::default()),
            files,
            tell,
        });
        let _ = later.set(Arc::downgrade(&playing));
        let ticking = Arc::downgrade(&playing);
        let _ = std::thread::Builder::new()
            .name("jackbird-playing".into())
            .spawn(move || {
                loop {
                    std::thread::sleep(TICK);
                    let Some(playing) = ticking.upgrade() else { break };
                    playing.tick();
                }
            });
        playing
    }

    fn file(&self, key: &str) -> File {
        match parts(key) {
            Some((root, track)) => (self.files)(root, track),
            None => File::Missing,
        }
    }

    /// The file a track is in, if it is here now.
    fn here(&self, key: &str) -> Option<PathBuf> {
        match self.file(key) {
            File::Here(path) => Some(path),
            File::Coming | File::Missing => None,
        }
    }

    /// The track to follow the one loaded handed to the player (none while it is on its way).
    fn hand_next(&self, state: &mut State, next: Option<String>) {
        state.next.clone_from(&next);
        let file = next.as_ref().and_then(|key| self.here(key).map(|path| (path, key)));
        if next.is_some() && file.is_none() {
            // Handed once it is here.
            state.next = None;
        }
        self.player
            .set_next(file.as_ref().map(|(path, key)| (path.as_path(), key.as_str())));
    }

    /// A track on its way is here: loaded if it is current (playing if it was to), handed ahead
    /// if it is next.
    pub fn arrived(&self, key: &str) {
        let mut state = held(&self.state);
        let mut loads = false;
        if state.loaded.as_deref() == Some(key)
            && let Some((at, play)) = state.waiting
            && let Some(path) = self.here(key)
        {
            state.waiting = None;
            self.player.load(&path, key, at, play);
            // Loading drops the next one the player had, here before this one: handed again.
            state.next = None;
            loads = true;
        }
        let next = state
            .view
            .upcoming
            .first()
            .and_then(|&at| key_at(&state.view, at))
            .filter(|next| Some(next) != state.loaded.as_ref());
        if state.next.is_none() && (loads || next.as_deref() == Some(key)) {
            self.hand_next(&mut state, next);
        }
    }

    /// A track on its way will not come: why, if it is the one loaded.
    pub fn lost(&self, key: &str, why: String) {
        let tell = {
            let mut state = held(&self.state);
            if state.loaded.as_deref() != Some(key) || state.waiting.is_none() {
                return;
            }
            state.waiting = None;
            state.failed = Some(why);
            std::mem::replace(&mut state.playing, false).then_some(Intent::Playing { on: false })
        };
        if let Some(intent) = tell {
            (self.tell)(intent);
        }
    }

    /// The queue as the engine sent it: its current track loaded (unless it is already), the next
    /// one handed to the player. What the engine is to be told.
    pub fn follow(&self, view: QueueView) -> Vec<Intent> {
        let mut tells = Vec::new();
        let mut state = held(&self.state);
        let sound = (view.sound.transition, view.sound.crossfade_seconds.to_bits());
        if state.sound != Some(sound) {
            state.sound = Some(sound);
            self.player.set_transition(match view.sound.transition {
                Transition::Normal => Way::Normal,
                Transition::Gapless => Way::Gapless,
                Transition::Crossfade => Way::Crossfade {
                    seconds: view.sound.crossfade_seconds,
                },
            });
        }
        let current = key_at(&view, view.index);
        if current != state.loaded {
            state.loaded.clone_from(&current);
            state.next = None;
            state.failed = None;
            state.ended = false;
            state.waiting = None;
            let mut play = false;
            match current {
                None => self.player.stop(),
                Some(key) => {
                    // Back after a restart: at the same second, playing if it was. Else it plays,
                    // unless it is to wait (queued into an empty queue, or current while paused).
                    let (at, starts) = match view.resume {
                        Some(resume) => (resume.at, resume.play),
                        None => (0.0, view.cue.as_deref() != Some(key.as_str())),
                    };
                    match self.file(&key) {
                        File::Here(path) => {
                            self.player.load(&path, &key, at, starts);
                            play = starts;
                        }
                        // Loaded once it is here; it counts as playing meanwhile, if it is to.
                        File::Coming => {
                            self.player.stop();
                            state.waiting = Some((at, starts));
                            play = starts;
                        }
                        File::Missing => {
                            self.player.stop();
                            state.failed = Some("its folder is not open".into());
                        }
                    }
                }
            }
            if state.playing != play {
                state.playing = play;
                tells.push(Intent::Playing { on: play });
            }
        }
        // The next one, unless it is this one again (a queue of one repeating: restarted at its end).
        let next = view
            .upcoming
            .first()
            .and_then(|&at| key_at(&view, at))
            .filter(|key| Some(key) != state.loaded.as_ref());
        if next != state.next {
            self.hand_next(&mut state, next);
        }
        state.view = view;
        tells
    }

    /// What the engine asks of the track loaded. What the engine is to be told.
    pub fn act(&self, act: PlayerAct) -> Vec<Intent> {
        let mut state = held(&self.state);
        let Some(key) = state.loaded.clone() else {
            // Nothing loaded yet: it plays once it is.
            return if act == PlayerAct::Toggle {
                vec![Intent::ResumeQueue]
            } else {
                Vec::new()
            };
        };
        let play = match act {
            PlayerAct::Toggle => !state.playing,
            PlayerAct::Play => true,
            // Played to its end: it plays again from its start.
            PlayerAct::Restart => true,
        };
        // On its way: it plays (or not) once it is here.
        if let Some((at, _)) = state.waiting {
            state.waiting = Some((if act == PlayerAct::Restart { 0.0 } else { at }, play));
            let was = std::mem::replace(&mut state.playing, play);
            return if was == play {
                Vec::new()
            } else {
                vec![Intent::Playing { on: play }]
            };
        }
        if act == PlayerAct::Restart || (play && state.ended) {
            // The same track again from its start: loaded again, as it ended.
            let Some(path) = self.here(&key) else { return Vec::new() };
            self.player.load(&path, &key, 0.0, true);
            state.ended = false;
            state.failed = None;
            let was = std::mem::replace(&mut state.playing, true);
            return if was {
                Vec::new()
            } else {
                vec![Intent::Playing { on: true }]
            };
        }
        if play == state.playing || state.failed.is_some() {
            return Vec::new();
        }
        if play {
            self.player.play();
        } else {
            self.player.pause();
        }
        state.playing = play;
        vec![Intent::Playing { on: play }]
    }

    /// Pauses or resumes the track loaded (the play key, the media keys); with none, the queue's
    /// current one plays once loaded. What the engine is to be told.
    pub fn toggle(&self) -> Vec<Intent> {
        self.act(PlayerAct::Toggle)
    }

    /// Moves the track loaded to `seconds`.
    pub fn seek(&self, seconds: f64) {
        if held(&self.state).loaded.is_some() {
            self.player.seek(seconds.max(0.0));
        }
    }

    /// The spectrum of what sounds last (bins 0–255, low first) and the rate it plays at; none
    /// before anything sounds, or from a sound that gives none.
    pub fn spectrum(&self) -> Option<(Vec<u8>, u32)> {
        self.player.spectrum()
    }

    /// The output Preferences chose (`kind`, `device`: empty for the system's default), as the
    /// desktop app's `applyOutput`: the player told when it changes (the song sounding goes on
    /// where it was). Flutter has no embedded output: that choice plays shared.
    pub fn configure(&self, kind: OutputKind, device: &str) {
        let device = (!device.is_empty()).then_some(device);
        let settings = settings_for(kind, device).unwrap_or(OutputSettings {
            mode: OutputMode::Shared,
            device: device.map(String::from),
        });
        let mut state = held(&self.state);
        // As it started (shared, the system's default), it is not told again.
        let was = state.output.clone().unwrap_or(OutputSettings {
            mode: OutputMode::Shared,
            device: None,
        });
        state.output = Some(settings.clone());
        drop(state);
        if settings != was {
            self.player.configure(&settings);
        }
    }

    /// Preferences' "Bit-perfect to a USB DAC" (P7 step 9c), as the page's `applyPhoneOutput`: the
    /// player told once the preferences first come, then when it changes.
    pub fn bit_perfect(&self, on: bool) {
        let was = held(&self.state).bit_perfect.replace(on);
        if was != Some(on) {
            self.player.set_bit_perfect(on);
        }
    }

    /// Preferences' "jackbird's own player" (M0), as [`Playing::bit_perfect`]: the player told
    /// once the preferences first come, then when it changes.
    pub fn own_player(&self, on: bool) {
        let was = held(&self.state).own_player.replace(on);
        if was != Some(on) {
            self.player.set_own_player(on);
        }
    }

    /// The formats the USB DAC takes bit-perfect, as the player was told last ("": none).
    pub fn dac_offers(&self) -> String {
        self.player.dac_offers()
    }

    /// Whether the player sounding plays a server's song from its address, not from a file.
    pub fn streams(&self) -> bool {
        self.player.streams()
    }

    /// Where it is.
    pub fn now(&self) -> Now {
        let state = held(&self.state);
        let Sounding {
            key,
            position,
            duration,
            codec,
            rate,
            bits,
            route,
            ..
        } = self.player.status();
        // What the player says of another track (the one before, until the new one sounds) is not shown.
        let sounding = key.is_some() && key == state.loaded;
        Now {
            key: state.loaded.clone(),
            playing: state.playing,
            position: if sounding { position } else { 0.0 },
            duration: if sounding { duration.unwrap_or(0.0) } else { 0.0 },
            codec: codec.filter(|_| sounding),
            rate: if sounding { rate } else { 0 },
            bits: if sounding { bits } else { 0 },
            route: route.filter(|_| sounding),
            failed: state.failed.clone(),
        }
    }

    /// What the player's thread says.
    fn heard(&self, event: Heard) {
        let tell = {
            let mut state = held(&self.state);
            match event {
                // The next track began by itself: it is the one loaded now, and the queue moves on.
                Heard::Started { key } if state.next.as_ref() == Some(&key) => {
                    let at = state
                        .view
                        .upcoming
                        .iter()
                        .copied()
                        .find(|&at| key_at(&state.view, at).as_ref() == Some(&key));
                    state.loaded = Some(key);
                    state.next = None;
                    state.failed = None;
                    state.ended = false;
                    at.map(|at| Intent::QueueAdvanced { at })
                }
                Heard::Started { .. } => None,
                Heard::Ended { key } if state.loaded.as_ref() == Some(&key) => {
                    // The engine says what follows: the next track, or this one again (`Restart`).
                    state.playing = false;
                    state.ended = true;
                    Some(Intent::TrackEnded)
                }
                Heard::Ended { .. } => None,
                Heard::Failed { key, .. } if state.next.as_ref() == Some(&key) => {
                    // Not handed ahead after all: it is loaded when it becomes current, and says why then.
                    state.next = None;
                    None
                }
                Heard::Failed { key, message } if state.loaded.as_ref() == Some(&key) => {
                    state.failed = Some(message);
                    let was = state.playing;
                    state.playing = false;
                    was.then_some(Intent::Playing { on: false })
                }
                Heard::Failed { .. } => None,
            }
        };
        if let Some(intent) = tell {
            (self.tell)(intent);
        }
    }

    /// Where it is, told to the engine while it plays: it counts a play, and keeps the second.
    fn tick(&self) {
        let report = {
            let state = held(&self.state);
            let status = self.player.status();
            match (&state.loaded, status.key) {
                (Some(loaded), Some(key)) if state.playing && status.playing && *loaded == key => {
                    Some(Intent::TrackProgress {
                        key,
                        at: status.position,
                        length: status.duration.unwrap_or(0.0),
                    })
                }
                _ => None,
            }
        };
        if let Some(intent) = report {
            (self.tell)(intent);
        }
    }
}

#[cfg(test)]
mod tests;
