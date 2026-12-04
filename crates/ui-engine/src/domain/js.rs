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

/// `encodeURIComponent`: every byte of the text's UTF-8 escaped but letters, digits and
/// `-_.!~*'()`.
pub fn encode_uri_component(text: &str) -> String {
    escape(text, b"-_.!~*'()", false)
}

/// A value as `URLSearchParams` writes it (`application/x-www-form-urlencoded`): a space as `+`,
/// letters, digits and `*-._` as they are, every other byte escaped.
pub fn form_encode(text: &str) -> String {
    escape(text, b"*-._", true)
}

fn escape(text: &str, kept: &[u8], plus: bool) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || kept.contains(&byte) {
            out.push(char::from(byte));
        } else if plus && byte == b' ' {
            out.push('+');
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// A number as `String(number)` writes it, for the numbers JSON carries: whole ones without a
/// point.
pub fn number_text(number: f64) -> String {
    if number.fract() == 0.0 && number.abs() < 1e21 {
        format!("{}", number as i128)
    } else {
        format!("{number}")
    }
}

const DAY_MS: i64 = 24 * 60 * 60 * 1000;

/// The day (`YYYY-MM-DD`, UTC) of a time in milliseconds since 1970.
pub fn day_of(ms: i64) -> String {
    let (year, month, day) = civil(ms.div_euclid(DAY_MS));
    format!("{year:04}-{month:02}-{day:02}")
}

/// A time in milliseconds since 1970 as `toISOString` writes it (`YYYY-MM-DDTHH:MM:SS.sssZ`).
pub fn iso_of(ms: i64) -> String {
    let in_day = ms.rem_euclid(DAY_MS);
    let (hours, minutes) = (in_day / 3_600_000, in_day / 60_000 % 60);
    let (seconds, millis) = (in_day / 1000 % 60, in_day % 1000);
    format!("{}T{hours:02}:{minutes:02}:{seconds:02}.{millis:03}Z", day_of(ms))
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

/// A time as `Date.parse` reads the ISO form `toISOString` writes (`YYYY-MM-DDTHH:MM(:SS(.sss))Z`,
/// or a day alone), in milliseconds since 1970; none for another text.
pub fn parse_time(iso: &str) -> Option<i64> {
    let (day, time) = match iso.split_once('T') {
        Some((day, time)) => (day, time.strip_suffix('Z')?),
        None => (iso, "00:00"),
    };
    let start = parse_day(day)?;
    let (clock, millis) = time.split_once('.').unwrap_or((time, ""));
    let parts: Vec<&str> = clock.split(':').collect();
    if !(2..=3).contains(&parts.len())
        || parts
            .iter()
            .any(|part| part.len() != 2 || !part.bytes().all(|b| b.is_ascii_digit()))
    {
        return None;
    }
    let numbers: Vec<i64> = parts.iter().filter_map(|part| part.parse().ok()).collect();
    let (hours, minutes, seconds) = (numbers[0], numbers[1], numbers.get(2).copied().unwrap_or(0));
    if hours > 24 || minutes > 59 || seconds > 59 || !millis.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let millis: i64 = if millis.is_empty() {
        0
    } else {
        format!("{millis:0<3}")[..3].parse().ok()?
    };
    Some(start + ((hours * 60 + minutes) * 60 + seconds) * 1000 + millis)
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

const BASE64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Bytes in base64, padded (`btoa` over a byte string).
pub fn base64_encode(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |n, (at, &byte)| n | u32::from(byte) << (16 - 8 * at));
        for at in 0..4 {
            if at <= chunk.len() {
                out.push(char::from(BASE64[(n >> (18 - 6 * at)) as usize & 63]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// Bytes from base64 as `atob` reads it (white space left out, the padding optional), or none when
/// it is not base64.
pub fn base64_decode(text: &str) -> Option<Vec<u8>> {
    let mut digits: Vec<u8> = text
        .bytes()
        .filter(|byte| !matches!(byte, b'\t' | b'\n' | b'\x0c' | b'\r' | b' '))
        .collect();
    if digits.len().is_multiple_of(4) {
        for _ in 0..2 {
            if digits.last() == Some(&b'=') {
                digits.pop();
            }
        }
    }
    if digits.len() % 4 == 1 {
        return None;
    }
    let values = digits
        .iter()
        .map(|&digit| BASE64.iter().position(|&one| one == digit).map(|at| at as u32))
        .collect::<Option<Vec<u32>>>()?;
    Some(
        values
            .chunks(4)
            .flat_map(|chunk| {
                let n = chunk
                    .iter()
                    .enumerate()
                    .fold(0u32, |n, (at, &d)| n | d << (18 - 6 * at));
                let [_, a, b, c] = n.to_be_bytes();
                [a, b, c].into_iter().take(chunk.len() - 1)
            })
            .collect(),
    )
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
        assert_eq!(parse_time("1970-01-01T00:00:01.5Z"), Some(1500));
        assert_eq!(parse_time("2025-11-25T15:00:00.000Z"), Some(ms));
        assert_eq!(parse_time("2025-11-25T15:00Z"), Some(ms));
        assert_eq!(parse_time("soon"), None);
    }
}
