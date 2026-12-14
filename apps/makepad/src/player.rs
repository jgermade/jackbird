//! The player in the app (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, M2 step 2): `jackbird-playing`'s,
//! following the engine's queue, with this platform's sound (jackbird's own through AAudio on Android, a computer's
//! devices elsewhere); what the session's keys do; and when the session shows something new.

use crate::library::Remote;
use jackbird_playing::{Files, Now, Playing, Tell};
use jackbird_ui_engine::library::Intent;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The player, with this platform's sound.
pub fn start(files: Files, tell: Tell) -> Arc<Playing> {
    #[cfg(target_os = "android")]
    {
        Playing::with(crate::own::sound, files, tell)
    }
    #[cfg(not(target_os = "android"))]
    {
        Playing::start(outputs(), files, tell)
    }
}

/// A computer's outputs: its devices, or with `JACKBIRD_AUDIO=capture` a capture of what they would have played
/// (a machine with no sound, as CI's and this container's), as the Flutter app's.
#[cfg(not(target_os = "android"))]
fn outputs() -> jackbird_audio::Outputs {
    use jackbird_audio::{Capture, CaptureOutput, DeviceOutput, Output, Settings};
    use std::sync::Mutex;
    if std::env::var("JACKBIRD_AUDIO").as_deref() == Ok("capture") {
        Box::new(|_: &Settings| {
            Box::new(CaptureOutput::new(Arc::new(Mutex::new(Capture::default())), None, 1)) as Box<dyn Output>
        })
    } else {
        Box::new(|settings: &Settings| Box::new(DeviceOutput::new(settings)) as Box<dyn Output>)
    }
}

/// What came from the session (`Playing.java`) or the faceplate: one of its keys, where to seek, or the phone's
/// volume.
#[derive(Debug, PartialEq)]
pub enum Event {
    Play,
    Pause,
    Next,
    Previous,
    /// The notification swiped away, paused: the person let the music go.
    Stop,
    /// To this second.
    Seek(f64),
    /// The phone's volume, as a gain (0–1).
    Gain(f32),
}

impl Event {
    /// The event as the session says it ("play", "seek 1500", "gain 0.5"…); none for another.
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    pub fn of(said: &str) -> Option<Event> {
        let (word, rest) = said.split_once(' ').unwrap_or((said, ""));
        Some(match word {
            "play" => Event::Play,
            "pause" => Event::Pause,
            "next" => Event::Next,
            "previous" => Event::Previous,
            "stop" => Event::Stop,
            "seek" => Event::Seek(rest.parse::<f64>().ok()? / 1000.0),
            "gain" => Event::Gain(rest.parse().ok()?),
            _ => return None,
        })
    }
}

/// Does what the session (or the faceplate) asked, at once, on the thread it came on: play and pause through the player, next and
/// previous to the engine, a seek to the player.
pub fn answer(remote: &Remote, event: &Event) {
    let Some(playing) = remote.playing() else {
        return;
    };
    match *event {
        Event::Play if !playing.now().playing => remote.tell(playing.toggle()),
        Event::Pause | Event::Stop if playing.now().playing => remote.tell(playing.toggle()),
        Event::Play | Event::Pause | Event::Stop => {}
        Event::Next => remote.send(Intent::QueueNext),
        Event::Previous => remote.send(Intent::QueuePrevious),
        Event::Seek(seconds) => playing.seek(seconds),
        #[cfg(target_os = "android")]
        Event::Gain(gain) => crate::own::gain_given(gain),
        #[cfg(not(target_os = "android"))]
        Event::Gain(_) => {}
    }
}

/// What the session shows of the player: the song, playing or not, its length, and where it was when told.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    pub key: Option<String>,
    pub playing: bool,
    /// Its length, in whole milliseconds (0 while unknown).
    pub length: u64,
    /// Where it was, in milliseconds, when shown.
    pub position: u64,
}

#[cfg_attr(not(target_os = "android"), allow(dead_code))]
impl Shown {
    /// The player as it is now.
    pub fn of(now: &Now) -> Shown {
        Shown {
            key: now.key.clone(),
            playing: now.playing,
            length: (now.duration * 1000.0) as u64,
            position: (now.position * 1000.0) as u64,
        }
    }

    /// Whether the session must be told `now`, shown `since` ago: another song, playing or not, its length known,
    /// or where it is moved from where it would be by now (a seek) by more than a second and a half.
    pub fn told_again(&self, since: Duration, now: &Shown) -> bool {
        if self.key != now.key || self.playing != now.playing || self.length != now.length {
            return true;
        }
        let expected = if self.playing {
            self.position + since.as_millis() as u64
        } else {
            self.position
        };
        expected.abs_diff(now.position) > 1500
    }
}

/// What the session was told last, and when.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
#[derive(Default)]
pub struct Told {
    last: Option<(Shown, Instant)>,
}

#[cfg_attr(not(target_os = "android"), allow(dead_code))]
impl Told {
    /// The player as it is now, if the session must be told it (then it is taken as told).
    pub fn take(&mut self, now: &Now) -> Option<Shown> {
        let shown = Shown::of(now);
        let again = match &self.last {
            None => shown.key.is_some(),
            Some((last, at)) => last.told_again(at.elapsed(), &shown),
        };
        if again {
            self.last = Some((shown.clone(), Instant::now()));
        }
        again.then_some(shown)
    }

    /// Whether the song is another than the one told last (its cover is then sent).
    pub fn new_song(&self, key: &Option<String>) -> bool {
        self.last.as_ref().is_none_or(|(last, _)| &last.key != key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sessions_events_are_read() {
        assert_eq!(Event::of("play"), Some(Event::Play));
        assert_eq!(Event::of("seek 1500"), Some(Event::Seek(1.5)));
        assert_eq!(Event::of("gain 0.25"), Some(Event::Gain(0.25)));
        assert_eq!(Event::of("seek"), None);
        assert_eq!(Event::of("error: no class"), None);
    }

    fn now(key: &str, playing: bool, position: f64) -> Now {
        Now {
            key: Some(key.into()),
            playing,
            position,
            duration: 200.0,
            ..Now::default()
        }
    }

    #[test]
    fn the_session_is_told_what_changed_and_a_seek() {
        let first = Shown::of(&now("r:a", true, 10.0));
        // Playing on as expected: nothing to tell.
        assert!(!first.told_again(Duration::from_secs(5), &Shown::of(&now("r:a", true, 15.2))));
        // A seek, paused, another song.
        assert!(first.told_again(Duration::from_secs(5), &Shown::of(&now("r:a", true, 60.0))));
        assert!(first.told_again(Duration::from_secs(1), &Shown::of(&now("r:a", false, 11.0))));
        assert!(first.told_again(Duration::from_secs(1), &Shown::of(&now("r:b", true, 0.0))));
        let mut told = Told::default();
        assert!(
            told.take(&Now::default()).is_none(),
            "nothing loaded: nothing to tell yet"
        );
        assert!(told.take(&now("r:a", true, 0.0)).is_some());
        assert!(!told.new_song(&Some("r:a".into())));
        assert!(told.take(&now("r:a", true, 0.1)).is_none());
    }
}
