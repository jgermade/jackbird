//! What the album sheet shows, and its breadcrumb. From `src/helpers/scope.ts`.

use super::types::{Track, TreeRow, TreeRowKind};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::HashMap;

/// A label and the tracks under it (the root's, referred to: never copied).
#[derive(Serialize, Clone, Debug, PartialEq, Default)]
pub struct Scope<'a> {
    /// Its label.
    pub label: String,
    /// Its tracks.
    pub tracks: Vec<&'a Track>,
    /// Its tracks in the order to play (a view's group, a playlist).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ordered: Option<bool>,
    /// The whole root.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub whole: Option<bool>,
}

/// The root a scope is taken from.
#[derive(Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ScopedRoot<'a> {
    /// Its label.
    pub label: String,
    /// Its tracks: the library's, borrowed (a fixture's, owned).
    pub tracks: Cow<'a, [Track]>,
    /// The row the person is on.
    pub active_row_key: Option<String>,
    /// How the library lists it (Files when not given).
    pub view: Option<String>,
}

/// The album sheet's scope: a folder row's tracks, a track's folder, a view's group or the whole
/// root.
pub fn detail_scope<'a>(root: Option<&'a ScopedRoot<'_>>, rows: &[TreeRow]) -> Scope<'a> {
    let Some(root) = root else { return Scope::default() };
    let find = |key: &str| rows.iter().find(|row| row.key == key);
    let row = root.active_row_key.as_deref().and_then(find);
    if let Some(row) = row.filter(|row| row.in_view.is_some()) {
        let by_id: HashMap<&str, &Track> = root
            .tracks
            .iter()
            .rev()
            .map(|track| (track.id.as_str(), track))
            .collect();
        let tracks_of = |ids: &mut dyn Iterator<Item = &String>| -> Vec<&'a Track> {
            ids.filter_map(|id| by_id.get(id.as_str()).copied()).collect()
        };
        let group = if row.track_ids.is_some() {
            Some(row)
        } else {
            row.parent_key.as_deref().and_then(find)
        };
        if let Some((group, ids)) = group.and_then(|group| group.track_ids.as_ref().map(|ids| (group, ids))) {
            return Scope {
                label: group.label.clone(),
                tracks: tracks_of(&mut ids.iter()),
                ordered: Some(true),
                whole: None,
            };
        }
        let ids: Vec<&String> = rows.iter().filter_map(|row| row.track_id.as_ref()).collect();
        return Scope {
            label: root.label.clone(),
            tracks: tracks_of(&mut ids.into_iter()),
            ordered: Some(true),
            whole: Some(true),
        };
    }
    if let Some(row) = row.filter(|row| {
        row.kind == Some(TreeRowKind::Album) || (row.kind == Some(TreeRowKind::Track) && !row.album.is_empty())
    }) {
        let prefix = format!("{}/", row.album);
        return Scope {
            label: if row.kind == Some(TreeRowKind::Album) {
                row.label.clone()
            } else {
                row.album.clone()
            },
            tracks: root
                .tracks
                .iter()
                .filter(|track| track.relative_path.starts_with(&prefix))
                .collect(),
            ordered: None,
            whole: None,
        };
    }
    Scope {
        label: root.label.clone(),
        tracks: root.tracks.iter().collect(),
        ordered: None,
        whole: Some(true),
    }
}

/// One step of the album sheet's breadcrumb: a row to go back to, or the root's top (`key` none).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Crumb {
    /// The row's key.
    pub key: Option<String>,
    /// Its label.
    pub label: String,
}

/// Where the album sheet's scope comes from, as a breadcrumb.
pub fn scope_crumbs(root: Option<&ScopedRoot<'_>>, rows: &[TreeRow]) -> Vec<Crumb> {
    let Some(root) = root else { return Vec::new() };
    let by_key: HashMap<&str, &TreeRow> = rows.iter().rev().map(|row| (row.key.as_str(), row)).collect();
    let row = root.active_row_key.as_deref().and_then(|key| by_key.get(key).copied());
    let mut crumbs = match root.view.as_deref() {
        Some(view) if !view.is_empty() && view != "files" => Vec::new(),
        _ => vec![Crumb {
            key: None,
            label: root.label.clone(),
        }],
    };
    let Some(row) = row else { return crumbs };
    let shown = if row.kind == Some(TreeRowKind::Album) {
        Some(row)
    } else {
        row.parent_key.as_deref().and_then(|key| by_key.get(key).copied())
    };
    let Some(shown) = shown.filter(|shown| shown.kind == Some(TreeRowKind::Album)) else {
        return crumbs;
    };
    if row.in_view.is_some() && shown.track_ids.is_none() {
        return crumbs;
    }
    let mut chain = Vec::new();
    let mut step = Some(shown);
    while let Some(current) = step {
        if current.kind == Some(TreeRowKind::Album) {
            chain.insert(
                0,
                Crumb {
                    key: Some(current.key.clone()),
                    label: current.label.clone(),
                },
            );
        }
        step = current.parent_key.as_deref().and_then(|key| by_key.get(key).copied());
    }
    crumbs.extend(chain);
    crumbs
}
