//! The session (P2, step 6): what a reload reopens, and where. From `src/lib/session.ts`.
//!
//! Once the host says the last session is restored (`restored`), the engine puts the root saved in
//! front back there (else the first restored with songs, else the first) and, after each input,
//! says what to keep whenever it changed (`keep`): the open roots, in tab order, each with its
//! view, open folders and current row, and the active one. A root read only (a folder Safari or
//! Firefox picked, an iPod) cannot be reopened: it is not kept.
//!
//! Where it is kept (IndexedDB, the desktop app's file, the phone's store), and each root's handle
//! and grouping beside it, are the host's: it reads the session back, reopens each source, and adds
//! each root (`addRoot`, not activated) before it says the session is restored.

use super::{Effect, Library, Request};
use crate::domain::types::LibraryView;
use serde::{Deserialize, Serialize};

/// What the session keeps of one open root (the host adds where it lives, and its grouping).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct KeptRoot {
    /// Its id.
    pub id: String,
    /// Its tab's name.
    pub label: String,
    /// How the library lists it.
    pub view: LibraryView,
    /// Its open folders.
    pub expanded_albums: Vec<String>,
    /// Its current row.
    pub active_row_key: Option<String>,
}

/// The open roots, in tab order, and the active one.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Kept {
    /// The open roots that can be reopened.
    pub roots: Vec<KeptRoot>,
    /// The active one.
    pub active_root_id: Option<String>,
}

impl Library {
    /// The session restored: the saved active root in front again if it was reopened, else the
    /// first with songs (an empty library should not hide a folder that has them), else the first.
    /// From now on the session is kept.
    pub(super) fn restored(&mut self, active: Option<String>) {
        let saved = active.filter(|id| self.root(id).is_some());
        let first = self
            .roots
            .iter()
            .find(|root| !root.tracks.is_empty())
            .or(self.roots.first())
            .map(|root| root.id.clone());
        if let Some(id) = saved.or(first) {
            self.active = Some(id);
        }
        self.keeping = true;
    }

    /// The session as it is now.
    fn session_now(&self) -> Kept {
        Kept {
            roots: self
                .roots
                .iter()
                .filter(|root| !root.caps.read_only)
                .map(|root| KeptRoot {
                    id: root.id.clone(),
                    label: root.label.clone(),
                    view: root.view,
                    expanded_albums: root.expanded_albums.clone(),
                    active_row_key: root.active_row_key.clone(),
                })
                .collect(),
            active_root_id: self.active.clone(),
        }
    }

    /// Says what to keep, when it changed (or a root was read from a new source: the host keeps
    /// where it lives) since the last time; nothing while the session is being restored.
    pub(super) fn keep(&mut self, requests: &mut Vec<Request>) {
        if !self.keeping {
            return;
        }
        let session = self.session_now();
        if !self.keep_again && self.kept.as_ref() == Some(&session) {
            return;
        }
        self.keep_again = false;
        self.kept = Some(session.clone());
        self.request(Effect::Keep { session }, None, requests);
    }
}
