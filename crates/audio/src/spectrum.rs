//! The spectrum of what the device took, as Web Audio's `AnalyserNode` gives it with
//! `getByteFrequencyData` (fftSize 8192, smoothing 0.6, -90 to -10 dB, the range the page sets on its
//! analyser: `SPECTRUM_DECIBELS` in `src/helpers/spectrum.ts`, headroom so loud bass does not clip): a Blackman window, the
//! magnitudes over the window's length, smoothed with the previous ones, in decibels, scaled to
//! 0–255. The interface turns the bins into bands as it does for the embedded output
//! (`src/helpers/spectrum.ts`). The FFT is written here: 8192 points, radix 2.

use std::f32::consts::PI;
use std::time::{Duration, Instant};

/// Points of the transform (Web Audio's `fftSize`).
pub const SIZE: usize = 8192;
/// Bins it gives (Web Audio's `frequencyBinCount`).
pub const BINS: usize = SIZE / 2;
const SMOOTHING: f32 = 0.6;
const MIN_DB: f32 = -90.0;
const MAX_DB: f32 = -10.0;
/// A reading this long after the one before starts its smoothing afresh: nothing was read while
/// nothing played (a pause, a stop), and the last song's magnitudes would come back into the next.
pub const FRESH_AFTER: Duration = Duration::from_secs(1);

/// The analyser's state between readings (the smoothing needs the previous magnitudes).
pub struct Spectrum {
    window: Vec<f32>,
    smoothed: Vec<f32>,
    /// When it was last read.
    read_at: Option<Instant>,
    real: Vec<f32>,
    imaginary: Vec<f32>,
}

impl Default for Spectrum {
    fn default() -> Self {
        Spectrum::new()
    }
}

impl Spectrum {
    /// An analyser with nothing heard yet.
    pub fn new() -> Spectrum {
        let window = (0..SIZE)
            .map(|index| {
                let x = index as f32 / SIZE as f32;
                0.42 - 0.5 * (2.0 * PI * x).cos() + 0.08 * (4.0 * PI * x).cos()
            })
            .collect();
        Spectrum {
            window,
            smoothed: vec![0.0; BINS],
            read_at: None,
            real: vec![0.0; SIZE],
            imaginary: vec![0.0; SIZE],
        }
    }

    /// The bins (0–255, low frequencies first) of the last [`SIZE`] samples, from -1 to 1.
    pub fn bins(&mut self, samples: &[f32]) -> Vec<u8> {
        self.bins_at(samples, Instant::now())
    }

    /// [`Spectrum::bins`], read at `now`: smoothed with the reading before, unless that was
    /// [`FRESH_AFTER`] ago or more.
    pub fn bins_at(&mut self, samples: &[f32], now: Instant) -> Vec<u8> {
        if self
            .read_at
            .is_none_or(|at| now.saturating_duration_since(at) >= FRESH_AFTER)
        {
            self.smoothed.fill(0.0);
        }
        self.read_at = Some(now);
        for index in 0..SIZE {
            self.real[index] = samples.get(index).copied().unwrap_or(0.0) * self.window[index];
            self.imaginary[index] = 0.0;
        }
        fft(&mut self.real, &mut self.imaginary);
        let mut bins = Vec::with_capacity(BINS);
        for index in 0..BINS {
            let magnitude = self.real[index].hypot(self.imaginary[index]) / SIZE as f32;
            let smoothed = SMOOTHING * self.smoothed[index] + (1.0 - SMOOTHING) * magnitude;
            self.smoothed[index] = if smoothed.is_finite() { smoothed } else { 0.0 };
            let decibels = 20.0 * self.smoothed[index].max(1e-12).log10();
            let scaled = 255.0 * (decibels - MIN_DB) / (MAX_DB - MIN_DB);
            bins.push(scaled.clamp(0.0, 255.0) as u8);
        }
        bins
    }
}

/// An in-place radix-2 FFT of a power-of-two length.
fn fft(real: &mut [f32], imaginary: &mut [f32]) {
    let size = real.len();
    let mut swap = 0;
    for index in 1..size {
        let mut bit = size >> 1;
        while swap & bit != 0 {
            swap ^= bit;
            bit >>= 1;
        }
        swap |= bit;
        if index < swap {
            real.swap(index, swap);
            imaginary.swap(index, swap);
        }
    }
    let mut length = 2;
    while length <= size {
        let angle = -2.0 * PI / length as f32;
        for start in (0..size).step_by(length) {
            for step in 0..length / 2 {
                let (sin, cos) = (angle * step as f32).sin_cos();
                let even = start + step;
                let odd = even + length / 2;
                let odd_real = real[odd] * cos - imaginary[odd] * sin;
                let odd_imaginary = real[odd] * sin + imaginary[odd] * cos;
                real[odd] = real[even] - odd_real;
                imaginary[odd] = imaginary[even] - odd_imaginary;
                real[even] += odd_real;
                imaginary[even] += odd_imaginary;
            }
        }
        length <<= 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone() -> Vec<f32> {
        (0..SIZE)
            .map(|index| (index as f32 * 2.0 * PI * 1000.0 / 44_100.0).sin() * 0.5)
            .collect()
    }

    #[test]
    fn silence_read_soon_after_music_still_shows_it_smoothed() {
        let mut spectrum = Spectrum::new();
        let start = Instant::now();
        spectrum.bins_at(&tone(), start);
        let after = spectrum.bins_at(&[0.0; SIZE], start + Duration::from_millis(16));
        assert!(after.iter().any(|&bin| bin > 0));
    }

    #[test]
    fn a_reading_after_a_quiet_spell_keeps_nothing_of_the_last_song() {
        let mut spectrum = Spectrum::new();
        let start = Instant::now();
        spectrum.bins_at(&tone(), start);
        let after = spectrum.bins_at(&[0.0; SIZE], start + FRESH_AFTER);
        assert!(after.iter().all(|&bin| bin == 0));
    }
}
