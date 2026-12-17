//! Renaming tracks from their tags by a pattern of `%field%`s, and the other way: tags read from
//! a file's name. Only the file's name changes; it stays in its folder and keeps its extension.
//! From `src/helpers/rename.ts`.

use super::metadata::empty_metadata;
use super::tracks::{first_number, infer_disc_number};
use super::types::{TextField, Track, TrackMetadata};
use serde::{Deserialize, Serialize};
use std::borrow::Borrow;
use std::collections::{BTreeMap, HashMap};

/// The fields a pattern can use.
pub const RENAME_FIELDS: [&str; 11] = [
    "title",
    "artist",
    "album",
    "album_artist",
    "year",
    "genre",
    "track",
    "disc",
    "composer",
    "comment",
    "filename",
];

/// Ready-made patterns; the first is the default.
pub const RENAME_PRESETS: [&str; 4] = [
    "%track% - %title%",
    "%artist% - %title%",
    "%track%. %artist% - %title%",
    "%disc%-%track% %title%",
];

/// What a track's rename would do.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum RenameStatus {
    /// A new name.
    Ok,
    /// Nothing.
    Same,
    /// No name left.
    Empty,
    /// A name taken.
    Clash,
}

/// What renaming one track would do.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RenamePlan {
    /// The track.
    pub track_id: String,
    /// Its path.
    pub from: String,
    /// Its new path.
    pub to: String,
    /// The new file name, extension included.
    pub name: String,
    /// The part of the path the pattern names, before.
    pub shown_from: String,
    /// And after.
    pub shown: String,
    /// What it would do.
    pub status: RenameStatus,
}

fn folder_of(path: &str) -> &str {
    path.rfind('/').map_or("", |at| &path[..=at])
}

/// A name's extension, with its dot (".mp3"); "" without one.
fn extension_of(name: &str) -> &str {
    match name.rfind('.') {
        Some(dot) if dot > 0 => &name[dot..],
        _ => "",
    }
}

fn track_number(value: &str) -> Option<f64> {
    first_number(value)
}

/// The total in a track field ("3/12" gives 12).
fn track_total(value: &str) -> Option<f64> {
    let after = &value[value.find('/')? + 1..];
    let after = after.trim_start_matches(is_space);
    let digits: String = after.chars().take_while(char::is_ascii_digit).collect();
    if digits.is_empty() {
        // `/\/\s*(\d+)/` looks on, past this slash.
        return track_total(after);
    }
    digits.parse().ok()
}

/// JavaScript's `\s`.
fn is_space(c: char) -> bool {
    c.is_whitespace() || c == '\u{FEFF}'
}

/// A number as `String(n)` writes it, for the whole numbers a tag holds.
fn whole(number: f64) -> String {
    format!("{number}")
}

/// How many digits `%track%` takes in each folder: its tracks' largest total or number, at least two.
pub fn track_widths<T: Borrow<Track>>(tracks: &[T]) -> HashMap<String, usize> {
    let mut widths: HashMap<String, usize> = HashMap::new();
    for track in tracks {
        let track = track.borrow();
        let tag = &track.metadata.track_number;
        let largest = track_total(tag).unwrap_or(0.0).max(track_number(tag).unwrap_or(0.0));
        let width = widths.entry(folder_of(&track.relative_path).into()).or_insert(2);
        *width = (*width).max(whole(largest).len());
    }
    widths
}

fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// The first of a genre text's genres, several joined by `;`; the text as it is when it has one.
fn first_genre(genre: &str) -> &str {
    if genre.contains(';') {
        genre
            .split(';')
            .map(str::trim)
            .find(|value| !value.is_empty())
            .unwrap_or_default()
    } else {
        genre
    }
}

/// A track's name by `pattern`, before it is made safe; an unknown `%word%` stays as typed.
pub fn fill_pattern(pattern: &str, track: &Track, width: usize) -> String {
    use jackbird_pattern::Value::{Known, Presumed};
    let tags = &track.metadata;
    // `%a | b%` and `( )` groups (jackbird_pattern, the owner's convention, 2026-12-17).
    jackbird_pattern::fill_values(pattern, |field| {
        Some(match field.to_lowercase().as_str() {
            "title" => Known(tags.title.clone()),
            "artist" => Known(tags.artist.clone()),
            "album" => Known(tags.album.clone()),
            "album_artist" => Known(tags.album_artist.clone()),
            "year" => Known(tags.year.clone()),
            // The first of several genres ("Trip Hop; Downtempo"): one name for a folder.
            "genre" => Known(first_genre(&tags.genre).into()),
            "track" => Known(
                track_number(&tags.track_number).map_or(String::new(), |number| format!("{:0>width$}", whole(number))),
            ),
            // Presumed 1 when nothing tells it (no tag, no "CD 2" folder): written alone, left out
            // of a `(%disc%-)` group.
            "disc" => {
                let told = !tags.disc_number.trim().is_empty()
                    || track.relative_path.split('/').any(|folder| {
                        let lower = folder.to_lowercase();
                        lower.starts_with("disc") || lower.starts_with("cd")
                    });
                let disc = whole(infer_disc_number(track));
                if told { Known(disc) } else { Presumed(disc) }
            }
            "composer" => Known(tags.composer.clone()),
            "comment" => Known(tags.comment.clone()),
            "filename" => Known(track.name[..track.name.len() - extension_of(&track.name).len()].into()),
            _ => return None,
        })
    })
}

/// A name any file system takes: `\ / : * ? " < > |` and control characters become `_`, the
/// spaces around it go, and so do trailing dots.
pub fn safe_name(name: &str) -> String {
    let replaced: String = name
        .chars()
        .map(|c| {
            if matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || c <= '\u{1f}' || c == '\u{7f}' {
                '_'
            } else {
                c
            }
        })
        .collect();
    replaced
        .trim_matches(is_space)
        .trim_end_matches(|c: char| c == '.' || is_space(c))
        .to_string()
}

/// What renaming `tracks` by `pattern` would do; a new name clashes with another of the batch or
/// a track of the library that stays where it is, compared without case. A name another track of
/// the batch leaves is free: two files can swap their names, or names go round
/// ([`order_renames`] puts the moves in an order that works).
pub fn plan_renames<T: Borrow<Track>>(tracks: &[T], pattern: &str, library_paths: &[String]) -> Vec<RenamePlan> {
    let widths = track_widths(tracks);
    let segments: Vec<&str> = pattern.split('/').collect();
    let named = segments.len() - 1;
    struct Draft<'a> {
        track: &'a Track,
        name: String,
        to: String,
        shown_from: String,
        shown: String,
    }
    let draft: Vec<Draft> = tracks
        .iter()
        .map(|track| {
            let track = track.borrow();
            let width = widths.get(folder_of(&track.relative_path)).copied().unwrap_or(2);
            let parts: Vec<&str> = track.relative_path.split('/').collect();
            let folders = &parts[..parts.len() - 1];
            let kept = &folders[..folders.len().saturating_sub(named)];
            let made: Vec<String> = segments[..named]
                .iter()
                .map(|segment| safe_name(&fill_pattern(segment, track, width)))
                .collect();
            let base = safe_name(&fill_pattern(segments[named], track, width));
            let name = if !base.is_empty() && made.iter().all(|one| !one.is_empty()) {
                format!("{base}{}", extension_of(&track.name))
            } else {
                String::new()
            };
            let to = kept
                .iter()
                .map(|one| one.to_string())
                .chain(made.iter().cloned())
                .chain([name.clone()])
                .collect::<Vec<_>>()
                .join("/");
            let shown_from = parts[parts.len().saturating_sub(named + 1)..].join("/");
            let shown = if name.is_empty() {
                String::new()
            } else {
                made.iter().cloned().chain([name.clone()]).collect::<Vec<_>>().join("/")
            };
            Draft {
                track,
                name,
                to,
                shown_from,
                shown,
            }
        })
        .collect();
    let mut targets: HashMap<String, usize> = HashMap::new();
    for one in draft.iter().filter(|one| !one.name.is_empty()) {
        *targets.entry(one.to.to_lowercase()).or_default() += 1;
    }
    let taken: std::collections::HashSet<String> = library_paths.iter().map(|path| path.to_lowercase()).collect();
    // The names the batch's files leave.
    let left: std::collections::HashSet<String> = draft
        .iter()
        .filter(|one| !one.name.is_empty() && one.to != one.track.relative_path)
        .map(|one| one.track.relative_path.to_lowercase())
        .collect();
    draft
        .into_iter()
        .map(
            |Draft {
                 track,
                 name,
                 to,
                 shown_from,
                 shown,
             }| {
                let from = track.relative_path.clone();
                let key = to.to_lowercase();
                let status = if name.is_empty() {
                    RenameStatus::Empty
                } else if to == from {
                    RenameStatus::Same
                } else if targets.get(&key).copied().unwrap_or(0) > 1
                    || (taken.contains(&key) && key != from.to_lowercase() && !left.contains(&key))
                {
                    RenameStatus::Clash
                } else {
                    RenameStatus::Ok
                };
                RenamePlan {
                    track_id: track.id.clone(),
                    to: if name.is_empty() { from.clone() } else { to },
                    from,
                    name,
                    shown_from,
                    shown,
                    status,
                }
            },
        )
        .collect()
}

// ---- the other way: tags from a file's name (and its folders) ----

/// The tags a pattern's fields set, read from a name.
pub type ReadTags = BTreeMap<TextField, String>;

/// What reading a track's name would do.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum ReadStatus {
    /// Set tags.
    Ok,
    /// Nothing new.
    Same,
    /// The name does not match.
    Nomatch,
}

/// What reading one track's name would do.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ReadPlan {
    /// The track.
    pub track_id: String,
    /// The part of the path the pattern was matched against.
    pub from: String,
    /// The tags read.
    pub tags: ReadTags,
    /// What it would do.
    pub status: ReadStatus,
}

/// The tag a pattern's field reads (none for `filename`); none for a word that is no field.
fn tag_of(field: &str) -> Option<Option<TextField>> {
    Some(match field {
        "title" => Some(TextField::Title),
        "artist" => Some(TextField::Artist),
        "album" => Some(TextField::Album),
        "album_artist" => Some(TextField::AlbumArtist),
        "year" => Some(TextField::Year),
        "genre" => Some(TextField::Genre),
        "track" => Some(TextField::TrackNumber),
        "disc" => Some(TextField::DiscNumber),
        "composer" => Some(TextField::Composer),
        "comment" => Some(TextField::Comment),
        "filename" => None,
        _ => return None,
    })
}

/// A piece of a pattern, as `rename.ts`'s regular expression reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Token {
    /// Text as written.
    Literal(Vec<char>),
    /// `\s*(\d+)\s*`: a number field, the `fields` one it reads.
    Digits(usize),
    /// `([^/]+?)`, read (the `fields` one) or not (an unknown `%word%`).
    Text(Option<usize>),
    /// `(?:…)?`: a group, there or not.
    Group(Vec<Token>),
}

/// A pattern made ready to read names: its pieces, the field each read piece is, and how many
/// segments of a path it spans.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PatternReader {
    tokens: Vec<Token>,
    /// The fields read, in order.
    pub fields: Vec<String>,
    /// The segments of a path it reads.
    pub depth: usize,
}

/// A pattern made ready to read names; none for an empty one.
pub fn pattern_reader(pattern: &str) -> Option<PatternReader> {
    let trimmed = pattern.trim_matches(is_space).trim_matches('/');
    if trimmed.is_empty() {
        return None;
    }
    let mut fields = Vec::new();
    let tokens = reader_tokens(&jackbird_pattern::parse(trimmed), &mut fields);
    Some(PatternReader {
        tokens,
        fields,
        depth: trimmed.split('/').count(),
    })
}

/// A pattern's pieces as a reader's tokens; a field of several words reads the first it knows.
fn reader_tokens(nodes: &[jackbird_pattern::Node], fields: &mut Vec<String>) -> Vec<Token> {
    let mut tokens = Vec::new();
    for node in nodes {
        match node {
            jackbird_pattern::Node::Text(text) if text.is_empty() => {}
            jackbird_pattern::Node::Text(text) => tokens.push(Token::Literal(text.chars().collect())),
            jackbird_pattern::Node::Field(words) => {
                let known = words
                    .iter()
                    .map(|word| word.to_lowercase())
                    .find(|field| tag_of(field).is_some());
                match known {
                    Some(field) => {
                        let at = fields.len();
                        tokens.push(if matches!(field.as_str(), "track" | "disc" | "year") {
                            Token::Digits(at)
                        } else {
                            Token::Text(Some(at))
                        });
                        fields.push(field);
                    }
                    // An unknown %word%: anything there, read as nothing.
                    None => tokens.push(Token::Text(None)),
                }
            }
            jackbird_pattern::Node::Group(inner) => tokens.push(Token::Group(reader_tokens(inner, fields))),
        }
    }
    tokens
}

impl PatternReader {
    /// What each read field matched in `subject`, as the regular expression `^…$` would; none
    /// when it does not match.
    fn captures(&self, subject: &str) -> Option<Vec<String>> {
        let chars: Vec<char> = subject.chars().collect();
        let mut found = Vec::new();
        step(&self.tokens, &chars, 0, &mut found).then(|| {
            let mut values = vec![String::new(); self.fields.len()];
            for (field, (from, to)) in found {
                values[field] = chars[from..to].iter().collect();
            }
            values
        })
    }
}

/// Matches `tokens` against `chars` from `at` to the end, lazily where the pattern is lazy and
/// greedily where it is greedy, as JavaScript backtracks.
fn step(tokens: &[Token], chars: &[char], at: usize, found: &mut Vec<(usize, (usize, usize))>) -> bool {
    let Some((token, rest)) = tokens.split_first() else {
        return at == chars.len();
    };
    match token {
        Token::Literal(text) => chars[at..].starts_with(text) && step(rest, chars, at + text.len(), found),
        Token::Group(inner) => {
            let mut with: Vec<Token> = inner.clone();
            with.extend(rest.iter().cloned());
            step(&with, chars, at, found) || step(rest, chars, at, found)
        }
        Token::Text(read) => {
            let mut end = at + 1;
            while end <= chars.len() && chars[end - 1] != '/' {
                if let Some(field) = read {
                    found.push((*field, (at, end)));
                }
                if step(rest, chars, end, found) {
                    return true;
                }
                if read.is_some() {
                    found.pop();
                }
                end += 1;
            }
            false
        }
        Token::Digits(field) => {
            let spaces = |from: usize| chars[from..].iter().take_while(|c| is_space(**c)).count();
            for before in (0..=spaces(at)).rev() {
                let start = at + before;
                let digits = chars[start..].iter().take_while(|c| c.is_ascii_digit()).count();
                for count in (1..=digits).rev() {
                    let end = start + count;
                    for after in (0..=spaces(end)).rev() {
                        found.push((*field, (start, end)));
                        if step(rest, chars, end + after, found) {
                            return true;
                        }
                        found.pop();
                    }
                }
            }
            false
        }
    }
}

/// A number field as read ("03" gives "3"), keeping the total the track had ("3/12").
fn with_total(read: &str, had: &str) -> String {
    let number = read.trim_start_matches('0');
    let number = if number.is_empty() { "0" } else { number };
    match track_total(had) {
        Some(total) => format!("{number}/{}", whole(total)),
        None => number.into(),
    }
}

/// The path's tail a pattern `depth` segments deep reads, the file's extension left out; none
/// when it has not as many.
pub fn read_subject(relative_path: &str, depth: usize) -> Option<String> {
    let parts: Vec<&str> = relative_path.split('/').collect();
    if parts.len() < depth {
        return None;
    }
    let mut tail: Vec<&str> = parts[parts.len() - depth..].to_vec();
    if let Some(name) = tail.last_mut() {
        *name = &name[..name.len() - extension_of(name).len()];
    }
    Some(tail.join("/"))
}

/// The tags a track's name gives by `pattern`; none when it does not match.
pub fn read_tags(pattern: &str, track: &Track) -> Option<ReadTags> {
    let reader = pattern_reader(pattern)?;
    let subject = read_subject(&track.relative_path, reader.depth)?;
    let values = reader.captures(&subject)?;
    let mut tags = ReadTags::new();
    for (field, value) in reader.fields.iter().zip(values) {
        let Some(Some(key)) = tag_of(field) else { continue };
        let value = value.trim_matches(is_space);
        if value.is_empty() || tags.contains_key(&key) {
            continue;
        }
        let value = match key {
            TextField::TrackNumber => with_total(value, &track.metadata.track_number),
            TextField::DiscNumber => with_total(value, &track.metadata.disc_number),
            _ => value.into(),
        };
        tags.insert(key, value);
    }
    Some(tags)
}

/// The order a batch of moves (from, to) runs in, so that each new name is free when its file
/// comes: a move onto a name another file of the batch still holds waits until that one has moved.
/// Where none can go (a swap, or names going round), one file of the ring is first put aside,
/// under `aside(its path, n)` (n counting from 1), and moved on from there when its turn comes.
/// Names compare without case, as `plan_renames` compares them; a move of the case alone is
/// free. Pure: whether a name is free on disk is the job's to check, each step at a time.
pub fn order_renames(moves: &[(String, String)], aside: impl Fn(&str, usize) -> String) -> Vec<(String, String)> {
    let mut pending: Vec<(String, String)> = moves.to_vec();
    let mut holding: HashMap<String, usize> = HashMap::new();
    for (from, _) in &pending {
        *holding.entry(from.to_lowercase()).or_default() += 1;
    }
    let free = |from: &str, to: &str, holding: &HashMap<String, usize>| {
        let key = to.to_lowercase();
        let own = usize::from(from.to_lowercase() == key);
        holding.get(&key).copied().unwrap_or(0) <= own
    };
    let mut steps = Vec::with_capacity(moves.len());
    let mut asides = 0;
    while !pending.is_empty() {
        let before = pending.len();
        let mut kept = Vec::with_capacity(before);
        for (from, to) in pending {
            if free(&from, &to, &holding) {
                if let Some(count) = holding.get_mut(&from.to_lowercase()) {
                    *count -= 1;
                }
                steps.push((from, to));
            } else {
                kept.push((from, to));
            }
        }
        pending = kept;
        if !pending.is_empty() && pending.len() == before {
            // Only rings are left: the first one's file goes aside, which frees its name.
            asides += 1;
            let from = &mut pending[0].0;
            let set = aside(from, asides);
            if let Some(count) = holding.get_mut(&from.to_lowercase()) {
                *count -= 1;
            }
            *holding.entry(set.to_lowercase()).or_default() += 1;
            steps.push((from.clone(), set.clone()));
            *from = set;
        }
    }
    steps
}

/// A run of moves as each file's first and last place: a file moved twice (put aside on the way)
/// is one move; one back where it was is none.
pub fn compose_moves(steps: &[(String, String)]) -> Vec<(String, String)> {
    let mut composed: Vec<(String, String)> = Vec::with_capacity(steps.len());
    for (from, to) in steps {
        match composed.iter_mut().find(|(_, now)| now == from) {
            Some(one) => one.1 = to.clone(),
            None => composed.push((from.clone(), to.clone())),
        }
    }
    composed.retain(|(from, to)| from != to);
    composed
}

/// What reading each track's name by `pattern` would set.
pub fn plan_reads<T: Borrow<Track>>(tracks: &[T], pattern: &str) -> Vec<ReadPlan> {
    let depth = pattern_reader(pattern).map_or(1, |reader| reader.depth);
    tracks
        .iter()
        .map(|track| {
            let track = track.borrow();
            let tags = read_tags(pattern, track).unwrap_or_default();
            let from = read_subject(&track.relative_path, depth).unwrap_or_else(|| track.name.clone());
            let status = if tags.is_empty() {
                ReadStatus::Nomatch
            } else if tags.iter().all(|(key, value)| track.metadata.get(*key) == value) {
                ReadStatus::Same
            } else {
                ReadStatus::Ok
            };
            ReadPlan {
                track_id: track.id.clone(),
                from,
                tags,
                status,
            }
        })
        .collect()
}

// ---- typing a pattern: the fields offered after a % ----

/// A place in a text as a text field counts it (UTF-16), as a byte offset.
fn byte_at(text: &str, units: usize) -> usize {
    let mut count = 0;
    for (at, c) in text.char_indices() {
        if count >= units {
            return at;
        }
        count += c.len_utf16();
    }
    text.len()
}

fn units(text: &str) -> usize {
    text.encode_utf16().count()
}

/// A field being typed: its `%`'s place (UTF-16) and what is typed of its name.
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
pub struct FieldQuery {
    /// Where its `%` is.
    pub start: usize,
    /// What is typed of its name.
    pub query: String,
}

/// Whether the caret (UTF-16) is in a field being typed: after a `%` that opens one, with only a
/// word's letters since.
pub fn field_query(value: &str, caret: usize) -> Option<FieldQuery> {
    let before = &value[..byte_at(value, caret)];
    let start = before.rfind('%')?;
    let query = &before[start + 1..];
    if !query.chars().all(is_word) {
        return None;
    }
    let opened = before[..start].matches('%').count().is_multiple_of(2);
    opened.then(|| FieldQuery {
        start: units(&before[..start]),
        query: query.into(),
    })
}

/// The fields a typed beginning can complete, in the fields' order.
pub fn fields_for(query: &str) -> Vec<&'static str> {
    let lower = query.to_lowercase();
    RENAME_FIELDS
        .into_iter()
        .filter(|field| field.starts_with(&lower))
        .collect()
}

/// A value with the caret's place (UTF-16).
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
pub struct Completed {
    /// The value.
    pub value: String,
    /// Where the caret goes.
    pub caret: usize,
}

/// The value with the field being typed at `caret` completed as `%field%`, and the caret after it.
pub fn complete_field(value: &str, caret: usize, field: &str) -> Completed {
    let Some(at) = field_query(value, caret) else {
        return Completed {
            value: value.into(),
            caret,
        };
    };
    let after = &value[byte_at(value, caret)..];
    let word = after.find(|c: char| !is_word(c)).unwrap_or(after.len());
    let rest = word + usize::from(after[word..].starts_with('%'));
    let token = format!("%{field}%");
    let start = byte_at(value, at.start);
    Completed {
        value: format!("{}{token}{}", &value[..start], &after[rest..]),
        caret: at.start + units(&token),
    }
}

/// The names a file's tags are guessed from before they are read (the first that matches).
const GUESSES: [&str; 4] = [
    "%track% - %title%",
    "%track%. %title%",
    "%track% %title%",
    "%artist% - %title%",
];

/// What a file's name says of its tags, shown until they are read: by the first of `GUESSES` that
/// reads a title; else its name without the extension as its title.
pub fn inferred_metadata(relative_path: &str) -> TrackMetadata {
    let track = Track {
        relative_path: relative_path.into(),
        metadata: empty_metadata(),
        ..Track::default()
    };
    for pattern in GUESSES {
        if let Some(read) = read_tags(pattern, &track).filter(|read| read.contains_key(&TextField::Title)) {
            let mut metadata = empty_metadata();
            for (key, value) in read {
                *metadata.get_mut(key) = value;
            }
            return metadata;
        }
    }
    TrackMetadata {
        title: read_subject(relative_path, 1).unwrap_or_else(|| relative_path.into()),
        ..empty_metadata()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn widths_by_folder() {
        let track = |path: &str, number: &str| Track {
            relative_path: path.into(),
            metadata: TrackMetadata {
                track_number: number.into(),
                ..TrackMetadata::default()
            },
            ..Track::default()
        };
        let widths = track_widths(&[
            track("A/1.mp3", "3/12"),
            track("B/1.mp3", "7"),
            track("C/1.mp3", "100"),
            track("C/2.mp3", "4/9"),
            track("D/1.mp3", ""),
        ]);
        assert_eq!(widths.len(), 4);
        assert_eq!((widths["A/"], widths["B/"], widths["C/"], widths["D/"]), (2, 2, 3, 2));
    }

    #[test]
    fn the_owners_convention_fills_and_reads() {
        let track = |path: &str, artist: &str, disc: &str| Track {
            relative_path: path.into(),
            name: path.rsplit('/').next().unwrap_or(path).into(),
            metadata: TrackMetadata {
                artist: artist.into(),
                album: "Road".into(),
                title: "Night".into(),
                track_number: "3".into(),
                disc_number: disc.into(),
                ..TrackMetadata::default()
            },
            ..Track::default()
        };
        let pattern = "%album_artist | artist%/(%year% - )%album%/(%disc%-)%track% - %title%";
        assert_eq!(
            fill_pattern(pattern, &track("x.mp3", "Ana", ""), 2),
            "Ana/Road/03 - Night"
        );
        // Read back: a group there or not.
        let read = read_tags(pattern, &track("Ana/1999 - Road/03 - Night.mp3", "", "")).unwrap();
        assert_eq!(read.get(&TextField::Year).map(String::as_str), Some("1999"));
        assert_eq!(read.get(&TextField::Album).map(String::as_str), Some("Road"));
        let read = read_tags(pattern, &track("Ana/Road/2-03 - Night.mp3", "", "")).unwrap();
        assert_eq!(read.get(&TextField::DiscNumber).map(String::as_str), Some("2"));
        assert_eq!(read.get(&TextField::Year), None);
    }

    fn moves(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
        pairs
            .iter()
            .map(|(from, to)| (from.to_string(), to.to_string()))
            .collect()
    }

    fn aside(path: &str, n: usize) -> String {
        format!("{path}.aside{n}")
    }

    #[test]
    fn moves_wait_for_the_names_they_take() {
        // A chain: c goes first, then b onto c's old name, then a onto b's.
        let steps = order_renames(&moves(&[("a", "b"), ("b", "c"), ("c", "d")]), aside);
        assert_eq!(steps, moves(&[("c", "d"), ("b", "c"), ("a", "b")]));
        // Free names go as they come; the case alone is free.
        let steps = order_renames(&moves(&[("x", "y"), ("So", "so")]), aside);
        assert_eq!(steps, moves(&[("x", "y"), ("So", "so")]));
    }

    #[test]
    fn a_swap_puts_one_file_aside() {
        let steps = order_renames(&moves(&[("01 b", "01 a"), ("01 a", "01 b")]), aside);
        assert_eq!(
            steps,
            moves(&[("01 b", "01 b.aside1"), ("01 a", "01 b"), ("01 b.aside1", "01 a")])
        );
        assert_eq!(compose_moves(&steps), moves(&[("01 b", "01 a"), ("01 a", "01 b")]));
        // Compared without case, as the plan compares them.
        let steps = order_renames(&moves(&[("A", "b"), ("B", "a")]), aside);
        assert_eq!(steps.len(), 3);
        // Three names going round, beside a chain.
        let ring = moves(&[("1", "2"), ("2", "3"), ("3", "1"), ("p", "q")]);
        let steps = order_renames(&ring, aside);
        assert_eq!(steps.len(), 5);
        let mut composed = compose_moves(&steps);
        composed.sort();
        let mut wanted = ring.clone();
        wanted.sort();
        assert_eq!(composed, wanted);
    }

    #[test]
    fn composing_follows_a_file_and_drops_one_back_home() {
        let steps = moves(&[("a", "t"), ("b", "a"), ("t", "b"), ("c", "d"), ("d", "c")]);
        assert_eq!(compose_moves(&steps), moves(&[("a", "b"), ("b", "a")]));
    }

    #[test]
    fn a_swap_is_no_clash() {
        let track = |path: &str, title: &str| Track {
            id: path.into(),
            relative_path: path.into(),
            name: path.rsplit('/').next().unwrap().into(),
            metadata: TrackMetadata {
                title: title.into(),
                ..TrackMetadata::default()
            },
            ..Track::default()
        };
        // Each file's title is the other's name.
        let tracks = [
            track("A/one.mp3", "two"),
            track("A/two.mp3", "one"),
            track("A/three.mp3", "four"),
        ];
        let paths: Vec<String> = ["A/one.mp3", "A/two.mp3", "A/three.mp3", "A/four.mp3"]
            .iter()
            .map(|one| one.to_string())
            .collect();
        let plans = plan_renames(&tracks[..2], "%title%", &paths);
        assert!(plans.iter().all(|plan| plan.status == RenameStatus::Ok));
        // A name held by a file that stays clashes still.
        let plans = plan_renames(&tracks[2..], "%title%", &paths);
        assert_eq!(plans[0].status, RenameStatus::Clash);
    }
}
