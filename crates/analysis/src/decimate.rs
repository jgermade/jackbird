//! A song taken down to a rate near another, by a whole factor, through a low-pass filter (a
//! windowed sinc) so that what lies above the new rate's half does not fold back into it.

/// The filter's taps for each step of the factor.
const TAPS_A_STEP: usize = 16;

pub(crate) struct Decimator {
    factor: usize,
    rate: f64,
    taps: Vec<f32>,
    /// The samples not yet filtered, and the filter's span before them.
    history: Vec<f32>,
}

impl Decimator {
    /// From `rate` to the rate nearest `near` that divides it by a whole number (none below 1).
    pub(crate) fn new(rate: u32, near: u32) -> Decimator {
        let factor = (rate / near.max(1)).max(1) as usize;
        let taps = if factor == 1 { vec![1.0] } else { low_pass(factor) };
        Decimator {
            factor,
            rate: f64::from(rate) / factor as f64,
            taps,
            history: Vec::new(),
        }
    }

    /// The rate it gives.
    pub(crate) fn rate(&self) -> f64 {
        self.rate
    }

    /// `input`'s samples filtered and taken one in `factor`, onto `out`.
    pub(crate) fn push(&mut self, input: &[f32], out: &mut Vec<f32>) {
        if self.factor == 1 {
            out.extend_from_slice(input);
            return;
        }
        self.history.extend_from_slice(input);
        let span = self.taps.len();
        let mut start = 0;
        while start + span <= self.history.len() {
            let window = &self.history[start..start + span];
            out.push(window.iter().zip(&self.taps).map(|(sample, tap)| sample * tap).sum());
            start += self.factor;
        }
        self.history.drain(..start.min(self.history.len()));
    }
}

/// A low-pass filter for a decimation by `factor`: its cut at 90 % of the new rate's half,
/// a Blackman window, its taps summing to 1.
fn low_pass(factor: usize) -> Vec<f32> {
    let span = TAPS_A_STEP * factor + 1;
    let middle = (span / 2) as f64;
    let cut = 0.45 / factor as f64;
    let mut taps: Vec<f64> = (0..span)
        .map(|at| {
            let x = at as f64 - middle;
            let sinc = if x == 0.0 {
                2.0 * cut
            } else {
                (2.0 * std::f64::consts::PI * cut * x).sin() / (std::f64::consts::PI * x)
            };
            let phase = 2.0 * std::f64::consts::PI * at as f64 / (span - 1) as f64;
            sinc * (0.42 - 0.5 * phase.cos() + 0.08 * (2.0 * phase).cos())
        })
        .collect();
    let sum: f64 = taps.iter().sum();
    taps.iter_mut().for_each(|tap| *tap /= sum);
    taps.into_iter().map(|tap| tap as f32).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine(rate: f64, hz: f64, seconds: f64) -> Vec<f32> {
        (0..(rate * seconds) as usize)
            .map(|at| (2.0 * std::f64::consts::PI * hz * at as f64 / rate).sin() as f32)
            .collect()
    }

    fn rms(samples: &[f32]) -> f32 {
        (samples.iter().map(|sample| sample * sample).sum::<f32>() / samples.len() as f32).sqrt()
    }

    #[test]
    fn a_rate_is_divided_by_a_whole_number() {
        for (rate, factor, gives) in [
            (22_050, 1, 22_050.0),
            (44_100, 2, 22_050.0),
            (48_000, 2, 24_000.0),
            (96_000, 4, 24_000.0),
            (192_000, 8, 24_000.0),
            (8_000, 1, 8_000.0),
        ] {
            let decimator = Decimator::new(rate, 22_050);
            assert_eq!((decimator.factor, decimator.rate()), (factor, gives), "{rate}");
        }
    }

    #[test]
    fn what_is_kept_passes_and_what_would_fold_back_does_not() {
        let mut low = Decimator::new(96_000, 22_050);
        let (mut kept, mut folded) = (Vec::new(), Vec::new());
        // In pieces, as a song is decoded.
        for piece in sine(96_000.0, 1_000.0, 1.0).chunks(4_093) {
            low.push(piece, &mut kept);
        }
        Decimator::new(96_000, 22_050).push(&sine(96_000.0, 30_000.0, 1.0), &mut folded);
        assert!((kept.len() as i64 - 24_000).abs() < 100, "{}", kept.len());
        assert!((rms(&kept[200..]) - std::f32::consts::FRAC_1_SQRT_2).abs() < 0.01);
        assert!(rms(&folded[200..]) < 0.001, "{}", rms(&folded[200..]));
    }
}
