//! Which tracks are selected, and the one a range extends from. From `src/helpers/selection.ts`.

use serde::{Deserialize, Serialize};

/// A selection.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
pub struct Selection {
    /// The tracks selected, in the order they were.
    pub selected: Vec<String>,
    /// The first track clicked.
    pub anchor: Option<String>,
}

/// How a click selects.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Mode {
    /// Adds or removes it (a plain click).
    Toggle,
    /// Adds every track between the anchor and it (Shift).
    Range,
}

fn unique(ids: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for id in ids {
        if !out.contains(&id) {
            out.push(id);
        }
    }
    out
}

/// The selection after a click on `track_id`, `order` the order the tracks are shown in.
pub fn next_selection(current: &Selection, track_id: &str, mode: Mode, order: &[String]) -> Selection {
    let anchor = Some(current.anchor.clone().unwrap_or_else(|| track_id.to_string()));
    if mode == Mode::Toggle {
        let selected = if current.selected.iter().any(|id| id == track_id) {
            current.selected.iter().filter(|id| *id != track_id).cloned().collect()
        } else {
            current.selected.iter().cloned().chain([track_id.to_string()]).collect()
        };
        return Selection { selected, anchor };
    }
    let start = current
        .anchor
        .as_deref()
        .or(current.selected.first().map(String::as_str))
        .unwrap_or(track_id);
    let from = order.iter().position(|id| id == start);
    let to = order.iter().position(|id| id == track_id);
    let (Some(from), Some(to)) = (from, to) else {
        return Selection {
            selected: vec![track_id.to_string()],
            anchor,
        };
    };
    let range = order[from.min(to)..=from.max(to)].iter().cloned();
    Selection {
        selected: unique(current.selected.iter().cloned().chain(range)),
        anchor,
    }
}

/// The selection with `track_ids` all added (`on`) or all removed, the rest as it was.
pub fn select_many(current: &Selection, track_ids: &[String], on: bool) -> Selection {
    if on {
        let selected = unique(current.selected.iter().chain(track_ids).cloned());
        let anchor = current.anchor.clone().or_else(|| track_ids.first().cloned());
        return Selection { selected, anchor };
    }
    Selection {
        selected: current
            .selected
            .iter()
            .filter(|id| !track_ids.contains(id))
            .cloned()
            .collect(),
        anchor: current.anchor.clone(),
    }
}

/// How many of `track_ids` are selected: "all", "some" or "none" (also when there are none).
pub fn chosen_state(selected: &[String], track_ids: &[String]) -> &'static str {
    let count = track_ids.iter().filter(|id| selected.contains(id)).count();
    if count == 0 {
        "none"
    } else if count == track_ids.len() {
        "all"
    } else {
        "some"
    }
}

/// The tracks a track's menu opens the selection dialog on: none of its own when the track is in
/// the selection, else that track alone.
pub fn menu_dialog_targets(selected: &[String], track_id: &str) -> Option<Vec<String>> {
    (!selected.iter().any(|id| id == track_id)).then(|| vec![track_id.to_string()])
}

/// The tracks the selection dialog works on: its own targets, else the selection.
pub fn dialog_track_ids(selected: &[String], targets: Option<&[String]>) -> Vec<String> {
    targets.unwrap_or(selected).to_vec()
}
