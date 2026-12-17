//! The background verifier (P2, step 5): a while after a root comes in front with its tags read,
//! the checksums missing are worked out in bulk where its source can, then the tracks whose
//! checksums are missing or more than a day old are read again one at a time, a pause before each,
//! and what is found recorded in the library and in `.meta/`. From `src/lib/verifier.ts`.
//!
//! It never works from what it saw when the run started: each result is applied to the root as it
//! is then, and dropped when something else recorded the track meanwhile (`apply_verification`,
//! `apply_sums`); while a save is under way (`saving`, the editor's) nothing is applied, and a track
//! read meanwhile is read again. A run ends when the root in front, or whether it is ready, changes:
//! its outcomes are then dropped.

use super::{Effect, Inspection, Kind, Library, Request};
use crate::domain::snapshot::{ChangedFile, Sums, Verification, apply_sums, apply_verification, checksum_of};
use crate::domain::tracks::tracks_to_verify;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// How long after a root is ready the verifier starts.
const START_AFTER_MS: f64 = 3000.0;
/// How long, where the source works out checksums in bulk and some are missing (a folder just read).
const BULK_AFTER_MS: f64 = 300.0;
/// The pause before each track, so the verifier stays in the background.
const PAUSE_MS: f64 = 300.0;
/// `.meta/` is written every this many tracks, and at the end.
const WRITE_EVERY: u32 = 10;
/// How many times a track is read again because a save started while it was read.
const RETRIES: u32 = 3;
/// How often the sums found in bulk are applied (each lays the library out again).
const SUMS_EVERY_MS: f64 = 1000.0;

/// One file's checksums found in bulk.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SumFound {
    /// The file.
    pub path: String,
    /// Its size.
    pub size: f64,
    /// Its date.
    pub last_modified: f64,
    /// Its whole file's checksum.
    pub full_checksum: String,
    /// Its audio's.
    pub audio_checksum: String,
}

/// What a verifier's request is waited for.
#[derive(Clone, Debug)]
pub(super) enum Step {
    /// A pause.
    Wait,
    /// The checksums in bulk.
    Sums,
    /// One track read again, its checksum then.
    Inspect { track: String, read_from: String },
}

enum Phase {
    /// The first pause.
    Starting,
    /// The checksums in bulk: those found not applied yet, how many applied, when last.
    Sums {
        read_from: HashMap<String, String>,
        pending: Vec<Sums>,
        applied: usize,
        applied_at: f64,
    },
    /// One at a time.
    One {
        ids: Vec<String>,
        index: usize,
        retries: u32,
        verified: u32,
    },
    /// Nothing left: until the root in front changes.
    Done,
}

/// A run on the root in front.
pub(super) struct Run {
    id: u64,
    root: String,
    phase: Phase,
}

impl Library {
    /// Starts a run when the root in front becomes ready (in front, its tags read, some tracks, not
    /// an iPod's: reading every file over USB would take long), and ends the one under way when
    /// that changes.
    pub(super) fn check_verifier(&mut self, requests: &mut Vec<Request>) {
        let ready = self.active_ready().map(|root| {
            (
                root.id.clone(),
                root.caps.sums && root.tracks.iter().any(|track| checksum_of(track).is_empty()),
            )
        });
        let running = self.verifier.as_ref().map(|run| run.root.as_str());
        if ready.as_ref().map(|(id, _)| id.as_str()) == running {
            return;
        }
        self.verifier = None;
        let Some((root, bulk)) = ready else { return };
        self.next_run += 1;
        self.verifier = Some(Run {
            id: self.next_run,
            root,
            phase: Phase::Starting,
        });
        self.pause(if bulk { BULK_AFTER_MS } else { START_AFTER_MS }, requests);
    }

    /// Whether the verifier has the checksums of this root (in front) worked out in bulk, or had
    /// none to work out: it is past them.
    pub(super) fn sums_settled(&self, root: &str) -> bool {
        self.verifier
            .as_ref()
            .is_some_and(|run| run.root == root && matches!(run.phase, Phase::One { .. } | Phase::Done))
    }

    pub(super) fn active_ready(&self) -> Option<&super::Root> {
        let root = self.active.as_deref().and_then(|id| self.root(id))?;
        (!root.loading && !root.tracks.is_empty() && !root.caps.ipod).then_some(root)
    }

    fn run_step(&mut self, step: Step, effect: Effect, requests: &mut Vec<Request>) {
        let Some(run) = &self.verifier else { return };
        let (root, run) = (run.root.clone(), run.id);
        self.ask(&root, Kind::Verify { run, step }, effect, requests);
    }

    fn pause(&mut self, ms: f64, requests: &mut Vec<Request>) {
        let Some(run) = &self.verifier else { return };
        let root = run.root.clone();
        self.run_step(Step::Wait, Effect::Wait { root, ms }, requests);
    }

    /// A verifier's outcome: dropped when its run has ended.
    pub(super) fn verifier_done(&mut self, run: u64, step: Step, outcome: super::Outcome, requests: &mut Vec<Request>) {
        if self.verifier.as_ref().is_none_or(|current| current.id != run) {
            return;
        }
        match (step, outcome) {
            (Step::Wait, _) => self.verify_next(requests),
            (Step::Sums, super::Outcome::Sums { done, sums, .. }) => self.summed(done, sums, requests),
            (Step::Sums, _) => self.summed(true, Vec::new(), requests),
            (Step::Inspect { track, read_from }, super::Outcome::Inspected { inspection }) => {
                self.verified(&track, &read_from, Some(inspection), requests)
            }
            (Step::Inspect { track, read_from }, _) => self.verified(&track, &read_from, None, requests),
        }
    }

    /// After a pause: the bulk pass (first), or the next track.
    fn verify_next(&mut self, requests: &mut Vec<Request>) {
        let Some(run) = &self.verifier else { return };
        let Some(root) = self.root(&run.root) else { return };
        match &run.phase {
            Phase::Starting => {
                let missing: Vec<&super::Track> = root
                    .tracks
                    .iter()
                    .filter(|track| checksum_of(track).is_empty())
                    .collect();
                if !root.caps.sums || missing.is_empty() {
                    return self.one_by_one(requests);
                }
                let read_from = missing
                    .iter()
                    .map(|track| (track.relative_path.clone(), checksum_of(track).to_string()))
                    .collect();
                let paths = missing.iter().map(|track| track.relative_path.clone()).collect();
                let root = root.id.clone();
                let now = self.now();
                if let Some(run) = &mut self.verifier {
                    run.phase = Phase::Sums {
                        read_from,
                        pending: Vec::new(),
                        applied: 0,
                        applied_at: now,
                    };
                }
                self.run_step(Step::Sums, Effect::Sums { root, paths }, requests);
            }
            Phase::One { ids, index, .. } => {
                let Some(id) = ids.get(*index) else {
                    return self.verify_end(requests);
                };
                // Not while a save is under way.
                if self.busy() {
                    return self.pause(PAUSE_MS, requests);
                }
                let Some(track) = root.tracks.iter().find(|track| &track.id == id) else {
                    return self.verified(&id.clone(), "", None, requests);
                };
                let read_from = checksum_of(track).to_string();
                let effect = Effect::Inspect {
                    root: root.id.clone(),
                    path: track.relative_path.clone(),
                    known: (!read_from.is_empty()).then(|| read_from.clone()),
                };
                let step = Step::Inspect {
                    track: track.id.clone(),
                    read_from,
                };
                self.run_step(step, effect, requests);
            }
            Phase::Sums { .. } | Phase::Done => {}
        }
    }

    /// The tracks to read again, one at a time, from the root as it is now.
    fn one_by_one(&mut self, requests: &mut Vec<Request>) {
        let now = self.now();
        let Some(run) = &mut self.verifier else { return };
        let ids = self
            .roots
            .iter()
            .find(|root| root.id == run.root)
            .map(|root| {
                tracks_to_verify(&root.tracks, now)
                    .into_iter()
                    .map(|track| track.id)
                    .collect()
            })
            .unwrap_or_default();
        run.phase = Phase::One {
            ids,
            index: 0,
            retries: 0,
            verified: 0,
        };
        self.pause(PAUSE_MS, requests);
    }

    /// A batch of the checksums in bulk: applied a few times a second (not while a save is under
    /// way: those wait for the next), `.meta/` written at the end if any were.
    fn summed(&mut self, done: bool, sums: Vec<SumFound>, requests: &mut Vec<Request>) {
        let now = self.now();
        let now_iso = self.now_iso();
        let saving = self.busy();
        let Some(run) = &mut self.verifier else { return };
        let Phase::Sums {
            read_from,
            pending,
            applied: _,
            applied_at,
        } = &mut run.phase
        else {
            return;
        };
        for sum in sums {
            pending.push(Sums {
                read_from: read_from.get(&sum.path).cloned().unwrap_or_default(),
                track_id: sum.path,
                full_checksum: sum.full_checksum,
                audio_checksum: sum.audio_checksum,
                size: sum.size,
                last_modified: sum.last_modified,
            });
        }
        let root_id = run.root.clone();
        if (done || now - *applied_at >= SUMS_EVERY_MS) && !saving && !pending.is_empty() {
            *applied_at = now;
            let batch = std::mem::take(pending);
            if let Some(root) = self.roots.iter_mut().find(|root| root.id == root_id)
                && let Some(summed) = apply_sums(&root.tracks, &root.snapshot, &batch, &now_iso)
            {
                root.tracks = summed.root.tracks;
                root.snapshot = summed.root.meta_snapshot;
                root.touch(&summed.applied);
                if let Some(Run {
                    phase: Phase::Sums { applied, .. },
                    ..
                }) = &mut self.verifier
                {
                    *applied += summed.applied.len();
                }
            }
        }
        if !done {
            return;
        }
        let any = matches!(&self.verifier, Some(Run { phase: Phase::Sums { applied, .. }, .. }) if *applied > 0);
        if any {
            self.write_meta(&root_id, requests);
        }
        self.one_by_one(requests);
    }

    /// One track read again: recorded unless a save started meanwhile (it is read again, up to
    /// three times) or something else recorded it since it was read.
    fn verified(&mut self, track: &str, read_from: &str, found: Option<Inspection>, requests: &mut Vec<Request>) {
        let saving = self.busy();
        let now_iso = self.now_iso();
        let Some(run) = &mut self.verifier else { return };
        let Phase::One {
            ids, index, retries, ..
        } = &mut run.phase
        else {
            return;
        };
        if found.is_some() && saving && *retries < RETRIES {
            *retries += 1;
            return self.pause(PAUSE_MS, requests);
        }
        *index += 1;
        *retries = 0;
        let last = *index >= ids.len();
        let root_id = run.root.clone();
        let mut write = false;
        if let Some(found) = found.filter(|_| !saving)
            && let Some(root) = self.roots.iter_mut().find(|root| root.id == root_id)
        {
            let known = root
                .tracks
                .iter()
                .find(|item| item.id == track)
                .and_then(|item| item.last_modified);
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
                apply_verification(&root.tracks, &root.snapshot, track, read_from, &verification, &now_iso)
            {
                root.tracks = recorded.tracks;
                root.snapshot = recorded.meta_snapshot;
                root.touch([&track.to_string()]);
                if let Some(Run {
                    phase: Phase::One { verified, .. },
                    ..
                }) = &mut self.verifier
                {
                    *verified += 1;
                    write = *verified % WRITE_EVERY == 0;
                }
            }
        }
        if write {
            self.write_meta(&root_id, requests);
        }
        if last {
            self.verify_end(requests);
        } else {
            self.pause(PAUSE_MS, requests);
        }
    }

    /// Every track gone through: `.meta/` written if any was recorded.
    fn verify_end(&mut self, requests: &mut Vec<Request>) {
        let Some(run) = &mut self.verifier else { return };
        let verified = match run.phase {
            Phase::One { verified, .. } => verified,
            _ => 0,
        };
        run.phase = Phase::Done;
        let root = run.root.clone();
        if verified > 0 {
            self.write_meta(&root, requests);
        }
    }
}
