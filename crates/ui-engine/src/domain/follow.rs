//! The tree following the current row on a computer: a click on a folder opens it, and the folders
//! opened that way (not by their caret) close again once the current row leaves them. From
//! `src/helpers/follow.ts`.

use serde::{Deserialize, Serialize};

/// The folders open, and those of them a click opened.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct Opened {
    /// Open.
    pub expanded: Vec<String>,
    /// Opened by a click.
    pub auto: Vec<String>,
}

/// The folders open after the current row moves to `folder` (a folder's key; none for a track),
/// whose folders above it are `ancestors`: the ones opened by a click that hold neither close, and
/// `folder` opens (counted as opened by a click) unless it was open already.
pub fn follow_folder(state: &Opened, folder: Option<&str>, ancestors: &[String]) -> Opened {
    let keep = |key: &str| ancestors.iter().any(|ancestor| ancestor == key) || folder == Some(key);
    let closing: Vec<&String> = state.auto.iter().filter(|key| !keep(key)).collect();
    let open = |keys: &[String]| -> Vec<String> { keys.iter().filter(|key| !closing.contains(key)).cloned().collect() };
    let mut expanded = open(&state.expanded);
    let mut auto = open(&state.auto);
    if let Some(folder) = folder
        && !expanded.iter().any(|key| key == folder)
    {
        expanded.push(folder.to_string());
        auto.push(folder.to_string());
    }
    Opened { expanded, auto }
}

/// A folder opened or closed by its caret is the person's: it is no longer one a click opened.
pub fn by_caret(auto: &[String], folder: &str) -> Vec<String> {
    auto.iter().filter(|key| *key != folder).cloned().collect()
}

/// Albums by artist keeps one artist open (the owner, 2026-11-25): of the groups at the top
/// (`tops`), only `keep` (the one holding the current row) stays among the folders open; the albums
/// under any of them keep their own state. With no `keep`, the top ones all close.
pub fn one_top_open(expanded: &[String], tops: &[String], keep: Option<&str>) -> Vec<String> {
    let closing = |key: &str| tops.iter().any(|top| top == key) && keep != Some(key);
    expanded.iter().filter(|key| !closing(key)).cloned().collect()
}
