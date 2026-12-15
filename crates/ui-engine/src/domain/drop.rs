//! Songs dropped on the library: where each lands, by a pattern of `%field%`s and `/`s (the rename
//! tab's syntax and fields), the tags it needs that it lacks, and its tags tidied before it lands.
//! From `src/helpers/drop.ts`.

use super::metadata::is_compilation;
use super::rename::{ReadTags, fill_pattern, read_tags, safe_name};
use super::types::{TextField, Track, TrackMetadata};
use std::collections::HashSet;

/// The pattern a dropped song's path is made by, unless the person chose another: by album artist
/// (the artist where there is none), so an album's songs by others land with it.
pub const DEFAULT_DROP_PATTERN: &str = "%album_artist%/%year% - %album%/%track% %title%";
/// The default before 2026-12-15, by each song's artist: kept as it was, it is taken for the new one.
const OLD_DROP_PATTERN: &str = "%artist%/%year% - %album%/%track% %title%";
/// The pattern a dropped compilation's path is made by, unless the person chose another.
pub const DEFAULT_COMPILATION_PATTERN: &str = "_compilations/%album%/%track% %title%";
/// The pattern names are read from, for a song missing tags, unless the person chose another.
pub const DEFAULT_READ_PATTERN: &str = "%artist% - %album%/%track% %title%";

/// The pattern kept, or the default where the one kept is the old default (never chosen, only kept).
pub fn current_drop_pattern(pattern: String) -> String {
    if pattern == OLD_DROP_PATTERN {
        DEFAULT_DROP_PATTERN.into()
    } else {
        pattern
    }
}

/// The pattern a song goes by: a compilation's (its tags say so), or everyone's.
pub fn pattern_for<'a>(metadata: &TrackMetadata, pattern: &'a str, compilation_pattern: &'a str) -> &'a str {
    if !compilation_pattern.trim().is_empty() && is_compilation(metadata) {
        compilation_pattern
    } else {
        pattern
    }
}

fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// Each `%word%` of `pattern` (JavaScript's `/%(\w+)%/g`), in order.
fn fields(pattern: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = pattern;
    while let Some(at) = rest.find('%') {
        let after = &rest[at + 1..];
        let length = after.find(|c: char| !is_word(c)).unwrap_or(after.len());
        if length > 0 && after[length..].starts_with('%') {
            out.push(&after[..length]);
            rest = &after[length + 1..];
        } else {
            rest = after;
        }
    }
    out
}

/// The tag a pattern's field is: `%album_artist%` is the artist's, the tag a song without either
/// is asked for (the path takes the artist where there is no album artist).
fn tag_of(field: &str) -> Option<TextField> {
    Some(match field.to_lowercase().as_str() {
        "title" => TextField::Title,
        "artist" | "album_artist" => TextField::Artist,
        "album" => TextField::Album,
        "year" => TextField::Year,
        "genre" => TextField::Genre,
        "track" => TextField::TrackNumber,
        "disc" => TextField::DiscNumber,
        "composer" => TextField::Composer,
        "comment" => TextField::Comment,
        _ => return None,
    })
}

/// The tags a pattern uses, in its order, once each (`%filename%` and unknown words are none).
pub fn pattern_tags(pattern: &str) -> Vec<TextField> {
    let mut tags = Vec::new();
    for tag in fields(pattern).into_iter().filter_map(tag_of) {
        if !tags.contains(&tag) {
            tags.push(tag);
        }
    }
    tags
}

/// The tags `pattern` uses that a song lacks: the artist, for `%album_artist%` alone, only with no
/// album artist either.
pub fn missing_tags(pattern: &str, metadata: &TrackMetadata) -> Vec<TextField> {
    let names_artist = fields(pattern).iter().any(|field| field.eq_ignore_ascii_case("artist"));
    pattern_tags(pattern)
        .into_iter()
        .filter(|&tag| {
            metadata.get(tag).trim().is_empty()
                && (tag != TextField::Artist || names_artist || metadata.album_artist.trim().is_empty())
        })
        .collect()
}

/// The text fields a drop tidies.
const TEXT: [TextField; 10] = [
    TextField::Title,
    TextField::Artist,
    TextField::Album,
    TextField::Year,
    TextField::Genre,
    TextField::TrackNumber,
    TextField::DiscNumber,
    TextField::AlbumArtist,
    TextField::Composer,
    TextField::Comment,
];

/// Runs of white space made one space, and none at the ends.
fn squeezed(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The first four digits standing as a word (`/\b(\d{4})\b/`).
fn four_digits(text: &str) -> Option<&str> {
    let bytes = text.as_bytes();
    let word = |at: usize| bytes.get(at).is_some_and(|&b| b.is_ascii_alphanumeric() || b == b'_');
    (0..bytes.len().saturating_sub(3)).find_map(|at| {
        let digits = bytes[at..at + 4].iter().all(u8::is_ascii_digit);
        let bounded = (at == 0 || !word(at - 1)) && !word(at + 4);
        (digits && bounded).then(|| &text[at..at + 4])
    })
}

/// A song's tags tidied: spaces trimmed and runs of them made one; the year cut to its four digits
/// (`2010-05-03` → `2010`).
pub fn tidy_tags(metadata: &TrackMetadata) -> TrackMetadata {
    let mut tidy = metadata.clone();
    for key in TEXT {
        let squeezed = squeezed(tidy.get(key));
        *tidy.get_mut(key) = squeezed;
    }
    if let Some(year) = four_digits(&tidy.year) {
        tidy.year = year.into();
    }
    tidy
}

/// Whether two songs' tags differ in a field the drop or a copy writes: the text ones, and the
/// compilation mark, lyrics and BPM.
pub fn tags_changed(before: &TrackMetadata, after: &TrackMetadata) -> bool {
    TEXT.iter()
        .chain(&[TextField::Compilation, TextField::Lyrics, TextField::Bpm])
        .any(|&key| before.get(key) != after.get(key))
}

/// What a song's dropped path says of the tags it lacks, by `pattern` (only those it lacks).
pub fn recover_tags(pattern: &str, relative_path: &str, metadata: &TrackMetadata) -> ReadTags {
    let track = Track {
        relative_path: relative_path.into(),
        metadata: metadata.clone(),
        ..Track::default()
    };
    read_tags(pattern, &track)
        .unwrap_or_default()
        .into_iter()
        .filter(|(tag, value)| !value.is_empty() && metadata.get(*tag).trim().is_empty())
        .collect()
}

fn is_dash(c: char) -> bool {
    matches!(c, '-' | '–' | '—')
}

/// Dashes left doubled by empty fields made one: `\s*[-–—]\s*(?:[-–—]\s*)+` → " - ".
fn one_dash(part: &str) -> String {
    let chars: Vec<char> = part.chars().collect();
    let skip_space = |mut at: usize| {
        while at < chars.len() && chars[at].is_whitespace() {
            at += 1;
        }
        at
    };
    let mut out = String::new();
    let mut at = 0;
    while at < chars.len() {
        let dash = skip_space(at);
        if dash < chars.len() && is_dash(chars[dash]) {
            let mut end = skip_space(dash + 1);
            let mut more = 0;
            while end < chars.len() && is_dash(chars[end]) {
                end = skip_space(end + 1);
                more += 1;
            }
            if more > 0 {
                out.push_str(" - ");
                at = end;
                continue;
            }
        }
        out.push(chars[at]);
        at += 1;
    }
    out
}

/// Empty brackets left by empty fields gone: `\(\s*\)|\[\s*\]`.
fn no_empty_brackets(part: &str) -> String {
    let chars: Vec<char> = part.chars().collect();
    let mut out = String::new();
    let mut at = 0;
    while at < chars.len() {
        let close = match chars[at] {
            '(' => Some(')'),
            '[' => Some(']'),
            _ => None,
        };
        if let Some(close) = close {
            let mut end = at + 1;
            while end < chars.len() && chars[end].is_whitespace() {
                end += 1;
            }
            if chars.get(end) == Some(&close) {
                at = end + 1;
                continue;
            }
        }
        out.push(chars[at]);
        at += 1;
    }
    out
}

/// A part of a path whose fields were empty, tidied: the separators left at its ends, or doubled, go.
fn tidy_part(part: &str) -> String {
    let dashed = one_dash(part);
    let trimmed = dashed
        .trim_start_matches(|c: char| c.is_whitespace() || is_dash(c) || matches!(c, '_' | '.' | ','))
        .trim_end_matches(|c: char| c.is_whitespace() || is_dash(c) || matches!(c, '_' | ','));
    squeezed(&no_empty_brackets(trimmed))
}

/// Where a dropped song lands, by `pattern`: each part filled from its tags, tidied (a part with
/// fields: what an empty one leaves; a part of plain text, `_compilations`, stays as written) and
/// made safe for any file system, empty ones left out; its extension kept. With no name left, its own.
/// `%album_artist%` is the artist where the song has no album artist.
pub fn drop_path(pattern: &str, name: &str, metadata: &TrackMetadata) -> String {
    let extension = match name.rfind('.') {
        Some(dot) if dot > 0 => &name[dot..],
        _ => "",
    };
    let mut metadata = metadata.clone();
    if metadata.album_artist.trim().is_empty() {
        metadata.album_artist = metadata.artist.clone();
    }
    let track = Track {
        name: name.into(),
        relative_path: name.into(),
        metadata,
        ..Track::default()
    };
    let mut parts: Vec<String> = pattern
        .split('/')
        .map(|part| {
            safe_name(&if fields(part).is_empty() {
                part.trim().to_string()
            } else {
                tidy_part(&fill_pattern(part, &track, 2))
            })
        })
        .filter(|part| !part.is_empty())
        .collect();
    let Some(file) = parts.pop() else {
        return name.into();
    };
    parts.push(format!("{file}{extension}"));
    parts.join("/")
}

/// A path not among `taken` (lower-cased): itself, or with ` (2)`, ` (3)`… before its extension.
pub fn free_path(path: &str, taken: &HashSet<String>) -> String {
    if !taken.contains(&path.to_lowercase()) {
        return path.into();
    }
    let name_start = path.rfind('/').map_or(0, |slash| slash + 1);
    let (stem, extension) = match path.rfind('.') {
        Some(dot) if dot > name_start => path.split_at(dot),
        _ => (path, ""),
    };
    (2..)
        .map(|n| format!("{stem} ({n}){extension}"))
        .find(|candidate| !taken.contains(&candidate.to_lowercase()))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frees_a_taken_path_without_case() {
        let taken: HashSet<String> = ["a/song.mp3", "a/song (2).mp3", "a.b/readme"].map(String::from).into();
        assert_eq!(free_path("a/Other.mp3", &taken), "a/Other.mp3");
        assert_eq!(free_path("a/Song.mp3", &taken), "a/Song (3).mp3");
        assert_eq!(free_path("a.b/README", &taken), "a.b/README (2)");
    }

    #[test]
    fn tidies_what_empty_fields_leave() {
        assert_eq!(tidy_part(" - Album - - [ ] ( ) x —"), "Album - x");
        assert_eq!(one_dash("a -- b"), "a - b");
        assert_eq!(one_dash("a - b"), "a - b");
    }
}
