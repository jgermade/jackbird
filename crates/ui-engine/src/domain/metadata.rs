//! A track's tags as the editor and the library handle them: empty ones, ones kept before some
//! fields came, and a batch's shared values and merged drafts. From `src/helpers/metadata.ts` (the batch's only here since P3, step 2: `library/dialog.rs`).

use super::types::{TextField, TextField::*, Track, TrackMetadata};
use serde::Serialize;
use serde_json::{Map, Value};
use std::borrow::Borrow;
use std::collections::BTreeMap;

/// The text fields, the six the tags started with first.
pub const TEXT_FIELDS: [TextField; 13] = [
    Title,
    Artist,
    Album,
    Year,
    Genre,
    TrackNumber,
    DiscNumber,
    AlbumArtist,
    Compilation,
    Composer,
    Comment,
    Lyrics,
    Bpm,
];

/// The fields added after the first six: a library read before them does not have them.
pub const LATER_FIELDS: [TextField; 7] = [DiscNumber, AlbumArtist, Compilation, Composer, Comment, Lyrics, Bpm];

/// A field's name, as the tags' JSON has it.
pub fn field_name(field: TextField) -> String {
    serde_json::to_value(field)
        .ok()
        .and_then(|value| value.as_str().map(String::from))
        .unwrap_or_default()
}

/// Metadata with every field empty and no cover.
pub fn empty_metadata() -> TrackMetadata {
    TrackMetadata::default()
}

/// Whether metadata (as kept, its fields as they were written) was read with every field there is
/// now.
pub fn reads_every_field(metadata: &Map<String, Value>) -> bool {
    LATER_FIELDS
        .iter()
        .all(|&field| metadata.get(&field_name(field)).is_some_and(Value::is_string))
}

/// Metadata kept before some fields came, with those empty.
pub fn with_every_field(metadata: &Map<String, Value>) -> TrackMetadata {
    serde_json::from_value(Value::Object(metadata.clone())).unwrap_or_default()
}

/// Whether the tags mark a compilation: iTunes' and Vorbis' "1".
pub fn is_compilation(metadata: &TrackMetadata) -> bool {
    metadata.compilation.trim() == "1"
}

/// The values a set of tracks share, for a batch editor: a field that differs between any two
/// tracks comes back empty (and the cover none).
pub fn compute_common_metadata<T: Borrow<Track>>(tracks: &[T]) -> TrackMetadata {
    let Some((first, rest)) = tracks.split_first() else {
        return empty_metadata();
    };
    let mut result = first.borrow().metadata.clone();
    for track in rest {
        let track = track.borrow();
        for field in TEXT_FIELDS {
            if track.metadata.get(field) != result.get(field) {
                result.get_mut(field).clear();
            }
        }
        if track.metadata.cover_data_url != result.cover_data_url {
            result.cover_data_url = None;
        }
    }
    result
}

/// Which fields differ from the first track's, by name (`coverDataUrl` among them). One track or
/// none varies in nothing.
#[derive(Serialize, Clone, Debug, PartialEq, Eq, Default)]
#[serde(transparent)]
pub struct VariedFields(pub BTreeMap<String, bool>);

impl VariedFields {
    /// Whether a field varied.
    pub fn of(&self, name: &str) -> bool {
        self.0.get(name).copied().unwrap_or(false)
    }
}

/// Which fields differ across a set of tracks.
pub fn get_varied_fields<T: Borrow<Track>>(tracks: &[T]) -> VariedFields {
    let many = tracks.len() > 1;
    let mut varied = BTreeMap::new();
    let first = tracks.first().map(|track| &track.borrow().metadata);
    let cover = many
        && tracks
            .iter()
            .any(|track| Some(&track.borrow().metadata.cover_data_url) != first.map(|first| &first.cover_data_url));
    varied.insert("coverDataUrl".into(), cover);
    for field in TEXT_FIELDS {
        let differs = many
            && tracks
                .iter()
                .any(|track| Some(track.borrow().metadata.get(field)) != first.map(|first| first.get(field)));
        varied.insert(field_name(field), differs);
    }
    VariedFields(varied)
}

/// One track's tags after a batch edit: the draft's, except that a field the selection varied in
/// and the draft left empty keeps the track's own value, unless that field is `confirmed` (the
/// form's "Override" box): then the empty value is written. A varied cover the draft left unset
/// keeps the track's own too. What the form does not hold (the ids) stays as the track has it.
pub fn merge_draft(
    original: &TrackMetadata,
    draft: &TrackMetadata,
    varied: &VariedFields,
    confirmed: &[String],
) -> TrackMetadata {
    let is_confirmed = |name: &str| confirmed.iter().any(|one| one == name);
    let mut merged = original.clone();
    merged.cover_data_url =
        if varied.of("coverDataUrl") && draft.cover_data_url.is_none() && !is_confirmed("coverDataUrl") {
            original.cover_data_url.clone()
        } else {
            draft.cover_data_url.clone()
        };
    for field in TEXT_FIELDS {
        let name = field_name(field);
        let keep = varied.of(&name) && draft.get(field).is_empty() && !is_confirmed(&name);
        *merged.get_mut(field) = if keep { original.get(field) } else { draft.get(field) }.to_string();
    }
    merged
}
