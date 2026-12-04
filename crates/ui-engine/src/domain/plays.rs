//! When a play counts (F3): once the song has played half its length, or four minutes of a longer
//! one, as most players count. From `src/helpers/plays.ts`.

/// Four minutes.
pub const PLAY_CAP_SECONDS: f64 = 240.0;

/// Whether `position` seconds into a song of `duration` seconds is a play.
pub fn counts_as_played(position: f64, duration: f64) -> bool {
    if duration.is_nan() || duration <= 0.0 || !position.is_finite() {
        return false;
    }
    position >= (duration / 2.0).min(PLAY_CAP_SECONDS)
}

/// The library paths a playlist of one's own folder lists (`../Music/a.mp3` → `Music/a.mp3`).
pub fn own_playlist_paths(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| line.strip_prefix("../").unwrap_or(line).to_string())
        .collect()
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
