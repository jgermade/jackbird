//! Dropping and copying songs (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, P3, step 6), from
//! `src/lib/dropping.ts` and `src/lib/copying.ts`.
//!
//! - **Where a drop goes.** The active root, by what it is ([`DropTarget`]): one's own music on a
//!   server (uploaded), a folder (written into it), or an iPod (staged and sent, the desktop app's),
//!   or why it cannot be (someone's music shared with one, a folder only read, an iPod not
//!   writable). Whether an iPod can be written is the interface's to find, and to say
//!   ([`super::Intent::IpodWritable`]).
//! - **The drop's dialog.** The songs dropped, read by the interface (their bytes are its own, kept
//!   under a handle), or a tab's songs copied ("Copy to…"); each one's new path by a pattern of one's
//!   own (a compilation's by its own), the tags it lacks for it, typed or read from its dropped path.
//!   The patterns are the interface's to keep, and the engine's to use.
//! - **Landing them** is a job: one song at a time ([`Effect::CopyIn`]: its bytes with its tags,
//!   where it goes; a folder's path made free first). Then a folder or a server is read again, and an
//!   iPod is sent what was staged ([`Effect::SendStaged`]). Each song's fate goes in the report.
//! - **"Copy to…"** offers the other tabs, those that cannot take songs off with why; the one chosen,
//!   the drop's dialog opens on it with the songs (only MP3s and FLACs: the rest are left out).

use super::{Effect, Kind, Library, Outcome, Patch, PreferencesChange, Request};
use crate::domain::drop::{
    DEFAULT_COMPILATION_PATTERN, DEFAULT_DROP_PATTERN, DEFAULT_READ_PATTERN, drop_path, free_path, missing_tags,
    pattern_for, recover_tags, tidy_tags,
};
use crate::domain::formats::is_audio_file;
use crate::domain::metadata::is_compilation;
use crate::domain::types::{TextField, TrackMetadata};
use crate::wire::Text;
use serde::{Deserialize, Serialize};
use std::collections::{HashSet, VecDeque};

/// What a drop's root is.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum TargetKind {
    /// One's own music on a server: uploaded.
    Server,
    /// A folder: written into it.
    #[default]
    Folder,
    /// An iPod: staged and sent.
    Ipod,
}

/// Where songs dropped (or copied) go.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DropTarget {
    /// The root.
    pub root: String,
    /// What it is.
    pub kind: TargetKind,
    /// Its name.
    pub label: String,
}

/// Where a song's bytes are.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum SongSource {
    /// Dropped: the interface keeps them under this handle.
    Dropped {
        /// The handle.
        handle: String,
    },
    /// A file of another root ("Copy to…").
    Track {
        /// The root.
        root: String,
        /// Its path there.
        path: String,
    },
}

/// A song dropped, as the interface read it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DroppedSong {
    /// The handle its bytes are kept under.
    pub handle: String,
    /// Its file's name.
    pub name: String,
    /// Its size, in bytes.
    pub size: f64,
    /// Its path in what was dropped.
    pub from: String,
    /// Its tags, as read.
    pub read: TrackMetadata,
}

/// A song in the dialog.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DropSongView {
    /// Its path in what was dropped (or in its tab).
    pub from: String,
    /// Where it would land.
    pub to: String,
    /// The tags its place needs that it lacks.
    pub missing: Vec<TextField>,
    /// Its tags, as they will be written.
    pub tags: TrackMetadata,
}

/// A song that could not land, and why.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DropFailure {
    /// Its path in what was dropped.
    pub from: String,
    /// Why.
    pub why: String,
}

/// What became of the songs.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DropReport {
    /// Landed.
    pub added: u32,
    /// There already.
    pub existing: u32,
    /// Not landed.
    pub failed: Vec<DropFailure>,
    /// Not songs (or not copied).
    pub left_out: u32,
}

/// What became of one song ([`Outcome::Copied`]).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum CopyResult {
    /// Landed (or, on a server, its tags suggested).
    #[default]
    Added,
    /// There already.
    Existing,
    /// Not landed.
    Failed,
}

/// The drop's dialog and its placeholder, as the interface draws them. The patterns are not sent
/// back (what is typed is the interface's).
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DropView {
    /// Where a drop on the active root would go…
    pub here: Option<DropTarget>,
    /// …or why it cannot.
    pub refusal: Option<Text>,
    /// The dialog shown.
    pub open: bool,
    /// Its songs come from another tab.
    pub copied: bool,
    /// The songs dropped are being read.
    pub reading: bool,
    /// Where they go.
    pub target: Option<DropTarget>,
    /// The songs.
    pub songs: Vec<DropSongView>,
    /// Those that lack tags their place needs.
    pub lacking: u32,
    /// Files that are not songs (or not copied).
    pub left_out: u32,
    /// A song is a compilation: their pattern shows too.
    pub compilations: bool,
    /// What reading the names filled.
    pub read_note: Option<Text>,
    /// Landing them.
    pub busy: bool,
    /// How many have landed (or not).
    pub done: u32,
    /// The one landing.
    pub current: String,
    /// The bytes of those done, and of them all.
    pub bytes_done: f64,
    /// The bytes of them all.
    pub bytes_total: f64,
    /// What became of them.
    pub report: Option<DropReport>,
    /// Why it all failed.
    pub error: Option<Text>,
}

/// How the interface names an iPod "Copy to…" is answered with: this, then its own name for it.
const IPOD_PLACE: &str = "ipod:";

/// A tab "Copy to…" offers.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CopyTab {
    /// The root.
    pub id: String,
    /// Its name.
    pub label: String,
    /// What it is, when it can take songs…
    pub kind: Option<TargetKind>,
    /// …or why it cannot.
    pub why: Option<Text>,
}

/// "Copy to…", as the interface draws it.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CopyView {
    /// Shown.
    pub open: bool,
    /// What the songs are called.
    pub label: Text,
    /// The other tabs, in their order.
    pub tabs: Vec<CopyTab>,
}

/// A song in the dialog.
#[derive(Clone)]
struct Song {
    source: SongSource,
    name: String,
    size: f64,
    from: String,
    tags: TrackMetadata,
}

/// Landing them.
pub(super) struct Job {
    id: u64,
    pub(super) root: String,
    kind: TargetKind,
    items: VecDeque<Song>,
    current: Option<Song>,
    taken: HashSet<String>,
    staged: u32,
}

/// The drop's dialog, "Copy to…", and what the engine knows of where songs can go.
pub(super) struct Drops {
    open: bool,
    copied: bool,
    reading: bool,
    target: Option<DropTarget>,
    songs: Vec<Song>,
    left_out: u32,
    pub(super) pattern: String,
    pub(super) read_pattern: String,
    pub(super) compilation_pattern: String,
    read_note: Option<Text>,
    done: u32,
    current: String,
    bytes_done: f64,
    report: Option<DropReport>,
    error: Option<Text>,
    pub(super) job: Option<Job>,
    /// The iPods' roots that can be written (the interface finds them).
    writable: HashSet<String>,
    /// "Copy to…": the root, its songs, what they are called.
    copy: Option<(String, Vec<String>, Text)>,
}

impl Default for Drops {
    fn default() -> Self {
        Drops {
            open: false,
            copied: false,
            reading: false,
            target: None,
            songs: Vec::new(),
            left_out: 0,
            pattern: DEFAULT_DROP_PATTERN.into(),
            read_pattern: DEFAULT_READ_PATTERN.into(),
            compilation_pattern: DEFAULT_COMPILATION_PATTERN.into(),
            read_note: None,
            done: 0,
            current: String::new(),
            bytes_done: 0.0,
            report: None,
            error: None,
            job: None,
            writable: HashSet::new(),
            copy: None,
        }
    }
}

impl Drops {
    fn pattern_of(&self, song: &Song) -> &str {
        pattern_for(&song.tags, &self.pattern, &self.compilation_pattern)
    }

    fn path_of(&self, song: &Song) -> String {
        drop_path(self.pattern_of(song), &song.name, &song.tags)
    }

    fn missing_of(&self, song: &Song) -> Vec<TextField> {
        missing_tags(self.pattern_of(song), &song.tags)
    }

    /// The dialog opened afresh.
    fn opened(&mut self, target: DropTarget, copied: bool, reading: bool) {
        self.open = true;
        self.copied = copied;
        self.reading = reading;
        self.target = Some(target);
        self.songs.clear();
        self.left_out = 0;
        self.read_note = None;
        self.done = 0;
        self.current.clear();
        self.bytes_done = 0.0;
        self.report = None;
        self.error = None;
    }
}

impl Library {
    /// Where a drop on a root goes, or why it cannot (a text's key).
    fn target_of(&self, id: Option<&str>) -> Result<DropTarget, &'static str> {
        let Some(root) = id.and_then(|id| self.root(id)) else {
            return Err("drop.noRoot");
        };
        let caps = &root.caps;
        let kind = if caps.family {
            if caps.shared {
                return Err("drop.shared");
            }
            TargetKind::Server
        } else if caps.ipod {
            if !self.drops.writable.contains(&root.id) {
                return Err("drop.ipodReadOnly");
            }
            TargetKind::Ipod
        } else if caps.read_only {
            return Err("drop.readOnly");
        } else {
            TargetKind::Folder
        };
        Ok(DropTarget {
            root: root.id.clone(),
            kind,
            label: root.label.clone(),
        })
    }

    pub(super) fn dropping(&self) -> bool {
        self.drops.job.is_some()
    }

    pub(super) fn ipod_writable(&mut self, root: String, writable: bool) {
        if writable {
            self.drops.writable.insert(root);
        } else {
            self.drops.writable.remove(&root);
        }
    }

    pub(super) fn drop_patterns(&mut self, pattern: String, read_pattern: String, compilation_pattern: String) {
        self.prefer(PreferencesChange {
            drop_pattern: Some(pattern),
            drop_read_pattern: Some(read_pattern),
            drop_compilation_pattern: Some(compilation_pattern),
            ..PreferencesChange::default()
        });
    }

    /// Files dropped on the active root, being read: the dialog opens (nothing where it cannot go).
    /// On the dialog still listing a drop's songs, they are read to join those; on its report, a
    /// drop anew. Not while songs are read or land, nor on "Copy to…" asking.
    pub(super) fn drop_started(&mut self) {
        if self.dropping() {
            return;
        }
        let drops = &mut self.drops;
        if drops.open && drops.report.is_none() {
            if !drops.copied && !drops.reading {
                drops.reading = true;
                drops.read_note = None;
            }
            return;
        }
        if let Ok(target) = self.target_of(self.active.as_deref()) {
            self.drops.opened(target, false, true);
        }
    }

    /// The songs dropped, read (their tags tidied), and how many files were not songs: added to
    /// those listed (none, on a drop anew).
    pub(super) fn drop_read(&mut self, songs: Vec<DroppedSong>, left_out: u32, error: Option<String>) {
        if !self.drops.open || !self.drops.reading {
            return;
        }
        self.drops.reading = false;
        self.drops.left_out += left_out;
        if let Some(error) = error {
            self.drops.error = Some(Text::plain(&error));
        }
        // The same file dropped again (its path in the drop and its size) is listed once.
        let listed: HashSet<(String, u64)> = self
            .drops
            .songs
            .iter()
            .map(|song| (song.from.clone(), song.size.to_bits()))
            .collect();
        let songs = songs
            .into_iter()
            .filter(|song| !listed.contains(&(song.from.clone(), song.size.to_bits())));
        self.drops.songs.extend(songs.map(|song| Song {
            source: SongSource::Dropped { handle: song.handle },
            tags: tidy_tags(&song.read),
            name: song.name,
            size: song.size,
            from: song.from,
        }));
    }

    /// A tag typed for a song.
    pub(super) fn drop_tag(&mut self, index: usize, tag: TextField, value: String) {
        if self.dropping() {
            return;
        }
        if let Some(song) = self.drops.songs.get_mut(index) {
            *song.tags.get_mut(tag) = value;
        }
    }

    /// What each song's dropped path gives of the tags it lacks, by the read pattern.
    pub(super) fn read_drop_names(&mut self) {
        if self.dropping() {
            return;
        }
        let pattern = self.drops.read_pattern.clone();
        let mut filled = 0;
        for song in &mut self.drops.songs {
            let read = recover_tags(&pattern, &song.from, &song.tags);
            if read.is_empty() {
                continue;
            }
            filled += 1;
            for (tag, value) in read {
                *song.tags.get_mut(tag) = value;
            }
            song.tags = tidy_tags(&song.tags);
        }
        self.drops.read_note = Some(if filled == 0 {
            Text::new("drop.readNone")
        } else {
            Text::counted("drop.readSome", filled)
        });
    }

    pub(super) fn close_drop(&mut self) {
        if self.dropping() {
            return;
        }
        self.drops.open = false;
        self.drops.reading = false;
        self.drops.songs.clear();
    }

    /// "Copy to…" asked for songs of a root.
    pub(super) fn ask_copy(&mut self, root: String, tracks: Vec<String>, label: Text) {
        if !tracks.is_empty() {
            self.drops.copy = Some((root, tracks, label));
        }
    }

    pub(super) fn close_copy(&mut self) {
        self.drops.copy = None;
    }

    /// The tab chosen: the drop's dialog opens on it with the songs, those not MP3s nor FLACs left out.
    pub(super) fn copy_to(&mut self, to: &str) {
        let Some((from, tracks, _)) = self.drops.copy.take() else {
            return;
        };
        // An iPod, by its drive's path: one the interface lists, whether or not it is a tab. Its
        // dialog is the interface's.
        if to.starts_with(IPOD_PLACE) {
            self.events
                .push(super::Patch::MenuAct(super::menus::MenuAct::SendToIpod {
                    root: from,
                    tracks,
                }));
            return;
        }
        if self.dropping() || to == from {
            return;
        }
        let Ok(target) = self.target_of(Some(to)) else { return };
        let Some(root) = self.root(&from) else { return };
        let mut left_out = 0;
        let songs: Vec<Song> = tracks
            .iter()
            .filter_map(|id| root.tracks.iter().find(|track| &track.id == id))
            .filter_map(|track| {
                if !is_audio_file(&track.relative_path) {
                    left_out += 1;
                    return None;
                }
                Some(Song {
                    source: SongSource::Track {
                        root: from.clone(),
                        path: track.relative_path.clone(),
                    },
                    name: track.name.clone(),
                    size: track.size,
                    from: track.relative_path.clone(),
                    tags: tidy_tags(&track.metadata),
                })
            })
            .collect();
        self.drops.opened(target, true, false);
        self.drops.songs = songs;
        self.drops.left_out = left_out;
    }

    /// Every song lands where the dialog says: a job, ended by [`Patch::JobDone`].
    pub(super) fn confirm_drop(&mut self, job: u64, requests: &mut Vec<Request>) {
        let target = self
            .drops
            .target
            .clone()
            .filter(|target| self.root(&target.root).is_some());
        let Some(target) = target.filter(|_| self.drops.open && !self.drops.reading && !self.dropping()) else {
            self.events.push(Patch::JobDone {
                job,
                ok: false,
                stale: false,
            });
            return;
        };
        // A folder's paths are made free against its files (and those landed before); a staging
        // folder's against those staged.
        let taken = match target.kind {
            TargetKind::Folder => self
                .root(&target.root)
                .map(|root| {
                    root.tracks
                        .iter()
                        .map(|track| track.relative_path.to_lowercase())
                        .collect()
                })
                .unwrap_or_default(),
            _ => HashSet::new(),
        };
        let drops = &mut self.drops;
        drops.done = 0;
        drops.bytes_done = 0.0;
        drops.error = None;
        drops.report = Some(DropReport {
            left_out: drops.left_out,
            ..DropReport::default()
        });
        drops.job = Some(Job {
            id: job,
            root: target.root.clone(),
            kind: target.kind,
            items: drops.songs.iter().cloned().collect(),
            current: None,
            taken,
            staged: 0,
        });
        self.land_next(requests);
    }

    fn land_next(&mut self, requests: &mut Vec<Request>) {
        let next = self.drops.job.as_mut().and_then(|job| job.items.pop_front());
        let Some(song) = next else {
            return self.landed(requests);
        };
        let path = self.drops.path_of(&song);
        let Some(job) = self.drops.job.as_mut() else { return };
        let path = match job.kind {
            TargetKind::Server => path,
            _ => {
                let free = free_path(&path, &job.taken);
                job.taken.insert(free.to_lowercase());
                free
            }
        };
        let root = job.root.clone();
        self.drops.current = song.name.clone();
        let effect = Effect::CopyIn {
            root: root.clone(),
            song: song.source.clone(),
            path,
            tags: tidy_tags(&song.tags),
        };
        job.current = Some(song);
        self.ask(&root, Kind::Land, effect, requests);
    }

    pub(super) fn land_done(&mut self, outcome: Outcome, requests: &mut Vec<Request>) {
        let Some(job) = self.drops.job.as_mut() else { return };
        let Some(song) = job.current.take() else { return };
        let report = self.drops.report.get_or_insert_with(DropReport::default);
        match outcome {
            Outcome::Copied {
                result: CopyResult::Added,
                ..
            } if job.kind == TargetKind::Ipod => job.staged += 1,
            Outcome::Copied {
                result: CopyResult::Added,
                ..
            } => report.added += 1,
            Outcome::Copied {
                result: CopyResult::Existing,
                ..
            } => report.existing += 1,
            Outcome::Copied { why, .. } => report.failed.push(DropFailure { from: song.from, why }),
            Outcome::Failed { message, .. } => report.failed.push(DropFailure {
                from: song.from,
                why: message,
            }),
            _ => {}
        }
        self.drops.done += 1;
        self.drops.bytes_done += song.size;
        self.land_next(requests);
    }

    /// Every song tried: an iPod is sent those staged; a folder or a server is read again.
    fn landed(&mut self, requests: &mut Vec<Request>) {
        let Some(job) = self.drops.job.as_ref() else { return };
        let root = job.root.clone();
        self.drops.current.clear();
        if job.kind == TargetKind::Ipod {
            let effect = Effect::SendStaged {
                root: root.clone(),
                any: job.staged > 0,
            };
            return self.ask(&root, Kind::Sent, effect, requests);
        }
        self.resync(&root, requests);
        self.land_end(None);
    }

    pub(super) fn sent_done(&mut self, outcome: Outcome) {
        match outcome {
            Outcome::Sent { count } => {
                if let Some(report) = self.drops.report.as_mut() {
                    report.added += count;
                }
                self.land_end(None);
            }
            Outcome::Failed { message, .. } => self.land_end(Some(Text::plain(&message))),
            _ => self.land_end(None),
        }
    }

    fn land_end(&mut self, error: Option<Text>) {
        let Some(job) = self.drops.job.take() else { return };
        self.drops.current.clear();
        let ok = error.is_none()
            && self
                .drops
                .report
                .as_ref()
                .is_some_and(|report| report.failed.is_empty());
        self.drops.error = error;
        self.events.push(Patch::JobDone {
            job: job.id,
            ok,
            stale: false,
        });
    }

    /// The root landed on closed: the songs left stop, and what was done is said.
    pub(super) fn drop_closed(&mut self) {
        if self.drops.job.is_some() {
            self.drops.current.clear();
            self.land_end(Some(Text::new("drop.closed")));
        }
    }

    pub(super) fn drop_view(&self) -> DropView {
        let drops = &self.drops;
        let (here, refusal) = match self.target_of(self.active.as_deref()) {
            Ok(target) => (Some(target), None),
            Err(why) => (None, Some(Text::new(why))),
        };
        let songs: Vec<DropSongView> = if drops.open {
            drops
                .songs
                .iter()
                .map(|song| DropSongView {
                    from: song.from.clone(),
                    to: drops.path_of(song),
                    missing: drops.missing_of(song),
                    tags: song.tags.clone(),
                })
                .collect()
        } else {
            Vec::new()
        };
        DropView {
            here,
            refusal,
            open: drops.open,
            copied: drops.copied,
            reading: drops.reading,
            target: drops.target.clone().filter(|_| drops.open),
            lacking: songs.iter().filter(|song| !song.missing.is_empty()).count() as u32,
            compilations: drops.open && drops.songs.iter().any(|song| is_compilation(&song.tags)),
            songs,
            left_out: drops.left_out,
            read_note: drops.read_note.clone(),
            busy: self.dropping(),
            done: drops.done,
            current: drops.current.clone(),
            bytes_done: drops.bytes_done,
            bytes_total: if drops.open {
                drops.songs.iter().map(|song| song.size).sum()
            } else {
                0.0
            },
            report: drops.report.clone().filter(|_| !self.dropping()),
            error: drops.error.clone(),
        }
    }

    pub(super) fn copy_view(&self) -> CopyView {
        let Some((from, _, label)) = &self.drops.copy else {
            return CopyView::default();
        };
        CopyView {
            open: true,
            label: label.clone(),
            tabs: self
                .roots
                .iter()
                .filter(|root| &root.id != from)
                .map(|root| {
                    let (kind, why) = match self.target_of(Some(&root.id)) {
                        Ok(target) => (Some(target.kind), None),
                        Err(why) => (None, Some(Text::new(why))),
                    };
                    CopyTab {
                        id: root.id.clone(),
                        label: root.label.clone(),
                        kind,
                        why,
                    }
                })
                .collect(),
        }
    }
}
