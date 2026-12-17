//! The classifier (RECORD/2026-12-15.song-classification.WIP.md, 1d): once the root in front has
//! its checksums (the verifier is past them), its songs are classified once a session, where its
//! host can (a folder of the desktop app or of a phone, written to: [`classifiable`]). The host
//! analyses those `.meta/analysis/` has no analysis of, fills the tags they lack and answers in
//! batches: each song's [`Classification`], and the songs whose tags it wrote, read again.
//!
//! Each batch is applied to the root as it is then: a song's classification set on its track, a
//! song written recorded as the verifier records one read again (`apply_verification`), unless a
//! save is under way (it is read again next time). `.meta/` is written at the end when a song was.
//! A run goes on when another root comes in front; it is dropped when its root closes.

use super::{Caps, Effect, Inspection, Kind, Library, Outcome, Progress, Request};
use crate::domain::snapshot::{ChangedFile, Verification, apply_verification, checksum_of};
use crate::domain::types::Classification;
use serde::{Deserialize, Serialize};

/// A song to classify.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ToClassify {
    /// Its path in the root.
    pub path: String,
    /// Its audio's checksum: the mirror keeps it by it.
    pub audio_checksum: String,
}

/// A song classified.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ClassifiedFound {
    /// Its path in the root.
    pub path: String,
    /// How it is classified.
    pub classification: Classification,
    /// When its tags were written: the file as it is now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tagged: Option<Inspection>,
}

/// A run on a root.
pub(super) struct Run {
    id: u64,
    root: String,
    /// How many songs' tags were recorded as written.
    tagged: u32,
}

/// Whether a root's host classifies its songs: one that works out checksums in bulk (a folder of
/// the desktop app, of a phone), written to, and none of a server's, an iPod's or the family's.
pub(super) fn classifiable(caps: &Caps) -> bool {
    caps.sums && !caps.read_only && !caps.ipod && !caps.listed && !caps.family && !caps.shared
}

impl Library {
    /// Starts a run on the root in front once its checksums are settled, if it has not been
    /// classified since it was read; drops a run whose root has closed.
    pub(super) fn check_classifier(&mut self, requests: &mut Vec<Request>) {
        if let Some(run) = &self.classifier {
            if self.root(&run.root).is_some() {
                return;
            }
            self.classifier = None;
        }
        let Some(root) = self.active_ready() else { return };
        if !classifiable(&root.caps) || self.classified.contains(&(root.id.clone(), root.generation)) {
            return;
        }
        let id = root.id.clone();
        if !self.sums_settled(&id) {
            return;
        }
        let songs: Vec<ToClassify> = root
            .tracks
            .iter()
            .filter_map(|track| {
                let audio_checksum = track.audio_checksum.clone().filter(|sum| !sum.is_empty())?;
                Some(ToClassify {
                    path: track.relative_path.clone(),
                    audio_checksum,
                })
            })
            .collect();
        self.classified.insert((id.clone(), root.generation));
        if songs.is_empty() {
            return;
        }
        let total = songs.len() as u32;
        if let Some(root) = self.root_mut(&id) {
            root.classifying = Some(Progress { done: 0, total });
        }
        self.next_run += 1;
        let run = self.next_run;
        self.classifier = Some(Run {
            id: run,
            root: id.clone(),
            tagged: 0,
        });
        self.ask(
            &id,
            Kind::Classify { run },
            Effect::Classify {
                root: id.clone(),
                songs,
            },
            requests,
        );
    }

    /// A batch of the classifier's: dropped when its run has ended.
    pub(super) fn classifier_done(&mut self, run: u64, outcome: Outcome, requests: &mut Vec<Request>) {
        let Some(current) = &self.classifier else { return };
        if current.id != run {
            return;
        }
        let root_id = current.root.clone();
        let (done, songs) = match outcome {
            Outcome::Classified { done, songs, unread } => {
                // How far: the songs classified, and those that could not be.
                let more = (songs.len() + unread.len()) as u32;
                if let Some(root) = self.root_mut(&root_id)
                    && let Some(progress) = &mut root.classifying
                {
                    progress.done = (progress.done + more).min(progress.total);
                }
                (done, songs)
            }
            // The host could not: this root waits for the next session.
            _ => (true, Vec::new()),
        };
        let saving = self.busy();
        let now_iso = self.now_iso();
        let mut tagged = 0;
        if let Some(root) = self.roots.iter_mut().find(|root| root.id == root_id) {
            let mut touched = Vec::new();
            for song in songs {
                let Some(track) = root.tracks.iter_mut().find(|track| track.relative_path == song.path) else {
                    continue;
                };
                let id = track.id.clone();
                if track.classification.as_ref() != Some(&song.classification) {
                    track.classification = Some(song.classification);
                    touched.push(id.clone());
                }
                let Some(found) = song.tagged.filter(|_| !saving) else {
                    continue;
                };
                let read_from = checksum_of(track).to_string();
                let known = track.last_modified;
                let verification = Verification {
                    full_checksum: found.full_checksum,
                    audio_checksum: found.audio_checksum,
                    file: found.metadata.map(|metadata| ChangedFile {
                        metadata,
                        size: found.size,
                        last_modified: found.last_modified.or(known),
                    }),
                };
                if let Some(recorded) =
                    apply_verification(&root.tracks, &root.snapshot, &id, &read_from, &verification, &now_iso)
                {
                    // The classification stays with the track read again.
                    let classification = root
                        .tracks
                        .iter()
                        .find(|track| track.id == id)
                        .and_then(|track| track.classification.clone());
                    root.tracks = recorded.tracks;
                    if let Some(track) = root.tracks.iter_mut().find(|track| track.id == id) {
                        track.classification = classification;
                    }
                    root.snapshot = recorded.meta_snapshot;
                    touched.push(id);
                    tagged += 1;
                }
            }
            root.touch(&touched);
        }
        if let Some(run) = &mut self.classifier {
            run.tagged += tagged;
        }
        if !done {
            return;
        }
        let written = self.classifier.take().map_or(0, |run| run.tagged);
        if let Some(root) = self.root_mut(&root_id) {
            root.classifying = None;
        }
        if written > 0 {
            self.write_meta(&root_id, requests);
        }
    }
}
