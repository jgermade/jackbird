//! The player with the capture output: what a device would be given is the files' own PCM, bit
//! for bit; the next song of the same format follows in the same opening (gapless); another
//! format reopens the output; seeking, pausing and the events.

mod common;

use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use common::{decode_all, fixture, pcm_bytes};
use jackbird_audio::{Capture, CaptureOutput, DeviceSample, Event, Fidelity, Mode, Player, Settings, Transition};

fn player(sample: Option<DeviceSample>) -> (Player, Arc<Mutex<Capture>>, Receiver<Event>) {
    paced(sample, 40)
}

fn paced(sample: Option<DeviceSample>, speed: u32) -> (Player, Arc<Mutex<Capture>>, Receiver<Event>) {
    let capture = Arc::new(Mutex::new(Capture::default()));
    let outputs = {
        let capture = Arc::clone(&capture);
        Box::new(move |_: &Settings| {
            Box::new(CaptureOutput::new(Arc::clone(&capture), sample, speed)) as Box<dyn jackbird_audio::Output>
        })
    };
    let (sender, events) = channel();
    let player = Player::new(outputs, Settings::default(), move |event| {
        let _ = sender.send(event);
    });
    (player, capture, events)
}

/// Events until `last` comes (or ten seconds pass).
fn until(events: &Receiver<Event>, last: impl Fn(&Event) -> bool) -> Vec<Event> {
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut seen = Vec::new();
    while let Some(left) = deadline.checked_duration_since(Instant::now()) {
        match events.recv_timeout(left) {
            Ok(event) => {
                let done = last(&event);
                seen.push(event);
                if done {
                    return seen;
                }
            }
            Err(_) => break,
        }
    }
    panic!("not there in time; seen: {seen:?}");
}

fn ended(event: &Event) -> bool {
    matches!(event, Event::Ended { .. })
}

fn started(event: &Event) -> Option<&str> {
    match event {
        Event::Started { key, .. } => Some(key),
        _ => None,
    }
}

/// The device's bytes for a whole file, written in 24-in-32 (`I24`) or 16 bits.
fn device_bytes(samples: &[i32], bits: u32, sample: DeviceSample) -> Vec<u8> {
    let mut bytes = vec![0u8; samples.len() * sample.bytes()];
    jackbird_audio::to_device(samples, bits, sample, &mut bytes);
    bytes
}

#[test]
fn a_24_96_flac_reaches_the_device_bit_for_bit() {
    let (player, capture, events) = player(None);
    player.load(&fixture("flac-24-96.flac"), "one", 0.0, true);
    let seen = until(&events, ended);
    match &seen[0] {
        Event::Started {
            key,
            codec,
            format,
            route,
            duration,
        } => {
            assert_eq!(key, "one");
            assert_eq!(codec, "FLAC");
            assert_eq!((format.rate, format.bits, format.channels), (96000, 24, 2));
            assert_eq!(route.rate, 96000);
            assert_eq!(route.fidelity, Fidelity::BitPerfect);
            assert!((duration.unwrap() - 0.25).abs() < 1e-9);
        }
        other => panic!("{other:?}"),
    }
    let (_, samples) = decode_all("flac-24-96.flac");
    let capture = capture.lock().unwrap();
    assert_eq!(capture.opens.len(), 1);
    let (_, route, bytes) = &capture.opens[0];
    assert_eq!(route.sample, DeviceSample::I24);
    assert_eq!(*bytes, device_bytes(&samples, 24, DeviceSample::I24));
    // The same samples as FLAC's own PCM, once the 24 bits are taken out of their 32.
    let back: Vec<i32> = bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|word| i32::from_ne_bytes(*word))
        .collect();
    assert_eq!(pcm_bytes(&back, 24), pcm_bytes(&samples, 24));
}

#[test]
fn the_next_song_of_the_same_format_follows_without_a_gap() {
    let (player, capture, events) = player(None);
    player.load(&fixture("flac-24-96.flac"), "one", 0.0, true);
    player.set_next(Some((&fixture("flac-24-96-b.flac"), "two")));
    let seen = until(&events, ended);
    let keys: Vec<&str> = seen.iter().filter_map(started).collect();
    assert_eq!(keys, ["one", "two"]);
    assert!(matches!(seen.last(), Some(Event::Ended { key }) if key == "two"));
    let (_, one) = decode_all("flac-24-96.flac");
    let (_, two) = decode_all("flac-24-96-b.flac");
    let capture = capture.lock().unwrap();
    assert_eq!(capture.opens.len(), 1, "one opening: the device never stopped");
    let mut both = one.clone();
    both.extend_from_slice(&two);
    assert_eq!(
        capture.opens[0].2,
        device_bytes(&both, 24, DeviceSample::I24),
        "sample after sample"
    );
}

#[test]
fn crossfaded_the_next_song_fades_in_over_the_end_of_the_one_ending() {
    let (player, capture, events) = player(None);
    player.set_transition(Transition::Crossfade { seconds: 0.05 });
    player.load(&fixture("flac-24-96.flac"), "one", 0.0, true);
    player.set_next(Some((&fixture("flac-24-96-b.flac"), "two")));
    let seen = until(&events, ended);
    let keys: Vec<&str> = seen.iter().filter_map(started).collect();
    assert_eq!(keys, ["one", "two"]);
    let (_, one) = decode_all("flac-24-96.flac");
    let (_, two) = decode_all("flac-24-96-b.flac");
    let expected = faded(&one, &two, 4800, 8_388_607.0);
    let capture = capture.lock().unwrap();
    assert_eq!(capture.opens.len(), 1, "one opening: the two overlap in it");
    let got = &capture.opens[0].2;
    let want = device_bytes(&expected, 24, DeviceSample::I24);
    assert_eq!(got, &want);
}

/// `one`'s end mixed with `two`'s start over `fade` frames (stereo), as the player does.
fn faded(one: &[i32], two: &[i32], fade: usize, top: f64) -> Vec<i32> {
    let samples = fade * 2;
    let mut out: Vec<i32> = one[..one.len() - samples].to_vec();
    for frame in 0..fade {
        let at = (frame as f64 + 0.5) / fade as f64 * std::f64::consts::FRAC_PI_2;
        for channel in 0..2 {
            let index = frame * 2 + channel;
            let value = f64::from(one[one.len() - samples + index]) * at.cos() + f64::from(two[index]) * at.sin();
            out.push(value.round().clamp(-top - 1.0, top) as i32);
        }
    }
    out.extend_from_slice(&two[samples..]);
    out
}

#[test]
fn crossfaded_a_changed_next_song_is_mixed_in_place_of_the_one_before() {
    let (player, capture, events) = player(None);
    player.set_transition(Transition::Crossfade { seconds: 0.05 });
    player.load(&fixture("flac-24-96.flac"), "one", 0.0, false);
    player.set_next(Some((&fixture("flac-24-96-b.flac"), "two")));
    // Paused, the decoder fills the pipe: "two" is mixed in ahead of time.
    std::thread::sleep(Duration::from_millis(300));
    player.set_next(Some((&fixture("flac-24-96.flac"), "three")));
    player.play();
    let seen = until(&events, ended);
    let keys: Vec<&str> = seen.iter().filter_map(started).collect();
    assert_eq!(keys, ["one", "three"]);
    let (_, one) = decode_all("flac-24-96.flac");
    assert_eq!(
        capture.lock().unwrap().opens[0].2,
        device_bytes(&faded(&one, &one, 4800, 8_388_607.0), 24, DeviceSample::I24)
    );
}

/// Frames of a song of `frames` at `from` Hz, resampled to `to` Hz.
fn resampled(frames: usize, from: f64, to: f64) -> usize {
    (frames as f64 * to / from).round() as usize
}

#[test]
fn gapless_a_next_song_of_another_rate_is_resampled_into_the_same_opening() {
    let (player, capture, events) = player(None);
    player.set_transition(Transition::Gapless);
    player.load(&fixture("flac-24-96.flac"), "one", 0.0, true);
    player.set_next(Some((&fixture("flac-16-44.flac"), "two")));
    let seen = until(&events, ended);
    let keys: Vec<&str> = seen.iter().filter_map(started).collect();
    assert_eq!(keys, ["one", "two"]);
    let two_started = seen.iter().find(|event| started(event) == Some("two"));
    assert!(
        matches!(two_started, Some(Event::Started { format, route, .. }) if format.rate == 44100 && route.rate == 96000 && route.fidelity == Fidelity::Converted),
        "said as its own format, converted to the output's: {two_started:?}"
    );
    let (_, one) = decode_all("flac-24-96.flac");
    let (_, two) = decode_all("flac-16-44.flac");
    let capture = capture.lock().unwrap();
    assert_eq!(capture.opens.len(), 1, "one opening: the device never stopped");
    let bytes = &capture.opens[0].2;
    let first = device_bytes(&one, 24, DeviceSample::I24);
    assert_eq!(&bytes[..first.len()], &first[..], "the first song as it is");
    assert_eq!(
        bytes.len() - first.len(),
        resampled(two.len() / 2, 44100.0, 96000.0) * 2 * 4,
        "the second at 96 kHz, to the frame"
    );
}

#[test]
fn crossfaded_a_next_song_of_another_rate_is_resampled_and_mixed() {
    let (player, capture, events) = player(None);
    player.set_transition(Transition::Crossfade { seconds: 0.05 });
    player.load(&fixture("flac-24-96.flac"), "one", 0.0, true);
    player.set_next(Some((&fixture("flac-16-44.flac"), "two")));
    until(&events, ended);
    let (_, one) = decode_all("flac-24-96.flac");
    let (_, two) = decode_all("flac-16-44.flac");
    let capture = capture.lock().unwrap();
    assert_eq!(capture.opens.len(), 1);
    let bytes = &capture.opens[0].2;
    let unfaded = device_bytes(&one[..one.len() - 4800 * 2], 24, DeviceSample::I24);
    assert_eq!(&bytes[..unfaded.len()], &unfaded[..]);
    assert_eq!(
        bytes.len() / 4 / 2,
        one.len() / 2 + resampled(two.len() / 2, 44100.0, 96000.0) - 4800
    );
}

#[test]
fn exclusive_a_next_song_of_another_rate_still_reopens_the_output() {
    let capture = Arc::new(Mutex::new(Capture::default()));
    let outputs = {
        let capture = Arc::clone(&capture);
        Box::new(move |_: &Settings| {
            Box::new(CaptureOutput::new(Arc::clone(&capture), None, 40)) as Box<dyn jackbird_audio::Output>
        })
    };
    let (sender, events) = channel();
    let settings = Settings {
        mode: Mode::Exclusive,
        device: None,
    };
    let player = Player::new(outputs, settings, move |event| {
        let _ = sender.send(event);
    });
    player.set_transition(Transition::Gapless);
    player.load(&fixture("flac-24-96.flac"), "one", 0.0, true);
    player.set_next(Some((&fixture("flac-16-44.flac"), "two")));
    until(&events, ended);
    let (_, two) = decode_all("flac-16-44.flac");
    let capture = capture.lock().unwrap();
    assert_eq!(capture.opens.len(), 2, "bit-perfect: each song at its own rate");
    assert_eq!(capture.opens[1].2, device_bytes(&two, 16, DeviceSample::I16));
}

#[test]
fn a_next_song_of_another_format_reopens_the_output_at_its_rate() {
    let (player, capture, events) = player(None);
    player.load(&fixture("flac-24-96.flac"), "one", 0.0, true);
    player.set_next(Some((&fixture("flac-16-44.flac"), "two")));
    let seen = until(&events, ended);
    let keys: Vec<&str> = seen.iter().filter_map(started).collect();
    assert_eq!(keys, ["one", "two"]);
    let (_, one) = decode_all("flac-24-96.flac");
    let (_, two) = decode_all("flac-16-44.flac");
    let capture = capture.lock().unwrap();
    assert_eq!(capture.opens.len(), 2);
    assert_eq!(capture.opens[0].1.rate, 96000);
    assert_eq!(capture.opens[0].2, device_bytes(&one, 24, DeviceSample::I24));
    assert_eq!(capture.opens[1].1.rate, 44100);
    assert_eq!(capture.opens[1].1.sample, DeviceSample::I16);
    assert_eq!(capture.opens[1].2, device_bytes(&two, 16, DeviceSample::I16));
}

#[test]
fn a_device_that_cannot_carry_the_depth_is_said_to_convert() {
    let (player, capture, events) = player(Some(DeviceSample::I16));
    player.load(&fixture("flac-24-96.flac"), "one", 0.0, true);
    let seen = until(&events, ended);
    assert!(matches!(&seen[0], Event::Started { route, .. } if route.fidelity == Fidelity::Converted));
    let (_, samples) = decode_all("flac-24-96.flac");
    assert_eq!(
        capture.lock().unwrap().opens[0].2,
        device_bytes(&samples, 24, DeviceSample::I16)
    );
}

#[test]
fn a_floating_point_device_carries_24_bits_exactly() {
    let (player, capture, events) = player(Some(DeviceSample::F32));
    player.load(&fixture("flac-24-96.flac"), "one", 0.0, true);
    let seen = until(&events, ended);
    assert!(matches!(&seen[0], Event::Started { route, .. } if route.fidelity == Fidelity::BitPerfect));
    let (_, samples) = decode_all("flac-24-96.flac");
    let capture = capture.lock().unwrap();
    let back: Vec<i32> = capture.opens[0]
        .2
        .as_chunks::<4>()
        .0
        .iter()
        .map(|word| (f32::from_ne_bytes(*word) * (1u32 << 23) as f32) as i32)
        .collect();
    assert_eq!(back, samples);
}

#[test]
fn seeking_plays_from_the_frame_and_the_position_follows() {
    let (player, capture, events) = player(None);
    player.load(&fixture("flac-24-96.flac"), "one", 0.1, true);
    until(&events, ended);
    let (_, samples) = decode_all("flac-24-96.flac");
    let capture = capture.lock().unwrap();
    let (taken, whole) = (
        &capture.opens[0].2,
        device_bytes(&samples[9600 * 2..], 24, DeviceSample::I24),
    );
    assert_eq!(taken.len(), whole.len());
    // It comes up in 10 ms, from silence; then it is the file's, bit for bit.
    let up = 960 * 2 * 4;
    assert_ne!(taken[..up], whole[..up]);
    assert_eq!(taken[up..], whole[up..]);
}

#[test]
fn stopped_while_it_sounds_it_goes_down_to_silence_first() {
    let (player, capture, _events) = paced(None, 1);
    player.load(&fixture("flac-24-96.flac"), "one", 0.0, true);
    while capture
        .lock()
        .unwrap()
        .opens
        .first()
        .is_none_or(|open| open.2.len() < 4000 * 2 * 4)
    {
        std::thread::sleep(Duration::from_millis(1));
    }
    player.stop();
    while player.status().key.is_some() {
        std::thread::sleep(Duration::from_millis(1));
    }
    let capture = capture.lock().unwrap();
    let taken: Vec<i32> = capture.opens[0]
        .2
        .as_chunks::<4>()
        .0
        .iter()
        .map(|word| i32::from_ne_bytes(*word))
        .collect();
    assert!(taken.len() < 24000 * 2, "stopped before its end");
    assert_eq!(taken[taken.len() - 2..], [0, 0], "its last frame is silence");
    let (_, samples) = decode_all("flac-24-96.flac");
    let down = taken.len() - 960 * 2;
    assert_eq!(taken[..down], samples[..down], "exact until its last 10 ms");
}

#[test]
fn a_paused_song_takes_nothing_until_it_plays() {
    let (player, capture, events) = player(None);
    player.load(&fixture("flac-24-96.flac"), "one", 0.0, false);
    until(&events, |event| started(event).is_some());
    std::thread::sleep(Duration::from_millis(200));
    let status = player.status();
    assert_eq!(status.key.as_deref(), Some("one"));
    assert!(!status.playing);
    assert_eq!(status.position, 0.0);
    assert!(capture.lock().unwrap().opens[0].2.is_empty());
    player.play();
    until(&events, ended);
    assert_eq!(capture.lock().unwrap().opens[0].2.len(), 24000 * 2 * 4);
}

#[test]
fn a_changed_next_song_replaces_what_was_decoded_ahead() {
    let (player, capture, events) = player(None);
    player.load(&fixture("flac-24-96.flac"), "one", 0.0, false);
    player.set_next(Some((&fixture("flac-24-96-b.flac"), "two")));
    // Paused, the decoder fills the pipe: "two" is decoded ahead of time.
    std::thread::sleep(Duration::from_millis(300));
    player.set_next(Some((&fixture("flac-24-96.flac"), "three")));
    player.play();
    let seen = until(&events, ended);
    let keys: Vec<&str> = seen.iter().filter_map(started).collect();
    assert_eq!(keys, ["one", "three"]);
    let (_, one) = decode_all("flac-24-96.flac");
    let mut both = one.clone();
    both.extend_from_slice(&one);
    assert_eq!(
        capture.lock().unwrap().opens[0].2,
        device_bytes(&both, 24, DeviceSample::I24)
    );
}

#[test]
fn a_missing_file_is_said_to_fail() {
    let (player, _, events) = player(None);
    player.load(std::path::Path::new("/nowhere/at/all.flac"), "gone", 0.0, true);
    let seen = until(&events, |event| matches!(event, Event::Failed { .. }));
    assert!(matches!(&seen[0], Event::Failed { key, .. } if key == "gone"));
}

#[test]
fn the_spectrum_shows_the_tones_played() {
    // At a device's own pace, so the song is still playing when the spectrum is read.
    let (player, _, events) = paced(None, 1);
    player.load(&fixture("flac-16-44.flac"), "one", 0.0, true);
    until(&events, |event| started(event).is_some());
    // Long enough for the 8192 frames the spectrum reads (186 ms at 44.1 kHz).
    std::thread::sleep(Duration::from_millis(250));
    let (bins, rate) = player.spectrum().expect("it plays");
    assert_eq!(rate, 44100);
    assert_eq!(bins.len(), 4096);
    // 440 and 880 Hz: bins 82 and 163 at 44.1 kHz over 8192 points.
    let loudest = bins.iter().enumerate().max_by_key(|(_, level)| **level).unwrap().0;
    assert!((78..=168).contains(&loudest), "{loudest}");
    assert!(bins[1600] < bins[loudest], "nothing up at 8.6 kHz");
}

/// MPEG-4 audio (RECORD/2026-11-28.aac-m4a.WIP.md, A6): Apple Lossless at 24/96 reaches the
/// device bit for bit, its padding left out; two AAC songs follow each other in one opening with
/// only their own frames between them (no encoder delay, no padding: gapless).
#[test]
fn alac_reaches_the_device_bit_for_bit_and_aac_follows_aac_without_a_gap() {
    let (lossless, capture, events) = player(None);
    lossless.load(&fixture("alac-24-96.m4a"), "lossless", 0.0, true);
    let seen = until(&events, ended);
    assert!(
        seen.iter()
            .any(|event| matches!(event, Event::Started { codec, .. } if codec == "ALAC")),
        "{seen:?}"
    );
    let (_, samples) = decode_all("alac-24-96.m4a");
    assert_eq!(samples.len(), 24_000 * 2);
    {
        let capture = capture.lock().unwrap();
        assert_eq!(capture.opens.len(), 1);
        assert_eq!(capture.opens[0].2, device_bytes(&samples, 24, DeviceSample::I24));
    }

    let (aac, capture, events) = player(None);
    aac.load(&fixture("aac-44.m4a"), "one", 0.0, true);
    aac.set_next(Some((&fixture("aac-44.m4a"), "two")));
    let seen = until(&events, |event| matches!(event, Event::Ended { key } if key == "two"));
    let keys: Vec<&str> = seen.iter().filter_map(started).collect();
    assert_eq!(keys, ["one", "two"]);
    assert!(
        seen.iter()
            .any(|event| matches!(event, Event::Started { codec, .. } if codec == "AAC")),
        "{seen:?}"
    );
    let capture = capture.lock().unwrap();
    assert_eq!(capture.opens.len(), 1, "one opening for both");
    let (_, one) = decode_all("aac-44.m4a");
    let both: Vec<i32> = one.iter().chain(one.iter()).copied().collect();
    assert_eq!(
        capture.opens[0].2,
        device_bytes(&both, 24, DeviceSample::I24),
        "their own frames, nothing between"
    );
}

/// An output that can be broken on purpose, as a real device breaks: its stream can stop asking
/// for samples (`asking` false: macOS after a sleep) or say it failed (`healthy` false); and, as a
/// shared device, it can take only `takes`. It counts each opening's format and the frames of
/// music it took.
struct Fragile {
    asking: Arc<std::sync::atomic::AtomicBool>,
    healthy: Arc<std::sync::atomic::AtomicBool>,
    takes: Option<jackbird_audio::PcmFormat>,
    opens: Arc<Mutex<Vec<(jackbird_audio::PcmFormat, usize)>>>,
    running: Arc<std::sync::atomic::AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl jackbird_audio::Output for Fragile {
    fn open(
        &mut self,
        format: jackbird_audio::PcmFormat,
        pipe: Arc<jackbird_audio::Pipe>,
    ) -> Result<jackbird_audio::Route, String> {
        use std::sync::atomic::Ordering;
        self.close();
        self.healthy.store(true, Ordering::SeqCst);
        self.asking.store(true, Ordering::SeqCst);
        let open = {
            let mut opens = self.opens.lock().unwrap();
            opens.push((format, 0));
            opens.len() - 1
        };
        self.running = Arc::new(std::sync::atomic::AtomicBool::new(true));
        let (running, asking, opens) = (
            Arc::clone(&self.running),
            Arc::clone(&self.asking),
            Arc::clone(&self.opens),
        );
        self.thread = Some(std::thread::spawn(move || {
            let mut samples = vec![0i32; 256 * usize::from(format.channels)];
            while running.load(Ordering::SeqCst) {
                if asking.load(Ordering::SeqCst) {
                    // Taken and counted under one lock: the song's end is told once its last frames are
                    // taken, and a test reads the count then.
                    let mut opens = opens.lock().unwrap();
                    let taken = pipe.pull(&mut samples);
                    opens[open].1 += taken;
                }
                // Forty times a device's pace.
                std::thread::sleep(Duration::from_secs_f64(256.0 / f64::from(format.rate) / 40.0));
            }
        }));
        Ok(jackbird_audio::Route {
            device: "fragile".into(),
            mode: Mode::Shared,
            rate: format.rate,
            sample: DeviceSample::F32,
            fidelity: Fidelity::Mixer,
            dac: false,
            silent: false,
        })
    }

    fn close(&mut self) {
        self.running.store(false, std::sync::atomic::Ordering::SeqCst);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }

    fn shared_format(&self, format: jackbird_audio::PcmFormat) -> Option<jackbird_audio::PcmFormat> {
        self.takes.filter(|takes| *takes != format)
    }

    fn healthy(&self) -> bool {
        self.healthy.load(std::sync::atomic::Ordering::SeqCst)
    }
}

type Opens = Arc<Mutex<Vec<(jackbird_audio::PcmFormat, usize)>>>;
type Flag = Arc<std::sync::atomic::AtomicBool>;

fn fragile(takes: Option<jackbird_audio::PcmFormat>) -> (Player, Opens, Flag, Flag, Receiver<Event>) {
    let opens: Opens = Arc::new(Mutex::new(Vec::new()));
    let asking: Flag = Arc::new(std::sync::atomic::AtomicBool::new(true));
    let healthy: Flag = Arc::new(std::sync::atomic::AtomicBool::new(true));
    let outputs = {
        let (opens, asking, healthy) = (Arc::clone(&opens), Arc::clone(&asking), Arc::clone(&healthy));
        Box::new(move |_: &Settings| {
            Box::new(Fragile {
                asking: Arc::clone(&asking),
                healthy: Arc::clone(&healthy),
                takes,
                opens: Arc::clone(&opens),
                running: Arc::new(std::sync::atomic::AtomicBool::new(false)),
                thread: None,
            }) as Box<dyn jackbird_audio::Output>
        })
    };
    let (sender, events) = channel();
    let player = Player::new(outputs, Settings::default(), move |event| {
        let _ = sender.send(event);
    });
    (player, opens, asking, healthy, events)
}

#[test]
fn an_output_that_died_during_a_pause_is_opened_again_and_plays() {
    use std::sync::atomic::Ordering;
    // Twenty seconds of silence at 8 kHz: long enough to pause in, played at forty times.
    let song = fixture("silence-20s.flac");

    // The device stops asking (the machine slept): after two seconds the engine opens it again,
    // paused as it was, and Play makes it take music.
    let (player, opens, asking, _, events) = fragile(None);
    player.load(&song, "song", 1.0, false);
    until(&events, |event| started(event).is_some());
    asking.store(false, Ordering::SeqCst);
    std::thread::sleep(Duration::from_millis(2600));
    assert_eq!(opens.lock().unwrap().len(), 2, "opened again while paused");
    let paused = player.status();
    assert!(
        !paused.playing && (paused.position - 1.0).abs() < 0.05,
        "where it was: {paused:?}"
    );
    player.play();
    std::thread::sleep(Duration::from_millis(300));
    assert!(opens.lock().unwrap()[1].1 > 0, "the new opening plays");
    player.stop();

    // The stream says it failed while paused: Play opens it again at once.
    let (player, opens, _, healthy, events) = fragile(None);
    player.load(&song, "song", 0.0, false);
    until(&events, |event| started(event).is_some());
    healthy.store(false, Ordering::SeqCst);
    player.play();
    std::thread::sleep(Duration::from_millis(300));
    let opens = opens.lock().unwrap();
    assert_eq!(opens.len(), 2, "opened again on Play");
    assert!(opens[1].1 > 0, "and it plays");
}

#[test]
fn a_shared_device_that_does_not_take_the_rate_gets_the_song_resampled() {
    // A 96 kHz song on a device that takes 48 kHz only: opened at 48, the song converted, not
    // handed to the embedded output.
    let takes = jackbird_audio::PcmFormat {
        rate: 48_000,
        channels: 2,
        bits: 24,
    };
    let (player, opens, _, _, events) = fragile(Some(takes));
    player.load(&fixture("flac-24-96.flac"), "song", 0.0, true);
    let seen = until(&events, ended);
    assert!(
        seen.iter().any(|event| matches!(
            event,
            Event::Started { route, .. } if route.rate == 48_000 && route.fidelity == Fidelity::Converted
        )),
        "{seen:?}"
    );
    let opens = opens.lock().unwrap();
    assert_eq!(opens.len(), 1);
    assert_eq!(opens[0].0, takes);
    // The quarter second, at 48 kHz.
    assert!((opens[0].1 as i64 - 12_000).abs() <= 1, "{} frames", opens[0].1);
}

#[test]
fn songs_a_shared_device_takes_neither_rate_of_follow_in_one_opening() {
    // Two 96 kHz songs on a device that takes 48 kHz only, in the normal transition: the first is
    // opened at 48 and converted; the second would be opened again at 48 and converted too, so it
    // follows in the same opening instead (gapless), converted, its frames right after the first's.
    let takes = jackbird_audio::PcmFormat {
        rate: 48_000,
        channels: 2,
        bits: 24,
    };
    let (player, opens, _, _, events) = fragile(Some(takes));
    player.load(&fixture("flac-24-96.flac"), "one", 0.0, true);
    player.set_next(Some((&fixture("flac-24-96-b.flac"), "two")));
    let seen = until(&events, ended);
    let keys: Vec<&str> = seen.iter().filter_map(started).collect();
    assert_eq!(keys, ["one", "two"]);
    assert!(matches!(seen.last(), Some(Event::Ended { key }) if key == "two"));
    let opens = opens.lock().unwrap();
    assert_eq!(opens.len(), 1, "one opening: {opens:?}");
    assert_eq!(opens[0].0, takes);
    // Both songs' frames at 48 kHz: half their frames at 96.
    let frames = |name: &str| decode_all(name).1.len() as i64 / 2 / 2;
    let want = frames("flac-24-96.flac") + frames("flac-24-96-b.flac");
    assert!(
        (opens[0].1 as i64 - want).abs() <= 2,
        "{} frames, {want} wanted",
        opens[0].1
    );
}
