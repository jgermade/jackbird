//! When a play counts (F3): once the song has played half its length, or four minutes of a longer
//! one, as most players count. From `src/helpers/plays.ts` (gone: one's own playlists are read as
//! any playlist, P5 step 4).

/// Four minutes.
pub const PLAY_CAP_SECONDS: f64 = 240.0;

/// Whether `position` seconds into a song of `duration` seconds is a play.
pub fn counts_as_played(position: f64, duration: f64) -> bool {
    if duration.is_nan() || duration <= 0.0 || !position.is_finite() {
        return false;
    }
    position >= (duration / 2.0).min(PLAY_CAP_SECONDS)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What JSON cannot carry, as `plays.test.ts` has it.
    #[test]
    fn nothing_counts_without_a_duration() {
        assert!(!counts_as_played(10.0, f64::NAN));
        assert!(!counts_as_played(f64::NAN, 100.0));
    }
}
