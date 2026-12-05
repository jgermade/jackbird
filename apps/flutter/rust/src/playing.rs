//! The app's player (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, P6 step 3): `jackbird-audio`'s
//! `Player` following the engine's queue, as `src/lib/player.ts` follows it with the desktop app's
//! native output. The engine says which track is current (`QueueView`), whether it starts paused
//! (`cue`) or where it comes back to (`resume`), and what follows (`upcoming`); this loads the
//! current track, hands the player the next one (it follows without a gap), and does what the
//! engine asks (`PlayerAct`). What the player says goes back as the page sends it: where it is
//! (`TrackProgress`, a few times a second while it plays), whether it plays (`Playing`), the next
//! track begun by itself (`QueueAdvanced`), the last one ended (`TrackEnded`).
//!
//! What the engine is told while its patches are delivered is returned (`follow`, `act`), for the
//! bridge to send once it has delivered them; what the player's thread hears is told at once.

use jackbird_audio::{Event, Outputs, Player, Settings, Status, Transition as Way};
use jackbird_ui_engine::domain::transition::Transition;
use jackbird_ui_engine::library::{Intent, PlayerAct, QueueView, key_of};
use std::path::PathBuf;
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
    /// Its rate and depth, once it sounds.
    pub rate: u32,
    pub bits: u32,
    /// Why it cannot be played.
    pub failed: Option<String>,
}

/// The player and what it follows.
pub struct Playing {
    player: Player,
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
    /// A player that opens its outputs with `outputs`, finds the queue's files with `files` and
    /// tells the engine with `tell`; it reports its position while it plays, on a thread of its own.
    pub fn start(outputs: Outputs, files: Files, tell: Tell) -> Arc<Playing> {
        let later: Arc<OnceLock<Weak<Playing>>> = Arc::new(OnceLock::new());
        let heard = Arc::clone(&later);
        let player = Player::new(outputs, Settings::default(), move |event| {
            if let Some(playing) = heard.get().and_then(Weak::upgrade) {
                playing.heard(event);
            }
        });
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
        if state.loaded.as_deref() == Some(key)
            && let Some((at, play)) = state.waiting
            && let Some(path) = self.here(key)
        {
            state.waiting = None;
            self.player.load(&path, key, at, play);
        }
        let next = state
            .view
            .upcoming
            .first()
            .and_then(|&at| key_at(&state.view, at))
            .filter(|next| Some(next) != state.loaded.as_ref());
        if state.next.is_none() && next.as_deref() == Some(key) {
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

    /// Where it is.
    pub fn now(&self) -> Now {
        let state = held(&self.state);
        let Status {
            key,
            position,
            duration,
            codec,
            format,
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
            rate: format.filter(|_| sounding).map_or(0, |format| format.rate),
            bits: format.filter(|_| sounding).map_or(0, |format| format.bits),
            failed: state.failed.clone(),
        }
    }

    /// What the player's thread says.
    fn heard(&self, event: Event) {
        let tell = {
            let mut state = held(&self.state);
            match event {
                // The next track began by itself: it is the one loaded now, and the queue moves on.
                Event::Started { key, .. } if state.next.as_ref() == Some(&key) => {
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
                Event::Started { .. } => None,
                Event::Ended { key } if state.loaded.as_ref() == Some(&key) => {
                    // The engine says what follows: the next track, or this one again (`Restart`).
                    state.playing = false;
                    state.ended = true;
                    Some(Intent::TrackEnded)
                }
                Event::Ended { .. } => None,
                Event::Failed { key, .. } if state.next.as_ref() == Some(&key) => {
                    // Not handed ahead after all: it is loaded when it becomes current, and says why then.
                    state.next = None;
                    None
                }
                Event::Failed { key, message } if state.loaded.as_ref() == Some(&key) => {
                    state.failed = Some(message);
                    let was = state.playing;
                    state.playing = false;
                    was.then_some(Intent::Playing { on: false })
                }
                Event::Failed { .. } => None,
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
