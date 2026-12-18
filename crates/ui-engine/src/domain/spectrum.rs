//! The display's spectrum: an analyser's bins folded into the bands a display shows, the looks it
//! may take and how its peaks fall (Preferences › General). From `src/helpers/spectrum.ts`; its
//! cases are the shared fixture's (`fixtures/helpers/spectrum.json`).

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// A span of frequencies, in Hz.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct Range {
    /// The lowest.
    pub low: f64,
    /// The highest.
    pub high: f64,
}

/// A span of decibels, from what reads 0 to what reads 255.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct Decibels {
    /// What reads 0.
    pub min: f64,
    /// What reads 255.
    pub max: f64,
}

/// The frequencies a spectrum display shows: where music has something to show.
pub const SPECTRUM_RANGE: Range = Range {
    low: 40.0,
    high: 16000.0,
};

/// The decibels an analyser's bins span, from 0 to 255: -90 to -10 dB, so loud bass does not clip
/// (`jackbird-audio`'s spectrum reads them so).
pub const SPECTRUM_DECIBELS: Decibels = Decibels { min: -90.0, max: -10.0 };

/// How much a display lifts each octave over the one below, in dB: music, like pink noise, loses
/// about 3 dB an octave, so with this lift every band moves around the same height.
pub const SPECTRUM_TILT: f64 = 3.0;

/// The bands a display's spectrum shows at its widest (the faceplate's LCD): what a row's bars are
/// folded from.
pub const DISPLAY_BANDS: usize = 24;

/// An analyser's spectrum (`bins`, each 0–255, low frequencies first, the last one at half of
/// `sample_rate`) folded into `bands` levels from 0 to 1, as a spectrum display shows it. The bands
/// are spaced logarithmically, as hearing is, over `range`, so they show the same frequencies
/// whatever the device's rate. Each is the mean of its bins and at least one bin wide; bands that
/// would start past the last bin repeat the last one. Bin 0 (DC) is left out. No bins, no bands or
/// no rate give no levels.
///
/// With a `tilt` (dB per octave, over bins spanning `decibels`), each band is lifted by that much
/// per octave from the range's middle: the low bands lowered, the high ones raised. A band with
/// nothing in it stays at 0.
pub fn spectrum_bands(
    bins: &[u8],
    bands: usize,
    sample_rate: f64,
    range: Range,
    tilt: f64,
    decibels: Decibels,
) -> Vec<f64> {
    let count = bins.len();
    if count == 0 || bands == 0 || sample_rate.is_nan() || sample_rate <= 0.0 {
        return Vec::new();
    }
    // Bin k is at k × bin_hz, up to the last at half the rate.
    let bin_hz = sample_rate / 2.0 / count as f64;
    let bin_at = |hz: f64| (hz / bin_hz).round().max(0.0) as usize;
    let mut levels = Vec::with_capacity(bands);
    let mut start = bin_at(range.low).max(1);
    for band in 0..bands {
        let edge = bin_at(range.low * (range.high / range.low).powf((band + 1) as f64 / bands as f64));
        let from = start.min(count - 1);
        let end = count.min(edge.max(from + 1));
        let sum: f64 = bins[from..end].iter().map(|&bin| f64::from(bin)).sum();
        let level = sum / (end - from) as f64 / 255.0;
        // The band's middle, in octaves from the range's middle.
        let octaves = (range.high / range.low).log2() * ((band as f64 + 0.5) / bands as f64 - 0.5);
        let lift = tilt * octaves / (decibels.max - decibels.min);
        levels.push(if level > 0.0 {
            (level + lift).clamp(0.0, 1.0)
        } else {
            0.0
        });
        start = end;
    }
    levels
}

/// A display's band levels folded into `groups` (a playing row's three bars), on the display's own
/// scale: the bands split into runs as even as can be, low first, each group the highest band of
/// its run. No levels or no groups give none.
pub fn fold_bands(levels: &[f64], groups: usize) -> Vec<f64> {
    if levels.is_empty() || groups == 0 {
        return Vec::new();
    }
    let length = levels.len();
    (0..groups)
        .map(|group| {
            let from = group * length / groups;
            let to = (from + 1).max((group + 1) * length / groups).min(length);
            levels[from.min(length)..to].iter().copied().fold(0.0, f64::max)
        })
        .collect()
}

/// How the display's spectrum draws its columns.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum SpectrumLook {
    /// Lit segments.
    #[default]
    Segments,
    /// Thin lines.
    Lines,
    /// Solid columns over a solid ground, their peaks thin lines.
    Solid,
}

/// The display spectrum's looks, the default first: stacked segments, fine horizontal lines, or
/// solid columns.
pub const SPECTRUM_LOOKS: [SpectrumLook; 3] = [SpectrumLook::Segments, SpectrumLook::Lines, SpectrumLook::Solid];

/// The look a saved value names, else segments.
pub fn spectrum_look_of(value: &Value) -> SpectrumLook {
    serde_json::from_value(value.clone()).unwrap_or_default()
}

/// How the display spectrum's peaks fall, or none.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum PeakFall {
    /// No peaks.
    None,
    /// The default.
    #[default]
    Fast,
    /// Slower.
    Slow,
    /// Slowest.
    VerySlow,
}

/// How the display spectrum's peaks may fall, none first; fast is the default.
pub const PEAK_FALLS: [PeakFall; 4] = [PeakFall::None, PeakFall::Fast, PeakFall::Slow, PeakFall::VerySlow];

/// The fall a saved value names, else the default.
pub fn peak_fall_of(value: &Value) -> PeakFall {
    serde_json::from_value(value.clone()).unwrap_or_default()
}

/// A peak's motion: held `hold` ms at the highest its column reached, then falling `speed` of the
/// height a second.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct PeakMotion {
    /// Milliseconds held at the top.
    pub hold: f64,
    /// The share of the height it falls a second.
    pub speed: f64,
}

/// How a fall moves the peaks; none for `None` (no peaks drawn).
pub fn peak_motion(fall: PeakFall) -> Option<PeakMotion> {
    let (hold, speed) = match fall {
        PeakFall::None => return None,
        PeakFall::Fast => (600.0, 0.4),
        PeakFall::Slow => (1000.0, 0.15),
        PeakFall::VerySlow => (1600.0, 0.06),
    };
    Some(PeakMotion { hold, speed })
}

#[cfg(test)]
mod tests {
    use super::*;

    // The shared fixture holds the page's cases; these check what it cannot carry: the constants.

    #[test]
    fn the_constants_are_the_pages() {
        assert_eq!(
            SPECTRUM_RANGE,
            Range {
                low: 40.0,
                high: 16000.0
            }
        );
        assert_eq!(SPECTRUM_DECIBELS, Decibels { min: -90.0, max: -10.0 });
        assert_eq!(SPECTRUM_TILT, 3.0);
        assert_eq!(DISPLAY_BANDS, 24);
        assert_eq!(SPECTRUM_LOOKS[0], SpectrumLook::default());
        assert_eq!(PEAK_FALLS[1], PeakFall::default());
    }

    #[test]
    fn the_display_folds_its_bands_for_a_row() {
        let levels: Vec<f64> = (0..DISPLAY_BANDS)
            .map(|band| band as f64 / DISPLAY_BANDS as f64)
            .collect();
        assert_eq!(fold_bands(&levels, 3), vec![7.0 / 24.0, 15.0 / 24.0, 23.0 / 24.0]);
    }

    #[test]
    fn a_full_spectrum_lights_every_band_even_tilted() {
        let bins = vec![255u8; 4096];
        let levels = spectrum_bands(&bins, 12, 48000.0, SPECTRUM_RANGE, SPECTRUM_TILT, SPECTRUM_DECIBELS);
        assert_eq!(levels.len(), 12);
        // Lifted past 1 at the top, held there; the lowest band, about 4 octaves under the range's
        // middle, lowered 3 dB each over the 80 dB the bins span: about 0.15.
        let lowered = 3.0 * 400f64.log2() * (0.5 - 0.5 / 12.0) / 80.0;
        assert_eq!(levels[11], 1.0);
        assert!((levels[0] - (1.0 - lowered)).abs() < 1e-12, "{}", levels[0]);
    }
}
