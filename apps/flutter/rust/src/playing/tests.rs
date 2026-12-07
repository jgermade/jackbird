//! The player following a queue as the engine sends it, over the capture output (what a device
//! would have been given, sped up): what it tells the engine, and what it plays.

use super::*;
use jackbird_audio::{Capture, CaptureOutput, Output, Outputs, Settings};
use jackbird_ui_engine::domain::queue::{PlaybackQueue, QueueItem};
use jackbird_ui_engine::library::Resume;
use std::path::Path;
use std::sync::mpsc::{Receiver, channel};
use std::time::Instant;

/// A player over the capture output (`speed` times a device's pace), on `fixtures/audio/` as root
/// `r`, and what it tells the engine.
fn playing(speed: u32) -> (Arc<Playing>, Arc<Mutex<Capture>>, Receiver<Intent>) {
    playing_with(speed, Arc::default())
}

/// The same, with root `s` a server's: its songs are on their way until they are in `arrived`.
fn playing_with(speed: u32, arrived: Arc<Mutex<Vec<String>>>) -> (Arc<Playing>, Arc<Mutex<Capture>>, Receiver<Intent>) {
    let capture = Arc::new(Mutex::new(Capture::default()));
    let outputs: Outputs = {
        let capture = Arc::clone(&capture);
        Box::new(move |_: &Settings| Box::new(CaptureOutput::new(Arc::clone(&capture), None, speed)) as Box<dyn Output>)
    };
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/audio");
    let files: Files = Box::new(move |root, track| match root {
        "r" => File::Here(folder.join(track)),
        "s" if held(&arrived).iter().any(|here| here == track) => File::Here(folder.join(track)),
        "s" => File::Coming,
        _ => File::Missing,
    });
    let (sender, told) = channel();
    let tell: Tell = Box::new(move |intent| {
        let _ = sender.send(intent);
    });
    (Playing::start(outputs, files, tell), capture, told)
}

/// A queue of `tracks` (of root `r`) at `index`, the rest following in order.
fn queue(tracks: &[&str], index: u32) -> QueueView {
    QueueView {
        queue: Some(PlaybackQueue {
            items: tracks
                .iter()
                .map(|track| QueueItem {
                    root_id: "r".into(),
                    track_id: (*track).into(),
                    queued: None,
                    mixed: None,
                })
                .collect(),
            source_label: String::new(),
        }),
        index,
        upcoming: (index + 1..tracks.len() as u32).collect(),
        ..QueueView::default()
    }
}

/// What the player tells until `last` (or ten seconds pass).
fn until(told: &Receiver<Intent>, last: impl Fn(&Intent) -> bool) -> Vec<Intent> {
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut seen = Vec::new();
    while let Some(left) = deadline.checked_duration_since(Instant::now()) {
        let Ok(intent) = told.recv_timeout(left) else { break };
        let done = last(&intent);
        seen.push(intent);
        if done {
            return seen;
        }
    }
    panic!("not told what was waited for; told {seen:?}");
}

/// Waits for `ready` of where the player is (or two seconds).
fn settles(playing: &Playing, ready: impl Fn(&Now) -> bool) -> Now {
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        let now = playing.now();
        if ready(&now) || Instant::now() > deadline {
            return now;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn a_queue_plays_through_gapless_then_its_last_track_again() {
    let (playing, capture, told) = playing(40);
    let tracks = ["flac-24-96.flac", "flac-24-96-b.flac"];
    assert_eq!(
        playing.follow(queue(&tracks, 0)),
        vec![Intent::Playing { on: true }],
        "the current track loads and plays"
    );
    // The next track begins by itself: the queue moves on to it, and then it ends.
    let heard = until(&told, |intent| matches!(intent, Intent::QueueAdvanced { .. }));
    assert_eq!(heard.last(), Some(&Intent::QueueAdvanced { at: 1 }));
    assert_eq!(
        playing.follow(queue(&tracks, 1)),
        vec![],
        "the track advanced to is the one loaded"
    );
    until(&told, |intent| *intent == Intent::TrackEnded);
    {
        let capture = held(&capture);
        assert_eq!(capture.opens.len(), 1, "the same format: one opening, no gap");
        let (format, _, bytes) = &capture.opens[0];
        assert_eq!((format.rate, format.bits), (96000, 24));
        assert_eq!(
            bytes.len(),
            (24000 + 19200) * 2 * 4,
            "every frame of both, in 24-in-32 bits"
        );
    }
    // Repeating it: the engine asks for it again from its start.
    assert_eq!(playing.act(PlayerAct::Restart), vec![Intent::Playing { on: true }]);
    until(&told, |intent| *intent == Intent::TrackEnded);
    // Played to its end, the play key plays it again.
    assert_eq!(playing.toggle(), vec![Intent::Playing { on: true }]);
    until(&told, |intent| *intent == Intent::TrackEnded);
    let capture = held(&capture);
    let taken: usize = capture.opens.iter().map(|(_, _, bytes)| bytes.len()).sum();
    assert_eq!(taken, (24000 + 19200 + 19200 + 19200) * 2 * 4);
}

#[test]
fn back_at_the_second_kept_paused_by_its_key_and_moved() {
    let (playing, _, told) = playing(4);
    let mut view = queue(&["silence-20s.flac", "flac-16-44.flac"], 0);
    view.resume = Some(Resume { at: 12.0, play: true });
    assert_eq!(playing.follow(view), vec![Intent::Playing { on: true }]);
    let now = settles(&playing, |now| now.position >= 12.0);
    assert_eq!(now.key.as_deref(), Some("r:silence-20s.flac"));
    assert!(
        now.position >= 12.0 && now.position < 14.0,
        "from where it was: {now:?}"
    );
    assert_eq!(
        (now.duration.round(), now.codec.as_deref(), now.bits),
        (20.0, Some("FLAC"), 16)
    );
    // Where it is, told while it plays.
    let heard = until(&told, |intent| matches!(intent, Intent::TrackProgress { .. }));
    let Some(Intent::TrackProgress { key, at, length }) = heard.last() else {
        unreachable!()
    };
    assert_eq!(key, "r:silence-20s.flac");
    assert!(*at >= 12.0 && length.round() == 20.0, "{at} of {length}");

    assert_eq!(playing.toggle(), vec![Intent::Playing { on: false }]);
    let paused = settles(&playing, |now| !now.playing).position;
    std::thread::sleep(Duration::from_millis(300));
    assert!((playing.now().position - paused).abs() < 0.2, "paused, it stays");
    playing.seek(3.0);
    assert!(settles(&playing, |now| now.position < 4.0).position < 4.0, "moved");
    assert_eq!(playing.toggle(), vec![Intent::Playing { on: true }]);
    assert_eq!(playing.toggle(), vec![Intent::Playing { on: false }]);
}

#[test]
fn a_track_cued_waits_and_the_engine_plays_it() {
    let (playing, _, _) = playing(40);
    let mut view = queue(&["flac-16-44.flac"], 0);
    view.cue = Some("r:flac-16-44.flac".into());
    assert_eq!(playing.follow(view), vec![], "loaded paused");
    assert!(!settles(&playing, |now| now.duration > 0.0).playing);
    assert_eq!(playing.act(PlayerAct::Play), vec![Intent::Playing { on: true }]);
    assert_eq!(playing.act(PlayerAct::Play), vec![], "already playing");
    // The queue emptied: the music stops.
    assert_eq!(
        playing.follow(QueueView::default()),
        vec![Intent::Playing { on: false }]
    );
    assert_eq!(playing.now().key, None);
    assert_eq!(
        playing.toggle(),
        vec![Intent::ResumeQueue],
        "nothing loaded: once it is"
    );
}

#[test]
fn a_file_it_cannot_play_says_why() {
    let (playing, _, _) = playing(40);
    playing.follow(queue(&["cases.json"], 0));
    let now = settles(&playing, |now| now.failed.is_some());
    assert!(now.failed.is_some() && !now.playing, "{now:?}");
    playing.follow(queue(&["gone.flac"], 0));
    assert!(settles(&playing, |now| now.failed.is_some()).failed.is_some());
    // A root not open here.
    let mut view = queue(&["flac-16-44.flac"], 0);
    if let Some(queue) = view.queue.as_mut() {
        queue.items[0].root_id = "elsewhere".into();
    }
    playing.follow(view);
    assert_eq!(playing.now().failed.as_deref(), Some("its folder is not open"));
}

#[test]
fn a_servers_song_plays_once_it_is_here_and_says_why_if_it_never_comes() {
    let arrived = Arc::new(Mutex::new(Vec::new()));
    let (playing, capture, told) = playing_with(4, Arc::clone(&arrived));
    let mut view = queue(&["flac-16-44.flac", "silence-20s.flac"], 0);
    if let Some(queue) = view.queue.as_mut() {
        for item in &mut queue.items {
            item.root_id = "s".into();
        }
    }
    // Played as soon as it is here: the engine hears it plays at once.
    assert_eq!(playing.follow(view.clone()), vec![Intent::Playing { on: true }]);
    let now = playing.now();
    assert!(now.playing && now.failed.is_none() && now.position == 0.0, "{now:?}");
    assert!(held(&capture).opens.is_empty(), "nothing sounds before it is here");
    held(&arrived).push("flac-16-44.flac".into());
    playing.arrived("s:flac-16-44.flac");
    let now = settles(&playing, |now| now.codec.is_some());
    assert_eq!(now.codec.as_deref(), Some("FLAC"));
    // The next one, once here, follows it.
    held(&arrived).push("silence-20s.flac".into());
    playing.arrived("s:silence-20s.flac");
    until(&told, |intent| matches!(intent, Intent::QueueAdvanced { at: 1 }));

    // One that never comes says why.
    view.index = 0;
    if let Some(queue) = view.queue.as_mut() {
        queue.items[0].track_id = "gone.flac".into();
    }
    playing.follow(view);
    playing.lost("s:gone.flac", "no such song".into());
    let now = playing.now();
    assert_eq!(now.failed.as_deref(), Some("no such song"));
    assert!(!now.playing);
}

#[test]
fn a_servers_song_plays_from_its_file_as_it_comes() {
    use std::io::Write;
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/audio/flac-24-96.flac");
    let bytes = std::fs::read(fixture).unwrap();
    let part = std::env::temp_dir().join(format!("jackbird-playing-coming-{}.part.flac", std::process::id()));
    let mut out = std::fs::File::create(&part).unwrap();
    // Its first bytes are here, the rest coming.
    let arrival = jackbird_audio::coming(&part, Some(bytes.len() as u64));
    out.write_all(&bytes[..16 << 10]).unwrap();
    arrival.wrote(16 << 10);
    let capture = Arc::new(Mutex::new(Capture::default()));
    let outputs: Outputs = {
        let capture = Arc::clone(&capture);
        Box::new(move |_: &Settings| Box::new(CaptureOutput::new(Arc::clone(&capture), None, 40)) as Box<dyn Output>)
    };
    let file = part.clone();
    let files: Files = Box::new(move |_, _| File::Here(file.clone()));
    let (sender, told) = channel();
    let playing = Playing::start(outputs, files, Box::new(move |intent| drop(sender.send(intent))));
    let mut view = queue(&["flac-24-96.flac"], 0);
    if let Some(queue) = view.queue.as_mut() {
        queue.items[0].root_id = "s".into();
    }
    assert_eq!(playing.follow(view), vec![Intent::Playing { on: true }]);
    let writer = std::thread::spawn(move || {
        let mut written = 16 << 10;
        for piece in bytes[written..].chunks(8 << 10) {
            std::thread::sleep(Duration::from_millis(5));
            out.write_all(piece).unwrap();
            written += piece.len();
            arrival.wrote(written as u64);
        }
        arrival.ended(Ok(()));
    });
    until(&told, |intent| *intent == Intent::TrackEnded);
    writer.join().unwrap();
    let now = playing.now();
    assert!(now.failed.is_none(), "{now:?}");
    let capture = held(&capture);
    let taken: usize = capture.opens.iter().map(|(_, _, bytes)| bytes.len()).sum();
    assert_eq!(taken, 24000 * 2 * 4, "every frame of it, as it came");
    let _ = std::fs::remove_file(&part);
}

#[test]
fn the_spectrum_is_the_players_once_a_track_sounds() {
    let (playing, _, _told) = playing(1);
    assert_eq!(playing.spectrum(), None, "nothing sounds yet");
    playing.follow(queue(&["silence-20s.flac"], 0));
    let deadline = Instant::now() + Duration::from_secs(5);
    let heard = loop {
        if let Some(heard) = playing.spectrum() {
            break heard;
        }
        assert!(Instant::now() < deadline, "no spectrum while it plays");
        std::thread::sleep(Duration::from_millis(10));
    };
    // The analyser's bins (Web Audio's 8192 points, halved) at the rate it plays (the silence's 8 kHz).
    let (bins, rate) = heard;
    assert_eq!((bins.len(), rate), (4096, 8000));
    // Silence lights nothing: what the display shows is made from these (`player_spectrum`).
    assert!(bins.iter().all(|&bin| bin == 0));
}

/// A sound that gives no spectrum (the phone's player): only what every sound does.
struct Mute;

impl Sound for Mute {
    fn load(&self, _: &Path, _: &str, _: f64, _: bool) {}
    fn set_next(&self, _: Option<(&Path, &str)>) {}
    fn play(&self) {}
    fn pause(&self) {}
    fn stop(&self) {}
    fn seek(&self, _: f64) {}
    fn set_transition(&self, _: Way) {}
    fn status(&self) -> Sounding {
        Sounding::default()
    }
}

#[test]
fn a_sound_without_a_spectrum_gives_none() {
    let playing = Playing::with(
        |_| Box::new(Arc::new(Mute)),
        Box::new(|_, _| File::Missing),
        Box::new(|_| {}),
    );
    assert_eq!(playing.spectrum(), None);
}

/// A sound that keeps the outputs it was told of, and whether bit-perfect.
#[derive(Default)]
struct Told(Mutex<Vec<OutputSettings>>, Mutex<Vec<bool>>);

impl Sound for Told {
    fn load(&self, _: &Path, _: &str, _: f64, _: bool) {}
    fn set_next(&self, _: Option<(&Path, &str)>) {}
    fn play(&self) {}
    fn pause(&self) {}
    fn stop(&self) {}
    fn seek(&self, _: f64) {}
    fn set_transition(&self, _: Way) {}
    fn status(&self) -> Sounding {
        Sounding::default()
    }
    fn configure(&self, settings: &OutputSettings) {
        held(&self.0).push(settings.clone());
    }
    fn set_bit_perfect(&self, on: bool) {
        held(&self.1).push(on);
    }
}

#[test]
fn the_output_chosen_is_told_when_it_changes() {
    let sound = Arc::new(Told::default());
    let playing = {
        let sound = Arc::clone(&sound);
        Playing::with(
            move |_| Box::new(sound),
            Box::new(|_, _| File::Missing),
            Box::new(|_| {}),
        )
    };
    let told = || held(&sound.0).clone();
    let settings = |mode, device: Option<&str>| OutputSettings {
        mode,
        device: device.map(String::from),
    };
    // As it started (shared, the system's default): nothing to tell.
    playing.configure(OutputKind::Shared, "");
    assert_eq!(told(), vec![]);
    playing.configure(OutputKind::Exclusive, "");
    playing.configure(OutputKind::Exclusive, "");
    assert_eq!(told(), vec![settings(OutputMode::Exclusive, None)], "told once");
    playing.configure(OutputKind::Shared, "usb-dac");
    // Flutter has no embedded output: that choice plays shared, on the system's default.
    playing.configure(OutputKind::Embedded, "");
    assert_eq!(
        told(),
        vec![
            settings(OutputMode::Exclusive, None),
            settings(OutputMode::Shared, Some("usb-dac")),
            settings(OutputMode::Shared, None),
        ]
    );
}

#[test]
fn bit_perfect_is_told_once_the_preferences_come_then_when_it_changes() {
    let sound = Arc::new(Told::default());
    let playing = {
        let sound = Arc::clone(&sound);
        Playing::with(
            move |_| Box::new(sound),
            Box::new(|_, _| File::Missing),
            Box::new(|_| {}),
        )
    };
    let told = || held(&sound.1).clone();
    // Off, as the preferences first come: told (the page's player is told at start too).
    playing.bit_perfect(false);
    playing.bit_perfect(false);
    assert_eq!(told(), vec![false]);
    playing.bit_perfect(true);
    playing.bit_perfect(true);
    playing.bit_perfect(false);
    assert_eq!(told(), vec![false, true, false]);
}
