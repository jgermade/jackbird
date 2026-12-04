//! The library's tree in Files as rows, and its keys. From `src/helpers/tree.ts`; the order is the
//! engine's own (`crate::tree::order`), so the rows and the engine's window cannot sort apart.

use super::formats::codec_label;
use super::types::{Track, TreeRow, TreeRowKind};
use crate::text::Collator;
use crate::tree::{Entry, order};
use serde::Serialize;
use std::collections::{BTreeSet, HashMap};

/// The library tree as flat rows, in display order: each folder, sorted by name, then the tracks
/// directly in it, sorted by path; a folder's content only when its path is in `expanded`.
pub fn build_wizard_rows(tracks: &[Track], expanded: &[String], collator: &dyn Collator) -> Vec<TreeRow> {
    let open: BTreeSet<String> = expanded.iter().cloned().collect();
    let mut by_path: HashMap<&str, Vec<&Track>> = HashMap::new();
    for track in tracks {
        by_path.entry(&track.relative_path).or_default().push(track);
    }
    // Each path once: two tracks of one path are both listed where it is.
    let mut paths: Vec<&str> = Vec::new();
    for track in tracks {
        if by_path[track.relative_path.as_str()]
            .first()
            .is_some_and(|first| std::ptr::eq(*first, track))
        {
            paths.push(&track.relative_path);
        }
    }
    let mut rows = Vec::new();
    // The open folders' keys above the current row, by depth.
    let mut parents: Vec<String> = Vec::new();
    for entry in order(paths, &open, collator) {
        match entry {
            Entry::Folder { path, depth, expanded } => {
                parents.truncate(depth as usize);
                let key = format!("folder:{path}");
                rows.push(TreeRow {
                    key: key.clone(),
                    kind: Some(TreeRowKind::Album),
                    label: crate::tree::name_of(&path).into(),
                    album: path,
                    expanded: Some(expanded),
                    parent_key: parents.last().cloned(),
                    depth,
                    ..TreeRow::default()
                });
                parents.push(key);
            }
            Entry::Track { path, depth } => {
                parents.truncate(depth as usize);
                let folder = path.rfind('/').map_or("", |at| &path[..at]);
                for track in &by_path[path.as_str()] {
                    let name = crate::tree::name_of(&track.relative_path);
                    rows.push(TreeRow {
                        key: format!("track:{}", track.id),
                        kind: Some(TreeRowKind::Track),
                        album: folder.into(),
                        label: if name.is_empty() {
                            track.name.clone()
                        } else {
                            name.into()
                        },
                        track_id: Some(track.id.clone()),
                        track_number: Some(track.metadata.track_number.clone()),
                        artist: Some(track.metadata.artist.clone()),
                        relative_path: Some(track.relative_path.clone()),
                        format: Some(codec_label(&track.relative_path, track.audio.as_ref())),
                        pending: track.pending.filter(|pending| *pending),
                        parent_key: parents.last().cloned(),
                        depth,
                        ..TreeRow::default()
                    });
                }
            }
        }
    }
    rows
}

/// What a key does in the tree.
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(untagged)]
pub enum TreeKeyAction {
    /// Move to a row.
    Move {
        /// Its key.
        #[serde(rename = "move")]
        to: String,
    },
    /// Open or close a folder.
    Toggle {
        /// Its path.
        toggle: String,
    },
    /// Play a row.
    Play {
        /// Its key.
        play: String,
    },
    /// Select or deselect a track; with Shift, select up to it.
    Pick {
        /// Its id.
        pick: String,
        /// With Shift.
        range: bool,
    },
}

/// The tree's keys over the visible rows: arrows move, open and close; Enter plays; Space picks.
pub fn tree_key_action(
    rows: &[TreeRow],
    active_key: Option<&str>,
    key: &str,
    shift_key: bool,
) -> Option<TreeKeyAction> {
    if rows.is_empty() {
        return None;
    }
    let index = rows.iter().position(|row| Some(row.key.as_str()) == active_key);
    let row = index.map(|index| &rows[index]);
    match key {
        "Enter" => return row.map(|row| TreeKeyAction::Play { play: row.key.clone() }),
        " " => {
            return row
                .filter(|row| row.kind == Some(TreeRowKind::Track))
                .and_then(|row| row.track_id.clone().filter(|id| !id.is_empty()))
                .map(|pick| TreeKeyAction::Pick { pick, range: shift_key });
        }
        "ArrowUp" | "ArrowDown" | "ArrowLeft" | "ArrowRight" => {}
        _ => return None,
    }
    let (Some(index), Some(row)) = (index, row) else {
        return Some(TreeKeyAction::Move {
            to: rows[0].key.clone(),
        });
    };
    let below = rows[(index + 1).min(rows.len() - 1)].key.clone();
    let folder = row.kind == Some(TreeRowKind::Album);
    let open = row.expanded == Some(true);
    Some(match key {
        "ArrowUp" => TreeKeyAction::Move {
            to: rows[index.saturating_sub(1)].key.clone(),
        },
        "ArrowDown" => TreeKeyAction::Move { to: below },
        "ArrowRight" if folder && !open => TreeKeyAction::Toggle {
            toggle: row.album.clone(),
        },
        "ArrowRight" => TreeKeyAction::Move { to: below },
        _ if folder && open => TreeKeyAction::Toggle {
            toggle: row.album.clone(),
        },
        _ => {
            return row
                .parent_key
                .clone()
                .filter(|key| !key.is_empty())
                .map(|to| TreeKeyAction::Move { to });
        }
    })
}
