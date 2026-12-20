//! How alike two songs are: a weighted distance, from 0 (the same) to 1, over what is known of
//! each: genres and styles (how many they share), tempo (half and double counted near), key (steps
//! on the Camelot wheel), energy and brightness (by their rank in the library, which mastering
//! moves less than their raw values), year and artist. Pure, with no I/O and no dependency: the
//! UI engine and the service use it alike (RECORD/2026-12-15.song-classification.WIP.md, phase 2,
//! 2a).
//!
//! A part missing on either side is counted halfway (0.5) at half its weight, so that a song known
//! by little is not near everything; styles and the artist, often missing, are left out instead.

use std::collections::BTreeSet;

/// A key's place on the Camelot wheel: its number (1 to 12) and whether it is minor (`A`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Key {
    /// 1 to 12.
    pub number: u8,
    /// `A`: minor; `B`: major.
    pub minor: bool,
}

impl Key {
    /// `8A`, `12b`; none for anything else.
    pub fn parse(text: &str) -> Option<Key> {
        let text = text.trim();
        let split = text.find(|c: char| !c.is_ascii_digit())?;
        let number: u8 = text[..split].parse().ok()?;
        let minor = match text[split..].trim() {
            "A" | "a" => true,
            "B" | "b" => false,
            _ => return None,
        };
        (1..=12).contains(&number).then_some(Key { number, minor })
    }

    /// Steps between two keys: around the wheel, and one more from minor to major.
    pub fn steps(self, other: Key) -> u8 {
        let apart = self.number.abs_diff(other.number) % 12;
        apart.min(12 - apart) + u8::from(self.minor != other.minor)
    }
}

/// What is known of a song.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Song {
    /// Its genres, as written ("Hip-Hop", "hip hop" are one: see [`name_key`]).
    pub genres: Vec<String>,
    /// Its styles (Discogs'), as written.
    pub styles: Vec<String>,
    /// Its tempo, in beats a minute.
    pub bpm: Option<f64>,
    /// Its key.
    pub key: Option<Key>,
    /// Its RMS level, in dBFS (or any measure where louder is higher).
    pub energy: Option<f64>,
    /// Its spectral centroid, in Hz (or any measure where brighter is higher).
    pub brightness: Option<f64>,
    /// Its year.
    pub year: Option<i32>,
    /// Its artist.
    pub artist: Option<String>,
}

/// How much each part weighs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Weights {
    /// Genres shared.
    pub genres: f64,
    /// Styles shared.
    pub styles: f64,
    /// Tempo.
    pub tempo: f64,
    /// Key.
    pub key: f64,
    /// Energy, by rank.
    pub energy: f64,
    /// Brightness, by rank.
    pub brightness: f64,
    /// Year.
    pub year: f64,
    /// The same artist or not.
    pub artist: f64,
}

impl Default for Weights {
    /// The plan's (2a): genres and styles first, tempo next, year and artist least.
    fn default() -> Self {
        Weights {
            genres: 3.0,
            styles: 3.0,
            tempo: 2.0,
            key: 1.0,
            energy: 1.5,
            brightness: 1.0,
            year: 1.0,
            artist: 0.5,
        }
    }
}

/// A name as compared: small letters and digits alone ("Hip-Hop", "Hip Hop", "hiphop": `hiphop`).
pub fn name_key(name: &str) -> String {
    name.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// A year in a text: its first four digits in a row (`1997`, `1997-05-01`, `c. 1997`).
pub fn year_of(text: &str) -> Option<i32> {
    let bytes = text.as_bytes();
    (0..bytes.len().saturating_sub(3))
        .find(|&at| {
            bytes[at..at + 4].iter().all(u8::is_ascii_digit)
                && (at == 0 || !bytes[at - 1].is_ascii_digit())
                && bytes.get(at + 4).is_none_or(|next| !next.is_ascii_digit())
        })
        .and_then(|at| text[at..at + 4].parse().ok())
}

/// A tempo's distance: 0 the same, 1 at 25 % apart or more; half or double a little further than
/// the same (a quarter), as tempo is so often read.
pub fn tempo_distance(a: f64, b: f64) -> f64 {
    let scale = 1.25_f64.ln();
    let apart = (a / b).ln().abs();
    let direct = apart / scale;
    let folded = (apart - 2.0_f64.ln()).abs() / scale + 0.25;
    direct.min(folded).min(1.0)
}

/// A song made ready to compare: its names keyed and sorted, its energy and brightness ranked.
#[derive(Clone, Debug, Default)]
struct Ready {
    genres: Vec<String>,
    styles: Vec<String>,
    bpm: Option<f64>,
    key: Option<Key>,
    energy: Option<f64>,
    brightness: Option<f64>,
    year: Option<i32>,
    artist: Option<String>,
}

fn keyed(names: &[String]) -> Vec<String> {
    names
        .iter()
        .map(|name| name_key(name))
        .filter(|name| !name.is_empty())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

/// Each value's rank among those given, from 0 (the least) to 1 (the most); equal values share
/// their middle rank, and one value alone is 0.5.
fn ranks(values: &[Option<f64>]) -> Vec<Option<f64>> {
    let mut known: Vec<f64> = values.iter().flatten().copied().filter(|v| v.is_finite()).collect();
    known.sort_by(f64::total_cmp);
    let count = known.len();
    values
        .iter()
        .map(|value| {
            let value = (*value).filter(|v| v.is_finite())?;
            if count < 2 {
                return Some(0.5);
            }
            let less = known.partition_point(|known| *known < value);
            let equal = known.partition_point(|known| *known <= value) - less;
            Some((less as f64 + (equal as f64 - 1.0) / 2.0) / (count as f64 - 1.0))
        })
        .collect()
}

/// 1 − the share of names in common; none when either has none.
fn names_distance(a: &[String], b: &[String]) -> Option<f64> {
    if a.is_empty() || b.is_empty() {
        return None;
    }
    let shared = a.iter().filter(|name| b.binary_search(name).is_ok()).count();
    let all = a.len() + b.len() - shared;
    Some(1.0 - shared as f64 / all as f64)
}

fn both<T: Copy>(a: Option<T>, b: Option<T>) -> Option<(T, T)> {
    a.zip(b)
}

/// Songs to compare, each by its index in the list given.
#[derive(Clone, Debug)]
pub struct Library {
    songs: Vec<Ready>,
    weights: Weights,
}

impl Library {
    /// The songs, with the default weights.
    pub fn new(songs: &[Song]) -> Self {
        Self::with_weights(songs, Weights::default())
    }

    /// The songs, weighed as given.
    pub fn with_weights(songs: &[Song], weights: Weights) -> Self {
        let energy = ranks(&songs.iter().map(|song| song.energy).collect::<Vec<_>>());
        let brightness = ranks(&songs.iter().map(|song| song.brightness).collect::<Vec<_>>());
        let songs = songs
            .iter()
            .zip(energy.into_iter().zip(brightness))
            .map(|(song, (energy, brightness))| Ready {
                genres: keyed(&song.genres),
                styles: keyed(&song.styles),
                bpm: song.bpm.filter(|bpm| bpm.is_finite() && *bpm > 0.0),
                key: song.key,
                energy,
                brightness,
                year: song.year,
                artist: song.artist.as_deref().map(name_key).filter(|artist| !artist.is_empty()),
            })
            .collect();
        Library { songs, weights }
    }

    /// How many songs.
    pub fn len(&self) -> usize {
        self.songs.len()
    }

    /// Whether there are none.
    pub fn is_empty(&self) -> bool {
        self.songs.is_empty()
    }

    /// How far apart two songs are, from 0 to 1.
    pub fn distance(&self, a: usize, b: usize) -> f64 {
        let (a, b) = (&self.songs[a], &self.songs[b]);
        let w = &self.weights;
        // Parts counted halfway when missing.
        let halfway = [
            (w.genres, names_distance(&a.genres, &b.genres)),
            (w.tempo, both(a.bpm, b.bpm).map(|(a, b)| tempo_distance(a, b))),
            (
                w.key,
                both(a.key, b.key).map(|(a, b)| (f64::from(a.steps(b)) / 6.0).min(1.0)),
            ),
            (w.energy, both(a.energy, b.energy).map(|(a, b)| (a - b).abs())),
            (
                w.brightness,
                both(a.brightness, b.brightness).map(|(a, b)| (a - b).abs()),
            ),
            (
                w.year,
                both(a.year, b.year).map(|(a, b)| (f64::from(a.abs_diff(b)) / 20.0).min(1.0)),
            ),
        ];
        // Parts left out when missing.
        let artist = a
            .artist
            .as_ref()
            .zip(b.artist.as_ref())
            .map(|(a, b)| if a == b { 0.0 } else { 0.5 });
        let optional = [(w.styles, names_distance(&a.styles, &b.styles)), (w.artist, artist)];
        let (mut sum, mut total) = (0.0, 0.0);
        for (weight, part) in halfway {
            let (weight, part) = match part {
                Some(part) => (weight, part),
                None => (weight / 2.0, 0.5),
            };
            sum += weight * part;
            total += weight;
        }
        for (weight, part) in optional {
            if let Some(part) = part {
                sum += weight * part;
                total += weight;
            }
        }
        if total > 0.0 { sum / total } else { 1.0 }
    }

    /// The `count` songs nearest `seed`, nearest first (by index when as near), the seed left out.
    pub fn nearest(&self, seed: usize, count: usize) -> Vec<(usize, f64)> {
        let mut found: Vec<(usize, f64)> = (0..self.songs.len())
            .filter(|&other| other != seed)
            .map(|other| (other, self.distance(seed, other)))
            .collect();
        found.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
        found.truncate(count);
        found
    }
}

#[cfg(test)]
mod tests;
