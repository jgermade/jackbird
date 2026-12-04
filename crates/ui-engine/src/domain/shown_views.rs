//! Which of the library's views have their key in its head (Settings, Library): every one but
//! Artists unless chosen otherwise (the owner, 2026-11-24), and never none. Kept as their names,
//! comma-separated. From `src/helpers/shown-views.ts`.

use super::types::LibraryView::{self, *};

/// The views, in the order their keys stand.
pub const VIEW_ORDER: [LibraryView; 6] = [Files, Playlists, Artists, AlbumsByArtist, Albums, Compilations];

/// A view's name, as kept.
fn name(view: LibraryView) -> &'static str {
    match view {
        Files => "files",
        Playlists => "playlists",
        Artists => "artists",
        AlbumsByArtist => "albumsByArtist",
        Albums => "albums",
        Compilations => "compilations",
    }
}

/// The views shown when none were chosen.
pub fn default_shown() -> Vec<LibraryView> {
    VIEW_ORDER.into_iter().filter(|&view| view != Artists).collect()
}

/// The views shown, from what was kept: the known ones, in their order; the default when none.
pub fn shown_views_of(raw: Option<&str>) -> Vec<LibraryView> {
    let Some(raw) = raw else { return default_shown() };
    let kept: Vec<&str> = raw.split(',').map(str::trim).collect();
    let shown: Vec<LibraryView> = VIEW_ORDER
        .into_iter()
        .filter(|&view| kept.contains(&name(view)))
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
