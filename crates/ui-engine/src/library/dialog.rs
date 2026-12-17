//! The selection's dialog and its editor (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, P3,
//! step 2), from `src/lib/editor.ts`: which tracks it works on (a track's menu's, or the
//! selection), the tab it shows, and the edit tab's form: the values its tracks share, the varied
//! fields whose "Override" box is ticked, the compilation box, the cover, whose tags a save changes
//! in the family library, and the BPMs found for several tracks. Saving it merges the form into
//! each track's tags (`merge_draft`) and writes them through step 1's job; the dialog closes when
//! every file was written.
//!
//! The form is the engine's, but what is typed is the interface's first: a field typed
//! (`EditField`) is not sent back, so an echo arriving late never overwrites newer keystrokes. The
//! form goes out (`Patch::DialogForm`) only when the engine changed it: the dialog opened, a box
//! unticked, the compilation, the cover, a BPM, a song read again.

use super::{Library, Patch, Scope, Track};
use crate::domain::metadata::{TEXT_FIELDS, compute_common_metadata, field_name, get_varied_fields, merge_draft};
use crate::domain::roles::Role;
use crate::domain::selection::{dialog_track_ids, menu_dialog_targets};
use crate::domain::types::{Ordered, TrackMetadata};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// The dialog's tabs.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum DialogTab {
    /// The files' info.
    Info,
    /// Their tags.
    #[default]
    Edit,
    /// Their names.
    Rename,
    /// Removing them.
    Danger,
}

/// The dialog as the interface draws it (but its form: [`Patch::DialogForm`]).
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DialogView {
    /// Shown.
    pub open: bool,
    /// The tab shown.
    pub tab: DialogTab,
    /// The tracks a track's menu opened it on; none: the selection.
    pub targets: Option<Vec<String>>,
    /// The varied fields whose "Override" box is ticked while empty (and the compilation box
    /// unticked, the cover removed): emptied on every track.
    pub confirmed: Vec<String>,
    /// In the family library: whose tags a save changes.
    pub scope: Scope,
    /// The BPM found for each of several tracks, by id: a save writes each its own, unless one is
    /// typed for them all.
    pub bpms: Ordered<String>,
    /// The fields its tracks differ in (`coverDataUrl` among them).
    pub varied: Vec<String>,
    /// How its Delete tab deletes them (the active root's way).
    pub way: super::DeleteWay,
}

/// The dialog's state.
#[derive(Default)]
pub(super) struct Dialog {
    open: bool,
    tab: DialogTab,
    pub(super) targets: Option<Vec<String>>,
    form: TrackMetadata,
    confirmed: Vec<String>,
    pub(super) scope: Scope,
    bpms: Ordered<String>,
    /// The save (or renaming) it started.
    pub(super) job: Option<u64>,
    /// The form changed by the engine: sent.
    pub(super) form_changed: bool,
}

impl Library {
    /// The tracks the dialog works on, in the library's order.
    pub(super) fn dialog_tracks(&self) -> Vec<&Track> {
        let Some(root) = self.active_root() else {
            return Vec::new();
        };
        let ids: HashSet<String> = dialog_track_ids(&root.selected, self.dialog.targets.as_deref())
            .into_iter()
            .collect();
        if ids.is_empty() {
            return Vec::new();
        }
        root.tracks.iter().filter(|track| ids.contains(&track.id)).collect()
    }

    pub(super) fn dialog_tracks_owned(&self) -> Vec<Track> {
        self.dialog_tracks().into_iter().cloned().collect()
    }

    /// Opens the dialog on `tab`: on a track's menu's track (`track`) when it is not selected, else
    /// on the selection. What the person may change is their role's (S3, the account's). The form takes the values the
    /// tracks share.
    pub(super) fn open_dialog(&mut self, tab: DialogTab, track: Option<&str>) {
        let editor = self.can(Role::Editor);
        let Some(root) = self.active_root() else { return };
        let targets = track.and_then(|track| menu_dialog_targets(&root.selected, track));
        let (family, read_only, shared) = (root.caps.family, root.caps.read_only, root.caps.shared);
        self.dialog.targets = targets;
        let tracks = self.dialog_tracks();
        if tracks.is_empty() {
            self.dialog.targets = None;
            return;
        }
        let form = compute_common_metadata(&tracks);
        let dialog = &mut self.dialog;
        dialog.form = form;
        dialog.form_changed = true;
        dialog.confirmed.clear();
        dialog.bpms = Ordered::default();
        // A listener sees the files' info only (S3); in the family library they edit their own
        // version (F3); in someone's music shared with one, one saves one's own version (SH-D4).
        dialog.scope = if editor && !shared { Scope::Family } else { Scope::Mine };
        let may_change = editor && !read_only;
        // In the family library one edits one's own version and renames for oneself (each one's
        // names, 2026-12-17).
        dialog.tab = if may_change || (family && matches!(tab, DialogTab::Edit | DialogTab::Rename)) {
            tab
        } else {
            DialogTab::Info
        };
        dialog.open = true;
        self.notice.error = None;
    }

    pub(super) fn close_dialog(&mut self) {
        self.dialog.open = false;
    }

    pub(super) fn dialog_tab(&mut self, tab: DialogTab) {
        self.dialog.tab = tab;
    }

    pub(super) fn dialog_targets(&mut self, targets: Option<Vec<String>>) {
        self.dialog.targets = targets;
    }

    /// A field typed: the interface has it already.
    pub(super) fn edit_field(&mut self, field: &str, value: String) {
        if let Some(text) = TEXT_FIELDS.into_iter().find(|one| field_name(*one) == field) {
            *self.dialog.form.get_mut(text) = value;
        }
    }

    /// The "Override" box of a varied field: ticked, its value goes to every track; unticked, the
    /// field empties.
    pub(super) fn confirm_field(&mut self, field: &str, on: bool) {
        let dialog = &mut self.dialog;
        dialog.confirmed.retain(|one| one != field);
        if on {
            dialog.confirmed.push(field.into());
        } else if let Some(text) = TEXT_FIELDS.into_iter().find(|one| field_name(*one) == field) {
            dialog.form.get_mut(text).clear();
            dialog.form_changed = true;
        }
    }

    /// The "Compilation" box: ticked, every track is marked one ("1"); unticked, none is (the mark
    /// empties on every track, even where the selection varied).
    pub(super) fn set_compilation(&mut self, on: bool) {
        let dialog = &mut self.dialog;
        dialog.confirmed.retain(|one| one != "compilation");
        if !on {
            dialog.confirmed.push("compilation".into());
        }
        dialog.form.compilation = if on { "1".into() } else { String::new() };
        dialog.form_changed = true;
    }

    /// The cover chosen, or removed (on purpose: every track loses it, even where they had
    /// different ones).
    pub(super) fn set_cover(&mut self, cover: Option<String>) {
        let dialog = &mut self.dialog;
        dialog.confirmed.retain(|one| one != "coverDataUrl");
        if cover.is_none() {
            dialog.confirmed.push("coverDataUrl".into());
        }
        dialog.form.cover_data_url = cover;
        dialog.form_changed = true;
    }

    pub(super) fn set_scope(&mut self, scope: Scope) {
        self.dialog.scope = scope;
    }

    /// The BPMs worked out afresh (several tracks'): those found before are forgotten.
    pub(super) fn clear_bpms(&mut self) {
        self.dialog.bpms = Ordered::default();
    }

    /// A track's BPM worked out: one track's goes into the form, several tracks' are kept, each
    /// its own, for the save.
    pub(super) fn bpm_found(&mut self, track: &str, bpm: String) {
        if bpm.is_empty() {
            return;
        }
        if self.dialog_tracks().len() == 1 {
            self.dialog.form.bpm = bpm;
            self.dialog.form_changed = true;
        } else {
            self.dialog.bpms.set(track, bpm);
        }
    }

    /// Saves the form to the dialog's tracks (step 1's job, under `job`); the dialog closes when
    /// every file was written.
    pub(super) fn save_dialog(&mut self, job: u64, requests: &mut Vec<super::Request>) {
        let tracks = self.dialog_tracks_owned();
        let Some(root) = self.active.clone().filter(|_| !tracks.is_empty()) else {
            self.events.push(Patch::JobDone {
                job,
                ok: false,
                stale: false,
            });
            return;
        };
        let dialog = &self.dialog;
        let varied = get_varied_fields(&tracks);
        // The BPM worked out for each, where none was typed for them all (nor the field emptied on
        // purpose).
        let own_bpm = dialog.form.bpm.trim().is_empty() && !dialog.confirmed.iter().any(|one| one == "bpm");
        let items = tracks
            .iter()
            .map(|track| {
                let mut metadata = merge_draft(&track.metadata, &dialog.form, &varied, &dialog.confirmed);
                if let Some(bpm) = dialog.bpms.get(&track.id).filter(|_| own_bpm) {
                    metadata.bpm = bpm.clone();
                }
                super::SaveItem {
                    track: track.id.clone(),
                    metadata,
                }
            })
            .collect();
        let scope = dialog.scope;
        self.dialog.job = Some(job);
        self.save_tags(job, &root, items, scope, requests);
    }

    /// A save or a renaming ended: the dialog's closes it when it all worked, and lets the
    /// selection go when it was on it (the owner, 2026-12-17: "que se quite la selección sólo si
    /// se aplican cambios (guardar o renombrar)"); a song read again fills the form as it is now.
    pub(super) fn dialog_saved(&mut self, job: u64, ok: bool, stale: bool) {
        if self.dialog.job == Some(job) {
            self.dialog.job = None;
            if ok {
                self.dialog.open = false;
                if self.dialog.targets.take().is_none() {
                    self.clear_selection();
                }
            }
        }
        if stale && self.dialog.open {
            self.dialog.form = compute_common_metadata(&self.dialog_tracks());
            self.dialog.confirmed.clear();
            self.dialog.form_changed = true;
        }
    }

    /// Whether the dialog shows its Rename tab.
    pub(super) fn dialog_open_on_rename(&self) -> bool {
        self.dialog.open && self.dialog.tab == DialogTab::Rename
    }

    /// What the dialog shows now (its varied fields read only while it is open).
    pub(super) fn dialog_view(&self) -> DialogView {
        let dialog = &self.dialog;
        let varied = if dialog.open {
            get_varied_fields(&self.dialog_tracks())
                .0
                .into_iter()
                .filter_map(|(name, varies)| varies.then_some(name))
                .collect()
        } else {
            Vec::new()
        };
        DialogView {
            open: dialog.open,
            tab: dialog.tab,
            targets: dialog.targets.clone(),
            confirmed: dialog.confirmed.clone(),
            scope: dialog.scope,
            bpms: dialog.bpms.clone(),
            varied,
            way: self.delete_way(),
        }
    }

    /// The form, when the engine changed it.
    pub(super) fn dialog_form(&mut self) -> Option<TrackMetadata> {
        std::mem::take(&mut self.dialog.form_changed).then(|| self.dialog.form.clone())
    }
}
