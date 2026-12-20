//! What a session keeps across a reload: the open roots, the music, the view and the tabs. From
//! `src/helpers/session.ts`. A root's handle is the host's (a path, a browser's handle): kept as
//! it is, compared as the host's `PartialEq` compares it.

use super::queue::{PlaybackQueue, QueueItem};
use super::types::LibraryView;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// How a root's tree is grouped.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum GroupingMode {
    /// Flat.
    Flat,
    /// By folder.
    Wizard,
}

/// What the session keeps of one open root.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SessionRoot<Handle> {
    /// Its id.
    pub id: String,
    /// Its name.
    pub label: String,
    /// Where it lives, as the host saved it.
    pub handle: Handle,
    /// How its tree is grouped.
    pub grouping_mode: GroupingMode,
    /// Its open folders.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expanded_albums: Option<Vec<String>>,
    /// Its current row.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_row_key: Option<Option<String>>,
    /// How the library listed it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view: Option<LibraryView>,
}

/// The open roots, in tab order, and the active one.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Session<Handle> {
    /// The open roots.
    pub roots: Vec<SessionRoot<Handle>>,
    /// The active one.
    pub active_root_id: Option<String>,
}

/// A saved view as one there is: the Songs view, gone, reads as Lists; anything else unknown, or
/// none, as Files.
pub fn known_view(view: &Value) -> LibraryView {
    if view == "songs" {
        return LibraryView::Playlists;
    }
    serde_json::from_value(view.clone()).unwrap_or(LibraryView::Files)
}

/// Where an open root lives: what the session keeps of it.
#[derive(Deserialize, Clone, Debug, PartialEq)]
pub struct Source<Handle> {
    /// What it saved.
    pub saved: Handle,
}

/// An open root, as the session reads it.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OpenRoot<Handle> {
    /// Its id.
    pub id: String,
    /// Its name.
    pub label: String,
    /// Where it lives.
    pub source: Source<Handle>,
    /// How its tree is grouped.
    pub grouping_mode: GroupingMode,
    /// Its open folders.
    pub expanded_albums: Vec<String>,
    /// Its current row.
    pub active_row_key: Option<String>,
    /// How the library lists it.
    pub view: LibraryView,
}

/// The session to save for these open roots.
pub fn session_of<Handle: Clone>(roots: &[OpenRoot<Handle>], active_root_id: Option<&str>) -> Session<Handle> {
    Session {
        roots: roots
            .iter()
            .map(|root| SessionRoot {
                id: root.id.clone(),
                label: root.label.clone(),
                handle: root.source.saved.clone(),
                grouping_mode: root.grouping_mode,
                expanded_albums: Some(root.expanded_albums.clone()),
                active_row_key: Some(root.active_row_key.clone()),
                view: Some(root.view),
            })
            .collect(),
        active_root_id: active_root_id.map(String::from),
    }
}

/// Whether saving `next` would change nothing of what was last saved. Nothing saved yet always
/// differs.
pub fn same_session<Handle: PartialEq>(last: Option<&Session<Handle>>, next: &Session<Handle>) -> bool {
    let Some(last) = last else { return false };
    if last.active_root_id != next.active_root_id || last.roots.len() != next.roots.len() {
        return false;
    }
    last.roots.iter().zip(&next.roots).all(|(root, other)| {
        let open = root.expanded_albums.as_deref().unwrap_or_default();
        let other_open = other.expanded_albums.as_deref().unwrap_or_default();
        root.id == other.id
            && root.label == other.label
            && root.handle == other.handle
            && root.grouping_mode == other.grouping_mode
            && root.active_row_key.clone().flatten() == other.active_row_key.clone().flatten()
            && root.view.unwrap_or(LibraryView::Files) == other.view.unwrap_or(LibraryView::Files)
            && open == other_open
    })
}

/// What the tab keeps of the music across a reload.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct SavedPlayback {
    /// The queue.
    pub queue: PlaybackQueue,
    /// Its current track.
    pub index: usize,
    /// Seconds into the track.
    pub position: f64,
    /// Whether it played.
    pub playing: bool,
}

/// A queue as saved: `{ items, sourceLabel }`, or, before queues spanned roots, `{ rootId,
/// trackIds, sourceLabel }`.
fn queue_from(value: &Value) -> Option<PlaybackQueue> {
    let record = value.as_object()?;
    let source_label = record.get("sourceLabel")?.as_str()?.to_string();
    if let Some(items) = record.get("items").and_then(Value::as_array) {
        let items: Option<Vec<QueueItem>> = items
            .iter()
            .map(|item| {
                let item = item.as_object()?;
                Some(QueueItem {
                    root_id: item.get("rootId")?.as_str()?.into(),
                    track_id: item.get("trackId")?.as_str()?.into(),
                    queued: (item.get("queued") == Some(&Value::Bool(true))).then_some(true),
                    mixed: None,
                    disc: None,
                })
            })
            .collect();
        return items
            .filter(|items| !items.is_empty())
            .map(|items| PlaybackQueue { items, source_label });
    }
    let root_id = record.get("rootId")?.as_str()?;
    let track_ids: Option<Vec<&str>> = record.get("trackIds")?.as_array()?.iter().map(Value::as_str).collect();
    let track_ids = track_ids.filter(|ids| !ids.is_empty())?;
    Some(PlaybackQueue {
        items: track_ids
            .into_iter()
            .map(|track_id| QueueItem {
                root_id: root_id.into(),
                track_id: track_id.into(),
                ..QueueItem::default()
            })
            .collect(),
        source_label,
    })
}

fn record(raw: Option<&str>) -> Option<Map<String, Value>> {
    match serde_json::from_str(raw.filter(|raw| !raw.is_empty())?) {
        Ok(Value::Object(record)) => Some(record),
        _ => None,
    }
}

/// The music saved before a reload, from its text; none when there is none or it is not one.
pub fn parse_playback_state(raw: Option<&str>) -> Option<SavedPlayback> {
    let parsed = record(raw)?;
    let queue = queue_from(parsed.get("queue")?)?;
    let index = parsed
        .get("index")?
        .as_f64()
        .filter(|index| index.fract() == 0.0 && *index >= 0.0 && (*index as usize) < queue.items.len())?;
    let position = parsed
        .get("position")?
        .as_f64()
        .filter(|position| position.is_finite() && *position >= 0.0)?;
    let playing = parsed.get("playing")?.as_bool()?;
    Some(SavedPlayback {
        queue,
        index: index as usize,
        position,
        playing,
    })
}

/// The phone's panel.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Panel {
    /// The library.
    Library,
    /// Details.
    Details,
}

/// What the tab keeps of the view across a reload.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SavedView {
    /// The phone's panel.
    pub panel: Panel,
    /// The tree's scroll.
    pub tree_scroll: f64,
    /// The sheet's scroll.
    pub sheet_scroll: f64,
}

/// The view saved before a reload; anything missing or wrong reads as the start.
pub fn parse_view_state(raw: Option<&str>) -> SavedView {
    let start = SavedView {
        panel: Panel::Library,
        tree_scroll: 0.0,
        sheet_scroll: 0.0,
    };
    let Some(parsed) = record(raw) else { return start };
    let scroll = |key: &str| {
        parsed
            .get(key)
            .and_then(Value::as_f64)
            .filter(|value| value.is_finite() && *value > 0.0)
            .unwrap_or(0.0)
    };
    SavedView {
        panel: if parsed.get("panel") == Some(&Value::from("details")) {
            Panel::Details
        } else {
            Panel::Library
        },
        tree_scroll: scroll("treeScroll"),
        sheet_scroll: scroll("sheetScroll"),
    }
}

/// A tab of the last session, as kept where it can be read at once on the next start.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct SessionTab {
    /// Its id.
    pub id: String,
    /// Its name.
    pub label: String,
}

/// The tabs a session holds, in order.
pub fn session_tabs_of<Handle>(session: &Session<Handle>) -> Vec<SessionTab> {
    session
        .roots
        .iter()
        .map(|root| SessionTab {
            id: root.id.clone(),
            label: root.label.clone(),
        })
        .collect()
}

/// The tabs kept as text; none when there is nothing, or it cannot be read.
pub fn parse_session_tabs(text: Option<&str>) -> Vec<SessionTab> {
    let Some(Ok(Value::Array(items))) = text.filter(|text| !text.is_empty()).map(serde_json::from_str::<Value>) else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| {
            Some(SessionTab {
                id: item.get("id")?.as_str()?.into(),
                label: item.get("label")?.as_str()?.into(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As `session.test.ts` has it: a value JSON does not hold (none at all).
    #[test]
    fn a_saved_view_as_one_there_is() {
        assert_eq!(known_view(&Value::Null), LibraryView::Files);
        assert_eq!(known_view(&Value::from("songs")), LibraryView::Playlists);
        assert_eq!(known_view(&Value::from("albums")), LibraryView::Albums);
        assert_eq!(known_view(&Value::from(3)), LibraryView::Files);
    }
}
