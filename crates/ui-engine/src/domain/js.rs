//! What the helpers took from JavaScript itself, done as it does: `Number(text)`, and the days of
//! `Date` (UTC, as `toISOString` gives them).

/// `Number(text)`: the text trimmed; empty is 0; `0x`, `0o` and `0b` integers; a decimal, with an
/// exponent; `Infinity` with its sign; anything else NaN.
pub fn number(text: &str) -> f64 {
    let text = text.trim();
    if text.is_empty() {
        return 0.0;
    }
    for (prefix, radix) in [("0x", 16), ("0X", 16), ("0o", 8), ("0O", 8), ("0b", 2), ("0B", 2)] {
        if let Some(digits) = text.strip_prefix(prefix) {
            return u64::from_str_radix(digits, radix).map_or(f64::NAN, |n| n as f64);
        }
    }
    let unsigned = text.strip_prefix(['+', '-']).unwrap_or(text);
    if unsigned == "Infinity" {
        return if text.starts_with('-') {
            f64::NEG_INFINITY
        } else {
            f64::INFINITY
        };
    }
    // Rust also reads "inf" and "NaN", which JavaScript does not: only digits, a point and an exponent.
    let decimal = unsigned
        .chars()
        .all(|c| c.is_ascii_digit() || matches!(c, '.' | 'e' | 'E' | '+' | '-'));
    if !decimal || !unsigned.starts_with(|c: char| c.is_ascii_digit() || c == '.') {
        return f64::NAN;
    }
    text.parse().unwrap_or(f64::NAN)
}

const DAY_MS: i64 = 24 * 60 * 60 * 1000;

/// The day (`YYYY-MM-DD`, UTC) of a time in milliseconds since 1970.
pub fn day_of(ms: i64) -> String {
    let (year, month, day) = civil(ms.div_euclid(DAY_MS));
    format!("{year:04}-{month:02}-{day:02}")
}

/// A `YYYY-MM-DD` day's start in milliseconds, as `Date.parse` reads it; none for a day that is not
/// one (month 1–12, day 1–31, as `Date.parse` checks them).
pub fn parse_day(day: &str) -> Option<i64> {
    let mut parts = day.splitn(3, '-');
    let (year, month, date) = (parts.next()?, parts.next()?, parts.next()?);
    if year.len() != 4 || month.len() != 2 || date.len() != 2 {
        return None;
    }
    let (year, month, date): (i64, u32, u32) = (year.parse().ok()?, month.parse().ok()?, date.parse().ok()?);
    if !(1..=12).contains(&month) || !(1..=31).contains(&date) {
        return None;
    }
    Some(days_from_civil(year, month, date) * DAY_MS)
}

/// Days since 1970-01-01 of a date (Howard Hinnant's `days_from_civil`); a day past its month's
/// end rolls over, as `Date.parse` does.
fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    let month = i64::from(month);
    let day_of_year = (153 * (if month > 2 { month - 3 } else { month + 9 }) + 2) / 5 + i64::from(day) - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

/// The date of a day since 1970-01-01 (`civil_from_days`).
fn civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z - era * 146_097;
    let year_of_era = (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let mp = (5 * day_of_year + 2) / 153;
    let day = (day_of_year - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_as_javascript_reads_them() {
        assert_eq!(number(" 28.5 "), 28.5);
        assert_eq!(number(""), 0.0);
        assert_eq!(number("0x10"), 16.0);
        assert_eq!(number("1e3"), 1000.0);
        assert_eq!(number("-Infinity"), f64::NEG_INFINITY);
        assert_eq!(number(".5"), 0.5);
        for not in ["wide", "inf", "NaN", "1_0", "12px", "0x"] {
            assert!(number(not).is_nan(), "{not}");
        }
    }

    #[test]
    fn days_both_ways() {
        let ms = 1_764_082_800_000; // 2025-11-25T15:00:00Z
        assert_eq!(day_of(ms), "2025-11-25");
        assert_eq!(parse_day("1970-01-01"), Some(0));
        assert_eq!(parse_day("2025-11-25").map(day_of), Some("2025-11-25".into()));
        assert_eq!(parse_day("2024-02-29").map(day_of), Some("2024-02-29".into()));
        assert_eq!(day_of(-1), "1969-12-31");
        assert_eq!(parse_day("2026-99-99"), None);
        assert_eq!(parse_day("2026-1-01"), None);
    }
}
