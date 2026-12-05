//! Tags written (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, P3, step 1): a save is a job of
//! the engine's, from `saveMetadata` (`src/lib/editor.ts`). Each file in turn gets its new tags
//! (`SaveTags`, the host's), with jackbird's own track id the first time; each one written goes into
//! the root and its record at once, and `.meta/` is written once at the end. The first refusal
//! stops it, and says which file and why; one someone else saved meanwhile (`stale`, the family
//! library's) is read again and shown as it is now. One save runs at a time, and the verifier
//! records nothing while it does.
//!
//! The page that started a job waits for its end (`Patch::JobDone`); while it runs, which file is
//! being written goes out as `Patch::Writing`.

use super::{Effect, Inspection, Kind, Library, Notice, Outcome, Patch, Request};
use crate::domain::track_id::{new_track_id, with_track_id};
use crate::domain::types::{MetaRecord, TrackMetadata};
use crate::wire::Text;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

/// Whose tags a save changes in the family library: everyone's (an editor's) or one's own version.
/// Elsewhere it is always the file's.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Scope {
    /// The file's, for everyone.
    #[default]
    Family,
    /// One's own version.
    Mine,
}

/// A track and the tags it is to have.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SaveItem {
    /// The track's id.
    pub track: String,
    /// Its tags as they are to be.
    pub metadata: TrackMetadata,
}

/// Which file is being written: the `at`-th (from 1) of `total`; `total` 0 when none is.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Writing {
    /// Which, from 1.
    pub at: u32,
    /// Of how many.
    pub total: u32,
    /// Its file's name.
    pub name: String,
}

/// The tag errors the catalogues explain (`tags.error.*`); another is said as it came.
const TAG_ERRORS: [&str; 10] = [
    "not-supported",
    "stale",
    "unreadable",
    "invalid-year",
    "id3v22",
    "too-large",
    "refused-fields",
    "refused-audio",
    "refused-kept",
    "engine-failed",
];

struct Item {
    track: String,
    name: String,
    path: String,
    previous: TrackMetadata,
    metadata: TrackMetadata,
    expected: Option<String>,
}

/// A save under way.
pub(super) struct Job {
    id: u64,
    pub(super) root: String,
    scope: Scope,
    items: VecDeque<Item>,
    current: Option<Item>,
    total: u32,
    /// The first file's name, said when it is the only one.
    first: String,
    saved: u32,
    /// What went wrong, once something did.
    error: Option<Text>,
    stale: bool,
    /// `.meta/` being written, the job's last step.
    flushing: bool,
}

impl Library {
    /// Whether tags are being written: the verifier records nothing meanwhile.
    pub(super) fn busy(&self) -> bool {
        self.saving || self.save.is_some() || self.renaming() || self.deleting()
    }

    /// A save asked for: refused (ended at once, not well) while another runs.
    pub(super) fn save_tags(
        &mut self,
        id: u64,
        root: &str,
        items: Vec<SaveItem>,
        scope: Scope,
        requests: &mut Vec<Request>,
    ) {
        let busy = self.save.is_some() || self.renaming() || self.deleting();
        let Some(found) = self.root(root).filter(|_| !busy) else {
            self.events.push(Patch::JobDone {
                job: id,
                ok: false,
                stale: false,
            });
            return;
        };
        let family = found.caps.family;
        // One's own version of a family library's song is no file's: it gets no id of jackbird's.
        let own = family && scope == Scope::Mine;
        let mut queue = VecDeque::new();
        for item in items {
            let Some(track) = found.tracks.iter().find(|track| track.id == item.track) else {
                continue;
            };
            let mut metadata = item.metadata;
            if !own {
                let given = metadata.jackbird_track_id.as_deref();
                let current = track.metadata.jackbird_track_id.as_deref();
                let id = with_track_id(given, current, || new_track_id(|bytes| self.clock.random(bytes)));
                metadata.jackbird_track_id = Some(id);
            }
            queue.push_back(Item {
                track: track.id.clone(),
                name: track.name.clone(),
                path: track.relative_path.clone(),
                previous: track.metadata.clone(),
                metadata,
                // In the family library the version read goes with it: a song changed since is refused.
                expected: if family { track.full_checksum.clone() } else { None },
            });
        }
        if queue.is_empty() {
            self.events.push(Patch::JobDone {
                job: id,
                ok: false,
                stale: false,
            });
            return;
        }
        self.notice = Notice::default();
        self.save = Some(Job {
            id,
            root: root.into(),
            scope,
            total: queue.len() as u32,
            first: queue.front().map(|item| item.name.clone()).unwrap_or_default(),
            items: queue,
            current: None,
            saved: 0,
            error: None,
            stale: false,
            flushing: false,
        });
        self.save_next(requests);
    }

    /// The next file written, or the job ended.
    fn save_next(&mut self, requests: &mut Vec<Request>) {
        let Some(job) = self.save.as_mut() else { return };
        let Some(item) = job.items.pop_front() else {
            return self.save_end(requests);
        };
        self.writing = Writing {
            at: job.total - job.items.len() as u32,
            total: job.total,
            name: item.name.clone(),
        };
        let root = job.root.clone();
        let effect = Effect::SaveTags {
            root: root.clone(),
            path: item.path.clone(),
            previous: item.previous.clone(),
            metadata: item.metadata.clone(),
            scope: job.scope,
            expected: item.expected.clone(),
        };
        job.current = Some(item);
        self.ask(&root, Kind::Save, effect, requests);
    }

    /// A file written, or not.
    pub(super) fn saved(&mut self, outcome: Outcome, requests: &mut Vec<Request>) {
        let now = self.now();
        let now_iso = self.now_iso();
        let Some(job) = self.save.as_mut() else { return };
        let Some(item) = job.current.take() else { return };
        match outcome {
            Outcome::Saved { inspection } => {
                job.saved += 1;
                let root_id = job.root.clone();
                self.indexes.remove(&root_id);
                if let Some(root) = self.root_mut(&root_id) {
                    record_saved(root, &item, inspection, now, now_iso);
                }
                self.save_next(requests);
            }
            Outcome::Failed { code, message } => {
                let reason = if TAG_ERRORS.contains(&code.as_str()) {
                    Text::new(&format!("tags.error.{code}")).with("year", &item.metadata.year)
                } else {
                    Text::plain(&message)
                };
                job.error = Some(
                    if job.saved > 0 {
                        Text::counted("message.saveFailedAfter", job.saved)
                    } else {
                        Text::new("message.saveFailedFor")
                    }
                    .with("name", &item.name)
                    .with_text("reason", reason),
                );
                job.items.clear();
                if code == "stale" {
                    job.stale = true;
                    let root = job.root.clone();
                    let effect = Effect::Inspect {
                        root: root.clone(),
                        path: item.path.clone(),
                        known: None,
                    };
                    job.current = Some(item);
                    self.ask(&root, Kind::Reread, effect, requests);
                } else {
                    self.save_end(requests);
                }
            }
            _ => self.save_next(requests),
        }
    }

    /// A song saved by someone else meanwhile, read again: shown as it is now.
    pub(super) fn reread(&mut self, outcome: Outcome, requests: &mut Vec<Request>) {
        let Some(job) = self.save.as_mut() else { return };
        let item = job.current.take();
        let root_id = job.root.clone();
        if let (Some(item), Outcome::Inspected { inspection }) = (item, outcome) {
            self.indexes.remove(&root_id);
            if let (Some(root), Some(metadata)) = (self.root_mut(&root_id), inspection.metadata) {
                if let Some(track) = root.tracks.iter_mut().find(|track| track.id == item.track) {
                    track.metadata = metadata;
                    track.checksum = inspection.full_checksum.clone();
                    track.full_checksum = Some(inspection.full_checksum);
                    track.audio_checksum = Some(inspection.audio_checksum);
                }
                root.touch([&item.track]);
            }
        }
        self.save_end(requests);
    }

    /// The files written: `.meta/` once, if any was, then the end.
    fn save_end(&mut self, requests: &mut Vec<Request>) {
        self.writing = Writing::default();
        let Some(job) = self.save.as_mut() else { return };
        if job.saved > 0 && !job.flushing {
            job.flushing = true;
            let root = job.root.clone();
            return self.write_meta(&root, requests);
        }
        self.save_done(None);
    }

    /// A root's `.meta/` written (or not, `failed`): the save waiting for it ends.
    pub(super) fn meta_written(&mut self, root: &str, failed: Option<String>) {
        if self.save.as_ref().is_some_and(|job| job.flushing && job.root == root) {
            self.save_done(failed);
        }
    }

    /// The save's root closed: the job ends there, not well.
    pub(super) fn save_closed(&mut self) {
        self.writing = Writing::default();
        if let Some(job) = self.save.take() {
            self.events.push(Patch::JobDone {
                job: job.id,
                ok: false,
                stale: false,
            });
        }
    }

    fn save_done(&mut self, failed: Option<String>) {
        let Some(job) = self.save.take() else { return };
        let ok = job.error.is_none() && failed.is_none();
        if let Some(error) = job.error {
            self.notice.error = Some(error);
        } else if let Some(message) = failed {
            self.notice.error = Some(Text::plain(&message));
        } else {
            let target = match job.total {
                1 => Text::plain(&job.first),
                n => Text::counted("tracks.count", n),
            };
            self.notice.info = Some(Text::new("message.saved").with_text("target", target));
        }
        self.dialog_saved(job.id, ok, job.stale);
        self.events.push(Patch::JobDone {
            job: job.id,
            ok,
            stale: job.stale,
        });
    }
}

/// A file written: its track and its record as they are now.
fn record_saved(root: &mut super::Root, item: &Item, written: Inspection, now: f64, now_iso: String) {
    let full = written.full_checksum;
    // The date the disk gave the file, which the next load compares with: one of our own would
    // make it read every edited file again.
    let last_modified = written.last_modified.unwrap_or(now);
    let Some(track) = root.tracks.iter_mut().find(|track| track.id == item.track) else {
        return;
    };
    track.checksum = full.clone();
    track.full_checksum = Some(full.clone());
    track.audio_checksum = Some(written.audio_checksum.clone());
    track.size = written.size;
    track.last_modified = Some(last_modified);
    track.last_verified_at = Some(now_iso.clone());
    track.metadata = item.metadata.clone();
    // Its audio, unchanged by a tag's write, kept in the record (none there would read it again).
    let record = MetaRecord {
        checksum: full.clone(),
        full_checksum: Some(full),
        audio_checksum: Some(written.audio_checksum),
        size: Some(written.size),
        last_modified: Some(last_modified),
        last_verified_at: Some(now_iso.clone()),
        metadata: item.metadata.clone(),
        audio: Some(track.audio.clone()),
        updated_at: now_iso,
    };
    let path = item.path.clone();
    let id = item.track.clone();
    root.snapshot.tracks.set(&path, record);
    root.touch([&id]);
}
