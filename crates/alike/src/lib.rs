//! How alike two songs are: a weighted distance, from 0 (the same) to 1, over what is known of
//! each: genres and styles (how many they share), tempo (half and double counted near), key (steps
//! on the Camelot wheel), energy and brightness (by their rank in the library, which mastering
//! moves less than their raw values), year and artist. Pure, with no I/O and no dependency: the
//! UI engine and the service use it alike (RECORD/2026-12-15.song-classification.WIP.md, phase 2,
//! 2a).
//!
//! A part missing on either side counts as it typically is between two songs of the library (its
//! mean over pairs that have it, 0.5 when none has), so that a song known by little is not near
//! everything (counted halfway at half its weight, in 2a, a song with no genre came before one of
//! the seed's family); styles and the artist, often missing, are left out instead.
//!
//! Genres and styles are compared a third by their whole names, a third by their words and a third
//! by their broad families, as libraries name them every way ("Rock / Pop", "Alt. Rock", "Metal
//! alternativo", "Dance" beside "Electronic"); names that say nothing ("Unknown genre", "Otros") are
//! left out (tuned on the owner's library, 2026-12-20).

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
    genres: Names,
    styles: Names,
    bpm: Option<f64>,
    key: Option<Key>,
    energy: Option<f64>,
    brightness: Option<f64>,
    year: Option<i32>,
    artist: Option<String>,
}

/// Names that say nothing of how a song sounds, as keyed: left out ("Unknown genre", "Otros").
const SAYS_NOTHING: [&str; 13] = [
    "unknown",
    "unknowngenre",
    "genre",
    "other",
    "others",
    "otro",
    "otros",
    "misc",
    "miscellaneous",
    "none",
    "various",
    "varios",
    "na",
];

/// Words that join or label genres' names ("Rap y Hip-Hop", "French Music"): not compared.
const NOT_WORDS: [&str; 8] = ["y", "e", "and", "the", "de", "music", "musica", "n"];

/// The same word in other spellings and languages, as compared: `alt`, `alternativo`: `alternative`.
const SAME_WORD: [(&str, &str); 8] = [
    ("alt", "alternative"),
    ("alternativo", "alternative"),
    ("alternativa", "alternative"),
    ("electro", "electronic"),
    ("electronica", "electronic"),
    ("gotico", "gothic"),
    ("gotica", "gothic"),
    ("espanol", "spanish"),
];

/// Broad families of genres, by the words in their names: two genres of one family share it
/// ("Dance" and "Electronic", "Rap" and "Hip-Hop", "Grunge" and "Alternative Rock"). A word may be
/// in two ("britpop": rock and pop).
const FAMILIES: [(&str, &[&str]); 50] = [
    ("electronic", &["electronic"]),
    ("dance", &["electronic"]),
    ("techno", &["electronic"]),
    ("house", &["electronic"]),
    ("trance", &["electronic"]),
    ("edm", &["electronic"]),
    ("dubstep", &["electronic"]),
    ("breakbeat", &["electronic"]),
    ("ambient", &["electronic"]),
    ("downtempo", &["electronic"]),
    ("triphop", &["electronic"]),
    ("trip", &["electronic"]),
    ("synthpop", &["electronic", "pop"]),
    ("rock", &["rock"]),
    ("grunge", &["rock"]),
    ("postgrunge", &["rock"]),
    ("alternative", &["rock"]),
    ("indie", &["rock"]),
    ("punk", &["rock"]),
    ("hardcore", &["rock"]),
    ("posthardcore", &["rock"]),
    ("emo", &["rock"]),
    ("aor", &["rock"]),
    ("gothic", &["rock"]),
    ("britpop", &["rock", "pop"]),
    ("metal", &["metal"]),
    ("nu", &["metal"]),
    ("thrash", &["metal"]),
    ("metalcore", &["metal"]),
    ("industrial", &["metal", "electronic"]),
    ("pop", &["pop"]),
    ("hiphop", &["hiphop"]),
    ("rap", &["hiphop"]),
    ("trap", &["hiphop"]),
    ("rb", &["soul"]),
    ("r", &["soul"]),
    ("soul", &["soul"]),
    ("funk", &["soul"]),
    ("disco", &["soul", "electronic"]),
    ("jazz", &["jazz"]),
    ("blues", &["jazz"]),
    ("swing", &["jazz"]),
    ("folk", &["folk"]),
    ("world", &["folk"]),
    ("chanson", &["folk"]),
    ("latin", &["folk"]),
    ("flamenco", &["folk"]),
    ("classical", &["classical"]),
    ("soundtrack", &["classical"]),
    ("sonora", &["classical"]),
];

/// The families of a list of words ([`FAMILIES`]), sorted, each once.
fn families(words: &[String]) -> Vec<String> {
    let mut found = BTreeSet::new();
    for word in words {
        if let Some((_, families)) = FAMILIES.iter().find(|(known, _)| known == word) {
            found.extend(families.iter().map(|family| (*family).to_owned()));
        }
    }
    found.into_iter().collect()
}

fn keyed(names: &[String]) -> Vec<String> {
    names
        .iter()
        .map(|name| name_key(name))
        .filter(|name| !name.is_empty() && !SAYS_NOTHING.contains(&name.as_str()))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

/// The words of names that say something ("Alternative Metal / Hard Rock": `alternative`, `hard`,
/// `metal`, `rock`; "Hip-Hop": `hiphop`), small letters, the same word one way, sorted, each once.
fn words(names: &[String]) -> Vec<String> {
    let mut found = BTreeSet::new();
    for name in names {
        if SAYS_NOTHING.contains(&name_key(name).as_str()) {
            continue;
        }
        let folded: String = name
            .chars()
            .flat_map(char::to_lowercase)
            .map(|c| match c {
                'á' | 'à' | 'â' | 'ä' => 'a',
                'é' | 'è' | 'ê' | 'ë' => 'e',
                'í' | 'ì' | 'î' | 'ï' => 'i',
                'ó' | 'ò' | 'ô' | 'ö' => 'o',
                'ú' | 'ù' | 'û' | 'ü' => 'u',
                c => c,
            })
            .collect();
        // "Hip-Hop", "hip hop": one word.
        let folded = folded.replace("hip-hop", "hiphop").replace("hip hop", "hiphop");
        for word in folded
            .split(|c: char| !c.is_alphanumeric())
            .filter(|word| !word.is_empty())
        {
            if NOT_WORDS.contains(&word) {
                continue;
            }
            let word = SAME_WORD
                .iter()
                .find(|(other, _)| *other == word)
                .map_or(word, |(_, same)| same);
            found.insert(word.to_owned());
        }
    }
    found.into_iter().collect()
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

/// The share of sorted values in common (Jaccard's index), 0 when either has none.
fn shared(a: &[String], b: &[String]) -> f64 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let shared = a.iter().filter(|name| b.binary_search(name).is_ok()).count();
    shared as f64 / (a.len() + b.len() - shared) as f64
}

/// How far apart two lists of names are: a third each by whole names, by their words and by their
/// families, so that "Rock" and "Rock / Pop", "Alternative Metal" and "Metal alternativo", or
/// "Dance" and "Electronic" are nearer than "Rock" and "Dance"; none when either has none.
fn names_distance(a: &Names, b: &Names) -> Option<f64> {
    if a.names.is_empty() || b.names.is_empty() {
        return None;
    }
    let alike = shared(&a.names, &b.names) + shared(&a.words, &b.words) + shared(&a.families, &b.families);
    Some(1.0 - alike / 3.0)
}

/// Names made ready to compare: whole (keyed), by their words and by their families.
#[derive(Clone, Debug, Default)]
struct Names {
    names: Vec<String>,
    words: Vec<String>,
    families: Vec<String>,
}

impl Names {
    fn of(names: &[String]) -> Names {
        let keyed = keyed(names);
        let words = if keyed.is_empty() { Vec::new() } else { words(names) };
        Names {
            families: families(&words),
            words,
            names: keyed,
        }
    }
}

fn both<T: Copy>(a: Option<T>, b: Option<T>) -> Option<(T, T)> {
    a.zip(b)
}

/// How many seeds [`Library::nearest_any`] compares (an artist's whole work is a seed).
pub const SEEDS_COMPARED: usize = 20;

/// Songs to compare, each by its index in the list given.
#[derive(Clone, Debug)]
pub struct Library {
    songs: Vec<Ready>,
    weights: Weights,
    /// Each part's mean between two songs (`Library::typical_parts`): what a missing one counts.
    typical: [f64; PARTS],
}

/// The parts counted when missing (`Library::parts`).
const PARTS: usize = 6;

/// The most pairs [`Library::typical_parts`] measures.
const SAMPLED: usize = 4000;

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
                genres: Names::of(&song.genres),
                styles: Names::of(&song.styles),
                bpm: song.bpm.filter(|bpm| bpm.is_finite() && *bpm > 0.0),
                key: song.key,
                energy,
                brightness,
                year: song.year,
                artist: song.artist.as_deref().map(name_key).filter(|artist| !artist.is_empty()),
            })
            .collect();
        let mut library = Library {
            songs,
            weights,
            typical: [0.5; PARTS],
        };
        library.typical = library.typical_parts();
        library
    }

    /// Each part's mean between two songs that both have it, over up to [`SAMPLED`] pairs spread
    /// over the library (the same pairs every time); 0.5 for a part no pair has.
    fn typical_parts(&self) -> [f64; PARTS] {
        let count = self.songs.len();
        let mut sums = [(0.0, 0usize); PARTS];
        if count >= 2 {
            let pairs = (count * (count - 1) / 2).min(SAMPLED);
            for k in 0..pairs {
                let a = (k * 7919) % count;
                let b = (a + 1 + (k * 104_729) % (count - 1)) % count;
                for (sum, part) in sums.iter_mut().zip(self.parts(a, b)) {
                    if let Some(part) = part {
                        sum.0 += part;
                        sum.1 += 1;
                    }
                }
            }
        }
        sums.map(|(sum, known)| if known > 0 { sum / known as f64 } else { 0.5 })
    }

    /// The parts a missing one counts as typical for: genres, tempo, key, energy, brightness, year.
    fn parts(&self, a: usize, b: usize) -> [Option<f64>; PARTS] {
        let (a, b) = (&self.songs[a], &self.songs[b]);
        [
            names_distance(&a.genres, &b.genres),
            both(a.bpm, b.bpm).map(|(a, b)| tempo_distance(a, b)),
            both(a.key, b.key).map(|(a, b)| (f64::from(a.steps(b)) / 6.0).min(1.0)),
            both(a.energy, b.energy).map(|(a, b)| (a - b).abs()),
            both(a.brightness, b.brightness).map(|(a, b)| (a - b).abs()),
            both(a.year, b.year).map(|(a, b)| (f64::from(a.abs_diff(b)) / 20.0).min(1.0)),
        ]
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
        let w = &self.weights;
        let weights = [w.genres, w.tempo, w.key, w.energy, w.brightness, w.year];
        let parts = self.parts(a, b);
        let (a, b) = (&self.songs[a], &self.songs[b]);
        // Parts left out when missing.
        let artist = a
            .artist
            .as_ref()
            .zip(b.artist.as_ref())
            .map(|(a, b)| if a == b { 0.0 } else { 0.5 });
        let optional = [(w.styles, names_distance(&a.styles, &b.styles)), (w.artist, artist)];
        let (mut sum, mut total) = (0.0, 0.0);
        for ((weight, part), typical) in weights.into_iter().zip(parts).zip(self.typical) {
            let (weight, part) = match part {
                Some(part) => (weight, part),
                None => (weight, typical),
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
        let mut found = self.by_distance(seed);
        found.truncate(count);
        found
    }

    /// As [`Library::nearest`], with at most `per_artist` songs of one artist (the seed's
    /// counted from 0 too); songs with no artist are not held back. A song's own artist is near
    /// everything of its, so without it a list of what is alike is mostly that artist's.
    pub fn nearest_varied(&self, seed: usize, count: usize, per_artist: usize) -> Vec<(usize, f64)> {
        let mut taken: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
        self.by_distance(seed)
            .into_iter()
            .filter(|(other, _)| match self.songs[*other].artist.as_deref() {
                Some(artist) => {
                    let count = taken.entry(artist).or_default();
                    *count += 1;
                    *count <= per_artist
                }
                None => true,
            })
            .take(count)
            .collect()
    }

    /// The `count` songs nearest any of `seeds` (an album's, an artist's), nearest first, at most
    /// `per_artist` of one artist; the seeds are among them, at distance 0 (held back by their
    /// artist as any song). The first [`SEEDS_COMPARED`] seeds are compared.
    pub fn nearest_any(&self, seeds: &[usize], count: usize, per_artist: usize) -> Vec<(usize, f64)> {
        let seeds: Vec<usize> = seeds
            .iter()
            .copied()
            .filter(|seed| *seed < self.songs.len())
            .take(SEEDS_COMPARED)
            .collect();
        if seeds.is_empty() {
            return Vec::new();
        }
        let mut found: Vec<(usize, f64)> = (0..self.songs.len())
            .map(|other| {
                let near = seeds
                    .iter()
                    .map(|seed| {
                        if *seed == other {
                            0.0
                        } else {
                            self.distance(*seed, other)
                        }
                    })
                    .fold(f64::INFINITY, f64::min);
                (other, near)
            })
            .collect();
        found.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
        let mut taken: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
        found
            .into_iter()
            .filter(|(other, _)| match self.songs[*other].artist.as_deref() {
                Some(artist) => {
                    let count = taken.entry(artist).or_default();
                    *count += 1;
                    *count <= per_artist
                }
                None => true,
            })
            .take(count)
            .collect()
    }

    /// Every other song and its distance from `seed`, nearest first (by index when as near).
    fn by_distance(&self, seed: usize) -> Vec<(usize, f64)> {
        let mut found: Vec<(usize, f64)> = (0..self.songs.len())
            .filter(|&other| other != seed)
            .map(|other| (other, self.distance(seed, other)))
            .collect();
        found.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
        found
    }
}

#[cfg(test)]
mod tests;
