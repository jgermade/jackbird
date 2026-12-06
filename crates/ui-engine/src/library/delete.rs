//! Deleting (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, P3, step 5), from
//! `src/lib/deleting.ts`: the selection dialog's Delete tab (the owner, 2026-11-25).
//!
//! How a root's songs go is its [`DeleteWay`]: a family library's to the server's trash (30 days,
//! restored from Preferences, Server, Trash); a folder's, of this device or of a server, into its
//! quarantine (`domain/quarantine.rs`: 30 days, then deleted for good the next time it is read);
//! a folder only read, or an iPod's, only out of the list (they come back the next time it is
//! read).
//!
//! Deleting is a job: one file at a time ([`Effect::Trash`], or [`Effect::Mkdir`] of the day's
//! folder and [`Effect::Rename`] into it). The first failure stops it and says which file and why;
//! those done stay done. Then they leave the root at once, and the selection (but for a track's
//! menu's: its other tracks stay selected). The queue follows through [`Patch::Removed`] (P4 moves
//! it). Their records stay in `.meta/` until the folder is read again, as before.

use super::{Effect, Kind, Library, Notice, Outcome, Patch, Request, Writing};
use crate::domain::quarantine::{folder_of, quarantine_path};
use crate::wire::Text;
use serde::{Deserialize, Serialize};
use std::collections::{HashSet, VecDeque};

/// How a root's songs are deleted, for the Delete tab's text and its key.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum DeleteWay {
    /// To the server's trash (a family library's).
    Trash,
    /// Into the folder's quarantine.
    Quarantine,
    /// Only out of the list (a folder only read, an iPod's).
    #[default]
    List,
}

impl DeleteWay {
    /// The way of a root that can do what `caps` say.
    pub fn of(caps: &super::Caps) -> DeleteWay {
        if caps.read_only || caps.ipod {
            DeleteWay::List
        } else if caps.family {
            DeleteWay::Trash
        } else {
            DeleteWay::Quarantine
        }
    }
}

/// Where a file is in its deletion.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Step {
    /// The quarantine's day folder made.
    Mkdir,
    /// The file gone (moved into the quarantine, or to the trash).
    Gone,
}

/// A file to delete: its track and its path.
#[derive(Clone)]
struct Item {
    id: String,
    path: String,
}

/// A deletion under way.
pub(super) struct Job {
    id: u64,
    pub(super) root: String,
    way: DeleteWay,
    /// When it started (the quarantine's day).
    now: i64,
    items: VecDeque<Item>,
    current: Option<Item>,
    total: u32,
    done: Vec<String>,
    error: Option<Text>,
}

fn name_of(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

impl Library {
    pub(super) fn deleting(&self) -> bool {
        self.deleter.is_some()
    }

    /// How the active root's songs are deleted.
    pub(super) fn delete_way(&self) -> DeleteWay {
        self.active_root()
            .map_or(DeleteWay::List, |root| DeleteWay::of(&root.caps))
    }

    /// Deletes the dialog's tracks as their root does. Refused (ended at once, not well) with none,
    /// or while another job writes the root's files.
    pub(super) fn delete_tracks(&mut self, job: u64, requests: &mut Vec<Request>) {
        let items: VecDeque<Item> = self
            .dialog_tracks()
            .into_iter()
            .map(|track| Item {
                id: track.id.clone(),
                path: track.relative_path.clone(),
            })
            .collect();
        let root = self.active.clone();
        let Some(root) = root.filter(|_| !items.is_empty() && !self.busy() && !self.deleting()) else {
            self.events.push(Patch::JobDone {
                job,
                ok: false,
                stale: false,
            });
            return;
        };
        self.notice = Notice::default();
        self.dialog.job = Some(job);
        let way = self.delete_way();
        if way == DeleteWay::List {
            let ids: Vec<String> = items.into_iter().map(|item| item.id).collect();
            self.drop_tracks(&root, &ids);
            self.notice.info = Some(Text::counted("message.removed", ids.len() as u32));
            return self.delete_ended(job, true);
        }
        self.deleter = Some(Job {
            id: job,
            root,
            way,
            now: self.clock.now() as i64,
            total: items.len() as u32,
            items,
            current: None,
            done: Vec::new(),
            error: None,
        });
        self.delete_next(requests);
    }

    fn delete_next(&mut self, requests: &mut Vec<Request>) {
        let Some(job) = self.deleter.as_mut() else { return };
        let Some(item) = job.items.pop_front() else {
            return self.delete_end();
        };
        self.writing = Writing {
            at: job.total - job.items.len() as u32,
            total: job.total,
            name: name_of(&item.path).into(),
        };
        let root = job.root.clone();
        let (kind, effect) = match job.way {
            DeleteWay::Trash => (
                Kind::Delete(Step::Gone),
                Effect::Trash {
                    root: root.clone(),
                    path: item.path.clone(),
                },
            ),
            _ => (
                Kind::Delete(Step::Mkdir),
                Effect::Mkdir {
                    root: root.clone(),
                    path: folder_of(&quarantine_path(&item.path, job.now)).into(),
                },
            ),
        };
        job.current = Some(item);
        self.ask(&root, kind, effect, requests);
    }

    pub(super) fn delete_step(&mut self, step: Step, outcome: Outcome, requests: &mut Vec<Request>) {
        let Some(job) = self.deleter.as_mut() else { return };
        let Some(item) = job.current.clone() else { return };
        if let Outcome::Failed { message, .. } = outcome {
            job.error = Some(
                Text::new("message.deleteFailed")
                    .with("name", name_of(&item.path))
                    .with("reason", message),
            );
            job.items.clear();
            job.current = None;
            return self.delete_end();
        }
        match step {
            Step::Mkdir => {
                let root = job.root.clone();
                let effect = Effect::Rename {
                    root: root.clone(),
                    from: item.path.clone(),
                    to: quarantine_path(&item.path, job.now),
                };
                self.ask(&root, Kind::Delete(Step::Gone), effect, requests);
            }
            Step::Gone => {
                job.done.push(item.id);
                job.current = None;
                self.delete_next(requests);
            }
        }
    }

    fn delete_end(&mut self) {
        self.writing = Writing::default();
        let Some(job) = self.deleter.take() else { return };
        self.drop_tracks(&job.root, &job.done);
        let count = job.done.len() as u32;
        let said = Text::counted(
            if job.way == DeleteWay::Trash {
                "message.trashed"
            } else {
                "message.quarantined"
            },
            count,
        );
        let ok = job.error.is_none();
        match job.error {
            Some(error) if count > 0 => {
                self.notice.error = Some(
                    Text::new("message.deleteFailedAfter")
                        .with_text("done", said)
                        .with_text("failure", error),
                )
            }
            Some(error) => self.notice.error = Some(error),
            None => self.notice.info = Some(said),
        }
        self.delete_ended(job.id, ok);
    }

    fn delete_ended(&mut self, job: u64, ok: bool) {
        self.dialog_saved(job, ok, false);
        self.events.push(Patch::JobDone { job, ok, stale: false });
    }

    /// The root closed while it deleted: ended, those done left as they are until it is read again.
    pub(super) fn delete_closed(&mut self) {
        self.writing = Writing::default();
        if let Some(job) = self.deleter.take() {
            self.delete_ended(job.id, false);
        }
    }

    /// Tracks out of a root and of the selection (a track's menu's: its other tracks stay), the
    /// dialog's tracks back to the selection; the queue follows ([`Patch::Removed`]).
    fn drop_tracks(&mut self, id: &str, ids: &[String]) {
        let targeted = self.dialog.targets.take().is_some();
        self.drop_tracks_keeping(id, ids, targeted);
    }

    /// Songs gone from a root behind the library's back (taken off an iPod): the others stay
    /// selected.
    pub(super) fn tracks_gone(&mut self, id: &str, ids: &[String]) {
        self.drop_tracks_keeping(id, ids, true);
    }

    /// Tracks out of a root: `targeted`, the others stay selected; else the selection is cleared.
    fn drop_tracks_keeping(&mut self, id: &str, ids: &[String], targeted: bool) {
        if ids.is_empty() {
            return;
        }
        let gone: HashSet<&str> = ids.iter().map(String::as_str).collect();
        self.indexes.remove(id);
        let Some(root) = self.root_mut(id) else { return };
        root.tracks.retain(|track| !gone.contains(track.id.as_str()));
        if !root.reset {
            root.put.retain(|one| !gone.contains(one.as_str()));
            root.removed.extend(ids.iter().cloned());
        }
        if targeted {
            root.selected.retain(|one| !gone.contains(one.as_str()));
            if root.anchor.as_deref().is_some_and(|one| gone.contains(one)) {
                root.anchor = None;
            }
        } else {
            root.selected.clear();
            root.anchor = None;
        }
        if root
            .active_row_key
            .as_deref()
            .and_then(|row| row.strip_prefix("track:"))
            .is_some_and(|track| gone.contains(track))
        {
            root.active_row_key = None;
        }
        let root_id = id.to_string();
        self.drop_from_queue(|item| item.root_id == root_id && gone.contains(item.track_id.as_str()));
        self.events.push(Patch::Removed {
            root: id.into(),
            tracks: ids.to_vec(),
        });
    }
}
