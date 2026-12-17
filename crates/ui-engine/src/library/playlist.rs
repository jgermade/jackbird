//! Playlists (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, P3, step 4), from
//! `src/lib/playlists.ts`: each root's playlist files, read when its folder is walked
//! (`ReadPlaylists`, their text parsed here), and what the library does with them: make one (from
//! tracks, or from the queue the page gives), add to one, move and take out its entries, like a
//! track, rename one, delete one, export a list as a file for the person. The playlist dialog's
//! state is here too.
//!
//! Each change is applied to the root's playlists when it starts and its file is written then
//! (`WritePlaylist`, `DeletePlaylist`): one change at a time, in the order they came, so the last
//! file written is the playlist as the library has it. A new playlist or a like that cannot be
//! written is taken back; an entry moved or taken out stays as it is, and the failure is said.
//! A playlist's own name problems (empty, taken) go to the dialog only.

use super::{Effect, Kind, Library, Patch, Request};
use crate::domain::m3u::{playlist_name, serialize_m3u};
use crate::domain::playlists::{
    entry_for, move_entry, new_playlist_path, path_taken, renamed_entries, renamed_playlist_path, toggled_like,
    with_playlist, without_entry,
};
use crate::domain::types::{Playlist, PlaylistEntry};
use crate::wire::Text;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};

/// What the playlist dialog asks.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum PlaylistMode {
    /// Add tracks to a playlist (one of the root's, or a new one).
    #[default]
    Add,
    /// Save the queue as a playlist.
    Queue,
    /// Delete a playlist.
    Delete,
    /// Rename a playlist.
    Rename,
}

/// One of the root's playlists, to add to.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistChoice {
    /// Its path.
    pub path: String,
    /// Its name.
    pub name: String,
    /// How many entries it has.
    pub count: u32,
}

/// The playlist dialog as the interface draws it. The name typed is the interface's: it is not
/// sent back.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistDialogView {
    /// Shown.
    pub open: bool,
    /// What it asks.
    pub mode: PlaylistMode,
    /// The root it is for (saving the queue: the one chosen).
    pub root: Option<String>,
    /// The playlist renamed or deleted.
    pub path: Option<String>,
    /// Its name.
    pub name: String,
    /// What the tracks added are (a menu's words).
    pub label: Text,
    /// In the queue's dialog.
    pub sub: bool,
    /// Adding: the root's playlists, by name.
    pub choices: Vec<PlaylistChoice>,
    /// Why the name typed cannot be used (once something is typed).
    pub problem: Option<Text>,
    /// Why it failed.
    pub error: Option<Text>,
    /// Where a new playlist goes.
    pub hint: Option<Text>,
    /// Its heading.
    pub title: Option<Text>,
    /// Working.
    pub busy: bool,
    /// Its main key can run.
    pub ready: bool,
}

/// The dialog's state.
#[derive(Default)]
pub(super) struct Dialog {
    open: bool,
    mode: PlaylistMode,
    root: Option<String>,
    tracks: Vec<String>,
    path: Option<String>,
    name: String,
    label: Text,
    sub: bool,
    typed: String,
    error: Option<Text>,
    job: Option<u64>,
}

/// A change to a root's playlists.
#[derive(Clone, Debug)]
pub(super) enum Change {
    Create {
        name: String,
        tracks: Vec<String>,
    },
    Add {
        path: String,
        tracks: Vec<String>,
    },
    Move {
        path: String,
        from: i64,
        to: i64,
    },
    Remove {
        path: String,
        index: i64,
    },
    Like {
        track: String,
    },
    Delete {
        path: String,
    },
    Rename {
        path: String,
        name: String,
    },
    /// Its entries after files were renamed.
    Follow {
        path: String,
        entries: Vec<PlaylistEntry>,
    },
}

struct Op {
    job: Option<u64>,
    root: String,
    change: Change,
}

/// Where a change's files are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Step {
    /// Its new path looked for on disk.
    Stat,
    /// Its file written.
    Write,
    /// A file deleted (the playlist, or a renamed one's old file).
    Delete,
}

/// A change under way.
struct Running {
    job: Option<u64>,
    root: String,
    change: Change,
    /// The playlist as it is to be written.
    playlist: Option<Playlist>,
    /// The root's playlists before, put back if it cannot be written.
    undo: Option<Vec<Playlist>>,
    /// What to say once done.
    said: Option<Text>,
}

/// The playlists' changes and the dialog.
#[derive(Default)]
pub(super) struct Lists {
    queue: VecDeque<Op>,
    running: Option<Running>,
    pub(super) dialog: Dialog,
}

/// A library's "Recently played": the server makes it from one's plays, kept by song, so it
/// follows a rename on its own, and it takes no writing.
const RECENTLY_PLAYED: &str = "My playlists/Recently played.m3u";

fn failed(name: &str, reason: &str) -> Text {
    Text::new("message.playlistFailed")
        .with("name", name)
        .with_text("reason", Text::plain(reason))
}

impl Library {
    fn playlists_of(&self, root: &str) -> Vec<Playlist> {
        self.root(root).map(|root| root.playlists.clone()).unwrap_or_default()
    }

    fn set_playlists(&mut self, root: &str, playlists: Vec<Playlist>) {
        if let Some(root) = self.root_mut(root) {
            root.playlists = playlists;
            root.playlists_changed = true;
        }
    }

    /// The entries for tracks of a root, in the order given (a track given twice is in it twice).
    fn entries_of(&self, root: &str, tracks: &[String]) -> Vec<PlaylistEntry> {
        let Some(root) = self.root(root) else {
            return Vec::new();
        };
        let by_id: HashMap<&str, &super::Track> = root.tracks.iter().map(|track| (track.id.as_str(), track)).collect();
        tracks
            .iter()
            .filter_map(|id| by_id.get(id.as_str()).map(|track| entry_for(track)))
            .collect()
    }

    /// Why a new playlist's name cannot be used in a root; none when it can.
    fn name_problem(&self, root: &str, name: &str) -> Option<Text> {
        let Some(path) = new_playlist_path(name) else {
            return Some(Text::new("playlist.nameEmpty"));
        };
        let taken: Vec<String> = self.playlists_of(root).into_iter().map(|one| one.path).collect();
        path_taken(&path, &taken).then(|| Text::new("playlist.nameTaken"))
    }

    /// Why a playlist cannot be renamed `name`; none when it can.
    fn rename_problem(&self, root: &str, path: &str, name: &str) -> Option<Text> {
        let Some(next) = renamed_playlist_path(path, name) else {
            return Some(Text::new("playlist.nameEmpty"));
        };
        if next == path {
            return None;
        }
        let taken: Vec<String> = self
            .playlists_of(root)
            .into_iter()
            .map(|one| one.path)
            .filter(|one| one != path)
            .collect();
        path_taken(&next, &taken).then(|| Text::new("playlist.nameTaken"))
    }

    /// A change to a root's playlists, after those before it (`job`: the page waits for it).
    pub(super) fn change_playlists(
        &mut self,
        job: Option<u64>,
        root: String,
        change: Change,
        requests: &mut Vec<Request>,
    ) {
        self.lists.queue.push_back(Op { job, root, change });
        self.next_change(requests);
    }

    fn next_change(&mut self, requests: &mut Vec<Request>) {
        while self.lists.running.is_none() {
            let Some(Op { job, root, change }) = self.lists.queue.pop_front() else {
                return;
            };
            self.start_change(job, root, change, requests);
        }
    }

    fn start_change(&mut self, job: Option<u64>, root: String, change: Change, requests: &mut Vec<Request>) {
        let before = self.playlists_of(&root);
        let find = |path: &str| before.iter().find(|one| one.path == path).cloned();
        let mut running = Running {
            job,
            root: root.clone(),
            change: change.clone(),
            playlist: None,
            undo: None,
            said: None,
        };
        if self.root(&root).is_none() {
            return self.end_change(running, false, None);
        }
        match change {
            Change::Create { name, tracks } => {
                if let Some(problem) = self.name_problem(&root, &name) {
                    return self.end_change(running, false, Some((problem, false)));
                }
                let path = new_playlist_path(&name).unwrap_or_default();
                let entries = self.entries_of(&root, &tracks);
                let playlist = Playlist {
                    name: playlist_name(&path),
                    path: path.clone(),
                    entries,
                };
                running.said = Some(
                    Text::counted("message.playlistMade", playlist.entries.len() as u32).with("name", &playlist.name),
                );
                running.playlist = Some(playlist);
                running.undo = Some(before);
                self.lists.running = Some(running);
                self.ask(
                    &root,
                    Kind::List(Step::Stat),
                    Effect::Stat {
                        root: root.clone(),
                        path,
                    },
                    requests,
                );
            }
            Change::Add { path, tracks } => {
                let Some(mut playlist) = find(&path) else {
                    return self.end_change(running, false, None);
                };
                let added = self.entries_of(&root, &tracks);
                running.said =
                    Some(Text::counted("message.addedToPlaylist", added.len() as u32).with("name", &playlist.name));
                playlist.entries.extend(added);
                self.write_playlist(running, playlist, requests);
            }
            Change::Move { path, from, to } => {
                let Some(mut playlist) = find(&path) else {
                    return self.end_change(running, false, None);
                };
                playlist.entries = move_entry(&playlist.entries, from, to);
                self.write_playlist(running, playlist, requests);
            }
            Change::Remove { path, index } => {
                let Some(mut playlist) = find(&path) else {
                    return self.end_change(running, false, None);
                };
                playlist.entries = without_entry(&playlist.entries, index);
                self.write_playlist(running, playlist, requests);
            }
            Change::Follow { path, entries } => {
                let Some(mut playlist) = find(&path) else {
                    return self.end_change(running, false, None);
                };
                playlist.entries = entries;
                // The family library keeps its lists by song (the service, 2026-12-17): they follow
                // a renamed song there by themselves, and need not be written (nor could be, in
                // someone else's music).
                if self.root(&root).is_some_and(|one| one.caps.family) {
                    let playlists = with_playlist(&before, &playlist);
                    self.set_playlists(&root, playlists);
                    return self.end_change(running, true, None);
                }
                self.write_playlist(running, playlist, requests);
            }
            Change::Like { track } => {
                let found = self
                    .root(&root)
                    .and_then(|root| root.tracks.iter().find(|one| one.id == track).cloned());
                let Some(track) = found else {
                    return self.end_change(running, false, None);
                };
                let playlist = toggled_like(&before, &track);
                running.undo = Some(before);
                self.write_playlist(running, playlist, requests);
            }
            Change::Delete { path } => {
                let Some(playlist) = find(&path) else {
                    return self.end_change(running, false, None);
                };
                running.said = Some(Text::new("message.playlistDeleted").with("name", &playlist.name));
                running.playlist = Some(playlist);
                self.lists.running = Some(running);
                let effect = Effect::DeletePlaylist {
                    root: root.clone(),
                    path,
                };
                self.ask(&root, Kind::List(Step::Delete), effect, requests);
            }
            Change::Rename { path, name } => {
                if let Some(problem) = self.rename_problem(&root, &path, &name) {
                    return self.end_change(running, false, Some((problem, false)));
                }
                let (Some(playlist), Some(next)) = (find(&path), renamed_playlist_path(&path, &name)) else {
                    return self.end_change(running, false, None);
                };
                if next == path {
                    return self.end_change(running, true, None);
                }
                let renamed = Playlist {
                    name: playlist_name(&next),
                    path: next.clone(),
                    entries: playlist.entries,
                };
                running.said = Some(Text::new("message.playlistRenamed").with("name", &renamed.name));
                running.playlist = Some(renamed);
                self.lists.running = Some(running);
                if next.to_lowercase() == path.to_lowercase() {
                    self.list_step(Step::Stat, super::Outcome::Stat { found: false }, requests);
                } else {
                    let effect = Effect::Stat {
                        root: root.clone(),
                        path: next,
                    };
                    self.ask(&root, Kind::List(Step::Stat), effect, requests);
                }
            }
        }
    }

    /// A playlist changed: in the root at once, then its file written.
    fn write_playlist(&mut self, mut running: Running, playlist: Playlist, requests: &mut Vec<Request>) {
        let root = running.root.clone();
        let playlists = with_playlist(&self.playlists_of(&root), &playlist);
        self.set_playlists(&root, playlists);
        let effect = Effect::WritePlaylist {
            root: root.clone(),
            path: playlist.path.clone(),
            text: serialize_m3u(&playlist.entries, &playlist.path),
        };
        running.playlist = Some(playlist);
        self.lists.running = Some(running);
        self.ask(&root, Kind::List(Step::Write), effect, requests);
    }

    /// A step of the change under way done, or not.
    pub(super) fn list_step(&mut self, step: Step, outcome: super::Outcome, requests: &mut Vec<Request>) {
        let Some(running) = self.lists.running.take() else {
            return;
        };
        let name = running
            .playlist
            .as_ref()
            .map(|one| one.name.clone())
            .unwrap_or_default();
        match (step, outcome) {
            (_, super::Outcome::Failed { message, .. }) => {
                // Name problems are the dialog's; a file that cannot be written is said too.
                let notice = step != Step::Stat;
                let text = if notice {
                    failed(&name, &message)
                } else {
                    Text::plain(&message)
                };
                self.end_change(running, false, Some((text, notice)));
            }
            (Step::Stat, super::Outcome::Stat { found: true }) => {
                self.end_change(running, false, Some((Text::new("playlist.nameTaken"), false)))
            }
            (Step::Stat, _) => {
                let playlist = running.playlist.clone().unwrap_or_default();
                if matches!(running.change, Change::Rename { .. }) {
                    // Written under its new name first, then the old file deleted.
                    let root = running.root.clone();
                    let effect = Effect::WritePlaylist {
                        root: root.clone(),
                        path: playlist.path.clone(),
                        text: serialize_m3u(&playlist.entries, &playlist.path),
                    };
                    self.lists.running = Some(running);
                    self.ask(&root, Kind::List(Step::Write), effect, requests);
                } else {
                    self.write_playlist(running, playlist, requests);
                }
            }
            (Step::Write, _) => match &running.change {
                Change::Rename { path, .. } => {
                    let next = running
                        .playlist
                        .as_ref()
                        .map(|one| one.path.clone())
                        .unwrap_or_default();
                    if next.to_lowercase() == path.to_lowercase() {
                        return self.list_step(Step::Delete, super::Outcome::Finished, requests);
                    }
                    let root = running.root.clone();
                    let effect = Effect::DeletePlaylist {
                        root: root.clone(),
                        path: path.clone(),
                    };
                    self.lists.running = Some(running);
                    self.ask(&root, Kind::List(Step::Delete), effect, requests);
                }
                _ => self.end_change(running, true, None),
            },
            (Step::Delete, _) => {
                let root = running.root.clone();
                match running.change.clone() {
                    Change::Delete { path } => {
                        let playlists = self
                            .playlists_of(&root)
                            .into_iter()
                            .filter(|one| one.path != path)
                            .collect();
                        self.set_playlists(&root, playlists);
                    }
                    Change::Rename { path, .. } => {
                        let renamed = running.playlist.clone().unwrap_or_default();
                        self.renamed_playlist(&root, &path, renamed);
                    }
                    _ => {}
                }
                self.end_change(running, true, None);
            }
        }
    }

    /// A playlist renamed: in the root, and its open lists and current row follow.
    fn renamed_playlist(&mut self, root: &str, path: &str, renamed: Playlist) {
        let (from, to) = (format!("@playlist:{path}"), format!("@playlist:{}", renamed.path));
        let (inside, now) = (format!("@pl:{path}#"), format!("@pl:{}#", renamed.path));
        let moved = |key: &str| -> String {
            if key == from {
                to.clone()
            } else if let Some(rest) = key.strip_prefix(&inside) {
                format!("{now}{rest}")
            } else {
                key.to_string()
            }
        };
        let playlists = self
            .playlists_of(root)
            .into_iter()
            .map(|one| if one.path == path { renamed.clone() } else { one })
            .collect();
        self.set_playlists(root, playlists);
        if let Some(root) = self.root_mut(root) {
            root.expanded_albums = root.expanded_albums.iter().map(|key| moved(key)).collect();
            root.active_row_key = root.active_row_key.as_deref().map(moved);
        }
    }

    /// A change ended: well, or with what to say (`notice`: to the library too, not only the
    /// dialog). A new playlist or a like not written is taken back.
    fn end_change(&mut self, running: Running, ok: bool, failure: Option<(Text, bool)>) {
        if ok {
            if let Some(said) = running.said {
                self.notice.error = None;
                self.notice.info = Some(said);
            }
        } else {
            if let Some(undo) = running.undo {
                self.set_playlists(&running.root, undo);
            }
            if let Some((text, true)) = &failure {
                self.notice.error = Some(text.clone());
            }
        }
        let dialog = &mut self.lists.dialog;
        if running.job.is_some() && dialog.job == running.job {
            dialog.job = None;
            if ok {
                dialog.open = false;
                // The queue saved: a disc waiting for it now replaces it.
                if dialog.mode == PlaylistMode::Queue {
                    self.queue_saved();
                }
            } else {
                dialog.error = failure.map(|(text, _)| text);
            }
        }
        if let Some(job) = running.job {
            self.events.push(Patch::JobDone { job, ok, stale: false });
        }
    }

    /// Changes under way on a closed root end there.
    pub(super) fn lists_closed(&mut self, root: &str) {
        let (gone, kept): (Vec<Op>, Vec<Op>) = std::mem::take(&mut self.lists.queue)
            .into_iter()
            .partition(|op| op.root == root);
        self.lists.queue = kept.into();
        for op in gone {
            if let Some(job) = op.job {
                self.events.push(Patch::JobDone {
                    job,
                    ok: false,
                    stale: false,
                });
            }
        }
        if self.lists.running.as_ref().is_some_and(|running| running.root == root) {
            let running = self.lists.running.take();
            if let Some(running) = running {
                self.end_change(running, false, None);
            }
        }
    }

    /// A step's outcome came for a change that ended: the next starts.
    pub(super) fn list_done(&mut self, step: Step, outcome: super::Outcome, requests: &mut Vec<Request>) {
        self.list_step(step, outcome, requests);
        self.next_change(requests);
    }

    /// A root's playlists follow its renamed tracks (old path to new), each written.
    pub(super) fn follow_in_playlists(
        &mut self,
        root: &str,
        renames: &HashMap<String, String>,
        requests: &mut Vec<Request>,
    ) {
        let Some(found) = self.root(root) else { return };
        let library = found.caps.family;
        let changes: Vec<Change> = found
            .playlists
            .iter()
            .filter(|playlist| !(library && playlist.path == RECENTLY_PLAYED))
            .filter_map(|playlist| {
                renamed_entries(&playlist.entries, renames).map(|entries| Change::Follow {
                    path: playlist.path.clone(),
                    entries,
                })
            })
            .collect();
        for change in changes {
            self.change_playlists(None, root.into(), change, requests);
        }
    }

    /// A list as a `.m3u8` file for the person, for other players: its songs' paths relative to
    /// the root's top, each with its artist and title.
    pub(super) fn export_list(&mut self, root: &str, name: &str, tracks: &[String], requests: &mut Vec<Request>) {
        let file = format!("{name}.m3u8");
        let text = serialize_m3u(&self.entries_of(root, tracks), &file);
        self.request(Effect::Export { name: file, text }, None, requests);
    }

    // ---- the dialog ----

    #[allow(clippy::too_many_arguments)]
    pub(super) fn open_playlist_dialog(
        &mut self,
        mode: PlaylistMode,
        root: Option<String>,
        tracks: Vec<String>,
        path: Option<String>,
        name: String,
        label: Text,
        sub: bool,
    ) {
        self.lists.dialog = Dialog {
            open: true,
            mode,
            root: root.or_else(|| self.active.clone()),
            tracks,
            path,
            typed: if mode == PlaylistMode::Rename {
                name.clone()
            } else {
                String::new()
            },
            name,
            label,
            sub,
            error: None,
            job: None,
        };
    }

    pub(super) fn close_playlist_dialog(&mut self) {
        let dialog = &mut self.lists.dialog;
        let unsaved = dialog.open && dialog.mode == PlaylistMode::Queue;
        dialog.open = false;
        if unsaved {
            self.queue_not_saved();
        }
    }

    pub(super) fn playlist_name_typed(&mut self, name: String) {
        self.lists.dialog.typed = name;
        self.lists.dialog.error = None;
    }

    pub(super) fn playlist_root(&mut self, root: String) {
        self.lists.dialog.root = Some(root);
    }

    fn playlist_problem(&self) -> Option<Text> {
        let dialog = &self.lists.dialog;
        let root = dialog.root.as_deref()?;
        if dialog.typed.trim().is_empty() {
            return None;
        }
        match (dialog.mode, dialog.path.as_deref()) {
            (PlaylistMode::Rename, Some(path)) => self.rename_problem(root, path, &dialog.typed),
            _ => self.name_problem(root, &dialog.typed),
        }
    }

    fn playlist_ready(&self) -> bool {
        let dialog = &self.lists.dialog;
        if !dialog.open || dialog.job.is_some() {
            return false;
        }
        if dialog.mode == PlaylistMode::Delete {
            return true;
        }
        !dialog.typed.trim().is_empty()
            && self.playlist_problem().is_none()
            && dialog.root.as_deref().is_some_and(|root| self.root(root).is_some())
    }

    /// The dialog's main key: make the playlist named (with the tracks, or the queue's of the root),
    /// rename or delete the one asked about. It closes when it went.
    pub(super) fn submit_playlist(&mut self, job: u64, requests: &mut Vec<Request>) {
        let dialog = &self.lists.dialog;
        let (Some(root), true) = (dialog.root.clone(), self.playlist_ready()) else {
            self.events.push(Patch::JobDone {
                job,
                ok: false,
                stale: false,
            });
            return;
        };
        let name = dialog.typed.clone();
        let change = match (dialog.mode, dialog.path.clone()) {
            (PlaylistMode::Delete, Some(path)) => Change::Delete { path },
            (PlaylistMode::Rename, Some(path)) => Change::Rename { path, name },
            (PlaylistMode::Queue, _) => Change::Create {
                tracks: self.queue_tracks_of(&root),
                name,
            },
            _ => Change::Create {
                name,
                tracks: dialog.tracks.clone(),
            },
        };
        self.lists.dialog.job = Some(job);
        self.lists.dialog.error = None;
        self.change_playlists(Some(job), root, change, requests);
    }

    /// The dialog's tracks added to one of the root's playlists.
    pub(super) fn add_to_chosen(&mut self, job: u64, path: String, requests: &mut Vec<Request>) {
        let dialog = &self.lists.dialog;
        let root = dialog
            .root
            .clone()
            .filter(|_| dialog.open && dialog.mode == PlaylistMode::Add);
        let Some(root) = root.filter(|_| dialog.job.is_none()) else {
            self.events.push(Patch::JobDone {
                job,
                ok: false,
                stale: false,
            });
            return;
        };
        let tracks = dialog.tracks.clone();
        self.lists.dialog.job = Some(job);
        self.lists.dialog.error = None;
        self.change_playlists(Some(job), root, Change::Add { path, tracks }, requests);
    }

    pub(super) fn playlist_dialog_view(&self) -> PlaylistDialogView {
        let dialog = &self.lists.dialog;
        if !dialog.open {
            return PlaylistDialogView::default();
        }
        let root = dialog.root.as_deref().unwrap_or_default();
        let mut choices: Vec<PlaylistChoice> = if dialog.mode == PlaylistMode::Add {
            self.playlists_of(root)
                .into_iter()
                .map(|one| PlaylistChoice {
                    count: one.entries.len() as u32,
                    path: one.path,
                    name: one.name,
                })
                .collect()
        } else {
            Vec::new()
        };
        let locale = &self.settings.labels.locale;
        choices.sort_by(|left, right| self.collator.compare(&left.name, &right.name, locale));
        let title = match dialog.mode {
            PlaylistMode::Add => Text::new("playlist.addTitle"),
            PlaylistMode::Queue => Text::new("playlist.queueTitle"),
            PlaylistMode::Rename => Text::new("playlist.renameTitle").with("name", &dialog.name),
            PlaylistMode::Delete => Text::new("playlist.deleteTitle").with("name", &dialog.name),
        };
        let hint = (dialog.mode != PlaylistMode::Rename)
            .then(|| new_playlist_path(&dialog.typed))
            .flatten()
            .map(|path| Text::new("playlist.where").with("path", path));
        PlaylistDialogView {
            open: true,
            mode: dialog.mode,
            root: dialog.root.clone(),
            path: dialog.path.clone(),
            name: dialog.name.clone(),
            label: dialog.label.clone(),
            sub: dialog.sub,
            choices,
            problem: self.playlist_problem(),
            error: dialog.error.clone(),
            hint,
            title: Some(title),
            busy: dialog.job.is_some(),
            ready: self.playlist_ready(),
        }
    }
}
