//! A root's duplicates while the interface asks for them (P7 step 4): the domain's rules
//! (`domain::duplicates`, the twin of `src/helpers/duplicates.ts`) over the root's tracks, as the
//! view its dialog draws (`views/duplicates-dialog.html`). Worked out again only when the root's
//! tracks change, or the language its facts are written in.

use super::{Library, Patch};
use crate::domain::duplicates::{DuplicateGroup, best_of, find_duplicates, kept_of};
use crate::domain::format::{AudioLine, audio_line, format_bytes};
use crate::domain::types::Track;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// A song of a group of copies.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct DuplicateCopy {
    /// Its track.
    pub id: String,
    /// Where it is in the root.
    pub path: String,
    /// Its format, rates and length, then its size: what "best" is told by ("MP3 · 320 kbps ·
    /// 44.1 kHz · 3:17 · 7.52 MB").
    pub facts: String,
    /// It has a cover.
    pub cover: bool,
}

/// A group of copies, as the dialog lists it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct DuplicateSet {
    /// `audio:<checksum>` or `song:<key>`.
    pub key: String,
    /// Its first song's title (or file name).
    pub title: String,
    /// Its first song's artist.
    pub artist: String,
    /// Its songs, in path order.
    pub copies: Vec<DuplicateCopy>,
    /// The one the rules point to: of exact copies, the one kept; of probable ones, the best in
    /// quality (none of those is chosen by itself).
    pub chosen: String,
}

/// A root's duplicates.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct DuplicatesView {
    /// The root.
    pub root: String,
    /// The same audio, whatever their names, tags or covers.
    pub exact: Vec<DuplicateSet>,
    /// The same artist and title, the audio not the same.
    pub probable: Vec<DuplicateSet>,
    /// Songs whose audio is not summed yet: their copies are not found until it is.
    pub unchecked: u32,
}

/// Whose duplicates are asked for, and what they were last worked out from (the root, its
/// tracks' revision, the language).
#[derive(Default)]
pub(super) struct Asked {
    root: Option<String>,
    from: Option<(String, u64, String)>,
}

/// A song's facts as the page writes them: its audio's line (its extension as its format) and its
/// size.
fn facts_of(track: &Track, language: &str) -> String {
    let format = track.name.rsplit('.').next().unwrap_or_default().to_uppercase();
    let audio = track.audio.as_ref().map(|audio| AudioLine {
        duration_ms: audio.duration_ms,
        bitrate: audio.bitrate,
        sample_rate: audio.sample_rate,
        bits: audio.bits,
        vbr: audio.vbr,
    });
    [audio_line(audio.as_ref(), &format, language), format_bytes(track.size)].join(" · ")
}

impl Library {
    /// A root's duplicates asked for, or no longer (the dialog closed).
    pub(super) fn ask_duplicates(&mut self, root: Option<String>) {
        self.duplicates = Asked { root, from: None };
    }

    /// The duplicates' patch, while asked for, when what they come from changed.
    pub(super) fn duplicates_patch(&mut self) -> Option<Patch> {
        let id = self.duplicates.root.clone()?;
        let from = (id.clone(), self.tracks_rev, self.prefs.now.language.clone());
        if self.duplicates.from.as_ref() == Some(&from) {
            return None;
        }
        self.duplicates.from = Some(from);
        Some(Patch::Duplicates(Box::new(self.duplicates_view(&id))))
    }

    fn duplicates_view(&self, id: &str) -> DuplicatesView {
        let Some(root) = self.root(id) else {
            return DuplicatesView {
                root: id.into(),
                ..DuplicatesView::default()
            };
        };
        let all = &root.tracks;
        let collator = self.collator.as_ref();
        let language = self.prefs.now.language.as_str();
        let by_id: HashMap<&str, &Track> = all.iter().map(|track| (track.id.as_str(), track)).collect();
        let set = |group: &DuplicateGroup, exact: bool| -> Option<DuplicateSet> {
            let members: Vec<&Track> = group
                .track_ids
                .iter()
                .filter_map(|id| by_id.get(id.as_str()).copied())
                .collect();
            if members.is_empty() {
                return None;
            }
            let chosen = if exact {
                kept_of(&members, all, collator)
            } else {
                best_of(&members, collator)
            };
            Some(DuplicateSet {
                key: group.key.clone(),
                title: group.title.clone(),
                artist: group.artist.clone(),
                chosen: chosen.id.clone(),
                copies: members
                    .iter()
                    .map(|track| DuplicateCopy {
                        id: track.id.clone(),
                        path: track.relative_path.clone(),
                        facts: facts_of(track, language),
                        cover: track
                            .metadata
                            .cover_data_url
                            .as_deref()
                            .is_some_and(|cover| !cover.is_empty()),
                    })
                    .collect(),
            })
        };
        let found = find_duplicates(all, collator);
        DuplicatesView {
            root: id.into(),
            exact: found.exact.iter().filter_map(|group| set(group, true)).collect(),
            probable: found.probable.iter().filter_map(|group| set(group, false)).collect(),
            unchecked: all
                .iter()
                .filter(|track| track.audio_checksum.as_deref().is_none_or(str::is_empty))
                .count() as u32,
        }
    }
}
