//! The split between the library pane and the album sheet on wider screens, in rem: the library's
//! width, which the person drags, kept within the room the window gives. From `src/helpers/split.ts`.

use super::js;

/// The library's width when none was chosen.
pub const INITIAL: f64 = 23.75;
/// The library's width in the landing page's window (the app embedded).
pub const EMBED: f64 = 19.0;
/// The least the library keeps.
pub const MIN_LIBRARY: f64 = 16.0;
/// The least the sheet keeps.
pub const MIN_SHEET: f64 = 20.0;

/// The library's width within the panes' (`total`, both in rem): at least `MIN_LIBRARY`, leaving
/// the sheet at least `MIN_SHEET`. When the panes are too narrow for both, the library keeps its
/// least.
pub fn clamp_split(width: f64, total: f64) -> f64 {
    let most = MIN_LIBRARY.max(total - MIN_SHEET);
    let wanted = if width.is_finite() { width } else { INITIAL };
    most.min(MIN_LIBRARY.max(wanted))
}

/// A width read back from storage: a number of rem, or none for anything else (none chosen).
pub fn parse_split(value: Option<&str>) -> Option<f64> {
    let value = value?;
    if value.trim().is_empty() {
        return None;
    }
    let width = js::number(value);
    (width.is_finite() && width > 0.0).then_some(width)
}

/// Where a key moves the split from `width` (rem), or none for a key that does not move it.
pub fn split_by_key(key: &str, width: f64, total: f64) -> Option<f64> {
    match key {
        "ArrowLeft" => Some(clamp_split(width - 1.0, total)),
        "ArrowRight" => Some(clamp_split(width + 1.0, total)),
        "Home" => Some(clamp_split(MIN_LIBRARY, total)),
        "End" => Some(clamp_split(total, total)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What JSON cannot carry, as `split.test.ts` has it.
    #[test]
    fn a_width_that_is_not_a_number_starts_from_the_initial_one() {
        assert_eq!(clamp_split(f64::NAN, 70.0), INITIAL);
    }
}
