//! The library's tree without its songs (a preference: Settings, "Songs in the library"): its
//! folders and groups only, a song reached through Details. Each row says whether it is a leaf, a
//! folder or group that holds no other, which a phone opens in Details instead of entering. From
//! `src/helpers/folders.ts`.

use super::types::{LibraryView, TreeRow, TreeRowKind};
use std::collections::BTreeSet;

/// The folders that hold another folder, by path, from the tracks' paths.
pub fn folders_with_subfolders<'a>(paths: impl IntoIterator<Item = &'a str>) -> BTreeSet<String> {
    let mut parents = BTreeSet::new();
    for path in paths {
        let folders: Vec<&str> = path.split('/').collect();
        let folders = &folders[..folders.len().saturating_sub(1)];
        for depth in 1..folders.len() {
            parents.insert(folders[..depth].join("/"));
        }
    }
    parents
}

/// `rows` without their songs (and their discs, which only hold songs), each folder or group
/// marked a leaf or not, a leaf closed. `paths` are the root's tracks' paths.
pub fn without_songs<'a>(
    rows: &[TreeRow],
    view: LibraryView,
    paths: impl IntoIterator<Item = &'a str>,
) -> Vec<TreeRow> {
    let parents = (view == LibraryView::Files).then(|| folders_with_subfolders(paths));
    rows.iter()
        .filter(|row| row.kind == Some(TreeRowKind::Album))
        .map(|row| {
            // Files: a folder with none under it; Album artists: an album (an artist holds
            // albums); elsewhere every group.
            let leaf = match &parents {
                Some(parents) => !parents.contains(&row.album),
                None => view != LibraryView::AlbumsByArtist || row.depth > 0,
            };
            TreeRow {
                leaf: Some(leaf),
                expanded: if leaf { Some(false) } else { row.expanded },
                ..row.clone()
            }
        })
        .collect()
}
