//! A folder's quarantine (the owner, 2026-11-25): a song deleted from a folder is moved into
//! `.jackbird-trash/<day>/<its path>` inside that folder, out of the library's sight, and deleted
//! for good once it has been there 30 days. From `src/helpers/quarantine.ts`; times are
//! milliseconds since 1970 (`Date`'s).

use super::js;

/// The quarantine's folder, at the top of the folder the songs were deleted from.
pub const QUARANTINE_DIR: &str = ".jackbird-trash";

/// How long a song stays in quarantine before it is deleted for good.
pub const QUARANTINE_DAYS: i64 = 30;

const DAY_MS: i64 = 24 * 60 * 60 * 1000;

/// Whether a path is in the quarantine (left out of the library, its playlists and its checks).
pub fn in_quarantine(path: &str) -> bool {
    path == QUARANTINE_DIR
        || path
            .strip_prefix(QUARANTINE_DIR)
            .is_some_and(|rest| rest.starts_with('/'))
}

/// Where a song deleted at `now` goes: its path under that day's folder of the quarantine.
pub fn quarantine_path(path: &str, now: i64) -> String {
    format!("{QUARANTINE_DIR}/{}/{}", js::day_of(now), path.trim_start_matches('/'))
}

/// The folder a path is in ("" at the top).
pub fn folder_of(path: &str) -> &str {
    path.rfind('/').map_or("", |at| &path[..at])
}

/// The files of the quarantine that have been there `days` days or more at `now` (by the day
/// folder they are in), to delete for good. A path not under a day's folder is left alone.
pub fn expired_in_quarantine(paths: &[String], now: i64, days: i64) -> Vec<String> {
    let today = js::parse_day(&js::day_of(now)).unwrap_or(now);
    paths
        .iter()
        .filter(|path| {
            let Some(rest) = path.strip_prefix(".jackbird-trash/") else {
                return false;
            };
            let (day, file) = rest.split_at(rest.len().min(10));
            let shaped = day.len() == 10
                && day.char_indices().all(|(at, c)| {
                    if at == 4 || at == 7 {
                        c == '-'
                    } else {
                        c.is_ascii_digit()
                    }
                });
            // A file under the day's folder: a slash, then at least one character.
            shaped
                && file.starts_with('/')
                && file
                    .chars()
                    .nth(1)
                    .is_some_and(|c| c != '\n' && c != '\r' && c != '\u{2028}' && c != '\u{2029}')
                && js::parse_day(day).is_some_and(|day| today - day >= days * DAY_MS)
        })
        .cloned()
        .collect()
}
