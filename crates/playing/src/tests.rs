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
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/audio");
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
                    disc: None,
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
fn the_next_song_here_before_the_current_one_still_follows_it() {
    let arrived = Arc::new(Mutex::new(Vec::new()));
    let (playing, capture, told) = playing_with(4, Arc::clone(&arrived));
    let mut view = queue(&["flac-24-96.flac", "flac-24-96-b.flac"], 0);
    view.sound.transition = Transition::Gapless;
    if let Some(queue) = view.queue.as_mut() {
        for item in &mut queue.items {
            item.root_id = "s".into();
        }
    }
    playing.follow(view);
    for song in ["flac-24-96-b.flac", "flac-24-96.flac"] {
        held(&arrived).push(song.into());
        playing.arrived(&format!("s:{song}"));
    }
    until(&told, |intent| matches!(intent, Intent::QueueAdvanced { at: 1 }));
    assert_eq!(held(&capture).opens.len(), 1, "the two share a format, and one opening");
}

#[test]
fn a_servers_song_plays_from_its_file_as_it_comes() {
    use std::io::Write;
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/audio/flac-24-96.flac");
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

/// A sound that keeps the outputs it was told of, whether bit-perfect, and whether its own player.
#[derive(Default)]
struct Told(Mutex<Vec<OutputSettings>>, Mutex<Vec<bool>>, Mutex<Vec<bool>>);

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
    fn set_own_player(&self, on: bool) {
        held(&self.2).push(on);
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

#[test]
fn the_own_player_is_told_once_the_preferences_come_then_when_it_changes() {
    let sound = Arc::new(Told::default());
    let playing = {
        let sound = Arc::clone(&sound);
        Playing::with(
            move |_| Box::new(sound),
            Box::new(|_, _| File::Missing),
            Box::new(|_| {}),
        )
    };
    let told = || held(&sound.2).clone();
    playing.own_player(false);
    playing.own_player(false);
    playing.own_player(true);
    playing.own_player(true);
    assert_eq!(told(), vec![false, true]);
}

/// A sound that writes down what it is told, says where it is as it is set, and hears what the
/// test says it heard.
struct Logged {
    name: &'static str,
    log: Arc<Mutex<Vec<String>>>,
    sounding: Mutex<Sounding>,
    hear: Hear,
}

impl Logged {
    fn note(&self, what: String) {
        held(&self.log).push(format!("{} {what}", self.name));
    }
}

impl Sound for Logged {
    fn load(&self, file: &Path, key: &str, at: f64, play: bool) {
        self.note(format!("load {} {key} {at} {play}", file.display()));
    }
    fn set_next(&self, next: Option<(&Path, &str)>) {
        self.note(format!("next {:?}", next.map(|(_, key)| key)));
    }
    fn play(&self) {
        self.note("play".into());
    }
    fn pause(&self) {
        self.note("pause".into());
    }
    fn stop(&self) {
        self.note("stop".into());
    }
    fn seek(&self, seconds: f64) {
        self.note(format!("seek {seconds}"));
    }
    fn set_transition(&self, way: Way) {
        self.note(format!("transition {way:?}"));
    }
    fn status(&self) -> Sounding {
        held(&self.sounding).clone()
    }
    fn set_bit_perfect(&self, on: bool) {
        self.note(format!("bit-perfect {on}"));
    }
    fn dac_offers(&self) -> String {
        format!("{}'s", self.name)
    }
    fn streams(&self) -> bool {
        self.name == "phone"
    }
}

/// The phone's sound and the own one, switched, what each was told written down, and what the
/// switched one heard.
struct Switching {
    switched: Switched,
    log: Arc<Mutex<Vec<String>>>,
    heard: Arc<Mutex<Vec<Heard>>>,
    phone: Arc<Logged>,
    own: Arc<Logged>,
}

fn switching() -> Switching {
    let log = Arc::new(Mutex::new(Vec::new()));
    let heard = Arc::new(Mutex::new(Vec::new()));
    let (phone, own) = (Arc::new(OnceLock::new()), Arc::new(OnceLock::new()));
    let made = |name: &'static str, slot: Arc<OnceLock<Arc<Logged>>>, log: Arc<Mutex<Vec<String>>>| {
        move |hear: Hear| -> Box<dyn Sound> {
            let sound = Arc::new(Logged {
                name,
                log,
                sounding: Mutex::new(Sounding::default()),
                hear,
            });
            let _ = slot.set(Arc::clone(&sound));
            Box::new(sound)
        }
    };
    let switched = {
        let heard = Arc::clone(&heard);
        Switched::new(
            made("phone", Arc::clone(&phone), Arc::clone(&log)),
            made("own", Arc::clone(&own), Arc::clone(&log)),
            Box::new(move |event| held(&heard).push(event)),
        )
    };
    Switching {
        switched,
        log,
        heard,
        phone: Arc::clone(phone.get().unwrap()),
        own: Arc::clone(own.get().unwrap()),
    }
}

impl Switching {
    /// What the sounds were told since asked last.
    fn told(&self) -> Vec<String> {
        std::mem::take(&mut *held(&self.log))
    }
}

fn started(key: &str) -> Heard {
    Heard::Started { key: key.into() }
}

#[test]
fn the_phone_sounds_until_the_own_player_is_on_which_goes_on_where_it_was() {
    let switching = switching();
    let sound = &switching.switched;
    sound.load(Path::new("/m/a.flac"), "r:a", 0.0, true);
    sound.set_next(Some((Path::new("/m/b.flac"), "r:b")));
    assert_eq!(
        switching.told(),
        ["phone load /m/a.flac r:a 0 true", "phone next Some(\"r:b\")"]
    );
    assert_eq!(sound.dac_offers(), "phone's");
    assert!(sound.streams(), "a server's song streamed, as Media3 plays it");
    *held(&switching.phone.sounding) = Sounding {
        key: Some("r:a".into()),
        playing: true,
        position: 42.5,
        ..Sounding::default()
    };

    sound.set_own_player(true);
    assert_eq!(
        switching.told(),
        [
            "phone stop",
            "own load /m/a.flac r:a 42.5 true",
            "own next Some(\"r:b\")"
        ],
        "the phone stops; the own player takes the song where it was, and the next"
    );
    sound.set_own_player(true);
    assert_eq!(switching.told(), Vec::<String>::new(), "on already");
    assert_eq!(sound.dac_offers(), "own's");
    assert!(
        !sound.streams(),
        "a server's song downloaded, for the own player to read"
    );

    // What the phone says now is not heard; the own player's is.
    (switching.phone.hear)(started("r:a"));
    (switching.own.hear)(started("r:a"));
    assert_eq!(*held(&switching.heard), [started("r:a")]);

    // Paused, then back to the phone: paused there, where the own player was.
    sound.pause();
    sound.seek(10.0);
    *held(&switching.own.sounding) = Sounding {
        key: Some("r:a".into()),
        position: 10.0,
        ..Sounding::default()
    };
    sound.set_own_player(false);
    assert_eq!(
        switching.told(),
        [
            "own pause",
            "own seek 10",
            "own stop",
            "phone load /m/a.flac r:a 10 false",
            "phone next Some(\"r:b\")"
        ]
    );
}

#[test]
fn a_song_begun_by_itself_or_ended_is_switched_as_it_is() {
    let switching = switching();
    let sound = &switching.switched;
    sound.set_own_player(true);
    sound.load(Path::new("/m/a.flac"), "r:a", 0.0, true);
    sound.set_next(Some((Path::new("/m/b.flac"), "r:b")));
    switching.told();
    // The next one began by itself: it is the one loaded, with none after it.
    (switching.own.hear)(started("r:b"));
    sound.set_own_player(false);
    assert_eq!(switching.told(), ["own stop", "phone load /m/b.flac r:b 0 true"]);

    // It ended: switched, it waits at its start.
    (switching.phone.hear)(Heard::Ended { key: "r:b".into() });
    sound.set_own_player(true);
    assert_eq!(switching.told(), ["phone stop", "own load /m/b.flac r:b 0 false"]);

    // Stopped: nothing to take.
    sound.stop();
    sound.set_own_player(false);
    assert_eq!(switching.told(), ["own stop", "own stop"]);
}

#[test]
fn how_songs_follow_and_bit_perfect_are_told_to_both() {
    let switching = switching();
    let sound = &switching.switched;
    sound.set_transition(Way::Gapless);
    sound.set_bit_perfect(true);
    sound.set_own_player(true);
    sound.set_bit_perfect(false);
    assert_eq!(
        switching.told(),
        [
            "phone transition Gapless",
            "own transition Gapless",
            "phone bit-perfect true",
            "own bit-perfect true",
            "phone stop",
            "phone bit-perfect false",
            "own bit-perfect false"
        ]
    );
}

#[test]
fn a_dac_that_does_not_answer_is_said_silent_not_bit_perfect() {
    let said = |silent: bool| {
        let route = jackbird_audio::Route {
            device: "HiBy FC3".into(),
            mode: jackbird_audio::Mode::Exclusive,
            rate: 96_000,
            sample: jackbird_audio::DeviceSample::I32,
            fidelity: jackbird_audio::Fidelity::BitPerfect,
            dac: true,
            silent,
        };
        let status = jackbird_audio::Status {
            route: Some(route),
            ..Default::default()
        };
        super::sounding_of(status).route.unwrap().fidelity
    };
    assert_eq!(said(false), "bit-perfect");
    assert_eq!(said(true), "silent");
}
