//! What the search suggests as a filter is written (RECORD/2026-12-15.song-classification.WIP.md,
//! 1e): from the query's last piece, the filters a word begins (`ke` → `key:`), and the values a
//! filter can take in this library, each with how many songs it has (`key:` → `8A · Am (34)`).
//!
//! The counts are of the songs that pass the filters written before. A suggestion taken is the
//! whole query with that piece replaced (`query`), so an app only sets it.

use super::filters::{Filter, bpm_of, camelot_of, camelot_of_track, parse_query, passes, rank_energy};
use super::search::fold_text;
use super::types::Track;
use jackbird_alike::year_of;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// As many genres or styles as are suggested.
const NAMES_LIMIT: usize = 8;

/// The filters, as written.
const FILTERS: [&str; 7] = ["bpm", "key", "genre", "style", "energy", "year", "decade"];

/// The energy's thirds as written, highest first.
const ENERGIES: [&str; 3] = ["high", "mid", "low"];

/// What a suggestion is: a filter's name, or one of its values.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum SuggestionKind {
    /// A tempo, or `bpm:` itself.
    Bpm,
    /// A key, or `key:`.
    Key,
    /// A genre, or `genre:`.
    Genre,
    /// A style, or `style:`.
    Style,
    /// An energy's third, or `energy:` (2d).
    Energy,
    /// A year, or `year:`.
    Year,
    /// A decade, or `decade:`.
    Decade,
}

/// One suggestion.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SearchSuggestion {
    /// The query once taken.
    pub query: String,
    /// What it writes (`key:8A`, `key:`).
    pub text: String,
    /// What it shows (`8A · Am`, `Deep House`, `125–140`); empty for a filter's name.
    pub label: String,
    /// Which filter.
    pub kind: SuggestionKind,
    /// A filter's name, not a value.
    pub name: bool,
    /// How many songs it finds (a value's).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub count: Option<u32>,
}

/// The five tempo bands: what is written, what is shown, from and to.
pub(crate) const BANDS: [(&str, &str, f64, f64); 5] = [
    ("-90", "< 90", 0.0, 90.0),
    ("90-110", "90–110", 90.0, 110.0),
    ("110-125", "110–125", 110.0, 125.0),
    ("125-140", "125–140", 125.0, 140.0),
    ("140-", "> 140", 140.0, f64::INFINITY),
];

/// The keys' names by their place on the wheel: 1 to 12, minor (A) then major (B).
const MINORS: [&str; 12] = [
    "G#m", "D#m", "Bbm", "Fm", "Cm", "Gm", "Dm", "Am", "Em", "Bm", "F#m", "C#m",
];
const MAJORS: [&str; 12] = ["B", "F#", "Db", "Ab", "Eb", "Bb", "F", "C", "G", "D", "A", "E"];

/// A place on the wheel's key, as tags write it (`8A` → `Am`).
pub fn key_name(camelot: &str) -> Option<&'static str> {
    let (number, letter) = camelot.split_at(camelot.len().checked_sub(1)?);
    let at = number.parse::<usize>().ok()?.checked_sub(1).filter(|at| *at < 12)?;
    match letter {
        "A" => Some(MINORS[at]),
        "B" => Some(MAJORS[at]),
        _ => None,
    }
}

/// Where the query's last piece starts, if it is being written (no space after it); a quote
/// opened keeps the piece going.
fn last_piece(query: &str) -> Option<usize> {
    let mut start = None;
    let mut quoted = false;
    for (at, c) in query.char_indices() {
        match c {
            '"' => {
                quoted = !quoted;
                start.get_or_insert(at);
            }
            c if c.is_whitespace() && !quoted => start = None,
            _ => {
                start.get_or_insert(at);
            }
        }
    }
    start
}

/// A piece's filter name and value, if it names one (`key:8`, `Style:"deep`).
fn named(piece: &str) -> Option<(&'static str, String)> {
    let (name, value) = piece.split_once(':')?;
    let name = match name.to_lowercase().as_str() {
        "bpm" | "tempo" => "bpm",
        "key" => "key",
        "genre" => "genre",
        "style" => "style",
        "energy" => "energy",
        "year" => "year",
        "decade" => "decade",
        _ => return None,
    };
    Some((name, value.replace('"', "")))
}

/// The query without a filter still being written at its end (`key:`, `key:8`): what is searched
/// meanwhile.
pub fn searched_part(query: &str) -> &str {
    let Some(start) = last_piece(query) else { return query };
    let piece = &query[start..];
    let unfinished = named(piece).is_some_and(|_| parse_query(piece).filters.is_empty());
    if unfinished { &query[..start] } else { query }
}

/// `text` as a value is written: quoted when it has a space.
fn written(name: &str, value: &str) -> String {
    if value.contains(char::is_whitespace) {
        format!("{name}:\"{value}\"")
    } else {
        format!("{name}:{value}")
    }
}

fn kind_of(name: &str) -> SuggestionKind {
    match name {
        "bpm" => SuggestionKind::Bpm,
        "key" => SuggestionKind::Key,
        "genre" => SuggestionKind::Genre,
        "energy" => SuggestionKind::Energy,
        "year" => SuggestionKind::Year,
        "decade" => SuggestionKind::Decade,
        _ => SuggestionKind::Style,
    }
}

/// The names in a list (`A; B`), trimmed.
fn names(list: &str) -> impl Iterator<Item = &str> {
    list.split(';').map(str::trim).filter(|name| !name.is_empty())
}

/// What the search suggests for `query` over `tracks`.
pub fn suggestions(query: &str, tracks: &[Track]) -> Vec<SearchSuggestion> {
    let Some(start) = last_piece(query) else {
        return Vec::new();
    };
    let (before, piece) = query.split_at(start);
    let with = |text: &str, name: bool| format!("{before}{text}{}", if name { "" } else { " " });
    let Some((name, value)) = named(piece) else {
        // A word a filter's name begins with.
        let word = piece.to_lowercase();
        if word.chars().count() < 2 || word.contains(':') {
            return Vec::new();
        }
        return FILTERS
            .into_iter()
            .chain(["tempo"])
            .filter(|filter| filter.starts_with(&word) && *filter != word)
            .map(|filter| if filter == "tempo" { "bpm" } else { filter })
            .fold(Vec::new(), |mut found: Vec<SearchSuggestion>, filter| {
                let text = format!("{filter}:");
                if !found.iter().any(|one| one.text == text) {
                    found.push(SearchSuggestion {
                        query: with(&text, true),
                        text,
                        label: String::new(),
                        kind: kind_of(filter),
                        name: true,
                        count: None,
                    });
                }
                found
            });
    };
    // The songs the filters before let through.
    let filters: Vec<Filter> = rank_energy(parse_query(before).filters, tracks);
    let songs: Vec<&Track> = tracks.iter().filter(|track| passes(track, &filters)).collect();
    let value = value.trim();
    let suggestion = |text: String, label: String, count: usize| SearchSuggestion {
        query: with(&text, false),
        text,
        label,
        kind: kind_of(name),
        name: false,
        count: Some(count as u32),
    };
    match name {
        "bpm" => BANDS
            .iter()
            .filter(|(text, ..)| text.starts_with(value))
            .map(|(text, label, from, to)| {
                let count = songs
                    .iter()
                    .filter(|track| bpm_of(track).is_some_and(|bpm| bpm >= *from && bpm <= *to))
                    .count();
                (format!("bpm:{text}"), label.to_string(), count)
            })
            .filter(|(.., count)| *count > 0)
            .map(|(text, label, count)| suggestion(text, label, count))
            .collect(),
        "key" => {
            let mut counts: HashMap<String, usize> = HashMap::new();
            for camelot in songs.iter().filter_map(|track| camelot_of_track(track)) {
                *counts.entry(camelot).or_default() += 1;
            }
            let typed = value.to_uppercase();
            let named = camelot_of(value);
            let mut keys: Vec<(String, usize)> = counts
                .into_iter()
                .filter(|(camelot, _)| {
                    value.is_empty()
                        || camelot.starts_with(&typed)
                        || named.as_ref() == Some(camelot)
                        || key_name(camelot).is_some_and(|name| name.to_uppercase().starts_with(&typed))
                })
                .collect();
            keys.sort_by_key(|(camelot, _)| {
                let (number, letter) = camelot.split_at(camelot.len() - 1);
                (number.parse::<u32>().unwrap_or(0), letter.to_string())
            });
            keys.into_iter()
                .map(|(camelot, count)| {
                    let label = format!("{camelot} · {}", key_name(&camelot).unwrap_or_default());
                    suggestion(format!("key:{camelot}"), label, count)
                })
                .collect()
        }
        "energy" => ENERGIES
            .iter()
            .filter(|third| third.starts_with(&value.to_lowercase()))
            .map(|third| {
                let filters = rank_energy(parse_query(&format!("energy:{third}")).filters, tracks);
                let count = songs.iter().filter(|track| passes(track, &filters)).count();
                (format!("energy:{third}"), third.to_string(), count)
            })
            .filter(|(.., count)| *count > 0)
            .map(|(text, label, count)| suggestion(text, label, count))
            .collect(),
        "year" | "decade" => {
            // The years (or decades) the songs have, the newest first, as typed so far.
            let mut counts: HashMap<i32, usize> = HashMap::new();
            for year in songs.iter().filter_map(|track| year_of(&track.metadata.year)) {
                let at = if name == "decade" {
                    year - year.rem_euclid(10)
                } else {
                    year
                };
                *counts.entry(at).or_default() += 1;
            }
            let mut found: Vec<(i32, usize)> = counts
                .into_iter()
                .filter(|(at, _)| at.to_string().starts_with(value))
                .collect();
            found.sort_by_key(|(at, _)| std::cmp::Reverse(*at));
            found
                .into_iter()
                .take(if name == "decade" { usize::MAX } else { NAMES_LIMIT })
                .map(|(at, count)| {
                    let label = if name == "decade" {
                        format!("{at}s")
                    } else {
                        at.to_string()
                    };
                    suggestion(format!("{name}:{label}"), label, count)
                })
                .collect()
        }
        _ => {
            // Genres or styles: each name once (its first spelling), most songs first.
            let typed = fold_text(value);
            let mut counts: HashMap<String, (String, usize)> = HashMap::new();
            for track in &songs {
                let list = if name == "genre" {
                    Some(track.metadata.genre.as_str())
                } else {
                    track.classification.as_ref().and_then(|found| found.style.as_deref())
                };
                for one in list.into_iter().flat_map(names) {
                    let folded = fold_text(one);
                    if folded.is_empty() || !folded.contains(&typed) {
                        continue;
                    }
                    counts.entry(folded).or_insert_with(|| (one.to_string(), 0)).1 += 1;
                }
            }
            let mut found: Vec<(String, usize)> = counts.into_values().collect();
            found.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.to_lowercase().cmp(&b.0.to_lowercase())));
            found
                .into_iter()
                .take(NAMES_LIMIT)
                .map(|(one, count)| suggestion(written(name, &one), one, count))
                .collect()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::types::{Classification, TrackMetadata};

    fn song(genre: &str, bpm: f64, key: &str, style: &str) -> Track {
        Track {
            metadata: TrackMetadata {
                genre: genre.into(),
                ..TrackMetadata::default()
            },
            classification: Some(Classification {
                bpm: Some(bpm),
                camelot: Some(key.into()),
                style: Some(style.into()).filter(|style: &String| !style.is_empty()),
                ..Classification::default()
            }),
            ..Track::default()
        }
    }

    fn library() -> Vec<Track> {
        vec![
            song("Electronic; House", 124.0, "8A", "Deep House"),
            song("Electronic", 126.0, "8A", "Deep House; Tech House"),
            song("Rock", 92.0, "8B", ""),
            song("Rock", 150.0, "11A", ""),
            Track::default(),
        ]
    }

    fn shown(found: &[SearchSuggestion]) -> Vec<(String, Option<u32>)> {
        found.iter().map(|one| (one.text.clone(), one.count)).collect()
    }

    #[test]
    fn the_wheels_keys_have_their_names() {
        assert_eq!(key_name("8A"), Some("Am"));
        assert_eq!(key_name("8B"), Some("C"));
        assert_eq!(key_name("11A"), Some("F#m"));
        assert_eq!(key_name("3A"), Some("Bbm"));
        assert_eq!(key_name("13A"), None);
        // Every name back to its place.
        for number in 1..=12 {
            for letter in ["A", "B"] {
                let camelot = format!("{number}{letter}");
                assert_eq!(camelot_of(key_name(&camelot).unwrap()), Some(camelot));
            }
        }
    }

    #[test]
    fn a_word_suggests_the_filters_it_begins() {
        let found = suggestions("daft ke", &library());
        assert_eq!(shown(&found), vec![("key:".to_string(), None)]);
        assert_eq!(found[0].query, "daft key:");
        assert!(found[0].name);
        assert_eq!(shown(&suggestions("te", &library())), vec![("bpm:".to_string(), None)]);
        assert!(suggestions("k", &library()).is_empty(), "two letters at least");
        assert!(suggestions("key ", &library()).is_empty(), "a word written");
    }

    #[test]
    fn a_filter_suggests_the_librarys_values_with_their_counts() {
        let tracks = library();
        let keys = suggestions("key:", &tracks);
        assert_eq!(
            shown(&keys),
            vec![
                ("key:8A".to_string(), Some(2)),
                ("key:8B".into(), Some(1)),
                ("key:11A".into(), Some(1))
            ]
        );
        assert_eq!(keys[0].label, "8A · Am");
        assert_eq!(keys[0].query, "key:8A ");
        assert_eq!(shown(&suggestions("key:8", &tracks)).len(), 2);
        assert_eq!(
            shown(&suggestions("key:am", &tracks)),
            vec![("key:8A".to_string(), Some(2))]
        );
        assert_eq!(
            shown(&suggestions("bpm:", &tracks)),
            vec![
                ("bpm:90-110".to_string(), Some(1)),
                ("bpm:110-125".into(), Some(1)),
                ("bpm:125-140".into(), Some(1)),
                ("bpm:140-".into(), Some(1))
            ]
        );
        assert_eq!(
            shown(&suggestions("style:", &tracks)),
            vec![
                ("style:\"Deep House\"".to_string(), Some(2)),
                ("style:\"Tech House\"".into(), Some(1))
            ]
        );
        assert_eq!(
            shown(&suggestions("genre:roc", &tracks)),
            vec![("genre:Rock".to_string(), Some(2))]
        );
        assert_eq!(shown(&suggestions("style:\"tech", &tracks)).len(), 1, "a quote opened");
        // The filters before count: the keys of the songs from 120 to 130 BPM.
        assert_eq!(
            shown(&suggestions("bpm:120-130 key:", &tracks)),
            vec![("key:8A".to_string(), Some(2))]
        );
        assert_eq!(
            suggestions("bpm:120-130 key:8", &tracks)[0].query,
            "bpm:120-130 key:8A "
        );
    }

    #[test]
    fn a_filter_being_written_is_not_searched() {
        assert_eq!(searched_part("daft key:"), "daft ");
        assert_eq!(searched_part("daft key:8"), "daft ");
        assert_eq!(searched_part("daft key:8A"), "daft key:8A");
        assert_eq!(searched_part("daft key:8 "), "daft key:8 ");
        assert_eq!(searched_part("daft punk"), "daft punk");
    }

    #[test]
    fn energy_years_and_decades_are_suggested_with_their_counts() {
        let dated = |year: &str, energy: f64| Track {
            metadata: TrackMetadata {
                year: year.into(),
                ..TrackMetadata::default()
            },
            classification: Some(Classification {
                energy: Some(energy),
                ..Classification::default()
            }),
            ..Track::default()
        };
        let tracks = vec![
            dated("1994", 0.1),
            dated("1997-01-01", 0.2),
            dated("2003", 0.3),
            Track::default(),
        ];
        assert_eq!(shown(&suggestions("dec", &tracks)), [("decade:".to_string(), None)]);
        assert_eq!(
            shown(&suggestions("decade:", &tracks)),
            [("decade:2000s".to_string(), Some(1)), ("decade:1990s".into(), Some(2))]
        );
        assert_eq!(
            shown(&suggestions("year:19", &tracks)),
            [("year:1997".to_string(), Some(1)), ("year:1994".into(), Some(1))]
        );
        assert_eq!(
            shown(&suggestions("energy:", &tracks)),
            [
                ("energy:high".to_string(), Some(1)),
                ("energy:mid".into(), Some(1)),
                ("energy:low".into(), Some(1))
            ]
        );
        assert_eq!(suggestions("energy:", &tracks)[0].kind, SuggestionKind::Energy);
    }
}
