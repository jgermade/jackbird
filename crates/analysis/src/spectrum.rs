//! The spectrum of a song over time: Hann-windowed frames, each one's magnitudes.

use realfft::RealFftPlanner;

/// Calls `each` with every frame's magnitudes (`size / 2 + 1` of them, bin `k` at
/// `k × rate / size` Hz), frames of `size` samples `hop` apart; a last frame cut short is left out.
pub(crate) fn frames(samples: &[f32], size: usize, hop: usize, mut each: impl FnMut(&[f32])) {
    if samples.len() < size {
        return;
    }
    let fft = RealFftPlanner::<f32>::new().plan_fft_forward(size);
    let window: Vec<f32> = (0..size)
        .map(|at| 0.5 - 0.5 * (2.0 * std::f32::consts::PI * at as f32 / size as f32).cos())
        .collect();
    let mut input = fft.make_input_vec();
    let mut output = fft.make_output_vec();
    let mut scratch = fft.make_scratch_vec();
    let mut magnitudes = vec![0.0; size / 2 + 1];
    let mut start = 0;
    while start + size <= samples.len() {
        for ((slot, sample), weight) in input.iter_mut().zip(&samples[start..start + size]).zip(&window) {
            *slot = sample * weight;
        }
        if fft.process_with_scratch(&mut input, &mut output, &mut scratch).is_ok() {
            for (magnitude, bin) in magnitudes.iter_mut().zip(&output) {
                *magnitude = bin.norm();
            }
            each(&magnitudes);
        }
        start += hop;
    }
}
