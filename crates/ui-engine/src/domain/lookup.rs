//! The album lookup of the rename tab: MusicBrainz's and Discogs' answers read into one
//! `Release`, how well a release fits the files, which file is which of its tracks, and per file
//! the tags that would change. No requests here. From `src/helpers/lookup.ts`.

use super::js::{encode_uri_component, form_encode, number, number_text};
use super::search::{category, is_letter_or_number, is_mark};
use super::types::{GENRE_SEPARATOR, Track, TrackMetadata};
use crate::text::Collator;
use icu_normalizer::DecomposingNormalizerBorrowed;
use icu_properties::props::GeneralCategory;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};

/// Where a release comes from.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum LookupSource {
    /// MusicBrainz.
    Musicbrainz,
    /// Discogs.
    Discogs,
}

/// One track of a release, where it is on it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseTrack {
    /// Its disc.
    pub disc: i64,
    /// Its number on it.
    pub number: i64,
    /// Its title.
    pub title: String,
    /// Its own artist, else the release's.
    pub artist: String,
    /// Its length.
    pub length_ms: Option<f64>,
    /// MusicBrainz's recording.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recording_id: Option<String>,
    /// MusicBrainz's track of the release.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release_track_id: Option<String>,
}

/// A release as either source gives it: a search's summary (no tracks) or the whole of it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Release {
    /// Its source.
    pub source: LookupSource,
    /// Its id there.
    pub id: String,
    /// Its title.
    pub title: String,
    /// Its artist.
    pub artist: String,
    /// "" when not known.
    pub year: String,
    /// Its country.
    pub country: String,
    /// "CD", "2×Vinyl", …
    pub format: String,
    /// How many tracks, when known.
    pub track_count: Option<i64>,
    /// How many discs.
    pub disc_count: i64,
    /// The genre most said.
    pub genre: String,
    /// Empty in a search's summary.
    pub tracks: Vec<ReleaseTrack>,
    /// MusicBrainz's release group.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release_group_id: Option<String>,
    /// MusicBrainz's album artist.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artist_id: Option<String>,
}

// What the answers hold, as far as they are read: anything may be missing.
static NOTHING: Value = Value::Null;

fn field<'a>(value: &'a Value, key: &str) -> &'a Value {
    value.as_object().and_then(|object| object.get(key)).unwrap_or(&NOTHING)
}

fn list(value: &Value) -> Vec<&Value> {
    value
        .as_array()
        .map(|items| {
            items
                .iter()
                .map(|item| if item.is_object() { item } else { &NOTHING })
                .collect()
        })
        .unwrap_or_default()
}

fn is_space(c: char) -> bool {
    c.is_whitespace() || c == '\u{FEFF}'
}

fn text(value: &Value) -> String {
    match value {
        Value::String(text) => text.trim_matches(is_space).into(),
        Value::Number(n) => number_text(n.as_f64().unwrap_or(f64::NAN)),
        _ => String::new(),
    }
}

fn whole(value: &Value) -> Option<i64> {
    let n = match value {
        Value::Number(n) => n.as_f64()?,
        Value::String(text) if !text.trim_matches(is_space).is_empty() => number(text),
        _ => return None,
    };
    n.is_finite().then(|| n.trunc() as i64)
}

fn some(text: String) -> Option<String> {
    (!text.is_empty()).then_some(text)
}

fn year_of(value: &Value) -> String {
    let text = text(value);
    if text.len() >= 4 && text.as_bytes()[..4].iter().all(u8::is_ascii_digit) {
        text[..4].into()
    } else {
        String::new()
    }
}

/// Each word's first small letter (after the start, a space or a hyphen) capitalised.
fn titled(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut after = true;
    for c in name.chars() {
        if after && category(c) == GeneralCategory::LowercaseLetter {
            out.extend(c.to_uppercase());
        } else {
            out.push(c);
        }
        after = is_space(c) || c == '-';
    }
    out
}

/// "4:44" or "1:02:03" in milliseconds; none for anything else.
pub fn parse_duration(value: &str) -> Option<f64> {
    let parts: Vec<&str> = value.trim_matches(is_space).split(':').collect();
    let digits = |part: &str, sizes: std::ops::RangeInclusive<usize>| {
        sizes.contains(&part.len()) && part.bytes().all(|b| b.is_ascii_digit())
    };
    let (hours, minutes, seconds) = match parts.as_slice() {
        [minutes, seconds] => ("0", *minutes, *seconds),
        [hours, minutes, seconds] if digits(hours, 1..=usize::MAX) => (*hours, *minutes, *seconds),
        _ => return None,
    };
    if !digits(minutes, 1..=2) || !digits(seconds, 2..=2) {
        return None;
    }
    let n = |part: &str| part.parse::<f64>().unwrap_or(0.0);
    Some(((n(hours) * 60.0 + n(minutes)) * 60.0 + n(seconds)) * 1000.0)
}

/// MusicBrainz's artist credit as it is written.
fn credit(value: &Value) -> String {
    list(value)
        .into_iter()
        .map(|one| {
            format!(
                "{}{}",
                text(field(one, "name")),
                field(one, "joinphrase").as_str().unwrap_or_default()
            )
        })
        .collect::<String>()
        .trim_matches(is_space)
        .into()
}

/// How many genres a release is given at most.
const GENRES_KEPT: usize = 3;

/// The genres most said, from the first list that has any: the one with the most votes, and those
/// with at least half its votes, [`GENRES_KEPT`] at most, joined by `; `
/// (RECORD/2026-12-15.song-classification.WIP.md, 1a).
fn top_genres(lists: &[&Value]) -> String {
    for genres in lists {
        let mut genres: Vec<(i64, String)> = list(genres)
            .into_iter()
            .map(|genre| (whole(field(genre, "count")).unwrap_or(0), text(field(genre, "name"))))
            .filter(|(_, name)| !name.is_empty())
            .collect();
        genres.sort_by_key(|(count, _)| std::cmp::Reverse(*count));
        let Some(&(best, _)) = genres.first() else { continue };
        let mut kept: Vec<String> = Vec::new();
        for (count, name) in genres {
            let name = titled(&name);
            if kept.len() == GENRES_KEPT || count * 2 < best {
                break;
            }
            if !kept.iter().any(|known| known.eq_ignore_ascii_case(&name)) {
                kept.push(name);
            }
        }
        return kept.join(GENRE_SEPARATOR);
    }
    String::new()
}

fn format_of(media: &[&Value]) -> String {
    let mut counts: Vec<(String, usize)> = Vec::new();
    for medium in media {
        let name = some(text(field(medium, "format"))).unwrap_or_else(|| "?".into());
        match counts.iter_mut().find(|(one, _)| *one == name) {
            Some((_, count)) => *count += 1,
            None => counts.push((name, 1)),
        }
    }
    counts
        .into_iter()
        .map(|(name, count)| if count > 1 { format!("{count}×{name}") } else { name })
        .collect::<Vec<_>>()
        .join(" + ")
}

fn first_artist_id(release: &Value) -> Option<String> {
    some(text(field(
        field(
            list(field(release, "artist-credit"))
                .first()
                .copied()
                .unwrap_or(&NOTHING),
            "artist",
        ),
        "id",
    )))
}

/// MusicBrainz's release search: summaries, its own order.
pub fn music_brainz_search(json: &Value) -> Vec<Release> {
    list(field(json, "releases"))
        .into_iter()
        .map(|release| {
            let media = list(field(release, "media"));
            Release {
                source: LookupSource::Musicbrainz,
                id: text(field(release, "id")),
                title: text(field(release, "title")),
                artist: credit(field(release, "artist-credit")),
                year: year_of(field(release, "date")),
                country: text(field(release, "country")),
                format: format_of(&media),
                track_count: whole(field(release, "track-count")),
                disc_count: (media.len() as i64).max(1),
                genre: String::new(),
                tracks: Vec::new(),
                release_group_id: some(text(field(field(release, "release-group"), "id"))),
                artist_id: first_artist_id(release),
            }
        })
        .collect()
}

/// A MusicBrainz release with its recordings.
pub fn music_brainz_release(json: &Value) -> Release {
    let release = if json.is_object() { json } else { &NOTHING };
    let artist = credit(field(release, "artist-credit"));
    let media = list(field(release, "media"));
    let tracks: Vec<ReleaseTrack> = media
        .iter()
        .enumerate()
        .flat_map(|(at, medium)| {
            let artist = &artist;
            list(field(medium, "tracks"))
                .into_iter()
                .enumerate()
                .map(move |(index, track)| {
                    let recording = field(track, "recording");
                    ReleaseTrack {
                        disc: whole(field(medium, "position")).unwrap_or(at as i64 + 1),
                        number: whole(field(track, "position"))
                            .or_else(|| whole(field(track, "number")))
                            .unwrap_or(index as i64 + 1),
                        title: some(text(field(track, "title"))).unwrap_or_else(|| text(field(recording, "title"))),
                        artist: some(credit(field(track, "artist-credit")))
                            .or_else(|| some(credit(field(recording, "artist-credit"))))
                            .unwrap_or_else(|| artist.clone()),
                        length_ms: whole(field(track, "length"))
                            .or_else(|| whole(field(recording, "length")))
                            .map(|ms| ms as f64),
                        recording_id: some(text(field(recording, "id"))),
                        release_track_id: some(text(field(track, "id"))),
                    }
                })
        })
        .collect();
    let group = field(release, "release-group");
    Release {
        source: LookupSource::Musicbrainz,
        id: text(field(release, "id")),
        title: text(field(release, "title")),
        artist,
        year: some(year_of(field(release, "date"))).unwrap_or_else(|| year_of(field(group, "first-release-date"))),
        country: text(field(release, "country")),
        format: format_of(&media),
        track_count: Some(tracks.len() as i64),
        disc_count: (media.len() as i64).max(1),
        genre: top_genres(&[field(release, "genres"), field(group, "genres")]),
        tracks,
        release_group_id: some(text(field(group, "id"))),
        artist_id: first_artist_id(release),
    }
}

/// Discogs' name without the number that tells two artists of one name apart, nor its `*`.
fn discogs_name(name: &str) -> String {
    let mut name = name;
    if let Some(open) = name.rfind('(')
        && name.ends_with(')')
        && open + 1 < name.len() - 1
        && name[open + 1..name.len() - 1].bytes().all(|b| b.is_ascii_digit())
        && name[..open].ends_with(is_space)
    {
        name = name[..open].trim_end_matches(is_space);
    }
    name.strip_suffix('*').unwrap_or(name).trim_matches(is_space).into()
}

fn discogs_artists(value: &Value) -> String {
    let artists = list(value);
    let last = artists.len().saturating_sub(1);
    artists
        .iter()
        .enumerate()
        .map(|(at, one)| {
            let name = discogs_name(&some(text(field(one, "anv"))).unwrap_or_else(|| text(field(one, "name"))));
            if at == last {
                return name;
            }
            let join = text(field(one, "join"));
            if join.is_empty() || join == "," {
                format!("{name}, ")
            } else {
                format!("{name} {join} ")
            }
        })
        .collect::<String>()
        .trim_matches(is_space)
        .into()
}

/// A Discogs track's place.
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
pub struct DiscogsPlace {
    /// Its disc.
    pub disc: i64,
    /// A vinyl's side.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub side: Option<String>,
    /// Its number.
    pub number: i64,
}

/// A Discogs track's place: "7", "A1", "2-3", "CD2-3" or "2.3"; none for a heading or an index.
pub fn parse_discogs_position(position: &str) -> Option<DiscogsPlace> {
    let value = position.trim_matches(is_space);
    let digits = |text: &str| !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    let n = |text: &str| text.parse::<f64>().map_or(0, |n| n as i64);
    // `(?:CD|DVD|LP|Disc|Disk)?\s*(\d+)\s*[-.]\s*(\d+)`
    let lower = value.to_ascii_lowercase();
    let bare = ["disc", "disk", "dvd", "cd", "lp"]
        .iter()
        .find_map(|prefix| lower.strip_prefix(prefix).map(|_| &value[prefix.len()..]));
    for rest in bare.into_iter().chain([value]) {
        let rest = rest.trim_start_matches(is_space);
        let disc_end = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len());
        let after = rest[disc_end..].trim_start_matches(is_space);
        if let Some(number) = after.strip_prefix(['-', '.']) {
            let number = number.trim_start_matches(is_space);
            if disc_end > 0 && digits(number) {
                return Some(DiscogsPlace {
                    disc: n(&rest[..disc_end]),
                    side: None,
                    number: n(number),
                });
            }
        }
    }
    if digits(value) {
        return Some(DiscogsPlace {
            disc: 1,
            side: None,
            number: n(value),
        });
    }
    let mut chars = value.chars();
    let side = chars.next().filter(char::is_ascii_alphabetic)?;
    let rest = chars.as_str();
    (rest.is_empty() || digits(rest)).then(|| DiscogsPlace {
        disc: 1,
        side: Some(side.to_ascii_uppercase().into()),
        number: if rest.is_empty() { 1 } else { n(rest) },
    })
}

fn texts(value: &Value) -> Vec<String> {
    value
        .as_array()
        .map(|items| items.iter().map(text).collect())
        .unwrap_or_default()
}

fn first_text(value: &Value) -> String {
    value
        .as_array()
        .and_then(|items| items.first())
        .map(text)
        .unwrap_or_default()
}

fn falsy(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::Bool(on) => !on,
        Value::Number(n) => n.as_f64().is_none_or(|n| n == 0.0 || n.is_nan()),
        Value::String(text) => text.is_empty(),
        _ => false,
    }
}

/// Discogs' search: summaries, its own order.
pub fn discogs_search(json: &Value) -> Vec<Release> {
    list(field(json, "results"))
        .into_iter()
        .filter(|result| text(field(result, "type")) == "release" || falsy(field(result, "type")))
        .map(|result| {
            let full = text(field(result, "title"));
            let cut = full.find(" - ");
            let formats = texts(field(result, "format"));
            Release {
                source: LookupSource::Discogs,
                id: text(field(result, "id")),
                title: cut.map_or(full.clone(), |cut| full[cut + 3..].into()),
                artist: cut.map_or(String::new(), |cut| discogs_name(&full[..cut])),
                year: year_of(field(result, "year")),
                country: text(field(result, "country")),
                format: formats.iter().take(2).cloned().collect::<Vec<_>>().join(", "),
                track_count: None,
                disc_count: whole(field(result, "format_quantity")).unwrap_or(1).max(1),
                genre: some(first_text(field(result, "style"))).unwrap_or_else(|| first_text(field(result, "genre"))),
                tracks: Vec::new(),
                release_group_id: None,
                artist_id: None,
            }
        })
        .collect()
}

/// A Discogs release; a side-numbered one is numbered through its sides.
pub fn discogs_release(json: &Value) -> Release {
    let artist = discogs_artists(field(json, "artists"));
    let mut tracks = Vec::new();
    let mut counted: BTreeMap<i64, i64> = BTreeMap::new();
    for track in list(field(json, "tracklist")) {
        let kind = text(field(track, "type_"));
        if !kind.is_empty() && kind != "track" {
            continue;
        }
        let Some(place) = parse_discogs_position(&text(field(track, "position"))) else {
            continue;
        };
        let number = if place.side.is_some() {
            counted.get(&place.disc).copied().unwrap_or(0) + 1
        } else {
            place.number
        };
        counted.insert(place.disc, number);
        tracks.push(ReleaseTrack {
            disc: place.disc,
            number,
            title: text(field(track, "title")),
            artist: some(discogs_artists(field(track, "artists"))).unwrap_or_else(|| artist.clone()),
            length_ms: parse_duration(&text(field(track, "duration"))),
            recording_id: None,
            release_track_id: None,
        });
    }
    let format = list(field(json, "formats"))
        .into_iter()
        .map(|format| match whole(field(format, "qty")) {
            Some(quantity) if quantity > 1 => format!("{quantity}×{}", text(field(format, "name"))),
            _ => text(field(format, "name")),
        })
        .collect::<Vec<_>>()
        .join(" + ");
    Release {
        source: LookupSource::Discogs,
        id: text(field(json, "id")),
        title: text(field(json, "title")),
        year: some(year_of(field(json, "released"))).unwrap_or_else(|| year_of(field(json, "year"))),
        country: text(field(json, "country")),
        format,
        track_count: Some(tracks.len() as i64),
        disc_count: tracks.iter().map(|track| track.disc).max().unwrap_or(1).max(1),
        genre: some(first_text(field(json, "styles"))).unwrap_or_else(|| first_text(field(json, "genres"))),
        artist,
        tracks,
        release_group_id: None,
        artist_id: None,
    }
}

/// What the lookup needs of a file.
pub trait LookupFile {
    /// Its id.
    fn id(&self) -> &str;
    /// Its file's name.
    fn name(&self) -> &str;
    /// Its path in the root.
    fn relative_path(&self) -> &str;
    /// Its tags.
    fn metadata(&self) -> &TrackMetadata;
    /// Its length, when known.
    fn length(&self) -> Option<f64>;
}

impl LookupFile for Track {
    fn id(&self) -> &str {
        &self.id
    }
    fn name(&self) -> &str {
        &self.name
    }
    fn relative_path(&self) -> &str {
        &self.relative_path
    }
    fn metadata(&self) -> &TrackMetadata {
        &self.metadata
    }
    fn length(&self) -> Option<f64> {
        self.audio.as_ref().map(|audio| audio.duration_ms)
    }
}

/// How close two lengths must be to be one track's.
pub const LENGTH_SLACK_MS: f64 = 3000.0;

fn number_of(value: &str) -> Option<i64> {
    let digits: String = value
        .trim_start_matches(is_space)
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    (!digits.is_empty()).then(|| digits.parse::<f64>().map_or(0, |n| n as i64))
}

/// Removes `(…)` and `[…]`, each to its first closing (on one line).
fn without_brackets(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    'outer: while !rest.is_empty() {
        for (at, c) in rest.char_indices() {
            let close = match c {
                '(' => ')',
                '[' => ']',
                _ => continue,
            };
            let inside = &rest[at + 1..];
            if let Some(end) = inside.find([close, '\n', '\r', '\u{2028}', '\u{2029}'])
                && inside[end..].starts_with(close)
            {
                out.push_str(&rest[..at]);
                rest = &inside[end + 1..];
                continue 'outer;
            }
        }
        out.push_str(rest);
        break;
    }
    out
}

fn fold(value: &str) -> String {
    let decomposed = DecomposingNormalizerBorrowed::new_nfkd().normalize(value);
    let lower = decomposed
        .chars()
        .filter(|c| !is_mark(*c))
        .collect::<String>()
        .to_lowercase();
    let mut out = String::new();
    let mut gap = false;
    for c in without_brackets(&lower).chars() {
        if is_letter_or_number(c) {
            if gap && !out.is_empty() {
                out.push(' ');
            }
            gap = false;
            out.push(c);
        } else {
            gap = true;
        }
    }
    out
}

fn near(left: Option<f64>, right: Option<f64>) -> bool {
    matches!((left, right), (Some(left), Some(right)) if (left - right).abs() <= LENGTH_SLACK_MS)
}

/// What paired a file with a track.
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum PairedBy {
    /// Its numbers.
    Number,
    /// Its title.
    Title,
    /// Its length.
    Length,
    /// The files' order.
    Order,
}

/// One file and the release's track it is, if any.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct TrackPair<F> {
    /// The file.
    pub file: F,
    /// Its track.
    pub track: Option<ReleaseTrack>,
    /// What told them.
    pub by: Option<PairedBy>,
}

/// A file's title, else its name without its extension and leading number.
fn file_title<F: LookupFile>(file: &F) -> String {
    let title = &file.metadata().title;
    if !title.is_empty() {
        return fold(title);
    }
    let name = file.name();
    let name = match name.rfind('.') {
        Some(dot) if dot + 1 < name.len() => &name[..dot],
        _ => name,
    };
    let rest = name.trim_start_matches(is_space);
    let digits = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len());
    let name = if digits > 0 {
        let rest = rest[digits..].trim_start_matches(is_space);
        rest.strip_prefix(['-', '.'])
            .unwrap_or(rest)
            .trim_start_matches(is_space)
    } else {
        name
    };
    fold(name)
}

/// Which file is which track: by numbers where every file has one, then by title, by length, and
/// with as many files as tracks and nothing paired, by the files' order. In the files' order.
pub fn pair_tracks<F: LookupFile + Clone>(
    files: &[F],
    release: &[ReleaseTrack],
    collator: &dyn Collator,
) -> Vec<TrackPair<F>> {
    let mut free: Vec<usize> = (0..release.len()).collect();
    let mut pairs: Vec<Option<(usize, PairedBy)>> = vec![None; files.len()];
    fn take(pairs: &mut [Option<(usize, PairedBy)>], free: &mut Vec<usize>, file: usize, track: usize, by: PairedBy) {
        free.retain(|one| *one != track);
        pairs[file] = Some((track, by));
    }
    let places: Vec<(i64, Option<i64>)> = files
        .iter()
        .map(|file| {
            (
                number_of(&file.metadata().disc_number).unwrap_or(1),
                number_of(&file.metadata().track_number),
            )
        })
        .collect();
    let unique = places
        .iter()
        .map(|(disc, number)| (disc, number))
        .collect::<HashSet<_>>()
        .len()
        == places.len();
    if unique && places.iter().all(|(_, number)| number.is_some()) {
        for (at, (disc, number)) in places.iter().enumerate() {
            if let Some(track) = free
                .iter()
                .copied()
                .find(|one| release[*one].disc == *disc && Some(release[*one].number) == *number)
            {
                take(&mut pairs, &mut free, at, track, PairedBy::Number);
            }
        }
    }
    for (at, file) in files.iter().enumerate() {
        if pairs[at].is_some() {
            continue;
        }
        let title = file_title(file);
        let by_title: Vec<usize> = if title.is_empty() {
            Vec::new()
        } else {
            free.iter()
                .copied()
                .filter(|one| fold(&release[*one].title) == title)
                .collect()
        };
        let track = by_title
            .iter()
            .copied()
            .find(|one| near(release[*one].length_ms, file.length()))
            .or(by_title.first().copied());
        if let Some(track) = track {
            take(&mut pairs, &mut free, at, track, PairedBy::Title);
        }
    }
    for (at, file) in files.iter().enumerate() {
        if pairs[at].is_some() {
            continue;
        }
        let close: Vec<usize> = free
            .iter()
            .copied()
            .filter(|one| near(release[*one].length_ms, file.length()))
            .collect();
        if let [only] = close.as_slice() {
            take(&mut pairs, &mut free, at, *only, PairedBy::Length);
        }
    }
    if pairs.iter().all(Option::is_none) && files.len() == release.len() {
        let mut ordered: Vec<usize> = (0..files.len()).collect();
        ordered
            .sort_by(|left, right| collator.compare(files[*left].relative_path(), files[*right].relative_path(), "en"));
        for (at, file) in ordered.into_iter().enumerate() {
            take(&mut pairs, &mut free, file, at, PairedBy::Order);
        }
    }
    files
        .iter()
        .zip(pairs)
        .map(|(file, pair)| TrackPair {
            file: file.clone(),
            track: pair.map(|(track, _)| release[track].clone()),
            by: pair.map(|(_, by)| by),
        })
        .collect()
}

/// JavaScript's `Math.round`: halves up.
fn round_half_up(value: f64) -> f64 {
    (value + 0.5).floor()
}

/// How well a release fits the files, 0 to 1.
pub fn score_release<F: LookupFile + Clone>(files: &[F], release: &Release, collator: &dyn Collator) -> f64 {
    let round = |value: f64| round_half_up(value * 1000.0) / 1000.0;
    let count = release
        .track_count
        .or((!release.tracks.is_empty()).then_some(release.tracks.len() as i64));
    let count_score = match count {
        Some(count) if !files.is_empty() => {
            let (count, files) = (count as f64, files.len() as f64);
            (1.0 - (count - files).abs() / count.max(files)).max(0.0)
        }
        _ => 0.5,
    };
    if release.tracks.is_empty() {
        return round(count_score);
    }
    let pairs: Vec<TrackPair<F>> = pair_tracks(files, &release.tracks, collator)
        .into_iter()
        .filter(|pair| {
            pair.track.as_ref().is_some_and(|track| track.length_ms.is_some()) && pair.file.length().is_some()
        })
        .collect();
    if pairs.is_empty() {
        return round(count_score);
    }
    let close = pairs
        .iter()
        .filter(|pair| {
            near(
                pair.track.as_ref().and_then(|track| track.length_ms),
                pair.file.length(),
            )
        })
        .count();
    round(0.4 * count_score + 0.6 * close as f64 / files.len() as f64)
}

/// The tags a release gives, and only those.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
#[allow(missing_docs)]
pub enum LookupField {
    Title,
    Artist,
    Album,
    AlbumArtist,
    TrackNumber,
    DiscNumber,
    Year,
    Genre,
    MbAlbumId,
    MbReleaseGroupId,
    MbAlbumArtistId,
    MbReleaseTrackId,
    MbRecordingId,
    DiscogsReleaseId,
}

/// The ids a release gives.
pub const LOOKUP_IDS: [LookupField; 6] = [
    LookupField::MbAlbumId,
    LookupField::MbReleaseGroupId,
    LookupField::MbAlbumArtistId,
    LookupField::MbReleaseTrackId,
    LookupField::MbRecordingId,
    LookupField::DiscogsReleaseId,
];

const LOOKUP_FIELDS: [LookupField; 14] = [
    LookupField::Title,
    LookupField::Artist,
    LookupField::Album,
    LookupField::AlbumArtist,
    LookupField::TrackNumber,
    LookupField::DiscNumber,
    LookupField::Year,
    LookupField::Genre,
    LookupField::MbAlbumId,
    LookupField::MbReleaseGroupId,
    LookupField::MbAlbumArtistId,
    LookupField::MbReleaseTrackId,
    LookupField::MbRecordingId,
    LookupField::DiscogsReleaseId,
];

/// Whether a field is one of the ids.
pub fn is_lookup_id(field: LookupField) -> bool {
    LOOKUP_IDS.contains(&field)
}

fn slot(metadata: &mut TrackMetadata, field: LookupField) -> &mut String {
    fn id(slot: &mut Option<String>) -> &mut String {
        slot.get_or_insert_with(String::new)
    }
    match field {
        LookupField::Title => &mut metadata.title,
        LookupField::Artist => &mut metadata.artist,
        LookupField::Album => &mut metadata.album,
        LookupField::AlbumArtist => &mut metadata.album_artist,
        LookupField::TrackNumber => &mut metadata.track_number,
        LookupField::DiscNumber => &mut metadata.disc_number,
        LookupField::Year => &mut metadata.year,
        LookupField::Genre => &mut metadata.genre,
        LookupField::MbAlbumId => id(&mut metadata.mb_album_id),
        LookupField::MbReleaseGroupId => id(&mut metadata.mb_release_group_id),
        LookupField::MbAlbumArtistId => id(&mut metadata.mb_album_artist_id),
        LookupField::MbReleaseTrackId => id(&mut metadata.mb_release_track_id),
        LookupField::MbRecordingId => id(&mut metadata.mb_recording_id),
        LookupField::DiscogsReleaseId => id(&mut metadata.discogs_release_id),
    }
}

fn value_of(metadata: &TrackMetadata, field: LookupField) -> &str {
    fn id(slot: &Option<String>) -> &str {
        slot.as_deref().unwrap_or_default()
    }
    match field {
        LookupField::Title => &metadata.title,
        LookupField::Artist => &metadata.artist,
        LookupField::Album => &metadata.album,
        LookupField::AlbumArtist => &metadata.album_artist,
        LookupField::TrackNumber => &metadata.track_number,
        LookupField::DiscNumber => &metadata.disc_number,
        LookupField::Year => &metadata.year,
        LookupField::Genre => &metadata.genre,
        LookupField::MbAlbumId => id(&metadata.mb_album_id),
        LookupField::MbReleaseGroupId => id(&metadata.mb_release_group_id),
        LookupField::MbAlbumArtistId => id(&metadata.mb_album_artist_id),
        LookupField::MbReleaseTrackId => id(&metadata.mb_release_track_id),
        LookupField::MbRecordingId => id(&metadata.mb_recording_id),
        LookupField::DiscogsReleaseId => id(&metadata.discogs_release_id),
    }
}

/// One tag a release would change.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct LookupChange {
    /// The tag.
    pub field: LookupField,
    /// What the file has.
    pub from: String,
    /// What the release says.
    pub to: String,
}

/// What a release would change of one file.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LookupPlan {
    /// The file.
    pub track_id: String,
    /// Its track.
    pub track: Option<ReleaseTrack>,
    /// Its tags that would change.
    pub changes: Vec<LookupChange>,
}

/// Per file, what its tags would become with the release; a file not paired changes nothing.
pub fn lookup_plan<F: LookupFile>(pairs: &[TrackPair<F>], release: &Release) -> Vec<LookupPlan> {
    let mut on_disc: BTreeMap<i64, i64> = BTreeMap::new();
    for track in &release.tracks {
        *on_disc.entry(track.disc).or_default() += 1;
    }
    let musicbrainz = release.source == LookupSource::Musicbrainz;
    pairs
        .iter()
        .map(|TrackPair { file, track, .. }| {
            let Some(track) = track else {
                return LookupPlan {
                    track_id: file.id().into(),
                    track: None,
                    changes: Vec::new(),
                };
            };
            let wanted = |field: LookupField| -> String {
                match field {
                    LookupField::Title => track.title.clone(),
                    LookupField::Artist => track.artist.clone(),
                    LookupField::Album => release.title.clone(),
                    LookupField::AlbumArtist => release.artist.clone(),
                    LookupField::TrackNumber => format!(
                        "{}/{}",
                        track.number,
                        on_disc.get(&track.disc).copied().unwrap_or(track.number)
                    ),
                    LookupField::DiscNumber if release.disc_count > 1 => {
                        format!("{}/{}", track.disc, release.disc_count)
                    }
                    LookupField::DiscNumber => String::new(),
                    LookupField::Year => release.year.clone(),
                    LookupField::Genre => release.genre.clone(),
                    LookupField::MbAlbumId if musicbrainz => release.id.clone(),
                    LookupField::MbReleaseGroupId if musicbrainz => {
                        release.release_group_id.clone().unwrap_or_default()
                    }
                    LookupField::MbAlbumArtistId if musicbrainz => release.artist_id.clone().unwrap_or_default(),
                    LookupField::MbReleaseTrackId => track.release_track_id.clone().unwrap_or_default(),
                    LookupField::MbRecordingId => track.recording_id.clone().unwrap_or_default(),
                    LookupField::DiscogsReleaseId if !musicbrainz => release.id.clone(),
                    _ => String::new(),
                }
            };
            let changes = LOOKUP_FIELDS
                .into_iter()
                .filter_map(|field| {
                    let to = wanted(field).trim_matches(is_space).to_string();
                    let from = value_of(file.metadata(), field).trim_matches(is_space).to_string();
                    (!to.is_empty() && to != from).then_some(LookupChange { field, from, to })
                })
                .collect();
            LookupPlan {
                track_id: file.id().into(),
                track: Some(track.clone()),
                changes,
            }
        })
        .collect()
}

/// MusicBrainz's web service, its JSON.
pub const MUSICBRAINZ: &str = "https://musicbrainz.org/ws/2";

fn phrase(value: &str) -> String {
    format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""))
}

/// The address of MusicBrainz's release search for an album (and its artist, if known).
pub fn music_brainz_search_url(album: &str, artist: &str, limit: f64) -> String {
    let (album, artist) = (album.trim_matches(is_space), artist.trim_matches(is_space));
    let query = [
        (!album.is_empty()).then(|| format!("release:{}", phrase(album))),
        (!artist.is_empty()).then(|| format!("artist:{}", phrase(artist))),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(" AND ");
    format!(
        "{MUSICBRAINZ}/release/?query={}&fmt=json&limit={}",
        encode_uri_component(&query),
        number_text(limit)
    )
}

/// The address of a MusicBrainz release with what `music_brainz_release` reads.
pub fn music_brainz_release_url(id: &str) -> String {
    format!(
        "{MUSICBRAINZ}/release/{}?inc=recordings+artist-credits+release-groups+genres&fmt=json",
        encode_uri_component(id)
    )
}

/// What to look up.
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
pub struct LookupTerms {
    /// The album.
    pub album: String,
    /// Its artist.
    pub artist: String,
}

/// What to look up for the files: the album and artist they share, else the folder's name.
pub fn lookup_terms(files: &[Track]) -> LookupTerms {
    let shared = |read: &dyn Fn(&Track) -> &str| -> String {
        let values: Vec<&str> = files
            .iter()
            .map(|file| read(file).trim_matches(is_space))
            .filter(|value| !value.is_empty())
            .collect();
        let distinct: HashSet<&str> = values.iter().copied().collect();
        if distinct.len() == 1 {
            values[0].into()
        } else {
            String::new()
        }
    };
    let folders: HashSet<&str> = files
        .iter()
        .map(|file| {
            let parts: Vec<&str> = file.relative_path.split('/').collect();
            if parts.len() > 1 { parts[parts.len() - 2] } else { "" }
        })
        .collect();
    let folder = if folders.len() == 1 {
        folders.into_iter().next().unwrap_or_default().to_string()
    } else {
        String::new()
    };
    LookupTerms {
        album: some(shared(&|file| &file.metadata.album)).unwrap_or(folder),
        artist: some(shared(&|file| &file.metadata.album_artist))
            .unwrap_or_else(|| shared(&|file| &file.metadata.artist)),
    }
}

/// A file's tags with the plan's changes of the fields ticked.
pub fn with_changes(metadata: &TrackMetadata, changes: &[LookupChange], fields: &[LookupField]) -> TrackMetadata {
    let mut next = metadata.clone();
    for change in changes.iter().filter(|change| fields.contains(&change.field)) {
        *slot(&mut next, change.field) = change.to.clone();
    }
    next
}

/// The fields some file of the plan would change, in the plan's order.
pub fn changed_fields(plans: &[LookupPlan]) -> Vec<LookupField> {
    let changed: HashSet<LookupField> = plans
        .iter()
        .flat_map(|plan| plan.changes.iter().map(|change| change.field))
        .collect();
    LOOKUP_FIELDS
        .into_iter()
        .filter(|field| changed.contains(field))
        .collect()
}

/// Discogs' API.
pub const DISCOGS: &str = "https://api.discogs.com";

/// The address of Discogs' release search for an album (and its artist, if known).
pub fn discogs_search_url(album: &str, artist: &str, limit: f64) -> String {
    let mut query = vec![("type", "release".to_string())];
    let (album, artist) = (album.trim_matches(is_space), artist.trim_matches(is_space));
    if !album.is_empty() {
        query.push(("release_title", album.into()));
    }
    if !artist.is_empty() {
        query.push(("artist", artist.into()));
    }
    query.push(("per_page", number_text(limit)));
    let query: Vec<String> = query
        .into_iter()
        .map(|(key, value)| format!("{}={}", form_encode(key), form_encode(&value)))
        .collect();
    format!("{DISCOGS}/database/search?{}", query.join("&"))
}

/// The address of a Discogs release.
pub fn discogs_release_url(id: &str) -> String {
    format!("{DISCOGS}/releases/{}", encode_uri_component(id))
}

/// Discogs' header for a personal token; none without one.
pub fn discogs_headers(token: &str) -> BTreeMap<String, String> {
    let token = token.trim_matches(is_space);
    if token.is_empty() {
        BTreeMap::new()
    } else {
        BTreeMap::from([("Authorization".into(), format!("Discogs token={token}"))])
    }
}

/// How long to wait between two requests to a source, in ms.
pub fn pace_of(source: LookupSource, token: &str) -> u32 {
    match source {
        LookupSource::Musicbrainz => 1100,
        LookupSource::Discogs if token.trim_matches(is_space).is_empty() => 2450,
        LookupSource::Discogs => 1050,
    }
}

/// The candidates of several sources in one list: the best fit first, each source's own order
/// among equals, the sources taking turns.
pub fn merge_candidates<T: Clone>(lists: &[Vec<T>], fit: impl Fn(&T) -> f64) -> Vec<T> {
    let mut all: Vec<(&T, usize)> = lists
        .iter()
        .flat_map(|list| list.iter().enumerate().map(|(at, item)| (item, at)))
        .collect();
    all.sort_by(|left, right| {
        fit(right.0)
            .partial_cmp(&fit(left.0))
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(left.1.cmp(&right.1))
    });
    all.into_iter().map(|(item, _)| item.clone()).collect()
}

/// The Cover Art Archive's front picture of a MusicBrainz release.
pub fn cover_art_url(release_id: &str, size: u32) -> String {
    format!(
        "https://coverartarchive.org/release/{}/front-{size}",
        encode_uri_component(release_id)
    )
}

/// Whether a release's cover is offered ticked: only when none of the files has one.
pub fn cover_wanted(files: &[Track]) -> bool {
    files
        .iter()
        .all(|file| file.metadata.cover_data_url.as_deref().is_none_or(str::is_empty))
}

/// A picture's size.
#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
pub struct Size {
    /// Its width.
    pub width: f64,
    /// Its height.
    pub height: f64,
}

/// The side a picture is scaled to, at most `max` on its longer side, never larger than it is.
pub fn scaled_size(width: f64, height: f64, max: f64) -> Size {
    let ratio = (max / width.max(height).max(1.0)).min(1.0);
    Size {
        width: round_half_up(width * ratio).max(1.0),
        height: round_half_up(height * ratio).max(1.0),
    }
}
