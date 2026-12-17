//! Renaming (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, P3, step 3), from
//! `src/lib/rename.ts`: the selection dialog's Rename tab. The pattern and the way it is used are
//! the interface's to keep (as preferences are) and the engine's to use. Its plan (`plan_renames`,
//! `plan_reads`) is a view model, worked out while the tab shows.
//!
//! Renaming is a job: each file in turn, its new name checked free on disk first (`Stat`, which
//! may find a file the library does not list), the folder the pattern names made (`Mkdir`), then
//! moved (`Rename`). The first failure stops it and says which file and why; those done stay done.
//! The moves run in an order that frees each name before it is taken (`order_renames`): files can
//! swap names, one of a ring put aside under a passing name. The last renaming can be undone
//! (`UndoRename`): the same job, each file back to its name, while the root is open.
//! Then the root follows at once: its tracks, records, selection and current row, and the dialog's
//! tracks, and the root's playlists, each written (step 4). The queue and the player follow through
//! [`Patch::Renamed`] (P4 moves them), and `.meta/` is written. "Name → tags" is step 1's save.

use super::{Effect, Kind, Library, Notice, Outcome, Patch, PreferencesChange, Request, Track, Writing};
use crate::domain::rename::{
    ReadPlan, ReadStatus, RenamePlan, RenameStatus, compose_moves, fill_pattern, order_renames, pattern_reader,
    plan_reads, plan_renames, read_subject,
};
use crate::wire::Text;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};

/// Which way the Rename tab works.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Direction {
    /// The tags give the file's name.
    #[default]
    ToName,
    /// The name (and its folders) gives the tags.
    FromName,
    /// A database gives them (lookup, step 7).
    Lookup,
}

/// The Rename tab as the interface draws it, while it shows (else empty). The pattern is the
/// interface's: what is typed is not sent back.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RenameView {
    /// What renaming each track would do (the tags give the name).
    pub plans: Vec<RenamePlan>,
    /// What reading each track's name would set (the name gives the tags).
    pub reads: Vec<ReadPlan>,
    /// The fields the pattern reads, once each, in order: the reading's columns.
    pub fields: Vec<String>,
    /// The renaming can run: something to rename, no name clashing or empty.
    pub runnable: bool,
    /// How many files it renames.
    pub count: u32,
    /// How many tracks reading their names changes.
    pub read_count: u32,
    /// Examples from the first track: what two patterns name it, or what a pattern reads of it.
    pub example: Option<Text>,
    /// How many files the last renaming moved, which `UndoRename` puts back (0: none to undo).
    /// Told whether the tab shows or not.
    pub undo: u32,
}

/// A file renamed: its path before and after.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Moved {
    /// Its path before.
    pub from: String,
    /// And now.
    pub to: String,
}

/// Where a file's renaming is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Step {
    /// Its new name looked for on disk.
    Stat,
    /// The folder the pattern names made.
    Mkdir,
    /// Moved.
    Move,
}

/// A renaming under way.
pub(super) struct Job {
    id: u64,
    pub(super) root: String,
    /// The moves left, in the order that frees each name first (some to a name aside).
    items: VecDeque<Moved>,
    current: Option<Moved>,
    total: u32,
    /// Each move made, those aside included.
    done: Vec<Moved>,
    error: Option<Text>,
    /// `.meta/` being written, the job's last step.
    flushing: bool,
    /// It undoes the last renaming.
    undoing: bool,
}

/// The last renaming, while it can be undone: its root and each file's move, first place to last.
pub(super) struct Last {
    pub(super) root: String,
    moved: Vec<Moved>,
}

/// The tab's state.
pub(super) struct Renamer {
    pub(super) pattern: String,
    pub(super) direction: Direction,
    pub(super) job: Option<Job>,
    pub(super) last: Option<Last>,
}

impl Default for Renamer {
    fn default() -> Self {
        Renamer {
            pattern: crate::domain::rename::RENAME_PRESETS[0].into(),
            direction: Direction::default(),
            job: None,
            last: None,
        }
    }
}

/// Where a file waits during a renaming, beside where it is: its name with " (renaming n)" before
/// the extension, so a stop on the way leaves it in sight, a track of the library still.
fn aside(path: &str, n: usize) -> String {
    let folder = folder_of(path);
    let name = name_of(path);
    let extension = name.rfind('.').filter(|at| *at > 0).map_or("", |at| &name[at..]);
    let stem = &name[..name.len() - extension.len()];
    format!("{folder}{stem} (renaming {n}){extension}")
}

/// A batch's moves as the job runs them.
fn ordered(moves: &[(String, String)]) -> VecDeque<Moved> {
    order_renames(moves, aside)
        .into_iter()
        .map(|(from, to)| Moved { from, to })
        .collect()
}

/// Patterns the examples show: the first two whose fields the track has all filled.
const EXAMPLES: [&str; 5] = [
    "%track% - %title%",
    "%artist% - %album% (%year%)",
    "%artist% - %title%",
    "%artist% - %album%",
    "%title%",
];

/// The other way: the deepest its folders allow.
const READ_EXAMPLES: [&str; 3] = ["%artist%/%album%/%track% - %title%", "%album%/%title%", "%title%"];

fn name_of(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

fn folder_of(path: &str) -> &str {
    path.rfind('/').map_or("", |at| &path[..=at])
}

/// The examples under the pattern, from `track`.
fn example(track: &Track, direction: Direction) -> Option<Text> {
    match direction {
        Direction::Lookup => None,
        Direction::FromName => {
            let depth = |pattern: &str| pattern.split('/').count();
            let pattern = READ_EXAMPLES
                .into_iter()
                .find(|one| read_subject(&track.relative_path, depth(one)).is_some())
                .unwrap_or("%title%");
            let name = read_subject(&track.relative_path, depth(pattern)).unwrap_or_else(|| track.name.clone());
            Some(
                Text::new("rename.exampleRead")
                    .with("pattern", pattern)
                    .with("name", name),
            )
        }
        Direction::ToName => {
            let filled = |pattern: &str| {
                pattern
                    .split('%')
                    .skip(1)
                    .step_by(2)
                    .all(|field| !fill_pattern(&format!("%{field}%"), track, 2).is_empty())
            };
            let shown: Vec<String> = EXAMPLES
                .into_iter()
                .filter(|pattern| filled(pattern))
                .take(2)
                .map(|pattern| format!("{pattern} → {}", fill_pattern(pattern, track, 2)))
                .collect();
            Some(Text::new("rename.examples").with("examples", shown.join(" · ")))
        }
    }
}

impl Library {
    /// Whether a renaming runs: one writer of the files at a time.
    pub(super) fn renaming(&self) -> bool {
        self.renamer.job.is_some()
    }

    pub(super) fn rename_pattern(&mut self, pattern: String) {
        self.prefer(PreferencesChange {
            rename_pattern: Some(pattern),
            ..PreferencesChange::default()
        });
    }

    pub(super) fn rename_direction(&mut self, direction: Direction) {
        self.prefer(PreferencesChange {
            rename_direction: Some(direction),
            ..PreferencesChange::default()
        });
    }

    /// The tab as it shows now: empty unless the dialog shows it.
    pub(super) fn rename_view(&self) -> RenameView {
        let undo = self.renamer.last.as_ref().map_or(0, |last| last.moved.len() as u32);
        if !self.dialog_open_on_rename() {
            return RenameView {
                undo,
                ..RenameView::default()
            };
        }
        let tracks = self.dialog_tracks();
        let pattern = &self.renamer.pattern;
        let direction = self.renamer.direction;
        let mut view = RenameView {
            undo,
            example: tracks.first().and_then(|track| example(track, direction)),
            ..RenameView::default()
        };
        match direction {
            Direction::ToName => {
                let paths: Vec<String> = self
                    .active_root()
                    .map(|root| root.tracks.iter().map(|track| track.relative_path.clone()).collect())
                    .unwrap_or_default();
                let plans = plan_renames(&tracks, pattern, &paths);
                view.count = plans.iter().filter(|plan| plan.status == RenameStatus::Ok).count() as u32;
                view.runnable = view.count > 0
                    && !plans
                        .iter()
                        .any(|plan| matches!(plan.status, RenameStatus::Clash | RenameStatus::Empty));
                view.plans = plans;
            }
            Direction::FromName => {
                let reads = plan_reads(&tracks, pattern);
                view.read_count = reads.iter().filter(|read| read.status == ReadStatus::Ok).count() as u32;
                view.reads = reads;
                let mut fields: Vec<String> = Vec::new();
                for field in pattern_reader(pattern).map(|reader| reader.fields).unwrap_or_default() {
                    if !fields.contains(&field) {
                        fields.push(field);
                    }
                }
                view.fields = fields;
            }
            Direction::Lookup => {}
        }
        view
    }

    /// Renames the dialog's tracks by the pattern (a job, `job`): refused while a name clashes or
    /// is empty, the root is still being read, or another job writes its files.
    pub(super) fn rename_tracks(&mut self, job: u64, requests: &mut Vec<Request>) {
        let refused = |library: &mut Library| {
            library.events.push(Patch::JobDone {
                job,
                ok: false,
                stale: false,
            })
        };
        let Some(root) = self
            .active_root()
            .filter(|root| !root.loading)
            .map(|root| root.id.clone())
        else {
            return refused(self);
        };
        if self.save.is_some() || self.renaming() || self.deleting() || self.renamer.direction != Direction::ToName {
            return refused(self);
        }
        let paths: Vec<String> = self
            .active_root()
            .map(|root| root.tracks.iter().map(|track| track.relative_path.clone()).collect())
            .unwrap_or_default();
        let plans = plan_renames(&self.dialog_tracks(), &self.renamer.pattern, &paths);
        let clashing = plans
            .iter()
            .any(|plan| matches!(plan.status, RenameStatus::Clash | RenameStatus::Empty));
        let moves: Vec<(String, String)> = plans
            .into_iter()
            .filter(|plan| plan.status == RenameStatus::Ok)
            .map(|plan| (plan.from, plan.to))
            .collect();
        if clashing || moves.is_empty() {
            return refused(self);
        }
        self.dialog.job = Some(job);
        self.rename_run(job, root, &moves, false, requests);
    }

    /// Puts back the files the last renaming moved, each to its name before (a job, `job`, as a
    /// renaming's): refused when there is none, its root is closed or still read, or another job
    /// writes files. A name taken since stops it there, as a renaming's would.
    pub(super) fn undo_rename(&mut self, job: u64, requests: &mut Vec<Request>) {
        let busy = self.save.is_some() || self.renaming() || self.deleting();
        let ready = self
            .renamer
            .last
            .as_ref()
            .filter(|last| self.roots.iter().any(|root| root.id == last.root && !root.loading));
        let Some(last) = ready.filter(|_| !busy) else {
            self.events.push(Patch::JobDone {
                job,
                ok: false,
                stale: false,
            });
            return;
        };
        let root = last.root.clone();
        let moves: Vec<(String, String)> = last
            .moved
            .iter()
            .map(|one| (one.to.clone(), one.from.clone()))
            .collect();
        self.rename_run(job, root, &moves, true, requests);
    }

    /// Starts a renaming's job over `moves` (first place, last place).
    fn rename_run(
        &mut self,
        job: u64,
        root: String,
        moves: &[(String, String)],
        undoing: bool,
        requests: &mut Vec<Request>,
    ) {
        let items = ordered(moves);
        self.notice = Notice::default();
        self.renamer.last = None;
        self.renamer.job = Some(Job {
            id: job,
            root,
            total: items.len() as u32,
            items,
            current: None,
            done: Vec::new(),
            error: None,
            flushing: false,
            undoing,
        });
        self.rename_next(requests);
    }

    /// The next file renamed, or the job ended.
    fn rename_next(&mut self, requests: &mut Vec<Request>) {
        let Some(job) = self.renamer.job.as_mut() else { return };
        let Some(plan) = job.items.pop_front() else {
            return self.rename_end(requests);
        };
        self.writing = Writing {
            at: job.total - job.items.len() as u32,
            total: job.total,
            name: name_of(&plan.from).into(),
        };
        let root = job.root.clone();
        // Only its case changes: the "new" name is the file itself.
        let case_only = plan.from.to_lowercase() == plan.to.to_lowercase();
        let path = plan.to.clone();
        job.current = Some(plan);
        if case_only {
            self.rename_step(Step::Stat, Outcome::Stat { found: false }, requests);
        } else {
            let effect = Effect::Stat {
                root: root.clone(),
                path,
            };
            self.ask(&root, Kind::Rename(Step::Stat), effect, requests);
        }
    }

    /// A step of a file's renaming done, or not.
    pub(super) fn rename_step(&mut self, step: Step, outcome: Outcome, requests: &mut Vec<Request>) {
        let Some(job) = self.renamer.job.as_mut() else { return };
        let Some(plan) = job.current.clone() else { return };
        let root = job.root.clone();
        let failure = match (&outcome, step) {
            (Outcome::Failed { message, .. }, _) => Some(Text::plain(message)),
            (Outcome::Stat { found: true }, Step::Stat) => Some(Text::new("rename.exists")),
            _ => None,
        };
        if let Some(reason) = failure {
            job.error = Some(
                Text::new("message.renameFailed")
                    .with("name", name_of(&plan.from))
                    .with_text("reason", reason),
            );
            job.items.clear();
            job.current = None;
            return self.rename_end(requests);
        }
        match step {
            // Into a folder the pattern names (with /): made first, where the source can.
            Step::Stat => {
                let folder = folder_of(&plan.to);
                if !folder.is_empty() && folder != folder_of(&plan.from) {
                    let effect = Effect::Mkdir {
                        root: root.clone(),
                        path: folder.trim_end_matches('/').into(),
                    };
                    return self.ask(&root, Kind::Rename(Step::Mkdir), effect, requests);
                }
                self.rename_step(Step::Mkdir, Outcome::Finished, requests);
            }
            Step::Mkdir => {
                let effect = Effect::Rename {
                    root: root.clone(),
                    from: plan.from.clone(),
                    to: plan.to.clone(),
                };
                self.ask(&root, Kind::Rename(Step::Move), effect, requests);
            }
            Step::Move => {
                job.done.push(Moved {
                    from: plan.from,
                    to: plan.to,
                });
                job.current = None;
                self.rename_next(requests);
            }
        }
    }

    /// The files renamed: the root follows, `.meta/` is written, then the end.
    fn rename_end(&mut self, requests: &mut Vec<Request>) {
        self.writing = Writing::default();
        let Some(job) = self.renamer.job.as_mut() else { return };
        if job.done.is_empty() || job.flushing {
            return self.rename_done();
        }
        job.flushing = true;
        let root = job.root.clone();
        let moved: Vec<Moved> = compose_moves(
            &job.done
                .iter()
                .map(|one| (one.from.clone(), one.to.clone()))
                .collect::<Vec<_>>(),
        )
        .into_iter()
        .map(|(from, to)| Moved { from, to })
        .collect();
        job.done = moved.clone();
        self.follow_renames(&root, &moved, requests);
        let renames: Vec<(String, String)> = moved.iter().map(|one| (one.from.clone(), one.to.clone())).collect();
        self.queue_renamed(&root, &renames);
        self.events.push(Patch::Renamed {
            root: root.clone(),
            moved,
        });
        self.write_meta(&root, requests);
    }

    /// The root's `.meta/` written (or not: what was renamed stays renamed): the end.
    pub(super) fn rename_written(&mut self, root: &str) {
        if self
            .renamer
            .job
            .as_ref()
            .is_some_and(|job| job.flushing && job.root == root)
        {
            self.rename_done();
        }
    }

    /// The renaming's root closed: the job ends there, not well.
    pub(super) fn rename_closed(&mut self) {
        self.writing = Writing::default();
        if let Some(job) = self.renamer.job.take() {
            self.dialog_saved(job.id, false, false);
            self.events.push(Patch::JobDone {
                job: job.id,
                ok: false,
                stale: false,
            });
        }
    }

    fn rename_done(&mut self) {
        let Some(job) = self.renamer.job.take() else { return };
        let count = job.done.len() as u32;
        let ok = job.error.is_none();
        match job.error {
            Some(error) if count > 0 => {
                self.notice.error = Some(Text::counted("message.renameFailedAfter", count).with_text("failure", error));
            }
            Some(error) => self.notice.error = Some(error),
            None if job.undoing => self.notice.info = Some(Text::counted("message.renameUndone", count)),
            None => self.notice.info = Some(Text::counted("message.renamed", count)),
        }
        // What a renaming moved can be undone, even when it stopped on the way; an undoing's not.
        if count > 0 && !job.undoing {
            self.renamer.last = Some(Last {
                root: job.root,
                moved: job.done,
            });
        }
        self.dialog_saved(job.id, ok, false);
        self.events.push(Patch::JobDone {
            job: job.id,
            ok,
            stale: false,
        });
    }

    /// A root's tracks renamed: their ids, paths and names, their records, the selection, the
    /// current row and the dialog's tracks follow.
    fn follow_renames(&mut self, id: &str, moved: &[Moved], requests: &mut Vec<Request>) {
        let renames: HashMap<&str, &str> = moved.iter().map(|one| (one.from.as_str(), one.to.as_str())).collect();
        let follow = |id: &str| renames.get(id).map_or_else(|| id.to_string(), |to| to.to_string());
        self.indexes.remove(id);
        if let Some(targets) = self.dialog.targets.as_mut() {
            for target in targets.iter_mut() {
                *target = follow(target);
            }
        }
        let owned: HashMap<String, String> = moved.iter().map(|one| (one.from.clone(), one.to.clone())).collect();
        self.follow_in_playlists(id, &owned, requests);
        let Some(root) = self.root_mut(id) else { return };
        let mut put = Vec::new();
        for track in &mut root.tracks {
            if let Some(to) = renames.get(track.id.as_str()) {
                root.removed.push(std::mem::replace(&mut track.id, (*to).into()));
                track.relative_path = (*to).into();
                track.name = name_of(to).into();
                put.push(track.id.clone());
            }
        }
        root.touch(&put);
        let records = std::mem::take(&mut root.snapshot.tracks);
        root.snapshot.tracks = records
            .into_iter()
            .map(|(path, record)| (follow(&path), record))
            .collect();
        root.selected = root.selected.iter().map(|id| follow(id)).collect();
        root.anchor = root.anchor.as_deref().map(follow);
        root.active_row_key = root
            .active_row_key
            .as_deref()
            .map(|row| match row.strip_prefix("track:") {
                Some(track) => format!("track:{}", follow(track)),
                None => row.to_string(),
            });
    }

    /// Writes the tags the dialog's tracks' names give, those that change something, through step
    /// 1's save (under `job`); the dialog closes when every file was written.
    pub(super) fn read_names(&mut self, job: u64, requests: &mut Vec<Request>) {
        let tracks = self.dialog_tracks();
        let reads = plan_reads(&tracks, &self.renamer.pattern);
        let items: Vec<super::SaveItem> = tracks
            .iter()
            .zip(reads)
            .filter(|(_, read)| read.status == ReadStatus::Ok)
            .map(|(track, read)| {
                let mut metadata = track.metadata.clone();
                for (field, value) in read.tags {
                    *metadata.get_mut(field) = value;
                }
                super::SaveItem {
                    track: track.id.clone(),
                    metadata,
                }
            })
            .collect();
        let loading = self.active_root().is_none_or(|root| root.loading);
        let Some(root) = self.active.clone().filter(|_| !items.is_empty() && !loading) else {
            self.events.push(Patch::JobDone {
                job,
                ok: false,
                stale: false,
            });
            return;
        };
        let scope = self.dialog.scope;
        self.dialog.job = Some(job);
        self.save_tags(job, &root, items, scope, requests);
    }
}
