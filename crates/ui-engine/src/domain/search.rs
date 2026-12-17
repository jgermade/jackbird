//! Searching the songs of the open tab: each word typed is looked for in a song's title, artist,
//! album (and album artist) and file name, without telling capitals, accents, other marks or
//! punctuation apart. From `src/helpers/search.ts`.

use icu_normalizer::DecomposingNormalizerBorrowed;
use icu_properties::CodePointMapData;
use icu_properties::props::{GeneralCategory, GeneralCategoryGroup};
use serde::{Deserialize, Serialize};

/// What a song is searched by.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Searchable {
    /// Its title.
    pub title: String,
    /// Its artist.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artist: Option<String>,
    /// Its album.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub album: Option<String>,
    /// Its album's artist.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub album_artist: Option<String>,
    /// Its file's name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

/// A song that can be searched: what it is searched by.
pub trait Song {
    /// Its title, artist, album, album artist and file name.
    fn searched(&self) -> [&str; 5];
}

impl Song for Searchable {
    fn searched(&self) -> [&str; 5] {
        fn or(part: &Option<String>) -> &str {
            part.as_deref().unwrap_or_default()
        }
        [
            &self.title,
            or(&self.artist),
            or(&self.album),
            or(&self.album_artist),
            or(&self.name),
        ]
    }
}

impl Song for super::types::Track {
    fn searched(&self) -> [&str; 5] {
        let tags = &self.metadata;
        [&tags.title, &tags.artist, &tags.album, &tags.album_artist, &self.name]
    }
}

pub(crate) fn category(c: char) -> GeneralCategory {
    CodePointMapData::<GeneralCategory>::new().get(c)
}

pub(crate) fn is_mark(c: char) -> bool {
    GeneralCategoryGroup::Mark.contains(category(c))
}

pub(crate) fn is_letter_or_number(c: char) -> bool {
    let general = category(c);
    GeneralCategoryGroup::Letter.contains(general) || GeneralCategoryGroup::Number.contains(general)
}

/// `text` folded for comparing: small letters, no accents or marks, words of letters and digits
/// split by one space.
pub fn fold_text(text: &str) -> String {
    let decomposed = DecomposingNormalizerBorrowed::new_nfkd().normalize(text);
    let lower = decomposed
        .chars()
        .filter(|c| !is_mark(*c))
        .collect::<String>()
        .to_lowercase();
    let mut out = String::with_capacity(lower.len());
    let mut gap = false;
    for c in lower.chars() {
        let replaced = match c {
            'ß' => "ss",
            'æ' => "ae",
            'œ' => "oe",
            'ø' => "o",
            'ł' => "l",
            'đ' => "d",
            '\'' | '’' | '`' | '´' => "",
            _ => {
                if is_letter_or_number(c) {
                    if gap && !out.is_empty() {
                        out.push(' ');
                    }
                    gap = false;
                    out.push(c);
                } else {
                    gap = true;
                }
                continue;
            }
        };
        if !replaced.is_empty() {
            if gap && !out.is_empty() {
                out.push(' ');
            }
            gap = false;
            out.push_str(replaced);
        }
    }
    out
}

/// The words of a query, folded; none for an empty one.
pub fn query_words(query: &str) -> Vec<String> {
    let folded = fold_text(query);
    if folded.is_empty() {
        Vec::new()
    } else {
        folded.split(' ').map(String::from).collect()
    }
}

/// A song made ready to search: its title and all it is searched by, folded once.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Indexed<'a, T> {
    /// The song.
    pub song: &'a T,
    /// Its title, folded.
    pub title: String,
    /// All it is searched by, folded.
    pub all: String,
    /// The same with no spaces, so "acdc" finds "AC/DC".
    pub glued: String,
}

/// The songs made ready to search, folded once.
pub fn search_index<T: Song>(songs: &[T]) -> Vec<Indexed<'_, T>> {
    songs
        .iter()
        .map(|song| {
            let [title, rest @ ..] = song.searched();
            let title = fold_text(title);
            let all = std::iter::once(title.clone())
                .chain(rest.iter().map(|part| fold_text(part)))
                .collect::<Vec<_>>()
                .join(" ");
            let glued = all.replace(' ', "");
            Indexed {
                song,
                title,
                all,
                glued,
            }
        })
        .collect()
}

/// How well an indexed song answers: 0, not at all; 3, its title begins with it; 2, its title has
/// it; 1, it has every word.
pub fn rank_indexed<T>(item: &Indexed<'_, T>, words: &[String]) -> u8 {
    if words.is_empty()
        || !words
            .iter()
            .all(|word| item.all.contains(word.as_str()) || item.glued.contains(word.as_str()))
    {
        return 0;
    }
    let phrase = words.join(" ");
    if item.title.starts_with(&phrase) {
        3
    } else if item.title.contains(&phrase) {
        2
    } else {
        1
    }
}

/// How well a song answers (see `rank_indexed`).
pub fn search_rank<T: Song>(song: &T, words: &[String]) -> u8 {
    rank_indexed(&search_index(std::slice::from_ref(song))[0], words)
}

/// The songs found, best first, and how many answer.
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
pub struct Found<T> {
    /// At most the limit.
    pub found: Vec<T>,
    /// All that answer.
    pub total: usize,
}

/// The indexed songs that answer `query`, best first, at most `limit`; with the count of all.
pub fn search_indexed<T: Clone>(index: &[Indexed<'_, T>], query: &str, limit: usize) -> Found<T> {
    let words = query_words(query);
    if words.is_empty() {
        return Found {
            found: Vec::new(),
            total: 0,
        };
    }
    let mut ranked: Vec<(&T, u8, usize)> = index
        .iter()
        .enumerate()
        .map(|(at, item)| (item.song, rank_indexed(item, &words), at))
        .filter(|(_, rank, _)| *rank > 0)
        .collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then(a.2.cmp(&b.2)));
    Found {
        total: ranked.len(),
        found: ranked.into_iter().take(limit).map(|(song, ..)| song.clone()).collect(),
    }
}

/// The songs that answer `query` (see `search_indexed`).
pub fn search_songs<T: Song + Clone>(songs: &[T], query: &str, limit: usize) -> Found<T> {
    search_indexed(&search_index(songs), query, limit)
}

/// A piece of a text, and whether it is where a word of the query is found.
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
pub struct Part {
    /// Its text.
    pub text: String,
    /// Lit.
    pub hit: bool,
}

/// One character folded as `fold_text` folds it (a mark gone, a sign a space).
fn fold_char(c: char) -> String {
    let folded = fold_text(c.encode_utf8(&mut [0; 4]));
    if !folded.is_empty() {
        return folded;
    }
    if matches!(c, '\'' | '’' | '`' | '´') || is_mark(c) {
        String::new()
    } else {
        " ".into()
    }
}

/// `text` in pieces, those where a word of `query` is found marked, to light them.
pub fn highlight_parts(text: &str, query: &str) -> Vec<Part> {
    // Its filters (`bpm:120-128`, `key:8A`: domain/filters.rs) light nothing.
    let words = query_words(&super::filters::parse_query(query).words);
    if text.is_empty() {
        return Vec::new();
    }
    if words.is_empty() {
        return vec![Part {
            text: text.into(),
            hit: false,
        }];
    }
    let chars: Vec<char> = text.chars().collect();
    let mut folded: Vec<char> = Vec::new();
    let mut from: Vec<usize> = Vec::new();
    let foldings: Vec<String> = chars.iter().map(|c| fold_char(*c)).collect();
    for (at, letters) in foldings.iter().enumerate() {
        for letter in letters.chars() {
            folded.push(letter);
            from.push(at);
        }
    }
    let mut lit = vec![false; chars.len()];
    for word in &words {
        let word: Vec<char> = word.chars().collect();
        if word.len() > folded.len() {
            continue;
        }
        for at in 0..=folded.len() - word.len() {
            if folded[at..at + word.len()] == word[..] {
                for i in at..at + word.len() {
                    lit[from[i]] = true;
                }
            }
        }
    }
    for at in 1..chars.len() {
        if !foldings[at].is_empty() {
            continue;
        }
        lit[at] = if is_mark(chars[at]) {
            lit[at - 1]
        } else {
            lit[at - 1] && lit.get(at + 1).copied().unwrap_or(false)
        };
    }
    let mut parts: Vec<Part> = Vec::new();
    for (c, hit) in chars.iter().zip(lit) {
        match parts.last_mut() {
            Some(last) if last.hit == hit => last.text.push(*c),
            _ => parts.push(Part {
                text: c.to_string(),
                hit,
            }),
        }
    }
    parts
}
