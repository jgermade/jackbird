//! What a song sounds like, measured from its audio alone, with nothing sent anywhere
//! (RECORD/2026-12-15.song-classification.WIP.md, 1b):
//!
//! - its **tempo** ([`tempo`]): the onsets' strength over time (spectral flux), its autocorrelation,
//!   60 to 200 BPM, the tempo nearest 135 preferred when the half or the double fit as well;
//! - its **key** ([`key`]): a chromagram (the spectrum folded into 12 semitones), matched against
//!   Krumhansl and Kessler's major and minor profiles, and its place on the Camelot wheel;
//! - its **loudness**: EBU R128's integrated loudness, loudness range and true peak, and the
//!   ReplayGain 2.0 gain they give;
//! - its **energy** and **brightness**: its RMS level, its spectral centroid, how many onsets a
//!   second, as plain numbers; set against a library's they become its 0-to-1 scales (1e).
//!
//! An [`Analyser`] takes the song's samples as they are decoded, interleaved floats from −1 to 1,
//! and [`Analyser::finish`] gives the [`Analysis`]. The tempo and the key are read from its first
//! [`ANALYSED_SECONDS`], the loudness from the whole song. With the `decode` feature,
//! [`analyse_file`] decodes a file and analyses it.
//!
//! [`mirror`] keeps a folder's results in `.meta/analysis/`, and says what its songs' tags lack;
//! with the `folder` feature, [`pass`] classifies a folder's songs into it and into their tags.

mod decimate;
mod key;
pub mod mirror;
#[cfg(feature = "folder")]
pub mod pass;
mod spectrum;
pub mod summary;
mod tempo;

use decimate::Decimator;
use serde::{Deserialize, Serialize};

pub use key::Key;
pub use tempo::Tempo;

/// The analyser's version: an analysis made by an older one is made again.
/// 2: the key from Albrecht and Shanahan's profiles, each frame's prominent notes, E2 to B5.
pub const VERSION: u32 = 2;

/// How much of a song its tempo and key are read from: its first ten minutes (a long mix's
/// tempo and key are its start's).
pub const ANALYSED_SECONDS: u32 = 600;

/// The rate the tempo, the key and the spectrum are read at, about: the song's own divided by a
/// whole number (22,050 or 24,000 for most songs).
const NEAR_RATE: u32 = 22_050;

/// What a song sounds like.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Analysis {
    /// The analyser that made it ([`VERSION`]).
    pub version: u32,
    /// The song's length, in seconds.
    pub seconds: f64,
    /// Its tempo; none for a song with no beat to find (silence, a drone).
    pub tempo: Option<Tempo>,
    /// Its key; none for a song with no pitch to find.
    pub key: Option<Key>,
    /// EBU R128's integrated loudness, in LUFS; none for silence.
    pub loudness: Option<f64>,
    /// EBU R128's loudness range, in LU: how much the loudness moves.
    pub loudness_range: Option<f64>,
    /// The true peak, in dBTP (0 is full scale).
    pub true_peak: Option<f64>,
    /// The RMS level of its analysed part, in dBFS.
    pub rms: Option<f64>,
    /// Its spectral centroid, in Hz: higher sounds brighter.
    pub brightness: Option<f64>,
    /// Its onsets a second: how busy it is.
    pub onsets: Option<f64>,
}

impl Analysis {
    /// The ReplayGain 2.0 gain, in dB: what brings it to −18 LUFS.
    pub fn replay_gain(&self) -> Option<f64> {
        self.loudness.map(|lufs| -18.0 - lufs)
    }
}

/// A song's samples, taken as they are decoded.
pub struct Analyser {
    channels: usize,
    rate: u32,
    frames: u64,
    meter: Option<ebur128::EbuR128>,
    decimator: Decimator,
    /// The song as one channel at [`Decimator::rate`], its first [`ANALYSED_SECONDS`].
    mono: Vec<f32>,
    /// How many of `mono`'s samples are kept at most.
    room: usize,
    /// One frame's channels, summed, for the decimator.
    summed: Vec<f32>,
}

impl Analyser {
    /// An analyser for a song of `channels` channels at `rate` frames a second.
    pub fn new(rate: u32, channels: u16) -> Result<Analyser, String> {
        if rate == 0 || channels == 0 {
            return Err(format!("no song at {rate} Hz with {channels} channels"));
        }
        let meter = ebur128::EbuR128::new(
            u32::from(channels),
            rate,
            ebur128::Mode::I | ebur128::Mode::LRA | ebur128::Mode::TRUE_PEAK,
        )
        .ok();
        let decimator = Decimator::new(rate, NEAR_RATE);
        let room = (decimator.rate() * f64::from(ANALYSED_SECONDS)) as usize;
        Ok(Analyser {
            channels: usize::from(channels),
            rate,
            frames: 0,
            meter,
            decimator,
            mono: Vec::new(),
            room,
            summed: Vec::new(),
        })
    }

    /// The next samples, interleaved, each from −1 to 1. A last frame cut short is left out.
    pub fn push(&mut self, interleaved: &[f32]) {
        let whole = interleaved.len() - interleaved.len() % self.channels;
        let interleaved = &interleaved[..whole];
        if let Some(meter) = &mut self.meter
            && meter.add_frames_f32(interleaved).is_err()
        {
            self.meter = None;
        }
        self.frames += (whole / self.channels) as u64;
        if self.mono.len() >= self.room {
            return;
        }
        let scale = 1.0 / self.channels as f32;
        self.summed.clear();
        self.summed.extend(
            interleaved
                .chunks_exact(self.channels)
                .map(|frame| frame.iter().sum::<f32>() * scale),
        );
        self.decimator.push(&self.summed, &mut self.mono);
        self.mono.truncate(self.room);
    }

    /// What the song sounds like.
    pub fn finish(self) -> Analysis {
        let rate = self.decimator.rate();
        let (integrated, range, peak) = match &self.meter {
            Some(meter) => (
                meter.loudness_global().ok().filter(|lufs| lufs.is_finite()),
                meter.loudness_range().ok().filter(|lu| lu.is_finite()),
                (0..self.channels as u32)
                    .filter_map(|channel| meter.true_peak(channel).ok())
                    .fold(None, |most: Option<f64>, peak| {
                        Some(most.map_or(peak, |most| most.max(peak)))
                    })
                    .filter(|peak| *peak > 0.0)
                    .map(|peak| 20.0 * peak.log10()),
            ),
            None => (None, None, None),
        };
        let power =
            self.mono.iter().map(|&sample| f64::from(sample).powi(2)).sum::<f64>() / self.mono.len().max(1) as f64;
        let rms = (power > 1e-12).then(|| 10.0 * power.log10());
        let flux = tempo::onset_strength(&self.mono, rate);
        Analysis {
            version: VERSION,
            seconds: self.frames as f64 / f64::from(self.rate),
            tempo: flux.as_ref().and_then(tempo::tempo),
            key: key::key(&self.mono, rate),
            loudness: integrated,
            loudness_range: range,
            true_peak: peak,
            rms,
            brightness: flux.as_ref().and_then(|flux| flux.brightness),
            onsets: flux.as_ref().map(tempo::OnsetStrength::onsets_a_second),
        }
    }
}

/// A file analysed whole: decoded by `jackbird-audio` (FLAC, MP3, AAC, ALAC).
#[cfg(feature = "decode")]
pub fn analyse_file(path: &std::path::Path) -> Result<Analysis, String> {
    analyse_source(jackbird_audio::Source::open(path)?)
}

/// A song analysed whole, as its source decodes it.
#[cfg(feature = "decode")]
pub fn analyse_source(mut source: jackbird_audio::Source) -> Result<Analysis, String> {
    let format = source.format();
    let mut analyser = Analyser::new(format.rate, format.channels)?;
    let scale = 1.0 / (1_i64 << (format.bits.clamp(1, 32) - 1)) as f32;
    let mut samples: Vec<f32> = Vec::new();
    while let Some(block) = source.next_block()? {
        samples.clear();
        samples.extend(block.iter().map(|&sample| sample as f32 * scale));
        analyser.push(&samples);
    }
    Ok(analyser.finish())
}
