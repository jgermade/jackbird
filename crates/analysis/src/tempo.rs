//! A song's tempo: how strongly a note starts in each moment (spectral flux, on a log scale),
//! that strength's autocorrelation, and the period it repeats at most, 60 to 200 BPM.
//!
//! A tempo fits as well as its period's first four multiples correlate (a comb, each at its
//! fractional lag). The beat's tempo and its double or half fit a song alike; the one nearest 135
//! BPM is preferred (a log-normal weight 0.8 octaves wide), by half a BPM, then refined to a
//! hundredth of a BPM within 2 % of it.
//!
//! The preference was measured against 331 songs whose tags held a BPM (rock, pop, electronic, punk
//! and metal): librosa's, 120 BPM and an octave wide, read 72 % of them within 2 %, and halved 68
//! fast ones; 135 and 0.8 read 84 %, halving 18 and doubling 9. A slow song whose off-beats are
//! marked still reads at its double (a ballad at 76 as 152): a library's tempo range is to say
//! which octave (1e).

use serde::{Deserialize, Serialize};

use crate::spectrum;

/// The frame and the hop of the onsets' spectrum, at about 22 kHz: 46 ms frames, 12 ms apart.
const FRAME: usize = 1024;
const HOP: usize = 256;

/// What makes a frame's magnitudes a full-scale sine's 1.
const NORMAL: f32 = 4.0 / FRAME as f32;

/// The tempos looked at.
const SLOWEST: f64 = 60.0;
const FASTEST: f64 = 200.0;

/// The tempo preferred when its half or double fits as well, and how wide the preference is, in
/// octaves.
const PREFERRED: f64 = 135.0;
const OCTAVES: f64 = 0.8;

/// The multiples of the period a tempo is refined by.
const COMB: usize = 4;

/// How much of the song is needed: eight seconds.
const LEAST_SECONDS: f64 = 8.0;

/// A song's tempo.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tempo {
    /// Beats per minute.
    pub bpm: f64,
    /// How clearly the song repeats at it, from 0 to 1.
    pub confidence: f64,
}

impl Tempo {
    /// The tempo as a tag holds it: a whole number.
    pub fn whole(&self) -> u32 {
        self.bpm.round() as u32
    }
}

/// How strongly a note starts in each frame, and what the frames' spectra say besides.
pub(crate) struct OnsetStrength {
    /// Each frame's onset strength, less its neighbourhood's mean, never below 0.
    strength: Vec<f64>,
    /// Frames a second.
    rate: f64,
    /// The spectral centroid, in Hz, its frames weighed by their energy.
    pub(crate) brightness: Option<f64>,
}

impl OnsetStrength {
    /// The onsets a second: the frames whose strength is a local peak well above the mean.
    pub(crate) fn onsets_a_second(&self) -> f64 {
        let mean = self.strength.iter().sum::<f64>() / self.strength.len().max(1) as f64;
        let peaks = self
            .strength
            .windows(3)
            .filter(|three| three[1] > three[0] && three[1] >= three[2] && three[1] > 2.0 * mean)
            .count();
        peaks as f64 * self.rate / self.strength.len().max(1) as f64
    }
}

/// The onset strength of `mono`, at `rate`; none when it is too short.
pub(crate) fn onset_strength(mono: &[f32], rate: f64) -> Option<OnsetStrength> {
    if (mono.len() as f64) < LEAST_SECONDS * rate {
        return None;
    }
    let mut flux: Vec<f64> = Vec::new();
    let mut previous: Vec<f32> = Vec::new();
    let (mut weighted, mut energy) = (0.0_f64, 0.0_f64);
    let hz = rate / FRAME as f64;
    spectrum::frames(mono, FRAME, HOP, |magnitudes| {
        // Magnitudes as a full-scale sine's 1 (a Hann window halves a sine's FFT peak of FRAME/2).
        let logged: Vec<f32> = magnitudes
            .iter()
            .map(|&magnitude| (1.0 + 100.0 * magnitude * NORMAL).ln())
            .collect();
        let rise = if previous.is_empty() {
            0.0
        } else {
            logged
                .iter()
                .zip(&previous)
                .map(|(now, before)| f64::from((now - before).max(0.0)))
                .sum()
        };
        flux.push(rise);
        previous = logged;
        let power: f64 = magnitudes.iter().map(|&magnitude| f64::from(magnitude).powi(2)).sum();
        let centroid: f64 = magnitudes
            .iter()
            .enumerate()
            .map(|(bin, &magnitude)| bin as f64 * hz * f64::from(magnitude).powi(2))
            .sum();
        weighted += centroid;
        energy += power;
    });
    // Less the mean of the half second around it, so that a loud passage does not count as onsets.
    let frames_a_second = rate / HOP as f64;
    let reach = (frames_a_second / 4.0) as usize;
    let mut sums = vec![0.0; flux.len() + 1];
    for (at, value) in flux.iter().enumerate() {
        sums[at + 1] = sums[at] + value;
    }
    let strength = (0..flux.len())
        .map(|at| {
            let (from, to) = (at.saturating_sub(reach), (at + reach + 1).min(flux.len()));
            (flux[at] - (sums[to] - sums[from]) / (to - from) as f64).max(0.0)
        })
        .collect();
    Some(OnsetStrength {
        strength,
        rate: frames_a_second,
        brightness: (energy > 1e-9).then_some(weighted / energy),
    })
}

/// The tempo the onsets repeat at; none when they do not repeat.
pub(crate) fn tempo(onsets: &OnsetStrength) -> Option<Tempo> {
    let fps = onsets.rate;
    let strength = &onsets.strength;
    let longest = (fps * 60.0 / SLOWEST).ceil() as usize;
    let lags = COMB * (longest + 1) + 2;
    if strength.len() < 2 * lags {
        return None;
    }
    // Smoothed a little, so that a beat a frame off its place still meets it.
    let smoothed: Vec<f64> = (0..strength.len())
        .map(|at| {
            let near = |offset: isize| strength.get(at.wrapping_add_signed(offset)).copied().unwrap_or(0.0);
            0.25 * near(-1) + 0.5 * near(0) + 0.25 * near(1)
        })
        .collect();
    let acf = autocorrelation(&smoothed, lags)?;
    let lag_of = |bpm: f64| fps * 60.0 / bpm;
    let at = |lag: f64| {
        let below = lag.floor() as usize;
        let part = lag - below as f64;
        match (acf.get(below), acf.get(below + 1)) {
            (Some(low), Some(high)) => low + (high - low) * part,
            _ => 0.0,
        }
    };
    let preferred = |bpm: f64| (-0.5 * ((bpm / PREFERRED).log2() / OCTAVES).powi(2)).exp();
    // How well a tempo fits: its period's first multiples, each at its fractional lag (a period
    // between two frames falls between their correlations, its multiples less so).
    let comb = |bpm: f64| (1..=COMB).map(|k| at(k as f64 * lag_of(bpm))).sum::<f64>() / COMB as f64;
    // The tempo, by half a BPM, whose fit weighed by the preference is the most.
    let (coarse, fit) = (0..=((FASTEST - SLOWEST) * 2.0) as usize)
        .map(|step| SLOWEST + step as f64 / 2.0)
        .map(|bpm| (bpm, comb(bpm) * preferred(bpm)))
        .fold((0.0, f64::MIN), |most, this| if this.1 > most.1 { this } else { most });
    if fit <= 0.0 {
        return None;
    }
    // Refined to a hundredth of a BPM, within 2 % of it.
    let steps = (coarse * 0.04 / 0.01) as usize;
    let bpm = (0..=steps)
        .map(|step| coarse * 0.98 + step as f64 * 0.01)
        .filter(|bpm| (SLOWEST..=FASTEST).contains(bpm))
        .map(|bpm| (bpm, comb(bpm)))
        .fold(
            (coarse, f64::MIN),
            |most, this| if this.1 > most.1 { this } else { most },
        )
        .0;
    Some(Tempo {
        bpm: (bpm * 100.0).round() / 100.0,
        confidence: at(lag_of(bpm)).clamp(0.0, 1.0),
    })
}

/// The autocorrelation of `values` less their mean, for lags 0 to `lags − 1`, over lag 0's, each
/// lag's sum over its own count of products (so that a long lag is not worth less); none when they
/// do not vary.
fn autocorrelation(values: &[f64], lags: usize) -> Option<Vec<f64>> {
    let mean = values.iter().sum::<f64>() / values.len() as f64;
    let centred: Vec<f64> = values.iter().map(|value| value - mean).collect();
    let zero: f64 = centred.iter().map(|value| value * value).sum();
    if zero <= 1e-12 {
        return None;
    }
    Some(
        (0..lags)
            .map(|lag| {
                let sum: f64 = centred.iter().zip(&centred[lag..]).map(|(a, b)| a * b).sum();
                sum / (values.len() - lag) as f64 / (zero / values.len() as f64)
            })
            .collect(),
    )
}
