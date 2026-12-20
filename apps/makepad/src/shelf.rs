//! The library's rows and Details, in Makepad's `PortalList`, which draws only the lines in sight (RECORD/2026-12-03
//! .jackbird-rust-ui-engine.WIP.md, M2 step 1). As the Flutter app's `shelf.dart` and `sheet.dart` draw them: on a
//! computer the tree (a folder opens and closes, a song's row is followed); on a phone the levels (the open folders
//! first, then what the last holds: a folder's row enters it, an open one's leaves it, a song or a folder with
//! nothing to enter shows in Details); while something is searched, what is found. Details: its albums as lines (an
//! album's head, a disc's label, a song).
//!
//! What a list shows is kept as indices into the engine's view models (`Screen::listed`, `Screen::lines`), made
//! again when they change, not on each frame.

use crate::library::{Library, Model};
use crate::texts;
use jackbird_ui_engine::domain::format::format_duration;
use jackbird_ui_engine::domain::types::{LibraryView, Track, TreeRow, TreeRowKind};
use jackbird_ui_engine::library::{DialogTab, How, Intent};
use makepad_widgets::*;

/// The height of a row, in points: the measure scrolls by it.
pub const ROW_HEIGHT: f64 = 56.0;

script_mod! {
    use mod.prelude.widgets.*
    use mod.widgets.*

    let Line = View{
        width: Fill
        height: 56
        flow: Right
        spacing: 10
        padding: Inset{left: 12 right: 12 top: 6 bottom: 6}
        align: Align{y: 0.5}
        cursor: MouseCursor.Hand
        show_bg: true
        draw_bg.color: #x00000000
        indent := View{width: 0 height: 1}
        lead := Label{
            width: 34
            text: ""
            draw_text.color: #x8a8f98
            draw_text.text_style.font_size: 10
        }
        View{
            width: Fill
            height: Fit
            flow: Down
            spacing: 2
            label := Label{
                width: Fill
                text: ""
                draw_text.text_style.font_size: 11
            }
            sub := Label{
                width: Fill
                text: ""
                draw_text.color: #x8a8f98
                draw_text.text_style.font_size: 9
            }
        }
        meta := Label{
            text: ""
            draw_text.color: #x8a8f98
            draw_text.text_style.font_size: 9
        }
        format := Label{
            text: ""
            draw_text.color: #x6fa8dc
            draw_text.text_style.font_size: 9
        }
    }

    mod.widgets.RowsBase = #(Rows::register_widget(vm))
    mod.widgets.Rows = set_type_default() do mod.widgets.RowsBase{
        width: Fill
        height: Fill
        list := PortalList{
            width: Fill
            height: Fill
            scroll_bar: ScrollBar{}
            Row := Line{}
            Current := Line{draw_bg.color: #x2a3a4f}
            Level := Line{draw_bg.color: #x23272e}
        }
    }

    mod.widgets.SheetBase = #(Sheet::register_widget(vm))
    mod.widgets.Sheet = set_type_default() do mod.widgets.SheetBase{
        width: Fill
        height: Fill
        list := PortalList{
            width: Fill
            height: Fill
            scroll_bar: ScrollBar{}
            Head := View{
                width: Fill
                height: 92
                flow: Down
                spacing: 4
                padding: Inset{left: 12 right: 12 top: 14 bottom: 8}
                title := Label{
                    width: Fill
                    text: ""
                    draw_text.text_style.font_size: 14
                }
                line := Label{
                    width: Fill
                    text: ""
                    draw_text.color: #x8a8f98
                    draw_text.text_style.font_size: 10
                }
                count := Label{
                    text: ""
                    draw_text.color: #x8a8f98
                    draw_text.text_style.font_size: 9
                }
            }
            Disc := View{
                width: Fill
                height: 30
                padding: Inset{left: 12 right: 12 top: 8 bottom: 4}
                label := Label{
                    text: ""
                    draw_text.color: #x8a8f98
                    draw_text.text_style.font_size: 9
                }
            }
            Song := Line{height: 48}
        }
    }
}

/// One entry of the rows list.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Listed {
    /// An open level of a phone's (`Levels::open`).
    Level(usize),
    /// A row: of the tree (`Model::rows`), or of what the last level holds (`Levels::rows`) on a phone.
    Row(usize),
    /// A song the search found (`SearchView::results`).
    Found(usize),
}

/// One line of Details.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Detail {
    /// An album's head (`Model::albums`).
    Head(usize),
    /// A disc's label: the album's, its disc's.
    Disc(usize, usize),
    /// A song: the album's, its disc's, its place on the disc.
    Song(usize, usize, usize),
}

/// What the screen shows, for the lists: the library, how the rows are listed, and what each list holds.
pub struct Screen {
    pub library: Library,
    /// A phone's levels, not a computer's tree.
    pub phone: bool,
    /// What the search box holds ("" for none: the rows).
    pub query: String,
    /// What the rows list shows.
    pub listed: Vec<Listed>,
    /// What Details shows.
    pub lines: Vec<Detail>,
}

impl Screen {
    pub fn new(library: Library, phone: bool) -> Screen {
        Screen {
            library,
            phone,
            query: String::new(),
            listed: Vec::new(),
            lines: Vec::new(),
        }
    }

    pub fn model(&self) -> &Model {
        &self.library.model
    }

    /// The lists made again from the model.
    pub fn refresh(&mut self) {
        let model = &self.library.model;
        self.listed = listed(model, self.phone, !self.query.is_empty());
        self.lines = lines(model);
    }

    /// The row an entry of the rows list is.
    pub fn row(&self, entry: Listed) -> Option<&TreeRow> {
        let model = self.model();
        match entry {
            Listed::Level(at) => model.levels.open.get(at),
            Listed::Row(at) if self.phone => model.levels.rows.get(at),
            Listed::Row(at) => model.rows.get(at),
            Listed::Found(_) => None,
        }
    }

    /// What a tap on the entry `at` of the rows list asks of the engine, and whether Details is to be seen.
    pub fn tapped(&self, at: usize) -> (Vec<Intent>, bool) {
        let Some(&entry) = self.listed.get(at) else {
            return (Vec::new(), false);
        };
        let Some(row) = self.row(entry) else {
            return (Vec::new(), false);
        };
        let folder = row.kind != Some(TreeRowKind::Track);
        let enters = folder && row.leaf != Some(true);
        let key = row.key.clone();
        match (entry, self.phone) {
            // An open level left (those under it closing too).
            (Listed::Level(_), _) => (vec![Intent::LeaveLevel { row: key, keep: false }], false),
            // A phone's folder entered; a song, or a folder with nothing to enter, shown in Details.
            (_, true) if enters => (vec![Intent::EnterLevel { row: key }], false),
            (_, true) => (vec![Intent::CurrentRow { row: Some(key) }], true),
            // A computer's folder made current (Details shows it), and opened or closed; a song followed.
            (_, false) if folder && enters => (
                vec![
                    Intent::CurrentRow { row: Some(key) },
                    Intent::ToggleFolder {
                        folder: row.album.clone(),
                    },
                ],
                true,
            ),
            (_, false) if folder => (vec![Intent::CurrentRow { row: Some(key) }], true),
            (_, false) => (vec![Intent::FollowRow { row: key }], true),
        }
    }

    /// The song on the line `at` of Details (its track's id); none for an album's head or a disc's label.
    pub fn song_on_line(&self, at: usize) -> Option<&str> {
        let Some(&Detail::Song(album, disc, song)) = self.lines.get(at) else {
            return None;
        };
        let model = self.model();
        let id = model.albums.get(album)?.discs.get(disc)?.track_ids.get(song)?;
        Some(id)
    }

    /// What a tap on the line `at` of Details asks of the engine: a song played from there, Details' songs after it
    /// in the queue (the Flutter app's Play in a song's menu; a tap picks there, and this spike picks nothing yet);
    /// nothing for an album's head or a disc's label.
    pub fn tapped_line(&self, at: usize) -> Option<Intent> {
        Some(Intent::Play {
            row: None,
            track: Some(self.song_on_line(at)?.to_owned()),
            how: How::Play,
        })
    }

    /// What a long press (or a secondary click) on the line `at` of Details asks of the engine: its song's edit
    /// dialog (M2's step 3; the Flutter app's Edit in a song's menu).
    pub fn held_line(&self, at: usize) -> Option<Intent> {
        Some(Intent::OpenDialog {
            tab: DialogTab::Edit,
            track: Some(self.song_on_line(at)?.to_owned()),
        })
    }
}

/// What the rows list holds: what was found while something is searched; else a phone's open levels and what the
/// last holds, or a computer's tree.
pub fn listed(model: &Model, phone: bool, searching: bool) -> Vec<Listed> {
    if searching {
        let found = model.found.as_ref().map_or(0, |found| found.results.len());
        return (0..found).map(Listed::Found).collect();
    }
    if phone {
        let open = (0..model.levels.open.len()).map(Listed::Level);
        return open.chain((0..model.levels.rows.len()).map(Listed::Row)).collect();
    }
    (0..model.rows.len()).map(Listed::Row).collect()
}

/// What Details holds: each album's head, then its discs' labels (when it has more than one) and songs.
pub fn lines(model: &Model) -> Vec<Detail> {
    let mut lines = Vec::new();
    for (at, album) in model.albums.iter().enumerate() {
        lines.push(Detail::Head(at));
        for (disc_at, disc) in album.discs.iter().enumerate() {
            if album.discs.len() > 1 {
                lines.push(Detail::Disc(at, disc_at));
            }
            lines.extend((0..disc.track_ids.len()).map(|song| Detail::Song(at, disc_at, song)));
        }
    }
    lines
}

/// A song's codec as its mark shows it: its file's extension.
fn codec_of(track: &Track) -> String {
    track
        .relative_path
        .rsplit_once('.')
        .map(|(_, extension)| extension.to_uppercase())
        .unwrap_or_default()
}

/// Details' breadcrumb and name: where the scope comes from, then how many songs it holds.
pub fn heading(model: &Model) -> String {
    let crumbs: Vec<&str> = model.crumbs.iter().map(|crumb| crumb.label.as_str()).collect();
    let name = match (crumbs.is_empty(), &model.scope) {
        (false, _) => crumbs.join(" › "),
        (true, Some(scope)) => scope.label.clone(),
        (true, None) => String::new(),
    };
    let songs: usize = model
        .albums
        .iter()
        .flat_map(|album| album.discs.iter())
        .map(|disc| disc.track_ids.len())
        .sum();
    if name.is_empty() {
        return String::new();
    }
    format!("{name} · {}", texts::counted("tracks.count", songs))
}

/// Sets an item's texts by name.
fn texts_of(cx: &mut Cx, item: &WidgetRef, texts: &[(&[LiveId], &str)]) {
    for (name, text) in texts {
        item.label(cx, name).set_text(cx, text);
    }
}

#[derive(Script, ScriptHook, Widget)]
pub struct Rows {
    #[deref]
    view: View,
}

impl Widget for Rows {
    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        let screen = scope.data.get::<Screen>();
        while let Some(step) = self.view.draw_walk(cx, &mut Scope::empty(), walk).step() {
            let portal = step.as_portal_list();
            let Some(mut list) = portal.borrow_mut() else {
                continue;
            };
            let Some(screen) = screen else {
                list.set_item_range(cx, 0, 0);
                while list.next_visible_item(cx).is_some() {}
                continue;
            };
            let model = screen.model();
            let current = model.active().and_then(|root| root.active_row_key.as_deref());
            list.set_item_range(cx, 0, screen.listed.len());
            while let Some(at) = list.next_visible_item(cx) {
                let Some(&entry) = screen.listed.get(at) else {
                    continue;
                };
                if let Listed::Found(found) = entry {
                    let Some(result) = model
                        .found
                        .as_ref()
                        .and_then(|found_view| found_view.results.get(found))
                    else {
                        continue;
                    };
                    let item = list.item(cx, at, id!(Row));
                    set_indent(cx, &item, 0);
                    let sub = [result.artist.as_str(), result.album.as_str()]
                        .into_iter()
                        .filter(|part| !part.is_empty())
                        .collect::<Vec<_>>()
                        .join(" · ");
                    texts_of(
                        cx,
                        &item,
                        &[
                            (ids!(lead), ""),
                            (ids!(label), &result.title),
                            (ids!(sub), &sub),
                            (ids!(meta), &result.duration),
                            (ids!(format), &result.codec),
                        ],
                    );
                    item.draw_all_unscoped(cx);
                    continue;
                }
                let Some(row) = screen.row(entry) else {
                    continue;
                };
                let level = matches!(entry, Listed::Level(_));
                let template = if level {
                    id!(Level)
                } else if current == Some(row.key.as_str()) && !screen.phone {
                    id!(Current)
                } else {
                    id!(Row)
                };
                let item = list.item(cx, at, template);
                let song = row.kind == Some(TreeRowKind::Track);
                let depth = if screen.phone { 0 } else { row.depth };
                set_indent(cx, &item, depth);
                let lead = if level {
                    "‹".to_owned()
                } else if song {
                    row.track_number.clone().unwrap_or_default()
                } else if row.leaf == Some(true) || screen.phone {
                    String::new()
                } else if row.expanded == Some(true) {
                    "▾".to_owned()
                } else {
                    "▸".to_owned()
                };
                let sub = if song { row.artist.clone() } else { row.sub.clone() };
                // An artist's group of no name (songs with no artist): as Details names it. An album of no name
                // stays so, as the Flutter app's shelf draws it.
                let artists = model
                    .active()
                    .is_some_and(|root| root.view == LibraryView::AlbumsByArtist);
                let label = if row.label.is_empty() && !song && artists && row.depth == 0 {
                    texts::text("album.unknownArtist")
                } else {
                    row.label.as_str()
                };
                texts_of(
                    cx,
                    &item,
                    &[
                        (ids!(lead), &lead),
                        (ids!(label), label),
                        (ids!(sub), sub.as_deref().unwrap_or_default()),
                        (ids!(meta), row.meta.as_deref().unwrap_or_default()),
                        (
                            ids!(format),
                            if song {
                                row.format.as_deref().unwrap_or_default()
                            } else {
                                ""
                            },
                        ),
                    ],
                );
                item.draw_all_unscoped(cx);
            }
        }
        DrawStep::done()
    }

    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        self.view.handle_event(cx, event, scope);
    }
}

/// The room a row at `depth` leaves on its left.
/// A row's indent for its depth, set only when it changes: `set_walk` asks for a redraw whatever it sets, and asked
/// while the list draws its rows, the app would draw again at every frame, with nothing changed.
fn set_indent(cx: &mut Cx, item: &WidgetRef, depth: u32) {
    let view = item.view(cx, ids!(indent));
    let width = depth as f64 * 18.0;
    let same = view
        .borrow()
        .is_some_and(|inner| matches!(inner.walk.width, Size::Fixed(now) if now == width));
    if !same {
        view.set_walk(
            cx,
            Walk {
                width: Size::Fixed(width),
                height: Size::Fixed(1.0),
                ..Walk::default()
            },
        );
    }
}

#[derive(Script, ScriptHook, Widget)]
pub struct Sheet {
    #[deref]
    view: View,
}

impl Widget for Sheet {
    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        let screen = scope.data.get::<Screen>();
        while let Some(step) = self.view.draw_walk(cx, &mut Scope::empty(), walk).step() {
            let portal = step.as_portal_list();
            let Some(mut list) = portal.borrow_mut() else {
                continue;
            };
            let Some(screen) = screen else {
                list.set_item_range(cx, 0, 0);
                while list.next_visible_item(cx).is_some() {}
                continue;
            };
            let model = screen.model();
            list.set_item_range(cx, 0, screen.lines.len());
            while let Some(at) = list.next_visible_item(cx) {
                let Some(&line) = screen.lines.get(at) else {
                    continue;
                };
                match line {
                    Detail::Head(album) => {
                        let Some(album) = model.albums.get(album) else { continue };
                        let item = list.item(cx, at, id!(Head));
                        let artist = if album.artist.is_empty() {
                            texts::text("album.unknownArtist")
                        } else {
                            album.artist.as_str()
                        };
                        let line = [artist, album.year.as_str(), album.genre.as_str()]
                            .into_iter()
                            .filter(|part| !part.is_empty())
                            .collect::<Vec<_>>()
                            .join(" · ");
                        let count: usize = album.discs.iter().map(|disc| disc.track_ids.len()).sum();
                        texts_of(
                            cx,
                            &item,
                            &[
                                (ids!(title), &album.title),
                                (ids!(line), &line),
                                (ids!(count), &texts::counted("tracks.count", count)),
                            ],
                        );
                        item.draw_all_unscoped(cx);
                    }
                    Detail::Disc(album, disc) => {
                        let Some(disc) = model.albums.get(album).and_then(|album| album.discs.get(disc)) else {
                            continue;
                        };
                        let item = list.item(cx, at, id!(Disc));
                        let number = (disc.number as u32).to_string();
                        let label = texts::fill(texts::text("album.disc"), &[("number", number)]);
                        texts_of(cx, &item, &[(ids!(label), &label)]);
                        item.draw_all_unscoped(cx);
                    }
                    Detail::Song(album_at, disc, song) => {
                        let album = model.albums.get(album_at);
                        let id = album
                            .and_then(|album| album.discs.get(disc))
                            .and_then(|disc| disc.track_ids.get(song));
                        let Some(track) = id.and_then(|id| model.track(id)) else {
                            continue;
                        };
                        let item = list.item(cx, at, id!(Song));
                        let tags = &track.metadata;
                        let title = if tags.title.is_empty() {
                            &track.name
                        } else {
                            &tags.title
                        };
                        // The artist when it is not the album's.
                        let artist = if album.is_some_and(|album| album.artist == tags.artist) {
                            ""
                        } else {
                            tags.artist.as_str()
                        };
                        let length = format_duration(track.audio.as_ref().map(|audio| audio.duration_ms));
                        texts_of(
                            cx,
                            &item,
                            &[
                                (ids!(lead), &tags.track_number),
                                (ids!(label), title),
                                (ids!(sub), artist),
                                (ids!(meta), &length),
                                (ids!(format), &codec_of(track)),
                            ],
                        );
                        item.draw_all_unscoped(cx);
                    }
                }
            }
        }
        DrawStep::done()
    }

    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        self.view.handle_event(cx, event, scope);
    }
}
