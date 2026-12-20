//! The active root as the library and Details show it (P2, step 3): its tree's rows in its view
//! (with a phone's levels), what Details shows (the scope, its breadcrumb, its albums, the Lists
//! view's cards), the selection and the current row, and what a click, a key or a tap does to
//! them. From `src/lib/workspace.ts`'s derivations and actions.
//!
//! The view model goes out as one `shelf` patch carrying only what changed since the last one; the
//! rows go whole (a window of them, as P0's tree, waits for step 7's measures). The queue and the
//! player are still the interface's (P4): what plays goes out as a `play` patch for it to run.

use super::{Library, Notice, Patch, Root};
use crate::domain::albums::{AlbumGroup, group_albums};
use crate::domain::alike::{LIKE_COUNT, like_list};
use crate::domain::folders::without_songs;
use crate::domain::follow::{Opened, by_caret, follow_folder, one_top_open};
use crate::domain::levels::{Levels, levels_of, open_on_entering, open_on_leaving};
use crate::domain::lists::AUTO_KEY;
use crate::domain::lists::{
    ListCard, ListKind, ListLabels, list_cards, moment_card, smart_card, smart_key, smart_songs,
};
use crate::domain::scope::{Crumb, Scope, ScopedRoot, detail_scope, scope_crumbs};
use crate::domain::selection::{Mode, Selection, next_selection, select_many};
use crate::domain::tracks::collect_folder_paths;
use crate::domain::tree::{TreeKeyAction, build_wizard_rows, tree_key_action};
use crate::domain::types::{LibraryView, TreeRow, TreeRowKind};
use crate::domain::views::{
    Expanded, ViewLabels, album_artist_of, album_key_in, album_keys, build_view_rows, list_rows, track_place,
};
use crate::wire::Text;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// How long the shelf waits between two layouts while its root is read (the mirror's pace, as
/// `roots.ts` laid the library out at most every 400 ms): on a large root, laying it out after each
/// file read would be most of the reading's time.
const LAYOUT_EVERY_MS: f64 = 250.0;

/// While a root is read, the wait between two layouts is at least this many times what the last
/// one took, so laying out takes at most a quarter of the reading: a layout of 20,000 tracks
/// takes longer than `LAYOUT_EVERY_MS`, and was made again after every batch (P6 step 7).
const LAYOUT_SHARE: f64 = 3.0;

/// What the shelf is laid out with: the interface's words and preferences.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// The views' words, and the language.
    pub labels: ViewLabels,
    /// An album without a title.
    pub untitled: String,
}

/// What a click on a group's song plays with: a track's album, or its artist.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Group {
    /// Its album (Albums).
    Album,
    /// Its artist (Artists).
    Artist,
}

/// What a row plays (see [`Library::to_play`]).
pub struct ToPlay {
    /// Their root.
    pub root: String,
    /// The tracks, in the order they play.
    pub track_ids: Vec<String>,
    /// The one to start from.
    pub index: u32,
    /// The queue's name.
    pub label: Text,
    /// The track clicked.
    pub toggle: Option<String>,
}

/// What to do with the tracks a `play` intent finds.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum How {
    /// Play them from the one found (the one playing: paused or resumed, `toggle`).
    Play,
    /// Queue them after the one playing.
    Next,
    /// Queue them at the end.
    End,
    /// Queue them with the first loaded, paused (nothing starts by itself).
    Cue,
    /// Nothing: the interface wants the list (a menu's).
    List,
}

/// What Details shows: a label and its tracks, by id.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct ScopeView {
    /// Its label.
    pub label: String,
    /// Its tracks, by id, in order; sent only when `ordered` (else its albums name them: a large
    /// root's whole scope would name each of its tracks twice).
    pub track_ids: Vec<String>,
    /// Its tracks in the order they play (a view's group, a playlist); else its albums say it.
    pub ordered: bool,
    /// The whole root.
    pub whole: bool,
}

/// A disc of an album of Details.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DiscView {
    /// Its number.
    pub number: f64,
    /// Its tracks, by id, in order.
    pub track_ids: Vec<String>,
}

/// An album of Details.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AlbumView {
    /// Who it is by and its title, without case.
    pub key: String,
    /// Its title.
    pub title: String,
    /// Its artist.
    pub artist: String,
    /// Its first year.
    pub year: String,
    /// Its first track's genre.
    pub genre: String,
    /// The first cover one of its tracks has.
    pub cover_data_url: Option<String>,
    /// In disc-number order.
    pub discs: Vec<DiscView>,
}

impl From<AlbumGroup> for AlbumView {
    fn from(album: AlbumGroup) -> Self {
        AlbumView {
            key: album.key,
            title: album.title,
            artist: album.artist,
            year: album.year,
            genre: album.genre,
            cover_data_url: album.cover_data_url,
            discs: album
                .discs
                .into_iter()
                .map(|disc| DiscView {
                    number: disc.number,
                    track_ids: disc.tracks.into_iter().map(|track| track.id).collect(),
                })
                .collect(),
        }
    }
}

/// The shelf whole, as last sent.
#[derive(Clone, Debug, PartialEq, Default)]
pub(super) struct Shelf {
    root: Option<String>,
    rows: Vec<TreeRow>,
    levels: Levels,
    pub(super) scope: ScopeView,
    pub(super) crumbs: Vec<Crumb>,
    albums: Vec<AlbumView>,
    lists: Vec<ListCard>,
    /// What its albums were grouped from, besides its scope's tracks: kept while these stay.
    albums_from: AlbumsFrom,
}

/// What a shelf's albums depend on, besides which tracks its scope holds.
#[derive(Clone, Debug, PartialEq, Default)]
struct AlbumsFrom {
    /// [`Library::tracks_rev`] when they were grouped.
    tracks_rev: u64,
    by_artist: bool,
    untitled: String,
    locale: String,
}

/// What changed of the shelf; a part left out is as it was. With another root, every part.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct ShelfPatch {
    /// The active root.
    pub root: Option<String>,
    /// The tree's visible rows, in order.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rows: Option<Vec<TreeRow>>,
    /// A phone's list of the same rows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub levels: Option<Levels>,
    /// What Details shows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope: Option<ScopeView>,
    /// Where it comes from, as a breadcrumb.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub crumbs: Option<Vec<Crumb>>,
    /// Its tracks as albums and discs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub albums: Option<Vec<AlbumView>>,
    /// The Lists view's cards (none in the other views).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lists: Option<Vec<ListCard>>,
}

/// A root's rows: all of them, and without the songs when its view hides them.
struct Derived {
    all: Vec<TreeRow>,
    songless: Option<Vec<TreeRow>>,
}

impl Derived {
    /// What the tree shows.
    fn rows(&self) -> &[TreeRow] {
        self.songless.as_deref().unwrap_or(&self.all)
    }
}

fn scoped(root: &Root, row: Option<String>) -> ScopedRoot<'_> {
    ScopedRoot {
        label: root.label.clone(),
        tracks: std::borrow::Cow::Borrowed(&root.tracks),
        active_row_key: row,
        view: None,
    }
}

fn artists_of(root: &Root) -> HashMap<String, String> {
    root.snapshot
        .artists
        .as_ref()
        .map(|artists| artists.iter().cloned().collect())
        .unwrap_or_default()
}

fn is_folder(row: &TreeRow) -> bool {
    row.kind == Some(TreeRowKind::Album)
}

/// Where a track row is in the tracks it plays with: a playlist's entry by its place (a song can
/// be in a playlist twice; the missing entries before it do not count), another by its id.
fn place_of(row: &TreeRow, rows: &[TreeRow], ids: &[String]) -> Option<usize> {
    match row.playlist_index {
        None => ids.iter().position(|id| Some(id) == row.track_id.as_ref()),
        Some(at) => Some(
            rows.iter()
                .filter(|other| {
                    other.parent_key == row.parent_key
                        && other.track_id.is_some()
                        && other.playlist_index.unwrap_or(0) < at
                })
                .count(),
        ),
    }
}

impl Library {
    pub(super) fn active_root(&self) -> Option<&Root> {
        self.active.as_deref().and_then(|id| self.root(id))
    }

    fn active_root_mut(&mut self) -> Option<&mut Root> {
        let id = self.active.clone()?;
        self.root_mut(&id)
    }

    fn view_rows(&self, root: &Root, view: LibraryView, expanded: &Expanded) -> Vec<TreeRow> {
        let mut rows = build_view_rows(
            view,
            &root.tracks,
            expanded,
            &self.settings.labels,
            &root.playlists,
            &artists_of(root),
            self.prefs.now.articles_last,
            &*self.collator,
        );
        // "More like this" (2b), after the automatic lists, before the playlists.
        if let Some(like) = root.like.as_ref().filter(|_| view == LibraryView::Playlists) {
            let tracks = like_tracks(root, like);
            let at = rows
                .iter()
                .position(|row| row.depth == 0 && row.playlist.is_some())
                .unwrap_or(rows.len());
            rows.splice(at..at, list_rows(&like_key(&like.seed), &like.label, &tracks, expanded));
        }
        // The smart lists (2d), after it, each with the songs its search finds here.
        if view == LibraryView::Playlists {
            let at = rows
                .iter()
                .position(|row| row.depth == 0 && row.playlist.is_some())
                .unwrap_or(rows.len());
            let smart: Vec<TreeRow> = self
                .prefs
                .now
                .smart_lists
                .iter()
                .flat_map(|list| {
                    let tracks = smart_songs(&root.tracks, &list.query);
                    list_rows(&smart_key(&list.name), &list.name, &tracks, expanded)
                })
                .collect();
            rows.splice(at..at, smart);
        }
        rows
    }

    /// The active root's rows' keys, as its tree has them (for the tests).
    #[cfg(test)]
    pub(super) fn row_keys(&self) -> Vec<String> {
        self.active_root()
            .map(|root| self.derive(root).all.into_iter().map(|row| row.key).collect())
            .unwrap_or_default()
    }

    fn derive(&self, root: &Root) -> Derived {
        self.derive_open(root, root.view, &root.expanded_albums)
    }

    /// The rows Details looks the current row up in: the tree's, or, the current row closed away
    /// by the list going back up (`held_open`), the tree's with those folders open again.
    fn detail_rows<'d>(&self, root: &Root, derived: &'d Derived) -> std::borrow::Cow<'d, [TreeRow]> {
        let found = |rows: &[TreeRow]| match root.active_row_key.as_deref() {
            None => true,
            Some(key) => rows.iter().any(|row| row.key == key),
        };
        if found(&derived.all) {
            return std::borrow::Cow::Borrowed(&derived.all);
        }
        let mut open = root.expanded_albums.clone();
        open.extend(
            root.held_open
                .iter()
                .filter(|key| !root.expanded_albums.contains(key))
                .cloned(),
        );
        if !root.held_open.is_empty() {
            let rows = self.derive_open(root, root.view, &open).all;
            if found(&rows) {
                return std::borrow::Cow::Owned(rows);
            }
        }
        // Chosen in another view, which this one has no row of: that view's rows.
        if let Some(view) = root.kept_from.filter(|view| *view != root.view) {
            let rows = self.derive_open(root, view, &open).all;
            if found(&rows) {
                return std::borrow::Cow::Owned(rows);
            }
        }
        std::borrow::Cow::Borrowed(&derived.all)
    }

    fn derive_open(&self, root: &Root, view: LibraryView, expanded: &[String]) -> Derived {
        let all = match view {
            LibraryView::Files => build_wizard_rows(&root.tracks, expanded, &*self.collator),
            view => self.view_rows(root, view, &Expanded::Keys(expanded.to_vec())),
        };
        let songs = if view == LibraryView::Files {
            self.prefs.now.songs_in_folders
        } else {
            self.prefs.now.songs_in_views
        };
        let songless =
            (!songs).then(|| without_songs(&all, view, root.tracks.iter().map(|track| track.relative_path.as_str())));
        Derived { all, songless }
    }

    fn albums_of(&self, root: &Root, scope: &Scope) -> Vec<AlbumGroup> {
        group_albums(
            &scope.tracks,
            &self.settings.untitled,
            &self.settings.labels.locale,
            root.view == LibraryView::AlbumsByArtist,
            &*self.collator,
        )
    }

    /// A scope's tracks in the order they play: a view's own, else Details' (its albums by title,
    /// each by disc and number).
    fn play_order(&self, root: &Root, scope: &Scope) -> Vec<String> {
        if scope.ordered == Some(true) {
            return scope.tracks.iter().map(|track| track.id.clone()).collect();
        }
        self.albums_of(root, scope)
            .into_iter()
            .flat_map(|album| album.discs)
            .flat_map(|disc| disc.tracks)
            .map(|track| track.id)
            .collect()
    }

    pub(super) fn shelf_of(&self) -> Shelf {
        let Some(root) = self.active_root() else {
            return Shelf::default();
        };
        let derived = self.derive(root);
        let here = scoped(root, root.active_row_key.clone());
        let rows = self.detail_rows(root, &derived);
        let scope = detail_scope(Some(&here), &rows);
        let crumbs = scope_crumbs(Some(&here), &rows);
        let track_ids: Vec<String> = scope.tracks.iter().map(|track| track.id.clone()).collect();
        let albums_from = AlbumsFrom {
            tracks_rev: self.tracks_rev,
            by_artist: root.view == LibraryView::AlbumsByArtist,
            untitled: self.settings.untitled.clone(),
            locale: self.settings.labels.locale.clone(),
        };
        // Grouping a large root's albums is most of a layout: those sent are kept when nothing
        // they come from changed (a folder opened, a row picked in the same scope).
        let albums = match &self.shelf_sent {
            Some(sent)
                if sent.root.as_deref() == Some(root.id.as_str())
                    && sent.albums_from == albums_from
                    && sent.scope.track_ids == track_ids =>
            {
                sent.albums.clone()
            }
            _ => self.albums_of(root, &scope).into_iter().map(AlbumView::from).collect(),
        };
        let lists = if root.view == LibraryView::Playlists {
            let rows = derived.rows();
            let find = |key: &str| rows.iter().find(|row| row.key == key);
            let row = root.active_row_key.as_deref().and_then(find);
            let group = match row {
                Some(row) if is_folder(row) => Some(row),
                Some(row) => row.parent_key.as_deref().and_then(find),
                None => None,
            };
            let labels = ListLabels {
                all_songs: self.settings.labels.all_songs.clone(),
                liked: self.settings.labels.liked.clone(),
                locale: self.settings.labels.locale.clone(),
                auto: self.settings.labels.auto(),
            };
            let chosen = group.map(|group| group.key.as_str());
            // "More like this" (2b) and the smart lists (2d): the one chosen alone, or all of them
            // after the automatic lists.
            let mut extra: Vec<ListCard> = Vec::new();
            if let Some(like) = &root.like {
                extra.push(moment_card(
                    &like_key(&like.seed),
                    &like.label,
                    &like_tracks(root, like),
                ));
            }
            for list in &self.prefs.now.smart_lists {
                extra.push(smart_card(list, &smart_songs(&root.tracks, &list.query)));
            }
            match extra.iter().position(|card| Some(card.key.as_str()) == chosen) {
                Some(at) => vec![extra.swap_remove(at)],
                None => {
                    let mut cards = list_cards(&root.tracks, &root.playlists, &labels, chosen, &*self.collator);
                    if chosen.is_none() || cards.len() > 1 {
                        let at = cards
                            .iter()
                            .position(|card| matches!(card.kind, ListKind::Liked | ListKind::Playlist))
                            .unwrap_or(cards.len());
                        cards.splice(at..at, extra);
                    }
                    cards
                }
            }
        } else {
            Vec::new()
        };
        Shelf {
            root: Some(root.id.clone()),
            levels: levels_of(derived.rows()),
            rows: derived.songless.unwrap_or(derived.all),
            scope: ScopeView {
                label: scope.label,
                track_ids,
                ordered: scope.ordered == Some(true),
                whole: scope.whole == Some(true),
            },
            crumbs,
            albums,
            lists,
            albums_from,
        }
    }

    /// Whether the shelf (and the search) are to be laid out again now: at once after an intent,
    /// at a reading's pace while the active root is read.
    pub(super) fn layout_due(&mut self) -> bool {
        if !self.shelf_dirty {
            return false;
        }
        let now = self.now();
        let reading = self.active_root().is_some_and(|root| root.loading);
        let wait = LAYOUT_EVERY_MS.max(LAYOUT_SHARE * self.shelf_cost);
        if !self.shelf_urgent && reading && now - self.shelf_at < wait {
            return false;
        }
        self.shelf_dirty = false;
        self.shelf_urgent = false;
        true
    }

    /// The shelf's patch, if it changed.
    pub(super) fn shelf_patch(&mut self) -> Option<Patch> {
        let shelf = self.shelf_of();
        let sent = self.shelf_sent.take();
        let before = sent.filter(|sent| sent.root == shelf.root);
        let changed = |part: &dyn Fn(&Shelf) -> bool| before.as_ref().is_none_or(|before| !part(before));
        let patch = ShelfPatch {
            root: shelf.root.clone(),
            rows: changed(&|before| before.rows == shelf.rows).then(|| shelf.rows.clone()),
            levels: changed(&|before| before.levels == shelf.levels).then(|| shelf.levels.clone()),
            scope: changed(&|before| before.scope == shelf.scope).then(|| ScopeView {
                // Not in an order of their own: its albums name them (they are sent when they change).
                track_ids: if shelf.scope.ordered {
                    shelf.scope.track_ids.clone()
                } else {
                    Vec::new()
                },
                ..shelf.scope.clone()
            }),
            crumbs: changed(&|before| before.crumbs == shelf.crumbs).then(|| shelf.crumbs.clone()),
            albums: changed(&|before| before.albums == shelf.albums).then(|| shelf.albums.clone()),
            lists: changed(&|before| before.lists == shelf.lists).then(|| shelf.lists.clone()),
        };
        let same = before.is_some()
            && patch.rows.is_none()
            && patch.levels.is_none()
            && patch.scope.is_none()
            && patch.crumbs.is_none()
            && patch.albums.is_none()
            && patch.lists.is_none();
        self.shelf_sent = Some(shelf);
        (!same).then(|| Patch::Shelf(Box::new(patch)))
    }

    /// A click on a track's box: `range` (Shift) selects from the anchor to it, in the tree's
    /// order; else it is added or removed. The current row stays.
    pub(super) fn pick(&mut self, track: &str, range: bool) {
        let Some(root) = self.active_root() else { return };
        let derived = self.derive(root);
        let shown: Vec<String> = derived
            .rows()
            .iter()
            .filter(|row| row.kind == Some(TreeRowKind::Track))
            .filter_map(|row| row.track_id.clone())
            .collect();
        let order = if shown.is_empty() {
            root.tracks.iter().map(|track| track.id.clone()).collect()
        } else {
            shown
        };
        let current = Selection {
            selected: root.selected.clone(),
            anchor: root.anchor.clone(),
        };
        let mode = if range { Mode::Range } else { Mode::Toggle };
        let next = next_selection(&current, track, mode, &order);
        if let Some(root) = self.active_root_mut() {
            root.selected = next.selected;
            root.anchor = next.anchor;
        }
        self.notice = Notice::default();
    }

    /// All of `tracks` selected (`on`) or none of them (a disc's box), the rest as it was.
    pub(super) fn pick_many(&mut self, tracks: &[String], on: bool) {
        let Some(root) = self.active_root_mut() else { return };
        let current = Selection {
            selected: std::mem::take(&mut root.selected),
            anchor: root.anchor.take(),
        };
        let next = select_many(&current, tracks, on);
        root.anchor = if next.selected.is_empty() { None } else { next.anchor };
        root.selected = next.selected;
        self.notice = Notice::default();
    }

    pub(super) fn clear_selection(&mut self) {
        if let Some(root) = self.active_root_mut() {
            root.selected.clear();
            root.anchor = None;
        }
    }

    pub(super) fn set_current_row(&mut self, row: Option<String>) {
        if let Some(root) = self.active_root_mut() {
            root.active_row_key = row;
        }
    }

    /// In Albums by artist, its artists' keys (the groups at the top), which open one at a time.
    fn artist_tops(root: &Root, rows: &[TreeRow]) -> Vec<String> {
        if root.view != LibraryView::AlbumsByArtist {
            return Vec::new();
        }
        rows.iter()
            .filter(|row| is_folder(row) && row.depth == 0)
            .map(|row| row.album.clone())
            .collect()
    }

    /// A folder's caret: it opens or closes (an artist opened in Albums by artist closes the others).
    pub(super) fn toggle_folder(&mut self, folder: &str) {
        let Some(root) = self.active_root() else { return };
        let tops = if root.view == LibraryView::AlbumsByArtist {
            Self::artist_tops(root, self.derive(root).rows())
        } else {
            Vec::new()
        };
        let Some(root) = self.active_root_mut() else { return };
        root.auto_opened = by_caret(&root.auto_opened, folder);
        if root.expanded_albums.iter().any(|key| key == folder) {
            root.expanded_albums.retain(|key| key != folder);
            return;
        }
        let mut opened = root.expanded_albums.clone();
        opened.push(folder.into());
        root.expanded_albums = if tops.iter().any(|top| top == folder) {
            one_top_open(&opened, &tops, Some(folder))
        } else {
            opened
        };
    }

    /// A click on a row on a computer: it becomes current, a folder opens (closing again once the
    /// current row leaves it, unless its caret opened it) and the folders a click opened that do
    /// not hold it close.
    pub(super) fn follow_row(&mut self, key: &str) {
        let Some(root) = self.active_root() else { return };
        let derived = self.derive(root);
        let rows = derived.rows();
        let by_key: HashMap<&str, &TreeRow> = rows.iter().map(|row| (row.key.as_str(), row)).collect();
        let Some(row) = by_key.get(key) else { return };
        let mut ancestors: Vec<String> = Vec::new();
        let mut up = row.parent_key.as_deref().and_then(|parent| by_key.get(parent));
        while let Some(above) = up {
            if is_folder(above) {
                ancestors.push(above.album.clone());
            }
            up = above.parent_key.as_deref().and_then(|parent| by_key.get(parent));
        }
        let folder = is_folder(row).then(|| row.album.clone());
        let next = follow_folder(
            &Opened {
                expanded: root.expanded_albums.clone(),
                auto: root.auto_opened.clone(),
            },
            folder.as_deref(),
            &ancestors,
        );
        // Albums by artist: the artist holding the row the only one open (the owner, 2026-11-25).
        let tops = Self::artist_tops(root, rows);
        let artist = ancestors.last().cloned().or(folder);
        let expanded = if tops.is_empty() {
            next.expanded
        } else {
            one_top_open(&next.expanded, &tops, artist.as_deref())
        };
        let Some(root) = self.active_root_mut() else { return };
        root.auto_opened = next.auto.into_iter().filter(|key| expanded.contains(key)).collect();
        root.expanded_albums = expanded;
        root.active_row_key = Some(key.into());
    }

    /// A tap on a folder's row on a phone: its content takes the list, and it becomes current.
    pub(super) fn enter_level(&mut self, key: &str) {
        let Some(root) = self.active_root() else { return };
        let derived = self.derive(root);
        if !derived.rows().iter().any(|row| row.key == key) {
            return;
        }
        let expanded = open_on_entering(derived.rows(), &root.expanded_albums, key);
        let Some(root) = self.active_root_mut() else { return };
        // None is "opened by a click" any more: a computer's tree would close them behind the row.
        root.auto_opened.clear();
        root.held_open.clear();
        root.expanded_albums = expanded;
        root.active_row_key = Some(key.into());
    }

    /// A tap on an open level's row on a phone: it closes, with the ones under it, and the level
    /// holding it becomes current (at the top, none: the whole root); with `keep`, the current row
    /// stays (the owner, 2026-12-19: going back up the list lit "All", the whole root made current).
    pub(super) fn leave_level(&mut self, key: &str, keep: bool) {
        let Some(root) = self.active_root() else { return };
        let derived = self.derive(root);
        let Some(row) = derived.rows().iter().find(|row| row.key == key) else {
            return;
        };
        let parent = row.parent_key.clone();
        let expanded = open_on_leaving(derived.rows(), &root.expanded_albums, key);
        let Some(root) = self.active_root_mut() else { return };
        root.auto_opened.clear();
        if keep {
            let was = std::mem::replace(&mut root.expanded_albums, expanded);
            for key in was {
                if !root.held_open.contains(&key) {
                    root.held_open.push(key);
                }
            }
        } else {
            root.expanded_albums = expanded;
            root.active_row_key = parent;
        }
    }

    /// The library listed by `view`, the current row carried over (the owner, 2026-12-20: "la
    /// selección debería ser consistente"): the same row where the view has it (a song, or the
    /// view chosen in again), an album as its row there (Albums' `@album:` and Albums by artist's
    /// `@aba:`, its artist opened); the rows above it opened. Where the view has none (an artist
    /// with Albums shown: "no seleccionaría ninguno, para que no cambie la vista de detalle"), it
    /// stays the current row, nothing lit, Details showing it from the view it was chosen in
    /// (`kept_from`). The whole view stays the whole view ("All artists" becomes "All albums").
    pub(super) fn set_view(&mut self, view: LibraryView) {
        let Some(root) = self.active_root() else { return };
        let from = root.kept_from.unwrap_or(root.view);
        let carried = root
            .active_row_key
            .as_deref()
            .map(|key| self.carry(root, from, view, key));
        let Some(root) = self.active_root_mut() else { return };
        match carried {
            Some(Some((key, open))) => {
                for folder in open {
                    if !root.expanded_albums.contains(&folder) {
                        root.expanded_albums.push(folder);
                    }
                }
                root.active_row_key = Some(key);
                root.kept_from = None;
            }
            Some(None) => root.kept_from = Some(from),
            None => root.kept_from = None,
        }
        root.view = view;
    }

    /// The row `key` (chosen in `from`) is in `to`, and the folders to open above it; none when
    /// `to` has no row of it. Among Albums by artist, Albums and Compilations: the same key (a
    /// song's, an album's in Albums and Compilations), or an album's in the other's form. Into or
    /// out of Files and Playlists only the same view: there a song is in other places, or in a
    /// list of all of them, and lighting it would change what Details shows.
    fn carry(&self, root: &Root, from: LibraryView, to: LibraryView, key: &str) -> Option<(String, Vec<String>)> {
        let grouped = |view: LibraryView| {
            matches!(
                view,
                LibraryView::AlbumsByArtist | LibraryView::Albums | LibraryView::Compilations
            )
        };
        if !(from == to || grouped(from) && grouped(to)) {
            return None;
        }
        let open = Expanded::Every("all".into());
        let all_of = |view: LibraryView| match view {
            LibraryView::Files => build_wizard_rows(&root.tracks, &collect_folder_paths(&root.tracks), &*self.collator),
            view => self.view_rows(root, view, &open),
        };
        let rows = all_of(to);
        let by_key: HashMap<&str, &TreeRow> = rows.iter().map(|row| (row.key.as_str(), row)).collect();
        let above = |row: &TreeRow| {
            let mut open = Vec::new();
            let mut parent = row.parent_key.as_deref().and_then(|parent| by_key.get(parent));
            while let Some(up) = parent {
                open.insert(0, up.album.clone());
                parent = up.parent_key.as_deref().and_then(|parent| by_key.get(parent));
            }
            open
        };
        if let Some(row) = by_key.get(key) {
            return Some((key.to_owned(), above(row)));
        }
        // An album in the other form: Albums by artist's is `@aba:{artist}::{album}`, the album's
        // key (`@album:{album}`) after its artist's (`@artist:{artist}`).
        let aba_of = |row: &TreeRow| -> Option<String> {
            let artist = row.parent_key.as_deref()?.strip_prefix("@artist:")?;
            Some(format!("@aba:{artist}::"))
        };
        let found = if let Some(album) = key.strip_prefix("@album:") {
            rows.iter()
                .find(|row| aba_of(row).is_some_and(|head| row.key == format!("{head}{album}")))
        } else if key.starts_with("@aba:") {
            let mine = all_of(from);
            let head = mine.iter().find(|row| row.key == key).and_then(aba_of)?;
            let album = key.strip_prefix(head.as_str())?;
            by_key.get(format!("@album:{album}").as_str()).copied()
        } else {
            None
        };
        found.map(|row| (row.key.clone(), above(row)))
    }

    /// A track's album or artist: the library on Albums or Albums by artist, that group the current
    /// row (the artist by the album's artist there: the owner, 2026-12-17, "'Ir al artista' debería
    /// cambiar al modo artistas").
    /// "More like this" (2b): the songs nearest `track` in its root made a list, shown in Playlists'
    /// view and in Details, the current row (in place of the one asked before, if any).
    pub(super) fn more_like(&mut self, track: &str) {
        let Some(root) = self.active_root_mut() else { return };
        let Some(found) = root.tracks.iter().find(|one| one.id == track) else {
            return;
        };
        // Named by its seed, in no language: "≈ Song".
        let title = if found.metadata.title.trim().is_empty() {
            found.name.clone()
        } else {
            found.metadata.title.trim().to_owned()
        };
        let tracks = like_list(&root.tracks, track, LIKE_COUNT);
        root.like = Some(super::Like {
            seed: track.into(),
            label: format!("≈ {title}"),
            tracks,
        });
        root.view = LibraryView::Playlists;
        root.active_row_key = Some(like_key(track));
    }

    pub(super) fn go_to_group(&mut self, track: &str, group: Group) {
        let various = self.settings.labels.various_artists.clone();
        let Some(root) = self.active_root_mut() else { return };
        let Some(found) = root.tracks.iter().find(|one| one.id == track) else {
            return;
        };
        let (view, key) = match group {
            Group::Album => (LibraryView::Albums, album_key_in(&album_keys(&root.tracks), found)),
            Group::Artist => {
                let keys = album_keys(&root.tracks);
                let album = album_key_in(&keys, found);
                let members: Vec<_> = root
                    .tracks
                    .iter()
                    .filter(|one| album_key_in(&keys, one) == album)
                    .collect();
                (
                    LibraryView::AlbumsByArtist,
                    format!("@artist:{}", album_artist_of(&members, &various).to_lowercase()),
                )
            }
        };
        root.view = view;
        root.active_row_key = Some(key);
    }

    /// A key on the tree (on a phone's levels with `levels`): the arrows move and open or close
    /// folders, Enter plays the current row, Space picks the current track (Shift: up to it).
    pub(super) fn tree_key(&mut self, key: &str, shift: bool, levels: bool) {
        let Some(root) = self.active_root() else { return };
        let derived = self.derive(root);
        let listed = levels.then(|| levels_of(derived.rows()));
        let rows: Vec<TreeRow> = match &listed {
            Some(listed) => listed.open.iter().chain(&listed.rows).cloned().collect(),
            None => derived.rows().to_vec(),
        };
        match tree_key_action(&rows, root.active_row_key.as_deref(), key, shift) {
            None => {}
            Some(TreeKeyAction::Toggle { toggle }) => {
                let folder = rows.iter().find(|row| is_folder(row) && row.album == toggle);
                match folder.filter(|_| listed.is_some()) {
                    None => self.toggle_folder(&toggle),
                    Some(folder) if folder.expanded == Some(true) => self.leave_level(&folder.key, false),
                    Some(folder) => self.enter_level(&folder.key),
                }
            }
            Some(TreeKeyAction::Move { to }) => self.set_current_row(Some(to)),
            Some(TreeKeyAction::Play { play }) => self.play(Some(&play), None, How::Play),
            Some(TreeKeyAction::Pick { pick, range }) => self.pick(&pick, range),
        }
    }

    /// What plays: a tree row's (a track's folder from it, a folder's tracks from the first), else
    /// what Details shows (from `track`). Sent as a `play` patch for the interface's queue.
    pub(super) fn play(&mut self, row: Option<&str>, track: Option<&str>, how: How) {
        let Some(found) = self.to_play(row, track) else { return };
        self.play_tracks(found, how);
    }

    /// What a row (or Details from `track`) plays: its root, its tracks in order, the one to start
    /// from, its name, and the track clicked.
    pub(super) fn to_play(&self, row: Option<&str>, track: Option<&str>) -> Option<ToPlay> {
        let root = self.active_root()?;
        let derived = self.derive(root);
        let (scope, index, toggle) = match row {
            Some(key) => {
                let rows = derived.rows();
                let row = rows.iter().find(|row| row.key == key)?;
                let is_track = row.kind == Some(TreeRowKind::Track);
                if !is_track && !is_folder(row) {
                    return None;
                }
                let here = scoped(root, Some(key.into()));
                let scope = detail_scope(Some(&here), rows);
                let ids = self.play_order(root, &scope);
                let index = match &row.track_id {
                    Some(_) if is_track => place_of(row, rows, &ids),
                    _ => Some(0),
                };
                ((scope.label, ids), index, row.track_id.clone().filter(|_| is_track))
            }
            None => {
                let here = scoped(root, root.active_row_key.clone());
                let rows = self.detail_rows(root, &derived);
                let scope = detail_scope(Some(&here), &rows);
                let ids = self.play_order(root, &scope);
                let index = match track {
                    Some(track) => ids.iter().position(|id| id == track),
                    None => Some(0),
                };
                ((scope.label, ids), index, track.map(String::from))
            }
        };
        let ((label, track_ids), Some(index)) = (scope, index) else {
            return None;
        };
        (!track_ids.is_empty()).then(|| ToPlay {
            root: root.id.clone(),
            track_ids,
            index: index as u32,
            label: Text::plain(&label),
            toggle,
        })
    }

    /// An artist's picture set or taken away; the interfaces are told.
    pub(super) fn artist_picture(&mut self, id: &str, artist: &str, picture: Option<String>) {
        let key = crate::domain::views::artist_name(artist);
        self.indexes.remove(id);
        let Some(root) = self.root_mut(id) else { return };
        let mut artists = crate::domain::types::Ordered::default();
        for (name, one) in root.snapshot.artists.iter().flat_map(|artists| artists.iter()) {
            if *name != key {
                artists.set(name, one.clone());
            }
        }
        if let Some(picture) = picture {
            artists.set(&key, picture);
        }
        root.snapshot.artists = Some(artists.clone());
        self.shelf_dirty = true;
        self.events.push(Patch::Artists {
            root: id.into(),
            artists: Some(artists),
        });
    }

    /// The active root's tree row of `key`, as the tree shows it.
    pub(super) fn row_of(&self, key: &str) -> Option<TreeRow> {
        let root = self.active_root()?;
        self.derive(root).rows().iter().find(|row| row.key == key).cloned()
    }

    /// Tracks sent to the interface's queue (`how`), and, queued, what to say.
    pub(super) fn play_tracks(&mut self, found: ToPlay, how: How) {
        let n = found.track_ids.len() as u32;
        let said = match how {
            How::Next => Some(Text::counted("message.playNext", n).with_text("title", found.label.clone())),
            How::End => Some(Text::counted("message.queued", n).with_text("title", found.label.clone())),
            _ => None,
        };
        self.queue_found(found, how);
        if let Some(said) = said {
            self.events.push(Patch::Toast(said));
        }
    }

    /// Shows a track: its root active, the rows above it open in the root's view (Files when the
    /// view has no row of it), it the current row. With `details`, the view's other folders or
    /// groups close (a phone's way back goes up through the ones left).
    pub(super) fn show_track(&mut self, root_id: &str, track: &str, details: bool) {
        let Some(root) = self.root(root_id) else { return };
        let Some(found) = root.tracks.iter().find(|one| one.id == track) else {
            return;
        };
        let rows = (root.view != LibraryView::Files).then(|| {
            // The rows drawn all open, without the artists' pictures (they place nothing).
            build_view_rows(
                root.view,
                &root.tracks,
                &Expanded::Every("all".into()),
                &self.settings.labels,
                &root.playlists,
                &HashMap::new(),
                self.prefs.now.articles_last,
                &*self.collator,
            )
        });
        let place = rows.as_ref().and_then(|rows| track_place(rows, track));
        let open = match &place {
            Some(place) => place.open.clone(),
            None => collect_folder_paths(std::slice::from_ref(found)),
        };
        let shown: Option<HashSet<String>> = details.then(|| match (&place, &rows) {
            (Some(_), Some(rows)) => rows
                .iter()
                .filter(|row| is_folder(row))
                .map(|row| row.album.clone())
                .collect(),
            _ => collect_folder_paths(&root.tracks).into_iter().collect(),
        });
        let view = if place.is_some() { root.view } else { LibraryView::Files };
        let key = format!("track:{}", found.id);
        let Some(root) = self.root_mut(root_id) else { return };
        let mut expanded: Vec<String> = root
            .expanded_albums
            .iter()
            .filter(|key| shown.as_ref().is_none_or(|shown| !shown.contains(*key)))
            .cloned()
            .collect();
        for folder in open {
            if !expanded.contains(&folder) {
                expanded.push(folder);
            }
        }
        root.view = view;
        root.expanded_albums = expanded;
        root.active_row_key = Some(key);
        self.active = Some(root_id.into());
    }
}

/// A "More like this" list's songs still in its root, in its order.
fn like_tracks<'r>(root: &'r Root, like: &super::Like) -> Vec<&'r crate::domain::types::Track> {
    let by_id: HashMap<&str, &crate::domain::types::Track> =
        root.tracks.iter().map(|track| (track.id.as_str(), track)).collect();
    like.tracks
        .iter()
        .filter_map(|id| by_id.get(id.as_str()).copied())
        .collect()
}

/// A "More like this" list's key: an automatic list's, by its seed.
pub(super) fn like_key(seed: &str) -> String {
    format!("{AUTO_KEY}like:{seed}")
}
