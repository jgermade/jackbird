//! A song as one channel at a low rate, for what is told from its sound rather than heard: its
//! tempo (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, P7 step 3), which the page tells from
//! the file decoded by the browser's `OfflineAudioContext` (`src/lib/bpm.ts`). Its channels are
//! mixed into their mean, as the page mixes them, and resampled by the [`Converter`].

use crate::{Converter, PcmFormat, Source};

/// The depth the converter gives the mixed samples at, read back as floats.
const BITS: u32 = 24;
const SCALE: f32 = 1.0 / (1u32 << (BITS - 1)) as f32;

/// A song's samples mixed into one channel and resampled, block by block.
pub struct Mono {
    channels: usize,
    converter: Converter,
    mixed: Vec<i32>,
    out: Vec<f32>,
}

impl Mono {
    /// For samples of `format`, given at `rate`; none for a format with no channels, or whose
    /// rate cannot be converted.
    pub fn new(format: PcmFormat, rate: u32) -> Option<Mono> {
        if format.channels == 0 {
            return None;
        }
        let converter = Converter::new(
            PcmFormat { channels: 1, ..format },
            PcmFormat {
                rate,
                channels: 1,
                bits: BITS,
            },
        )?;
        Some(Mono {
            channels: usize::from(format.channels),
            converter,
            mixed: Vec::new(),
            out: Vec::new(),
        })
    }

    /// The next block of the song, its channels interleaved.
    pub fn push(&mut self, block: &[i32]) {
        let channels = self.channels as i64;
        self.mixed.clear();
        self.mixed.extend(
            block
                .chunks_exact(self.channels)
                .map(|frame| (frame.iter().map(|sample| i64::from(*sample)).sum::<i64>() / channels) as i32),
        );
        let converted = self.converter.push(&self.mixed);
        self.out.extend(converted.iter().map(|sample| *sample as f32 * SCALE));
    }

    /// The song's samples, from -1 to 1, its end given.
    pub fn finish(mut self) -> Vec<f32> {
        let rest = self.converter.finish();
        self.out.extend(rest.iter().map(|sample| *sample as f32 * SCALE));
        self.out
    }
}

/// A whole song (from where `source` is) as one channel at `rate`.
pub fn mono(source: &mut Source, rate: u32) -> Result<Vec<f32>, String> {
    let mut mono = Mono::new(source.format(), rate).ok_or_else(|| "its format cannot be converted".to_string())?;
    while let Some(block) = source.next_block()? {
        mono.push(block);
    }
    Ok(mono.finish())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn format(rate: u32, channels: u16, bits: u32) -> PcmFormat {
        PcmFormat { rate, channels, bits }
    }

    #[test]
    fn the_channels_are_mixed_into_their_mean() {
        let mut mono = Mono::new(format(11_025, 2, 16), 11_025).expect("made");
        // Opposite sides cancel out; the same on both stays.
        mono.push(&[1000, -1000, 8192, 8192, -16384, 0]);
        let out = mono.finish();
        assert_eq!(out, vec![0.0, 0.25, -0.25]);
    }

    #[test]
    fn a_song_keeps_its_length_and_its_pitch_at_the_lower_rate() {
        // A second of a 441 Hz sine at 44.1 kHz, stereo: a second at 11 025 Hz, still 441 Hz.
        let (rate, hz) = (44_100u32, 441.0);
        let samples: Vec<i32> = (0..rate)
            .flat_map(|frame| {
                let value = (2.0 * std::f64::consts::PI * hz * f64::from(frame) / f64::from(rate)).sin() * 8192.0;
                [value.round() as i32; 2]
            })
            .collect();
        let mut mono = Mono::new(format(rate, 2, 16), 11_025).expect("made");
        for block in samples.chunks(4096) {
            mono.push(block);
        }
        let out = mono.finish();
        assert_eq!(out.len(), 11_025);
        // Its rises through zero: 441 a second, away from the ends.
        let rises = out[100..11_000]
            .windows(2)
            .filter(|pair| pair[0] < 0.0 && pair[1] >= 0.0)
            .count();
        let expected = 441.0 * (10_900.0 / 11_025.0);
        assert!((rises as f64 - expected).abs() <= 1.0, "{rises} rises");
        let peak = out[100..11_000].iter().fold(0.0f32, |top, value| top.max(value.abs()));
        assert!((peak - 0.25).abs() < 0.01, "peak {peak}");
    }

    #[test]
    fn no_channels_no_mono() {
        assert!(Mono::new(format(44_100, 0, 16), 11_025).is_none());
    }
}
