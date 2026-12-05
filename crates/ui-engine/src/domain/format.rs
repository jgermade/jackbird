//! Numbers, lengths and track numbers as the interface writes them. From `src/helpers/format.ts`.

use serde::Serialize;

const BYTE_UNITS: [&str; 4] = ["Bytes", "KB", "MB", "GB"];

/// `1.50 MB`: binary units, two decimals, up to GB (anything larger in GB).
pub fn format_bytes(bytes: f64) -> String {
    if bytes == 0.0 {
        return "0 Bytes".into();
    }
    let unit = ((bytes.ln() / 1024f64.ln()).floor().max(0.0) as usize).min(BYTE_UNITS.len() - 1);
    format!("{:.2} {}", bytes / 1024f64.powi(unit as i32), BYTE_UNITS[unit])
}

/// A track number without its total: `"03/12"` is `"03"`. Empty when there is none.
pub fn format_track_number(value: Option<&str>) -> String {
    let trimmed = value.unwrap_or_default().trim();
    match trimmed.split_once('/') {
        Some((number, _)) => number.trim().into(),
        None => trimmed.into(),
    }
}

/// `03:12`: minutes and seconds of a duration, whole seconds; unknown or negative is `00:00`.
pub fn format_time(seconds: f64) -> String {
    let whole = if seconds.is_finite() && seconds > 0.0 {
        seconds.floor() as u64
    } else {
        0
    };
    format!("{:02}:{:02}", whole / 60, whole % 60)
}

/// The zeros a display dims at the left of a counter's digits: the leading ones, never the last
/// digit, unless every digit is a zero.
pub fn dimmed_lead(digits: &str) -> String {
    if !digits.is_empty() && digits.chars().all(|c| c == '0') {
        return digits.into();
    }
    let mut chars = digits.chars();
    chars.next_back();
    chars.as_str().chars().take_while(|&c| c == '0').collect()
}

/// A time as a display's clock shows it.
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
pub struct ClockParts {
    /// The minutes' zeros it dims.
    pub lead: String,
    /// The minutes it lights.
    pub minutes: String,
    /// Two digits.
    pub seconds: String,
}

/// A time as a display's clock shows it; below zero, or not a number, as 0.
pub fn clock_parts(seconds: f64) -> ClockParts {
    let whole = if seconds.is_finite() {
        seconds.floor().max(0.0) as u64
    } else {
        0
    };
    let minutes = format!("{:02}", whole / 60);
    let lead = dimmed_lead(&minutes);
    ClockParts {
        minutes: minutes[lead.len()..].into(),
        lead,
        seconds: format!("{:02}", whole % 60),
    }
}

/// What a list shows before a track's title: its number, "…" while its tags are read, a blank
/// (no-break) when others have one, else nothing.
pub fn track_lead(track_number: Option<&str>, loading: bool, numbered: bool) -> String {
    let number = format_track_number(track_number);
    if !number.is_empty() {
        number
    } else if loading {
        "…".into()
    } else if numbered {
        "\u{a0}".into()
    } else {
        String::new()
    }
}

/// A track's number alone, for a list: its leading digits as a number ("02" gives "2"); a value
/// with no leading digits as it is (its part before a "/").
pub fn clean_track_number(value: Option<&str>) -> String {
    let trimmed = value.unwrap_or_default().trim();
    let digits: String = trimmed.chars().take_while(char::is_ascii_digit).collect();
    if digits.is_empty() {
        return format_track_number(Some(trimmed));
    }
    let number = digits.trim_start_matches('0');
    if number.is_empty() { "0".into() } else { number.into() }
}

/// A track's length: "3:17", "1:02:03" past the hour; "" when unknown.
pub fn format_duration(ms: Option<f64>) -> String {
    let Some(ms) = ms.filter(|ms| ms.is_finite() && *ms > 0.0) else {
        return String::new();
    };
    // JavaScript's `Math.round`: halves up.
    let whole = (ms / 1000.0 + 0.5).floor() as u64;
    let (hours, minutes, seconds) = (whole / 3600, (whole % 3600) / 60, whole % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

/// A number as `toLocaleString(locale, { maximumFractionDigits })` writes it, for English and
/// Spanish (CLDR's: Spanish groups thousands only from five digits).
pub fn decimal(value: f64, locale: &str, fraction_digits: u32) -> String {
    let spanish = locale.split('-').next() == Some("es");
    let scale = 10f64.powi(fraction_digits as i32);
    let rounded = (value.abs() * scale).round() / scale;
    let text = format!("{rounded:.*}", fraction_digits as usize);
    let (whole, fraction) = text.split_once('.').unwrap_or((&text, ""));
    let fraction = fraction.trim_end_matches('0');
    let group = if spanish { '.' } else { ',' };
    let grouped = if whole.len() > 3 && !(spanish && whole.len() == 4) {
        let mut out = String::new();
        for (at, digit) in whole.chars().enumerate() {
            if at > 0 && (whole.len() - at) % 3 == 0 {
                out.push(group);
            }
            out.push(digit);
        }
        out
    } else {
        whole.to_string()
    };
    let sign = if value < 0.0 && rounded != 0.0 { "-" } else { "" };
    if fraction.is_empty() {
        format!("{sign}{grouped}")
    } else {
        format!("{sign}{grouped}{}{fraction}", if spanish { ',' } else { '.' })
    }
}

/// A file's audio, as `audio_line` reads it.
#[derive(serde::Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct AudioLine {
    /// Its length.
    pub duration_ms: f64,
    /// kbit/s.
    pub bitrate: f64,
    /// Hz.
    pub sample_rate: f64,
    /// Bits per sample.
    pub bits: f64,
    /// A variable bitrate.
    pub vbr: bool,
}

/// A file's audio as one line for a list: "MP3 · 320 kbps · 44.1 kHz · 3:17".
pub fn audio_line(audio: Option<&AudioLine>, format: &str, locale: &str) -> String {
    let mut parts = vec![format.to_string()];
    if let Some(audio) = audio {
        if audio.bitrate > 0.0 {
            parts.push(format!(
                "{} kbps{}",
                audio.bitrate,
                if audio.vbr && audio.bits == 0.0 { " VBR" } else { "" }
            ));
        }
        if audio.sample_rate > 0.0 {
            parts.push(format!("{} kHz", decimal(audio.sample_rate / 1000.0, locale, 1)));
        }
        if audio.bits > 0.0 {
            parts.push(format!("{} bits", audio.bits));
        }
        let length = format_duration(Some(audio.duration_ms));
        if !length.is_empty() {
            parts.push(length);
        }
    }
    parts.retain(|part| !part.is_empty());
    parts.join(" · ")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As `format.test.ts` has it: what JSON cannot carry (no value, NaN, infinity).
    #[test]
    fn nothing_known() {
        assert_eq!(format_track_number(None), "");
        for seconds in [f64::NAN, f64::INFINITY] {
            assert_eq!(format_time(seconds), "00:00");
            assert_eq!(
                clock_parts(seconds),
                ClockParts {
                    lead: "00".into(),
                    minutes: String::new(),
                    seconds: "00".into()
                }
            );
        }
        assert_eq!(track_lead(None, true, false), "…");
        assert_eq!(track_lead(None, false, true), "\u{a0}");
        assert_eq!(track_lead(None, false, false), "");
        assert_eq!(clean_track_number(None), "");
        assert_eq!(format_duration(None), "");
    }

    #[test]
    fn decimals_as_each_language_writes_them() {
        assert_eq!(decimal(44.1, "en", 1), "44.1");
        assert_eq!(decimal(44.1, "es", 1), "44,1");
        assert_eq!(decimal(48.0, "es", 1), "48");
        assert_eq!(decimal(1234.0, "en", 1), "1,234");
        assert_eq!(decimal(1234.0, "es", 1), "1234");
        assert_eq!(decimal(12345.0, "es", 1), "12.345");
        assert_eq!(decimal(-0.01, "en", 1), "0");
    }
}
