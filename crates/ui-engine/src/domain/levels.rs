//! A phone's list of the library: no nesting. The folders (or a view's groups) that are open are
//! listed first, from the top one down, one per level, and under them only what the last of them
//! holds. From `src/helpers/levels.ts`.

use super::types::{TreeRow, TreeRowKind};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// The open folders, and what the last of them holds.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Levels {
    /// The open folders, from the top one down: one per level.
    pub open: Vec<TreeRow>,
    /// What the last of them holds; with none open, the list's top level.
    pub rows: Vec<TreeRow>,
}

fn is_folder(row: &TreeRow) -> bool {
    row.kind == Some(TreeRowKind::Album)
}

/// The levels of the tree's visible `rows`: at each level the first open folder is the one followed.
pub fn levels_of(rows: &[TreeRow]) -> Levels {
    let mut open: Vec<TreeRow> = Vec::new();
    let mut parent: Option<String> = None;
    while let Some(next) = rows
        .iter()
        .find(|row| row.parent_key == parent && is_folder(row) && row.expanded == Some(true))
    {
        open.push(next.clone());
        parent = Some(next.key.clone());
    }
    let rows = rows.iter().filter(|row| row.parent_key == parent).cloned().collect();
    Levels { open, rows }
}

/// The folders from the top down to the row `row_key` (itself last, if it is a folder).
fn path_to(rows: &[TreeRow], row_key: &str) -> Vec<String> {
    let by_key: HashMap<&str, &TreeRow> = rows.iter().rev().map(|row| (row.key.as_str(), row)).collect();
    let mut path = Vec::new();
    let mut row = by_key.get(row_key).copied();
    while let Some(step) = row {
        if is_folder(step) {
            path.insert(0, step.album.clone());
        }
        row = step.parent_key.as_deref().and_then(|key| by_key.get(key).copied());
    }
    path
}

/// `expanded` with, of the folders in `rows`, only `keep` open: the ones the list does not show stay.
fn only_open(rows: &[TreeRow], expanded: &[String], keep: &[String]) -> Vec<String> {
    let shown: HashSet<&str> = rows
        .iter()
        .filter(|row| is_folder(row))
        .map(|row| row.album.as_str())
        .collect();
    let mut out: Vec<String> = expanded
        .iter()
        .filter(|key| !shown.contains(key.as_str()) || keep.contains(key))
        .cloned()
        .collect();
    out.extend(keep.iter().filter(|key| !expanded.contains(key)).cloned());
    out
}

/// The open folders once the folder of row `row_key` is entered: it and the ones above it.
pub fn open_on_entering(rows: &[TreeRow], expanded: &[String], row_key: &str) -> Vec<String> {
    only_open(rows, expanded, &path_to(rows, row_key))
}

/// The open folders once the open folder of row `row_key` is left: the ones above it.
pub fn open_on_leaving(rows: &[TreeRow], expanded: &[String], row_key: &str) -> Vec<String> {
    let mut path = path_to(rows, row_key);
    path.pop();
    only_open(rows, expanded, &path)
}

/// What the list would hold once the last open level is left: the rows of the level above it, the
/// folder left among them, closed. With no level open, none.
pub fn level_above(rows: &[TreeRow]) -> Vec<TreeRow> {
    let Some(last) = levels_of(rows).open.pop() else {
        return Vec::new();
    };
    rows.iter()
        .filter(|row| row.parent_key == last.parent_key)
        .map(|row| {
            if row.key == last.key {
                TreeRow {
                    expanded: Some(false),
                    ..row.clone()
                }
            } else {
                row.clone()
            }
        })
        .collect()
}
