//! A root's tracks: their disc, their number, their playing order, their folders and which to
//! verify. From `src/helpers/tracks.ts`.

use super::types::Track;
use crate::text::Collator;
use std::borrow::Borrow;
use std::cmp::Ordering;

/// The first run of ASCII digits in `text`, as a number.
pub(crate) fn first_number(text: &str) -> Option<f64> {
    let start = text.find(|c: char| c.is_ascii_digit())?;
    let digits: String = text[start..].chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok()
}

/// The disc a track sits on: its disc tag's number, else a `CD2`, `disc 2` or `Disc_2` folder in
/// its path; disc 1 when there is neither.
pub fn infer_disc_number(track: &Track) -> f64 {
    if let Some(number) = first_number(&track.metadata.disc_number).filter(|number| *number > 0.0) {
        return number;
    }
    for folder in track.relative_path.split('/') {
        let lower = folder.to_lowercase();
        let rest = lower.strip_prefix("disc").or_else(|| lower.strip_prefix("cd"));
        if let Some(rest) = rest {
            let rest = rest.strip_prefix([' ', '_', '-']).unwrap_or(rest);
            if !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit()) {
                return rest.parse().unwrap_or(1.0);
            }
        }
    }
    1.0
}

/// The first number in a track number (`"03/12"` is 3); tracks without one sort last.
pub fn track_number_order(track: &Track) -> f64 {
    first_number(&track.metadata.track_number).unwrap_or(f64::INFINITY)
}

fn album_key(track: &Track) -> &str {
    if track.metadata.album.is_empty() {
        track.relative_path.split('/').next().unwrap_or_default()
    } else {
        &track.metadata.album
    }
}

/// `a - b` as a sort reads it: NaN (∞ − ∞) is a tie.
pub(crate) fn by_difference(left: f64, right: f64) -> Ordering {
    let difference = left - right;
    if difference < 0.0 {
        Ordering::Less
    } else if difference > 0.0 {
        Ordering::Greater
    } else {
        Ordering::Equal
    }
}

/// Tracks in playing order: by album, then disc, then track number, then file name.
///
/// Tracks or references to them: a view orders its groups' references without copying a track.
/// Each track's disc and number are worked out once, not at every comparison.
pub fn order_detail_playlist<T: Borrow<Track> + Clone>(tracks: &[T], collator: &dyn Collator) -> Vec<T> {
    let mut keyed: Vec<(f64, f64, &T)> = tracks
        .iter()
        .map(|track| {
            (
                infer_disc_number(track.borrow()),
                track_number_order(track.borrow()),
                track,
            )
        })
        .collect();
    keyed.sort_by(|(left_disc, left_number, left), (right_disc, right_number, right)| {
        let (left, right) = ((*left).borrow(), (*right).borrow());
        collator
            .compare(album_key(left), album_key(right), "es")
            .then_with(|| by_difference(*left_disc, *right_disc))
            .then_with(|| by_difference(*left_number, *right_number))
            .then_with(|| collator.compare(&left.name, &right.name, "es"))
    });
    keyed.into_iter().map(|(_, _, track)| track.clone()).collect()
}

/// Every folder that holds a track, at any depth, each once: `a`, `a/b`, `a/b/c`.
pub fn collect_folder_paths(tracks: &[Track]) -> Vec<String> {
    let mut paths: Vec<String> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for track in tracks {
        let parts: Vec<&str> = track.relative_path.split('/').collect();
        let mut current = String::new();
        for folder in &parts[..parts.len() - 1] {
            current = if current.is_empty() {
                (*folder).to_string()
            } else {
                format!("{current}/{folder}")
            };
            if seen.insert(current.clone()) {
                paths.push(current.clone());
            }
        }
    }
    paths
}

/// How long a verification stays fresh: a day.
pub const VERIFICATION_TTL_MS: f64 = 24.0 * 60.0 * 60.0 * 1000.0;

/// When a track was last verified, in ms (0 never; an ISO time as `Date` reads it).
fn verified_at(track: &Track) -> f64 {
    track
        .last_verified_at
        .as_deref()
        .map_or(0.0, |iso| super::js::parse_time(iso).map_or(f64::NAN, |ms| ms as f64))
}

/// The tracks the background verifier should check, in the order it should check them.
pub fn tracks_to_verify(tracks: &[Track], now: f64) -> Vec<Track> {
    let checksum = |track: &Track| track.audio_checksum.as_deref().is_some_and(|sum| !sum.is_empty());
    let verified = |track: &Track| track.last_verified_at.as_deref().is_some_and(|at| !at.is_empty());
    let mut out: Vec<Track> = tracks
        .iter()
        .filter(|track| !checksum(track) || !verified(track) || now - verified_at(track) > VERIFICATION_TTL_MS)
        .cloned()
        .collect();
    out.sort_by(|a, b| {
        u8::from(checksum(a))
            .cmp(&u8::from(checksum(b)))
            .then_with(|| by_difference(verified_at(a), verified_at(b)))
    });
    out
}

/// Whether a root's files still hold the tracks it shows: the same paths, no more and no fewer.
pub fn same_track_files(paths: &[String], is_track: impl Fn(&str) -> bool, tracks: &[Track]) -> bool {
    let current: std::collections::HashSet<&str> =
        paths.iter().map(String::as_str).filter(|path| is_track(path)).collect();
    current.len() == tracks.len()
        && tracks
            .iter()
            .all(|track| current.contains(track.relative_path.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_files_by_the_roots_own_test() {
        let track = |path: &str| Track {
            relative_path: path.into(),
            ..Track::default()
        };
        let paths = vec!["a.mp3".to_string(), "b.m4a".into(), "c.txt".into()];
        let mp3 = |path: &str| path.ends_with(".mp3");
        assert!(same_track_files(&paths, mp3, &[track("a.mp3")]));
        assert!(!same_track_files(
            &paths,
            |path: &str| path.ends_with(".mp3") || path.ends_with(".m4a"),
            &[track("a.mp3")]
        ));
        assert!(!same_track_files(&paths, mp3, &[track("x.mp3")]));
        assert!(!same_track_files(&paths, mp3, &[track("a.mp3"), track("b.mp3")]));
        assert_eq!(track_number_order(&track("x.mp3")), f64::INFINITY);
    }
}
