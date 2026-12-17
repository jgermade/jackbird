//! The analysis of songs made here, whose tempo, key and loudness are known: clicks at a tempo,
//! chords of a key, EBU Tech 3341's sines.

use std::f64::consts::PI;

use jackbird_analysis::{Analyser, Analysis, Key};

const RATE: u32 = 44_100;

/// A stereo song of `seconds`, each frame `at(seconds)` in both channels, analysed in pieces.
fn analysed(rate: u32, seconds: f64, at: impl Fn(f64) -> f64) -> Analysis {
    let mut analyser = Analyser::new(rate, 2).unwrap();
    let frames = (f64::from(rate) * seconds) as usize;
    let mut piece = Vec::new();
    for start in (0..frames).step_by(4_096) {
        piece.clear();
        for frame in start..(start + 4_096).min(frames) {
            let sample = at(frame as f64 / f64::from(rate)) as f32;
            piece.extend([sample, sample]);
        }
        analyser.push(&piece);
    }
    analyser.finish()
}

/// A click: a kick's thump and a tick, at `since` seconds after it starts.
fn click(since: f64) -> f64 {
    if !(0.0..0.12).contains(&since) {
        return 0.0;
    }
    let thump = (2.0 * PI * 60.0 * since).sin() * (-since * 30.0).exp();
    let tick = (2.0 * PI * 3_000.0 * since).sin() * (-since * 200.0).exp();
    0.5 * thump + 0.3 * tick
}

/// Clicks at `bpm`, with an off-beat tick at half the beat's tick's strength.
fn beat(bpm: f64) -> impl Fn(f64) -> f64 {
    let period = 60.0 / bpm;
    move |time: f64| {
        let since = time % period;
        let half = (time + period / 2.0) % period;
        click(since)
            + 0.15 * (2.0 * PI * 3_000.0 * half).sin() * (-half * 200.0).exp() * f64::from(u8::from(half < 0.05))
    }
}

#[test]
fn a_beat_gives_its_tempo() {
    // A slow one's kicks alone (with off-beats it would read at its double, as a ballad does).
    let kicks = |bpm: f64| move |time: f64| click(time % (60.0 / bpm));
    let slow = analysed(RATE, 40.0, kicks(72.0)).tempo.unwrap();
    assert!((slow.bpm - 72.0).abs() < 1.0, "72 BPM read as {}", slow.bpm);
    for bpm in [90.0, 100.0, 120.0, 128.0, 140.0, 150.0] {
        let analysis = analysed(RATE, 40.0, beat(bpm));
        let tempo = analysis.tempo.unwrap_or_else(|| panic!("{bpm}: no tempo"));
        assert!(
            (tempo.bpm - bpm).abs() / bpm < 0.02,
            "{bpm} BPM read as {} ({})",
            tempo.bpm,
            tempo.confidence
        );
        assert_eq!(tempo.whole(), bpm as u32, "{bpm} read as {}", tempo.bpm);
        assert!(tempo.confidence > 0.2, "{bpm}: {}", tempo.confidence);
    }
}

#[test]
fn a_tempo_is_read_at_any_rate() {
    for rate in [48_000, 96_000] {
        let tempo = analysed(rate, 30.0, beat(124.0)).tempo.unwrap();
        assert!((tempo.bpm - 124.0).abs() < 1.0, "{rate}: {}", tempo.bpm);
    }
}

/// A note: its fundamental and three harmonics, softer each.
fn note(midi: i32, time: f64) -> f64 {
    let hz = 440.0 * 2f64.powf(f64::from(midi - 69) / 12.0);
    (1..=4)
        .map(|h| (2.0 * PI * hz * f64::from(h) * time).sin() / f64::from(h))
        .sum::<f64>()
}

/// Chords of `notes` (MIDI numbers), one a second, round and round, `shift` semitones up.
fn chords(progression: &'static [[i32; 3]], shift: i32) -> impl Fn(f64) -> f64 {
    move |time: f64| {
        let chord = progression[(time as usize) % progression.len()];
        let bass = chord[0] - 12;
        0.08 * (chord.iter().map(|&midi| note(midi + shift, time)).sum::<f64>() + note(bass + shift, time))
    }
}

/// I–IV–V–I in C major, and i–iv–V–i in A minor (its V major, with G♯).
const C_MAJOR: [[i32; 3]; 4] = [[60, 64, 67], [65, 69, 72], [67, 71, 74], [60, 64, 67]];
const A_MINOR: [[i32; 3]; 4] = [[57, 60, 64], [62, 65, 69], [64, 68, 71], [57, 60, 64]];

#[test]
fn chords_give_their_key() {
    for shift in [0, 2, 5, 7, 10] {
        let major = analysed(RATE, 24.0, chords(&C_MAJOR, shift)).key.unwrap();
        let wanted = Key {
            tonic: shift as u8,
            minor: false,
            confidence: 0.0,
        };
        assert_eq!(
            (major.tonic, major.minor),
            (wanted.tonic, false),
            "{} read as {}",
            wanted.name(),
            major.name()
        );
        let minor = analysed(RATE, 24.0, chords(&A_MINOR, shift)).key.unwrap();
        let wanted = Key {
            tonic: ((9 + shift) % 12) as u8,
            minor: true,
            confidence: 0.0,
        };
        assert_eq!(
            (minor.tonic, minor.minor),
            (wanted.tonic, true),
            "{} read as {}",
            wanted.name(),
            minor.name()
        );
        assert!(major.confidence > 0.0 && minor.confidence > 0.0);
    }
}

#[test]
fn a_sine_at_23_dbfs_is_23_lufs() {
    // EBU Tech 3341's first case: a 1 kHz stereo sine at −23 dBFS reads −23.0 LUFS; and at −33.
    for level in [-23.0, -33.0] {
        let amplitude = 10f64.powf(level / 20.0);
        let analysis = analysed(48_000, 20.0, |time| amplitude * (2.0 * PI * 1_000.0 * time).sin());
        let lufs = analysis.loudness.unwrap();
        assert!((lufs - level).abs() < 0.1, "{level}: {lufs}");
        assert!((analysis.replay_gain().unwrap() - (-18.0 - level)).abs() < 0.1);
        let peak = analysis.true_peak.unwrap();
        assert!((peak - level).abs() < 0.2, "{level}: peak {peak}");
        // A steady sine moves not at all.
        assert!(analysis.loudness_range.unwrap() < 0.5);
    }
}

#[test]
fn silence_has_no_tempo_key_or_loudness() {
    let analysis = analysed(RATE, 20.0, |_| 0.0);
    assert_eq!(
        (analysis.tempo, analysis.key, analysis.loudness, analysis.rms),
        (None, None, None, None)
    );
    assert!((analysis.seconds - 20.0).abs() < 0.01);
}

#[test]
fn brighter_and_busier_read_so() {
    let dull = analysed(RATE, 20.0, |time| 0.3 * (2.0 * PI * 200.0 * time).sin());
    let bright = analysed(RATE, 20.0, |time| 0.3 * (2.0 * PI * 4_000.0 * time).sin());
    assert!(bright.brightness.unwrap() > 3.0 * dull.brightness.unwrap());
    let slow = analysed(RATE, 30.0, beat(70.0)).onsets.unwrap();
    let fast = analysed(RATE, 30.0, beat(150.0)).onsets.unwrap();
    assert!(fast > 1.5 * slow, "{slow} {fast}");
}

#[test]
fn an_analysis_goes_as_json_and_comes_back() {
    let analysis = analysed(RATE, 20.0, beat(120.0));
    let json = serde_json::to_string(&analysis).unwrap();
    assert!(
        json.contains(&format!("\"version\":{}", jackbird_analysis::VERSION)),
        "{json}"
    );
    // Read back, it is what the text says (each float read as serde_json reads it).
    let back: Analysis = serde_json::from_str(&json).unwrap();
    assert_eq!(
        serde_json::to_value(&back).unwrap(),
        serde_json::from_str::<serde_json::Value>(&json).unwrap()
    );
    assert_eq!(back.tempo.map(|tempo| tempo.whole()), Some(120));
}
