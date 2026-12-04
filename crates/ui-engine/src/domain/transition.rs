//! How one song follows another (Preferences › Sound): as it always did, without a pause between
//! them, or crossfaded. From `src/helpers/transition.ts`.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The way one song follows another.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Transition {
    /// As it always did.
    Normal,
    /// With no pause.
    Gapless,
    /// Crossfaded.
    Crossfade,
}

/// The way until one is chosen: gapless (the owner, 2026-11-23).
pub const DEFAULT_TRANSITION: Transition = Transition::Gapless;
/// The crossfade's shortest length, in seconds.
pub const CROSSFADE_MIN: f64 = 1.0;
/// The crossfade's longest length.
pub const CROSSFADE_MAX: f64 = 12.0;
/// The crossfade's length until one is chosen.
pub const CROSSFADE_DEFAULT: f64 = 6.0;
/// How long before a song's end a gapless start is timed.
pub const GAPLESS_LEAD: f64 = 1.0;

/// The way a saved value names, else the default.
pub fn transition_of(value: &Value) -> Transition {
    serde_json::from_value(value.clone()).unwrap_or(DEFAULT_TRANSITION)
}

/// The crossfade's length a saved value names (whole seconds, 1 to 12), else the default.
pub fn crossfade_seconds_of(value: &Value) -> f64 {
    let seconds = match value {
        Value::Number(number) => number.as_f64().unwrap_or(f64::NAN),
        Value::String(text) if !text.trim().is_empty() => super::js::number(text),
        _ => f64::NAN,
    };
    if !seconds.is_finite() {
        return CROSSFADE_DEFAULT;
    }
    // JavaScript's `Math.round`: halves up.
    (seconds + 0.5).floor().clamp(CROSSFADE_MIN, CROSSFADE_MAX)
}

/// How long two songs overlap: the crossfade's length, but never more than half of either song. 0
/// when one of them has no known length.
pub fn overlap_of(seconds: f64, ending: f64, starting: f64) -> f64 {
    if ending.is_nan() || ending <= 0.0 || starting.is_nan() || starting <= 0.0 {
        return 0.0;
    }
    seconds.min(ending / 2.0).min(starting / 2.0).max(0.0)
}

/// The two songs' levels `progress` (0 to 1) into a crossfade, at equal power.
#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
pub struct FadeLevels {
    /// The ending song's.
    pub ending: f64,
    /// The starting song's.
    pub starting: f64,
}

/// The levels `progress` into a crossfade: the ending one's falls as a cosine, the starting one's
/// rises as a sine.
pub fn fade_levels(progress: f64) -> FadeLevels {
    let at = progress.clamp(0.0, 1.0) * std::f64::consts::FRAC_PI_2;
    FadeLevels {
        ending: at.cos(),
        starting: at.sin(),
    }
}

/// What to do about the next song now.
#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum TransitionStep {
    /// Nothing yet.
    Wait,
    /// Start the next song in `delay` seconds.
    Start {
        /// Seconds.
        delay: f64,
    },
    /// Start the next song now, fading over `overlap` seconds.
    Fade {
        /// Seconds.
        overlap: f64,
    },
}

/// What to do now about the next song, `remaining` seconds before the end of the one playing
/// (`duration` long), the next one `next` seconds long (0 when not known yet).
pub fn transition_step(way: Transition, remaining: f64, duration: f64, next: f64, seconds: f64) -> TransitionStep {
    if way == Transition::Normal || remaining.is_nan() || remaining < 0.0 {
        return TransitionStep::Wait;
    }
    if way == Transition::Crossfade {
        let overlap = overlap_of(seconds, duration, next);
        if overlap > 0.0 {
            return if remaining <= overlap {
                TransitionStep::Fade { overlap }
            } else {
                TransitionStep::Wait
            };
        }
    }
    if remaining <= GAPLESS_LEAD {
        TransitionStep::Start { delay: remaining }
    } else {
        TransitionStep::Wait
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As `transition.test.ts` has it: what JSON cannot carry.
    #[test]
    fn nothing_without_a_known_length() {
        assert_eq!(overlap_of(6.0, 200.0, f64::NAN), 0.0);
        assert_eq!(
            transition_step(Transition::Crossfade, f64::NAN, 200.0, 180.0, 6.0),
            TransitionStep::Wait
        );
    }
}
