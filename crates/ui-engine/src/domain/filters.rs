//! What a search can ask besides words (RECORD/2026-12-15.song-classification.WIP.md, 1e): a tempo,
//! a key, a genre or a style, written `name:value` among the words.
//!
//! - `bpm:128` (127.5 to 128.5), `bpm:120-128`, `bpm:140-` (140 or more), `bpm:-90`.
//! - `key:8A` or `key:Am`: the same key either way, on the Camelot wheel (`key:a#m` is `key:bbm`).
//! - `genre:house`, `style:"deep house"`: one of the song's genres or styles has the words (ID3v1's
//!   numbered genres by their names: `(9)` is `genre:metal`).
//! - `energy:high`, `energy:mid`, `energy:low` (or `alta`, `media`, `baja`): the root's songs in
//!   thirds by their energy's rank (2d), so a quiet library has its own high third. Ranked by
//!   [`rank_energy`] against the root, before [`passes`].
//! - `year:1995`, `year:1990-1999`, `year:2000-`, `year:-1979`; `decade:90s`, `decade:1990s`,
//!   `decade:1990` (the 1990s; `decade:00s` the 2000s): the tags' year.
//!
//! A song's tempo is its classification's (its tag's, else its analysis'), else its tag's; its key,
//! its classification's. A filter that cannot be read (`bpm:fast`) stays a word.

use super::search::fold_text;
use super::types::Track;

/// One thing a song must be.
#[derive(Clone, Debug, PartialEq)]
pub enum Filter {
    /// A tempo, from and to (both in).
    Bpm(f64, f64),
    /// A key, as its place on the Camelot wheel (`8A`).
    Key(String),
    /// A genre's words, folded.
    Genre(String),
    /// A style's words, folded.
    Style(String),
    /// A third of the root's songs by energy (0 low, 1 mid, 2 high), as written: [`rank_energy`] makes
    /// it an `EnergyRange`.
    Energy(u8),
    /// Energy from (in) and to (out), as the root's thirds fall.
    EnergyRange(f64, f64),
    /// A year, from and to (both in).
    Year(i32, i32),
}

/// A query parted: its filters, and the rest, its words.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Query {
    /// What the songs must be.
    pub filters: Vec<Filter>,
    /// The words searched, as typed.
    pub words: String,
}

/// The query's pieces: runs of letters between spaces, a quoted run (`"deep house"`) one piece.
fn pieces(query: &str) -> Vec<String> {
    let mut pieces = Vec::new();
    let mut piece = String::new();
    let mut quoted = false;
    for c in query.chars() {
        match c {
            '"' => quoted = !quoted,
            c if c.is_whitespace() && !quoted => {
                if !piece.is_empty() {
                    pieces.push(std::mem::take(&mut piece));
                }
            }
            c => piece.push(c),
        }
    }
    if !piece.is_empty() {
        pieces.push(piece);
    }
    pieces
}

fn number(text: &str) -> Option<f64> {
    text.trim()
        .replace(',', ".")
        .parse::<f64>()
        .ok()
        .filter(|value| value.is_finite() && *value >= 0.0)
}

/// `128`, `120-128`, `140-`, `-90`.
fn bpm_range(text: &str) -> Option<Filter> {
    match text.split_once('-') {
        Some((from, to)) => {
            let from = if from.trim().is_empty() {
                Some(0.0)
            } else {
                number(from)
            }?;
            let to = if to.trim().is_empty() {
                Some(f64::INFINITY)
            } else {
                number(to)
            }?;
            (from <= to).then_some(Filter::Bpm(from, to))
        }
        None => number(text).map(|bpm| Filter::Bpm(bpm - 0.5, bpm + 0.5)),
    }
}

/// A key as its place on the Camelot wheel: `8A`, `12b`, or a name (`Am`, `F#`, `Bb minor`, `C
/// major`); none for anything else.
pub fn camelot_of(text: &str) -> Option<String> {
    let text = text.trim();
    let digits: String = text.chars().take_while(char::is_ascii_digit).collect();
    if !digits.is_empty() {
        let number: u32 = digits.parse().ok()?;
        let letter = text[digits.len()..].trim().to_ascii_uppercase();
        return ((1..=12).contains(&number) && (letter == "A" || letter == "B")).then(|| format!("{number}{letter}"));
    }
    let mut chars = text.chars();
    let note = chars.next()?.to_ascii_uppercase();
    let mut semitone: i32 = match note {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    };
    let mut rest: String = chars.collect();
    if let Some(after) = rest.strip_prefix(['#', '♯']) {
        semitone += 1;
        rest = after.into();
    } else if let Some(after) = rest.strip_prefix(['b', '♭']) {
        semitone -= 1;
        rest = after.into();
    }
    let minor = match rest.trim().to_lowercase().as_str() {
        "" | "maj" | "major" => false,
        "m" | "min" | "minor" => true,
        _ => return None,
    };
    // A minor key is on its relative major's number (A minor, C major: 8).
    let major = (semitone + if minor { 3 } else { 0 }).rem_euclid(12);
    let fifths = (major * 7).rem_euclid(12);
    let number = (7 + fifths) % 12 + 1;
    Some(format!("{number}{}", if minor { "A" } else { "B" }))
}

/// A query's filters and words.
pub fn parse_query(query: &str) -> Query {
    let mut parsed = Query::default();
    let mut words: Vec<String> = Vec::new();
    for piece in pieces(query) {
        // A filter's name alone (`key:`): being written, neither a filter nor a word.
        if piece.strip_suffix(':').is_some_and(|name| {
            matches!(
                name.to_lowercase().as_str(),
                "bpm" | "tempo" | "key" | "genre" | "style" | "energy" | "year" | "decade"
            )
        }) {
            continue;
        }
        let filter = piece.split_once(':').and_then(|(name, value)| {
            let value = value.trim();
            if value.is_empty() {
                return None;
            }
            match name.to_lowercase().as_str() {
                "bpm" | "tempo" => bpm_range(value),
                "key" => camelot_of(value).map(Filter::Key),
                "genre" => Some(fold_text(value))
                    .filter(|text| !text.is_empty())
                    .map(Filter::Genre),
                "style" => Some(fold_text(value))
                    .filter(|text| !text.is_empty())
                    .map(Filter::Style),
                "energy" => energy_level(value).map(Filter::Energy),
                "year" => year_range(value),
                "decade" => decade(value),
                _ => None,
            }
        });
        match filter {
            Some(filter) => parsed.filters.push(filter),
            None => words.push(piece),
        }
    }
    parsed.words = words.join(" ");
    parsed
}

/// `high`, `mid`, `low` (and in Spanish): 2, 1, 0.
fn energy_level(text: &str) -> Option<u8> {
    match fold_text(text).as_str() {
        "low" | "baja" | "bajo" => Some(0),
        "mid" | "medium" | "middle" | "media" | "medio" => Some(1),
        "high" | "alta" | "alto" => Some(2),
        _ => None,
    }
}

fn whole_year(text: &str) -> Option<i32> {
    let text = text.trim();
    (text.len() == 4 && text.chars().all(|c| c.is_ascii_digit()))
        .then(|| text.parse().ok())
        .flatten()
}

/// `1995`, `1990-1999`, `2000-`, `-1979`.
fn year_range(text: &str) -> Option<Filter> {
    match text.split_once('-') {
        Some((from, to)) => {
            let from = if from.trim().is_empty() {
                Some(i32::MIN)
            } else {
                whole_year(from)
            }?;
            let to = if to.trim().is_empty() {
                Some(i32::MAX)
            } else {
                whole_year(to)
            }?;
            (from <= to).then_some(Filter::Year(from, to))
        }
        None => whole_year(text).map(|year| Filter::Year(year, year)),
    }
}

/// `90s`, `1990s`, `1990`, `00s` (the 2000s; a two digits' decade from 30 is the 1900s').
fn decade(text: &str) -> Option<Filter> {
    let digits = text.trim().trim_end_matches(['s', 'S']).trim_end_matches('\'');
    if !digits.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let start: i32 = match digits.len() {
        2 => {
            let tens: i32 = digits.parse().ok()?;
            if tens >= 30 { 1900 + tens } else { 2000 + tens }
        }
        4 => digits.parse().ok()?,
        _ => return None,
    };
    (start % 10 == 0).then_some(Filter::Year(start, start + 9))
}

/// The filters with each `energy:` third made a range of the root's energies (`tracks`): its
/// songs with an energy, by rank, in thirds; none known, a range nothing is in.
pub fn rank_energy(filters: Vec<Filter>, tracks: &[Track]) -> Vec<Filter> {
    if !filters.iter().any(|filter| matches!(filter, Filter::Energy(_))) {
        return filters;
    }
    let mut energies: Vec<f64> = tracks.iter().filter_map(energy_of).collect();
    energies.sort_by(f64::total_cmp);
    let cut = |at: usize| energies.get(at * energies.len() / 3).copied();
    filters
        .into_iter()
        .map(|filter| match filter {
            Filter::Energy(_) if energies.is_empty() => Filter::EnergyRange(0.0, 0.0),
            Filter::Energy(third) => {
                let from = if third == 0 {
                    f64::NEG_INFINITY
                } else {
                    cut(usize::from(third)).unwrap_or(f64::INFINITY)
                };
                let to = if third == 2 {
                    f64::INFINITY
                } else {
                    cut(usize::from(third) + 1).unwrap_or(f64::INFINITY)
                };
                Filter::EnergyRange(from, to)
            }
            other => other,
        })
        .collect()
}

fn energy_of(track: &Track) -> Option<f64> {
    track
        .classification
        .as_ref()
        .and_then(|found| found.energy)
        .filter(|energy| energy.is_finite())
}

/// A song's tempo: its classification's, else its tag's.
pub fn bpm_of(track: &Track) -> Option<f64> {
    track
        .classification
        .as_ref()
        .and_then(|found| found.bpm)
        .or_else(|| number(&track.metadata.bpm))
        .filter(|bpm| *bpm > 0.0)
}

/// A song's key on the Camelot wheel, when known.
pub fn camelot_of_track(track: &Track) -> Option<String> {
    let found = track.classification.as_ref()?;
    found
        .camelot
        .as_deref()
        .and_then(camelot_of)
        .or_else(|| found.key.as_deref().and_then(camelot_of))
}

/// Whether one of the names in `list` (`A; B`) has `words` (folded).
fn listed_has(list: &str, words: &str) -> bool {
    list.split(';').any(|name| {
        let name = fold_text(name);
        !name.is_empty() && format!(" {name} ").contains(&format!(" {words} "))
    })
}

/// Whether a song is all the filters say.
pub fn passes(track: &Track, filters: &[Filter]) -> bool {
    filters.iter().all(|filter| match filter {
        Filter::Bpm(from, to) => bpm_of(track).is_some_and(|bpm| bpm >= *from && bpm <= *to),
        Filter::Key(camelot) => camelot_of_track(track).as_ref() == Some(camelot),
        Filter::Genre(words) => super::alike::genres_of(&track.metadata.genre)
            .iter()
            .any(|name| format!(" {name} ").contains(&format!(" {words} "))),
        Filter::Style(words) => track
            .classification
            .as_ref()
            .and_then(|found| found.style.as_deref())
            .is_some_and(|style| listed_has(style, words)),
        // Not ranked against a root: nothing is in it.
        Filter::Energy(_) => false,
        Filter::EnergyRange(from, to) => {
            energy_of(track).is_some_and(|energy| energy >= *from && (energy < *to || to.is_infinite()))
        }
        Filter::Year(from, to) => {
            jackbird_alike::year_of(&track.metadata.year).is_some_and(|year| year >= *from && year <= *to)
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::types::{Classification, TrackMetadata};

    #[test]
    fn keys_named_or_numbered_are_one_place_on_the_wheel() {
        for (name, place) in [
            ("8A", "8A"),
            ("12b", "12B"),
            ("Am", "8A"),
            ("a minor", "8A"),
            ("C", "8B"),
            ("C major", "8B"),
            ("G", "9B"),
            ("F", "7B"),
            ("F#m", "11A"),
            ("Gbm", "11A"),
            ("Bb", "6B"),
            ("a#m", "3A"),
            ("bbm", "3A"),
            ("Ebm", "2A"),
            ("C#m", "12A"),
            ("Db", "3B"),
        ] {
            assert_eq!(camelot_of(name).as_deref(), Some(place), "{name}");
        }
        for not in ["13A", "0B", "8C", "H", "Am7", ""] {
            assert_eq!(camelot_of(not), None, "{not}");
        }
    }

    #[test]
    fn a_query_parts_into_filters_and_words() {
        let query = parse_query("daft bpm:120-128 key:Am style:\"Deep House\" GENRE:house punk bpm:fast");
        assert_eq!(
            query.filters,
            vec![
                Filter::Bpm(120.0, 128.0),
                Filter::Key("8A".into()),
                Filter::Style("deep house".into()),
                Filter::Genre("house".into()),
            ]
        );
        assert_eq!(query.words, "daft punk bpm:fast");
        assert_eq!(parse_query("bpm:128").filters, vec![Filter::Bpm(127.5, 128.5)]);
        assert_eq!(parse_query("bpm:140-").filters, vec![Filter::Bpm(140.0, f64::INFINITY)]);
        assert_eq!(parse_query("bpm:-90").filters, vec![Filter::Bpm(0.0, 90.0)]);
        assert_eq!(parse_query("bpm:130-120").words, "bpm:130-120");
        assert_eq!(parse_query("key: x:y").words, "x:y");
    }

    #[test]
    fn a_song_passes_by_its_tempo_key_genres_and_styles() {
        let track = Track {
            metadata: TrackMetadata {
                genre: "Electronic; House".into(),
                bpm: "100".into(),
                ..TrackMetadata::default()
            },
            classification: Some(Classification {
                bpm: Some(123.96),
                key: Some("Am".into()),
                style: Some("Deep House; Garage House".into()),
                ..Classification::default()
            }),
            ..Track::default()
        };
        let passes = |query: &str| passes_of(&track, query);
        assert!(passes("bpm:124"));
        assert!(passes("bpm:120-128 key:8A"));
        assert!(!passes("bpm:100"), "the classification's tempo first");
        assert!(passes("genre:house"));
        assert!(!passes("genre:hou"), "whole words");
        assert!(passes("style:\"deep house\""));
        assert!(passes("style:garage"));
        assert!(!passes("style:techno"));
        assert!(!passes("key:9A"));
        // Not classified: its tag's tempo, no key, no style.
        let tagged = Track {
            classification: None,
            ..track.clone()
        };
        assert!(passes_of(&tagged, "bpm:100"));
        assert!(!passes_of(&tagged, "key:8A"));
        assert!(!passes_of(&tagged, "style:house"));
        // ID3v1's numbered genres, by their names.
        let numbered = Track {
            metadata: TrackMetadata {
                genre: "(9); (20)Alternative".into(),
                ..TrackMetadata::default()
            },
            ..Track::default()
        };
        assert!(passes_of(&numbered, "genre:metal"));
        assert!(passes_of(&numbered, "genre:alternative"));
        assert!(!passes_of(&numbered, "genre:9"));
    }

    fn passes_of(track: &Track, query: &str) -> bool {
        passes(track, &parse_query(query).filters)
    }

    #[test]
    fn years_and_decades_are_read_and_passed() {
        assert_eq!(parse_query("year:1995").filters, vec![Filter::Year(1995, 1995)]);
        assert_eq!(parse_query("year:1990-1999").filters, vec![Filter::Year(1990, 1999)]);
        assert_eq!(parse_query("year:2000-").filters, vec![Filter::Year(2000, i32::MAX)]);
        assert_eq!(parse_query("year:-1979").filters, vec![Filter::Year(i32::MIN, 1979)]);
        for (text, from) in [
            ("90s", 1990),
            ("1990s", 1990),
            ("1990", 1990),
            ("00s", 2000),
            ("80's", 1980),
        ] {
            assert_eq!(
                parse_query(&format!("decade:{text}")).filters,
                vec![Filter::Year(from, from + 9)],
                "{text}"
            );
        }
        for not in ["year:95", "year:1999-1990", "decade:1995", "decade:x"] {
            assert!(parse_query(not).filters.is_empty(), "{not}");
        }
        let track = Track {
            metadata: TrackMetadata {
                year: "1997-05-01".into(),
                ..TrackMetadata::default()
            },
            ..Track::default()
        };
        assert!(passes_of(&track, "year:1997"));
        assert!(passes_of(&track, "decade:90s year:1990-"));
        assert!(!passes_of(&track, "decade:80s"));
        assert!(!passes_of(&Track::default(), "year:1990-"), "no year, no pass");
    }

    #[test]
    fn energy_is_ranked_in_thirds_of_the_root() {
        let with = |energy: Option<f64>| Track {
            classification: energy.map(|energy| Classification {
                energy: Some(energy),
                ..Classification::default()
            }),
            ..Track::default()
        };
        // Quiet songs all: the loudest third is still "high".
        let tracks: Vec<Track> = [0.01, 0.02, 0.03, 0.04, 0.05, 0.06]
            .into_iter()
            .map(|energy| with(Some(energy)))
            .chain([with(None)])
            .collect();
        let third = |query: &str| -> Vec<usize> {
            let filters = rank_energy(parse_query(query).filters, &tracks);
            (0..tracks.len()).filter(|at| passes(&tracks[*at], &filters)).collect()
        };
        assert_eq!(third("energy:low"), [0, 1]);
        assert_eq!(third("energy:mid"), [2, 3]);
        assert_eq!(third("energy:high"), [4, 5]);
        assert_eq!(third("energy:alta"), [4, 5]);
        assert!(parse_query("energy:loud").filters.is_empty());
        // Not ranked: nothing; none known: nothing.
        assert!(!passes(&tracks[5], &parse_query("energy:high").filters));
        assert!(third_of(&[with(None)], "energy:low").is_empty());
    }

    fn third_of(tracks: &[Track], query: &str) -> Vec<usize> {
        let filters = rank_energy(parse_query(query).filters, tracks);
        (0..tracks.len()).filter(|at| passes(&tracks[*at], &filters)).collect()
    }
}
