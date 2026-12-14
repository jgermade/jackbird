//! M2's Android spike (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md): jackbird's library drawn with Makepad, from
//! the library's own engine (`LibraryHost`) run in the app. A folder chosen with the system's picker (on Android a
//! folder of the phone, through the app's Java), its rows and Details, the search; the folder opened again at the
//! next start. On Android, a notification whose keys a thread of Rust's answers (M1's; the player is M2's step 2).

#[cfg(target_os = "android")]
mod android;
mod library;
mod measure;
mod shelf;
mod texts;

pub use makepad_widgets;

use jackbird_core::Root;
use jackbird_ui_engine::domain::types::LibraryView;
use jackbird_ui_engine::library::Intent;
use library::Library;
use makepad_widgets::file_dialogs::FileDialogAction;
use makepad_widgets::*;
use measure::{Ask, Measure};
use shelf::Screen;
use std::path::PathBuf;

// The system's own fonts draw what the Latin faces lack (CJK, emoji): Makepad's own would add some 48 MB to the APK.
app_main!(App, font_set: System);

script_mod! {
    use mod.prelude.widgets.*
    use mod.widgets.*

    let ViewKey = ButtonFlat{
        text: ""
        padding: Inset{left: 8 right: 8 top: 6 bottom: 6}
        draw_text.text_style.font_size: 9
    }

    startup() do #(App::script_component(vm)){
        ui: Root{
            main_window := Window{
                window.inner_size: vec2(960, 720)
                body +: {
                    padding: Inset{top: mod.widgets.SAFE_INSET_PAD_TOP right: mod.widgets.SAFE_INSET_PAD_RIGHT bottom: mod.widgets.SAFE_INSET_PAD_BOTTOM left: mod.widgets.SAFE_INSET_PAD_LEFT}
                    View{
                        width: Fill
                        height: Fill
                        flow: Down
                        head := View{
                            width: Fill
                            height: Fit
                            flow: Right
                            spacing: 10
                            padding: Inset{left: 12 right: 12 top: 8 bottom: 6}
                            align: Align{y: 0.5}
                            title := Label{
                                text: ""
                                draw_text.text_style.font_size: 18
                            }
                            tab := Label{
                                width: Fill
                                text: ""
                                draw_text.text_style.font_size: 10
                            }
                            open := Button{text: ""}
                        }
                        views := View{
                            width: Fill
                            height: Fit
                            flow: Right
                            spacing: 2
                            padding: Inset{left: 8 right: 8}
                            files := ViewKey{}
                            playlists := ViewKey{}
                            albums_by_artist := ViewKey{}
                            albums := ViewKey{}
                            compilations := ViewKey{}
                        }
                        search := TextInput{
                            width: Fill
                            height: 36
                            margin: Inset{left: 12 right: 12 top: 6 bottom: 6}
                            empty_text: ""
                        }
                        notice := Label{
                            width: Fill
                            margin: Inset{left: 12 right: 12}
                            text: ""
                            draw_text.color: #xe0a060
                            draw_text.text_style.font_size: 9
                        }
                        pages := View{
                            width: Fill
                            height: Fill
                            flow: Right
                            rows_page := View{
                                width: Fill
                                height: Fill
                                rows := mod.widgets.Rows{}
                            }
                            details_page := View{
                                width: Fill
                                height: Fill
                                flow: Down
                                back := ButtonFlat{text: ""}
                                heading := Label{
                                    width: Fill
                                    margin: Inset{left: 12 right: 12 top: 6 bottom: 2}
                                    text: ""
                                    draw_text.text_style.font_size: 11
                                }
                                sheet := mod.widgets.Sheet{}
                            }
                        }
                        foot := View{
                            width: Fill
                            height: Fit
                            flow: Right
                            spacing: 10
                            padding: Inset{left: 12 right: 12 top: 4 bottom: 6}
                            align: Align{y: 0.5}
                            notify := Button{text: ""}
                            keys := Label{text: ""}
                        }
                    }
                }
            }
        }
    }
}

/// The engine gave something: [`Library::take`] has it.
#[derive(Debug)]
struct Arrived;

/// A key of the notification's, answered by the thread that waits for them.
#[derive(Debug)]
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
struct Pressed {
    key: String,
    count: usize,
}

/// The views, as their keys and the catalogue name them.
const VIEWS: [(LibraryView, &str); 5] = [
    (LibraryView::Files, "views.files"),
    (LibraryView::Playlists, "views.playlists"),
    (LibraryView::AlbumsByArtist, "views.albumsByArtist"),
    (LibraryView::Albums, "views.albums"),
    (LibraryView::Compilations, "views.compilations"),
];

fn view_key(view: LibraryView) -> &'static [LiveId] {
    match view {
        LibraryView::Files => ids!(files),
        LibraryView::Playlists => ids!(playlists),
        LibraryView::AlbumsByArtist => ids!(albums_by_artist),
        LibraryView::Albums => ids!(albums),
        _ => ids!(compilations),
    }
}

#[derive(Script, ScriptHook)]
pub struct App {
    #[live]
    ui: WidgetRef,
    /// The library and what the lists show; none before the app starts.
    #[rust]
    screen: Option<Screen>,
    /// On a phone, Details in place of the rows.
    #[rust]
    details: bool,
    /// The measure, when the environment asks for it.
    #[rust]
    measure: Option<Measure>,
    /// What the log last said of the screen (a check follows it: scripts/makepad-check.mjs).
    #[rust]
    said: String,
    /// Whether the thread that waits for the notification's keys runs (Android's alone).
    #[rust]
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    listening: bool,
}

/// A folder as `jackbird-core` reaches it: a folder of paths, or on Android a `content://` address (through the
/// app's Java), which has none.
fn open_root(folder: &str) -> Result<Root, String> {
    #[cfg(target_os = "android")]
    if folder.starts_with("content://") {
        return android::PhoneFolder::open(folder)
            .map(|found| Root::tree(std::sync::Arc::new(found)))
            .map_err(|error| error.to_string());
    }
    Root::open(folder).map_err(|error| error.to_string())
}

/// Where the app keeps what it keeps (the session): Android's `getFilesDir()`, `JACKBIRD_DATA_DIR`, or Makepad's data
/// folder for the app.
fn data_dir(cx: &Cx) -> PathBuf {
    if let Some(folder) = cx.get_data_dir() {
        return PathBuf::from(folder);
    }
    if let Some(folder) = std::env::var_os("JACKBIRD_DATA_DIR") {
        return PathBuf::from(folder);
    }
    makepad_widgets::makepad_platform::home::app_data_dir("jackbird")
        .unwrap_or_else(|| std::env::temp_dir().join("jackbird-makepad"))
}

/// What a key of the notification's is called, in the texts it was given.
#[cfg(target_os = "android")]
fn key_name(key: &str) -> &str {
    match key {
        "previous" => texts::text("playback.previous"),
        "play" => texts::text("faceplate.play"),
        "pause" => texts::text("faceplate.pause"),
        "next" => texts::text("playback.next"),
        "stop" => texts::text("faceplate.state.stopped"),
        other => other,
    }
}

impl App {
    /// A folder picked (or given) opened in front: the others close, this spike shows one at a time.
    fn open_folder(&mut self, cx: &mut Cx, folder: &str) {
        let Some(screen) = &mut self.screen else { return };
        match open_root(folder) {
            Ok(root) => {
                let before: Vec<String> = screen.library.model.roots.iter().map(|root| root.id.clone()).collect();
                screen.library.open(folder, root, None, true);
                for root in before {
                    screen.library.send(Intent::CloseRoot { root });
                }
                self.details = false;
            }
            Err(error) => self.ui.label(cx, ids!(notice)).set_text(cx, &error),
        }
        self.show(cx);
    }

    /// Something the person did, sent to the engine.
    fn send(&mut self, intent: Intent) {
        if let Some(screen) = &self.screen {
            screen.library.send(intent);
        }
    }

    /// The labels and pages as the model is now, and the lists drawn again.
    fn show(&mut self, cx: &mut Cx) {
        let Some(screen) = &self.screen else { return };
        let phone = screen.phone;
        let model = screen.model();
        let tab = match model.active() {
            Some(root) if root.loading => format!(
                "{} · {}",
                root.label,
                texts::fill(
                    texts::text("library.loadingMetadata"),
                    &[
                        ("loaded", root.loaded.to_string()),
                        ("total", root.total.unwrap_or(root.loaded).to_string()),
                    ],
                )
            ),
            Some(root) => format!(
                "{} · {}",
                root.label,
                texts::counted("tracks.count", root.loaded as usize)
            ),
            None => String::new(),
        };
        self.ui.label(cx, ids!(tab)).set_text(cx, &tab);
        let view = model.active().map(|root| root.view);
        for (each, key) in VIEWS {
            let name = texts::text(key);
            let text = if view == Some(each) {
                format!("▪ {name}")
            } else {
                name.to_owned()
            };
            self.ui.button(cx, view_key(each)).set_text(cx, &text);
        }
        let notice = model
            .notice
            .error
            .as_ref()
            .or(model.notice.info.as_ref())
            .map(texts::say)
            .unwrap_or_default();
        self.ui.label(cx, ids!(notice)).set_text(cx, &notice);
        self.ui.label(cx, ids!(heading)).set_text(cx, &shelf::heading(model));
        // A phone shows the rows or Details; a computer both, side by side.
        self.ui
            .widget(cx, ids!(rows_page))
            .set_visible(cx, !phone || !self.details);
        self.ui
            .widget(cx, ids!(details_page))
            .set_visible(cx, !phone || self.details);
        self.ui.widget(cx, ids!(back)).set_visible(cx, phone);
        self.ui.redraw(cx);
        // What the screen shows, in the log when it changes and the folder is read.
        if let Some(root) = model.active().filter(|root| !root.loading) {
            let said = format!(
                "jackbird: {}: {}, {} rows, {} levels open, details {}",
                root.label,
                texts::counted("tracks.count", root.loaded as usize),
                if phone {
                    model.levels.rows.len()
                } else {
                    model.rows.len()
                },
                model.levels.open.len(),
                if !phone || self.details { "shown" } else { "hidden" },
            );
            if said != self.said {
                log!("{said}");
                self.said = said;
            }
        }
    }

    /// What the engine gave, applied, and shown.
    fn arrived(&mut self, cx: &mut Cx) {
        let Some(screen) = &mut self.screen else { return };
        if screen.library.take() {
            screen.refresh();
            self.show(cx);
        }
    }

    /// The measure's step on a frame drawn.
    fn measure(&mut self, cx: &mut Cx) {
        let (Some(measure), Some(screen)) = (&mut self.measure, &self.screen) else {
            return;
        };
        let asks = measure.frame(screen.model());
        cx.new_next_frame();
        for ask in asks {
            match ask {
                Ask::Open(folder) => self.open_folder(cx, &folder),
                Ask::Send(intent) => {
                    if let (Intent::Search { query }, Some(screen)) = (&intent, &mut self.screen) {
                        screen.query = query.clone();
                        self.ui.text_input(cx, ids!(search)).set_text(cx, query);
                        screen.refresh();
                    }
                    self.send(intent);
                }
                Ask::Scroll => {
                    let rows = self.ui.widget(cx, ids!(rows)).portal_list(cx, ids!(list));
                    let by = (measure::SCROLL / shelf::ROW_HEIGHT) as usize;
                    rows.set_first_id_and_scroll(rows.first_id() + by, 0.0);
                    self.ui.redraw(cx);
                }
                Ask::Quit => cx.quit(),
            }
        }
    }

    /// The notification shown, and the thread that answers its keys started (once).
    #[cfg(target_os = "android")]
    fn notify(&mut self, cx: &mut Cx) {
        let started = android::notify(&android::Notification {
            channel: texts::text("queue.playing"),
            title: texts::text("app.name"),
            keys: [
                texts::text("playback.previous"),
                texts::text("faceplate.play"),
                texts::text("faceplate.pause"),
                texts::text("playback.next"),
            ],
        });
        if let Err(error) = started {
            log!("the notification: {error}");
            self.ui.label(cx, ids!(keys)).set_text(cx, &error);
            return;
        }
        if self.listening {
            return;
        }
        self.listening = true;
        let (mut playing, mut count) = (false, 0);
        android::listen(move |key| {
            count += 1;
            match key {
                "play" => playing = true,
                "pause" | "stop" => playing = false,
                _ => {}
            }
            // Answered here, on this thread: with the screen off the interface may not draw, and the key is still
            // answered.
            let answered = android::answer(playing);
            log!("the notification's key {count}: {key}; playing: {playing}; answered: {answered:?}");
            Cx::post_action(Pressed {
                key: key.to_owned(),
                count,
            });
        });
    }

    /// The Back key on a phone: from Details to the rows, then out of the last level; else Android's.
    fn back(&mut self, cx: &mut Cx, event: &Event) {
        let Some(screen) = &self.screen else { return };
        if !matches!(event, Event::BackPressed { .. }) || !screen.phone {
            return;
        }
        let last = screen.model().levels.open.last().map(|row| row.key.clone());
        if self.details {
            event.back_pressed();
            self.details = false;
            self.show(cx);
        } else if let Some(row) = last {
            event.back_pressed();
            self.send(Intent::LeaveLevel { row });
        }
    }
}

impl MatchEvent for App {
    fn handle_startup(&mut self, cx: &mut Cx) {
        self.ui.label(cx, ids!(title)).set_text(cx, texts::text("app.name"));
        self.ui.button(cx, ids!(open)).set_text(cx, texts::text("landing.open"));
        self.ui
            .text_input(cx, ids!(search))
            .set_empty_text(cx, texts::text("search.placeholder").to_owned());
        self.ui
            .button(cx, ids!(back))
            .set_text(cx, &format!("‹ {}", texts::text("library.title")));
        self.ui
            .button(cx, ids!(notify))
            .set_text(cx, texts::text("makepad.notify"));
        // The notification is Android's alone.
        #[cfg(not(target_os = "android"))]
        self.ui.widget(cx, ids!(foot)).set_visible(cx, false);

        let phone = cfg!(target_os = "android") || std::env::var_os("JACKBIRD_PHONE").is_some();
        let mut library = Library::start(|| Cx::post_action(Arrived));
        self.measure = Measure::from_env();
        // The folders open at the last start opened again, behind; the session kept from now on.
        let session = data_dir(cx).join("session.json");
        let reopened = library.restore(session, open_root);
        log!("jackbird: {reopened} folders opened again");
        self.screen = Some(Screen::new(library, phone));
        // A folder given in the environment is opened at once, to check the app with no hand.
        if let Some(folder) = std::env::var("JACKBIRD_FOLDER").ok().filter(|_| self.measure.is_none()) {
            self.open_folder(cx, &folder);
        }
        if self.measure.is_some() {
            cx.new_next_frame();
        }
        self.show(cx);
    }

    fn handle_actions(&mut self, cx: &mut Cx, actions: &Actions) {
        if actions.iter().any(|action| action.downcast_ref::<Arrived>().is_some()) {
            self.arrived(cx);
        }
        if self.ui.button(cx, ids!(open)).clicked(actions) {
            cx.open_system_openfolder_dialog();
        }
        for action in actions {
            if let Some(FileDialogAction::FolderSelected(folder)) = action.downcast_ref() {
                let folder = folder.to_string_lossy().into_owned();
                self.open_folder(cx, &folder);
            }
            #[cfg(target_os = "android")]
            if let Some(Pressed { key, count }) = action.downcast_ref() {
                let said = format!("{} · {}", texts::counted("makepad.keys", *count), key_name(key));
                self.ui.label(cx, ids!(keys)).set_text(cx, &said);
            }
        }
        #[cfg(target_os = "android")]
        if self.ui.button(cx, ids!(notify)).clicked(actions) {
            self.notify(cx);
        }
        for (view, _) in VIEWS {
            if self.ui.button(cx, view_key(view)).clicked(actions) {
                self.send(Intent::SetView { view });
            }
        }
        if let Some(query) = self.ui.text_input(cx, ids!(search)).changed(actions)
            && let Some(screen) = &mut self.screen
        {
            screen.query = query.trim().to_owned();
            screen.library.send(Intent::Search { query });
            screen.refresh();
            self.ui.redraw(cx);
        }
        if self.ui.button(cx, ids!(back)).clicked(actions) {
            self.details = false;
            self.show(cx);
        }
        // A row tapped (a tap, not a scroll's drag).
        let rows = self.ui.widget(cx, ids!(rows)).portal_list(cx, ids!(list));
        let mut tapped = None;
        for (at, item) in rows.items_with_actions(actions) {
            if item.as_view().finger_up(actions).is_some_and(|up| up.was_tap()) {
                tapped = Some(at);
            }
        }
        if let (Some(at), Some(screen)) = (tapped, &self.screen) {
            let (intents, shown) = screen.tapped(at);
            for intent in intents {
                screen.library.send(intent);
            }
            if shown {
                self.details = true;
                self.show(cx);
            }
        }
    }
}

impl AppMain for App {
    fn script_mod(vm: &mut ScriptVm) -> ScriptValue {
        crate::makepad_widgets::script_mod(vm);
        crate::shelf::script_mod(vm);
        self::script_mod(vm)
    }

    fn handle_event(&mut self, cx: &mut Cx, event: &Event) {
        self.back(cx, event);
        if let Event::NextFrame(_) = event {
            self.measure(cx);
        }
        self.match_event(cx, event);
        match &mut self.screen {
            Some(screen) => self.ui.handle_event(cx, event, &mut Scope::with_data(screen)),
            None => self.ui.handle_event(cx, event, &mut Scope::empty()),
        }
    }
}
