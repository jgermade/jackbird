//! A song's tempo from its decoded audio: an onset envelope (where the sound's amplitude rises),
//! and its autocorrelation over 60–200 BPM, weighted towards 80–160 against half or double tempo.
//! The host decodes the file. From `src/helpers/bpm.ts`.

/// The slowest tempo looked at, in BPM.
pub const MIN_BPM: f64 = 60.0;
/// The fastest tempo looked at, in BPM.
pub const MAX_BPM: f64 = 200.0;
/// The tempos preferred: a peak outside them weighs `OUTSIDE` at once, then less the further an
/// octave away.
const PREFERRED: (f64, f64) = (80.0, 160.0);
const OUTSIDE: f64 = 0.7;
/// How fast the weight falls outside them, in octaves.
const FALL: f64 = 0.5;
/// How much of the song is looked at, in seconds: from its middle.
pub const SPAN_S: f64 = 60.0;
/// The envelope's step and window, in samples.
const HOP: usize = 32;
const WINDOW: usize = 128;

/// JavaScript's `Math.round`: halves up.
fn round(value: f64) -> f64 {
    (value + 0.5).floor()
}

/// The middle `SPAN_S` seconds of `samples` (all of them if shorter).
pub fn middle_span(samples: &[f32], sample_rate: f64) -> &[f32] {
    let length = samples.len().min(round(SPAN_S * sample_rate).max(0.0) as usize);
    let start = (samples.len() - length) / 2;
    &samples[start..start + length]
}

/// Where the amplitude rises, one value per `HOP` samples, its mean taken off.
pub fn onset_envelope(samples: &[f32]) -> Vec<f64> {
    let frames = if samples.len() >= WINDOW {
        (samples.len() - WINDOW) / HOP + 1
    } else {
        0
    };
    let mut out = vec![0.0; frames];
    let mut previous = 0.0;
    for (frame, value) in out.iter_mut().enumerate() {
        let start = frame * HOP;
        let energy: f64 = samples[start..start + WINDOW]
            .iter()
            .map(|&sample| f64::from(sample) * f64::from(sample))
            .sum();
        let amplitude = (energy / WINDOW as f64).sqrt();
        *value = if frame == 0 {
            0.0
        } else {
            (amplitude - previous).max(0.0)
        };
        previous = amplitude;
    }
    let mean = out.iter().sum::<f64>() / frames as f64;
    for value in &mut out {
        *value -= mean;
    }
    out
}

fn autocorrelation(envelope: &[f64], lag: i64) -> f64 {
    let lag = lag.max(0) as usize;
    (lag..envelope.len()).map(|i| envelope[i] * envelope[i - lag]).sum()
}

/// A tempo's weight: 1 within the preferred ones; outside them, a step down, then less the further
/// an octave away. A beat's half tempo is as strong a peak as the beat (every other beat lines up
/// too): within the range is what tells them apart.
pub fn tempo_weight(bpm: f64) -> f64 {
    let (low, high) = PREFERRED;
    if bpm >= low && bpm <= high {
        return 1.0;
    }
    let octaves = if bpm < low {
        (low / bpm).log2()
    } else {
        (bpm / high).log2()
    };
    OUTSIDE * (-0.5 * (octaves / FALL).powi(2)).exp()
}

/// The peak's place between its neighbours (a parabola through the three), as a fraction of a lag.
fn interpolate(before: f64, at: f64, after: f64) -> f64 {
    let curve = before - 2.0 * at + after;
    if curve == 0.0 {
        0.0
    } else {
        (0.5 * (before - after)) / curve
    }
}

/// The tempo of mono `samples` at `sample_rate`, in BPM to a tenth, or none when there is no beat
/// to tell (silence, or too short: less than four seconds).
pub fn detect_bpm(samples: &[f32], sample_rate: f64) -> Option<f64> {
    let span = middle_span(samples, sample_rate);
    if (span.len() as f64) < sample_rate * 4.0 {
        return None;
    }
    let envelope = onset_envelope(span);
    let fps = sample_rate / HOP as f64;
    let lag_of = |bpm: f64| (60.0 * fps) / bpm;
    // Four seconds are more than two of the longest lags (a beat at 60 BPM).
    let shortest = lag_of(MAX_BPM).floor() as i64;
    let longest = lag_of(MIN_BPM).ceil() as i64;

    let zero = autocorrelation(&envelope, 0);
    if zero.is_nan() || zero <= 0.0 {
        return None;
    }
    let first = shortest - 1;
    let scores: Vec<f64> = (first..=longest + 1)
        .map(|lag| autocorrelation(&envelope, lag))
        .collect();
    let score = |lag: i64| scores[(lag - first) as usize];
    let mut best = -1;
    let mut best_score = 0.0;
    for lag in shortest..=longest {
        let here = score(lag);
        // A peak only: higher than both its neighbours.
        if here <= score(lag - 1) || here < score(lag + 1) {
            continue;
        }
        let weighted = here * tempo_weight((60.0 * fps) / lag as f64);
        if weighted > best_score {
            best_score = weighted;
            best = lag;
        }
    }
    // No beat: the best peak is weak against the envelope's own energy. Steady noise gives ~0.03,
    // songs 0.08–0.25 (the samples), a click track ~0.9.
    if best < 0 || best_score < zero * 0.05 {
        return None;
    }

    // Told more finely at a multiple of the lag (up to four beats on, as far as half the envelope
    // reaches), whose error is shared between the beats.
    let rough = best as f64 + interpolate(score(best - 1), score(best), score(best + 1));
    let times = ((envelope.len() as f64 / 2.0 - 4.0) / rough).floor().clamp(1.0, 4.0);
    let around = round(rough * times) as i64;
    let mut peak = around;
    for lag in around - 3..=around + 3 {
        if autocorrelation(&envelope, lag) > autocorrelation(&envelope, peak) {
            peak = lag;
        }
    }
    let offset = interpolate(
        autocorrelation(&envelope, peak - 1),
        autocorrelation(&envelope, peak),
        autocorrelation(&envelope, peak + 1),
    );
    Some(round(((60.0 * fps * times) / (peak as f64 + offset)) * 10.0) / 10.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f64 = 11_025.0;

    /// A seeded white noise source (mulberry32), as the TypeScript test's.
    fn noise_source(seed: u32) -> impl FnMut() -> f32 {
        let mut state = seed;
        move || {
            state = state.wrapping_add(0x6d2b_79f5);
            let mut t = (state ^ (state >> 15)).wrapping_mul(1 | state);
            t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
            ((t ^ (t >> 14)) as f64 / 4_294_967_296.0 - 0.5) as f32
        }
    }

    /// A click track: a short decaying tone on every beat, `seconds` long, with `noise` under it.
    fn clicks(bpm: f64, seconds: f64, noise: f32, offbeat: f32) -> Vec<f32> {
        let mut out = vec![0f32; round(seconds * RATE) as usize];
        let mut random = noise_source(1);
        let beat = (60.0 / bpm) * RATE;
        let hit = |out: &mut Vec<f32>, at: usize, gain: f32| {
            for i in 0..600.min(out.len().saturating_sub(at)) {
                let tone = (2.0 * std::f64::consts::PI * 180.0 * i as f64 / RATE).sin() * (-(i as f64) / 120.0).exp();
                out[at + i] += gain * tone as f32;
            }
        };
        let mut n = 0.0;
        while n * beat < out.len() as f64 {
            hit(&mut out, round(n * beat) as usize, 1.0);
            if offbeat > 0.0 {
                hit(&mut out, round((n + 0.5) * beat) as usize, offbeat);
            }
            n += 1.0;
        }
        if noise > 0.0 {
            for sample in &mut out {
                *sample += noise * random();
            }
        }
        out
    }

    fn whole(bpm: Option<f64>) -> f64 {
        round(bpm.unwrap_or(0.0))
    }

    #[test]
    fn tells_the_tempo_of_a_click_track() {
        for bpm in [84.0, 90.0, 100.0, 120.0, 128.0, 140.0, 155.0] {
            assert_eq!(whole(detect_bpm(&clicks(bpm, 40.0, 0.0, 0.0), RATE)), bpm, "{bpm} BPM");
        }
        assert_eq!(whole(detect_bpm(&clicks(110.0, 40.0, 0.4, 0.0), RATE)), 110.0);
        assert_eq!(whole(detect_bpm(&clicks(96.0, 40.0, 0.0, 0.35), RATE)), 96.0);
    }

    #[test]
    fn looks_at_the_middle_of_a_long_song() {
        let mut song = vec![0f32; RATE as usize * 200];
        let middle = clicks(122.0, 90.0, 0.0, 0.0);
        let at = RATE as usize * 55;
        song[at..at + middle.len()].copy_from_slice(&middle);
        assert_eq!(whole(detect_bpm(&song, RATE)), 122.0);
    }

    #[test]
    fn finds_none_in_noise_silence_or_a_few_seconds() {
        let mut random = noise_source(7);
        let noise: Vec<f32> = (0..RATE as usize * 20).map(|_| random()).collect();
        assert_eq!(detect_bpm(&noise, RATE), None);
        assert_eq!(detect_bpm(&vec![0.0; RATE as usize * 30], RATE), None);
        assert_eq!(detect_bpm(&clicks(120.0, 3.0, 0.0, 0.0), RATE), None);
    }
}
