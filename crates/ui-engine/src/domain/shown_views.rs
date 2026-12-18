//! Which of the library's views have their key in its head (Settings, Library): every one unless
//! chosen otherwise, and never none (Artists alone, once left out by default, is no more: the
//! owner, 2026-12-17). Kept as their names,
//! comma-separated. From `src/helpers/shown-views.ts`.

use super::types::LibraryView::{self, *};

/// The views, in the order their keys stand.
pub const VIEW_ORDER: [LibraryView; 5] = [Files, Playlists, AlbumsByArtist, Albums, Compilations];

/// A view's name, as kept.
fn name(view: LibraryView) -> &'static str {
    match view {
        Files => "files",
        Playlists => "playlists",
        AlbumsByArtist => "albumsByArtist",
        Albums => "albums",
        Compilations => "compilations",
    }
}

/// The views shown when none were chosen.
pub fn default_shown() -> Vec<LibraryView> {
    VIEW_ORDER.to_vec()
}

/// The views shown, from what was kept: the known ones, in their order; the default when none.
pub fn shown_views_of(raw: Option<&str>) -> Vec<LibraryView> {
    let Some(raw) = raw else { return default_shown() };
    let kept: Vec<&str> = raw.split(',').map(str::trim).collect();
    // Artists, gone (2026-12-17), kept: as Albums by artist.
    let shown: Vec<LibraryView> = VIEW_ORDER
        .into_iter()
        .filter(|&view| kept.contains(&name(view)) || (view == AlbumsByArtist && kept.contains(&"artists")))
        .collect();
    if shown.is_empty() { default_shown() } else { shown }
}

/// The views shown once `view` is turned on or off; the last one shown stays.
pub fn toggled_view(shown: &[LibraryView], view: LibraryView, on: bool) -> Vec<LibraryView> {
    let next: Vec<LibraryView> = VIEW_ORDER
        .into_iter()
        .filter(|&one| if one == view { on } else { shown.contains(&one) })
        .collect();
    if next.is_empty() { shown.to_vec() } else { next }
}

/// The view to list a root in: its own if shown, else the first shown.
pub fn view_shown(view: LibraryView, shown: &[LibraryView]) -> LibraryView {
    if shown.contains(&view) {
        view
    } else {
        shown.first().copied().unwrap_or(view)
    }
}
