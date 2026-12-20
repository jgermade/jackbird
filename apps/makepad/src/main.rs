//! M2's Android spike (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md): jackbird's library drawn with Makepad, from
//! the library's own engine (`LibraryHost`) run in the app. A folder chosen with the system's picker (on Android a
//! folder of the phone, through the app's Java), its rows and Details, the search; the folder opened again at the
//! next start. Step 2: the player (`jackbird-playing`, following the engine's queue), its faceplate, a song of
//! Details played; on Android jackbird's own player (AAudio, bit-perfect to a USB DAC) and its session in the
//! notification, answered and kept up to date by threads of Rust's, whether the interface draws or not. Step 3: a
//! song's edit page (a long press on it in Details), saved into its file by the engine's job; the texts in the person's
//! language.

#[cfg(target_os = "android")]
mod android;
mod library;
mod measure;
#[cfg(target_os = "android")]
mod own;
mod player;
mod shelf;
mod texts;

pub use makepad_widgets;

use jackbird_core::Root;
use jackbird_playing::Now;
use jackbird_ui_engine::domain::format::format_duration;
use jackbird_ui_engine::domain::types::{LibraryView, TrackMetadata};
use jackbird_ui_engine::library::{Intent, PreferencesChange};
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

    let Key = ButtonFlat{
        text: ""
        padding: Inset{left: 10 right: 10 top: 6 bottom: 6}
        draw_text.text_style.font_size: 12
    }

    let EditField = View{
        width: Fill
        height: Fit
        flow: Down
        spacing: 2
        label := Label{
            text: ""
            draw_text.color: #x8a8f98
            draw_text.text_style.font_size: 9
        }
        input := TextInput{
            width: Fill
            height: Fit
            empty_text: ""
            return_key_type: Next
        }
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
                        edit_page := View{
                            width: Fill
                            height: Fill
                            flow: Down
                            visible: false
                            edit_heading := Label{
                                width: Fill
                                margin: Inset{left: 12 right: 12 top: 6 bottom: 4}
                                text: ""
                                draw_text.text_style.font_size: 12
                            }
                            // The keys above the fields: a phone's keyboard covers the page's foot.
                            View{
                                width: Fill
                                height: Fit
                                flow: Right
                                spacing: 8
                                padding: Inset{left: 12 right: 12 top: 0 bottom: 6}
                                align: Align{y: 0.5}
                                View{width: Fill height: 1}
                                cancel := Button{text: ""}
                                save := Button{text: ""}
                            }
                            ScrollYView{
                                width: Fill
                                height: Fill
                                flow: Down
                                spacing: 8
                                padding: Inset{left: 12 right: 12 top: 4 bottom: 12}
                                edit_title := EditField{}
                                edit_artist := EditField{}
                                edit_album_artist := EditField{}
                                edit_album := EditField{}
                                edit_year := EditField{input +: {input_mode: Numeric}}
                                edit_track := EditField{}
                                edit_disc := EditField{}
                                edit_genre := EditField{}
                                edit_composer := EditField{}
                                edit_bpm := EditField{input +: {input_mode: Decimal return_key_type: Done}}
                            }
                        }
                        face := View{
                            width: Fill
                            height: Fit
                            flow: Down
                            spacing: 2
                            padding: Inset{left: 12 right: 12 top: 6 bottom: 8}
                            show_bg: true
                            draw_bg.color: #x1c1f24
                            View{
                                width: Fill
                                height: Fit
                                flow: Right
                                spacing: 8
                                align: Align{y: 0.5}
                                song := Label{
                                    width: Fill
                                    text: ""
                                    draw_text.text_style.font_size: 11
                                }
                                time := Label{
                                    text: ""
                                    draw_text.color: #x8a8f98
                                    draw_text.text_style.font_size: 9
                                }
                            }
                            View{
                                width: Fill
                                height: Fit
                                flow: Right
                                spacing: 4
                                align: Align{y: 0.5}
                                previous := Key{text: "◀◀"}
                                play := Key{text: "▶"}
                                next := Key{text: "▶▶"}
                                View{width: Fill height: 1}
                                bit_perfect := ViewKey{}
                            }
                            sound := Label{
                                width: Fill
                                text: ""
                                draw_text.color: #x6fa8dc
                                draw_text.text_style.font_size: 9
                            }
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

/// The views, as their keys and the catalogue name them.
const VIEWS: [(LibraryView, &str); 5] = [
    (LibraryView::Files, "views.files"),
    (LibraryView::Playlists, "views.playlists"),
    (LibraryView::AlbumsByArtist, "views.albumsByArtist"),
    (LibraryView::Albums, "views.albums"),
    (LibraryView::Compilations, "views.compilations"),
];

/// The editor's fields, in the Flutter app's grid's order (`selection.dart`'s `editFields`): their widget, the engine's
/// name, their label, and an example.
const FIELDS: [(LiveId, &str, &str, &str); 10] = [
    (id!(edit_title), "title", "field.title", "Bohemian Rhapsody"),
    (id!(edit_artist), "artist", "field.artist", "Queen"),
    (id!(edit_album_artist), "albumArtist", "field.albumArtist", "Queen"),
    (id!(edit_album), "album", "field.album", "A Night at the Opera"),
    (id!(edit_year), "year", "field.year", "1975"),
    (id!(edit_track), "trackNumber", "field.track", "1/12"),
    (id!(edit_disc), "discNumber", "field.disc", "1/2"),
    (id!(edit_genre), "genre", "field.genre", "Rock"),
    (id!(edit_composer), "composer", "field.composer", "Freddie Mercury"),
    (id!(edit_bpm), "bpm", "field.bpm", "120"),
];

/// A field's value in the form, by the engine's name.
fn form_value<'a>(form: &'a TrackMetadata, field: &str) -> &'a str {
    match field {
        "title" => &form.title,
        "artist" => &form.artist,
        "albumArtist" => &form.album_artist,
        "album" => &form.album,
        "year" => &form.year,
        "trackNumber" => &form.track_number,
        "discNumber" => &form.disc_number,
        "genre" => &form.genre,
        "composer" => &form.composer,
        "bpm" => &form.bpm,
        _ => "",
    }
}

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
    /// The phone's measure, when the launch intent asks for it.
    #[rust]
    phone_measure: Option<measure::PhoneMeasure>,
    /// What the log last said of the screen (a check follows it: scripts/makepad-check.mjs).
    #[rust]
    said: String,
    /// The faceplate's clock: it reads the player four times a second.
    #[rust]
    clock: Timer,
    /// What the faceplate shows (drawn again when it changes), and what the log last said of the player.
    #[rust]
    face: Face,
    /// Android's: since when the app runs with no Activity (its task removed while the music played), and since
    /// when the music is paused then.
    #[rust]
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    windowless: Option<Windowless>,
    /// The system's language, as it gave it at the start: the texts' when the preferences choose none.
    #[rust]
    system_language: String,
    /// The edit page.
    #[rust]
    editing: Editing,
}

/// The edit page as it was last drawn, and its save.
#[derive(Default)]
struct Editing {
    /// Shown.
    open: bool,
    /// The form sent last put in the fields (`Model::forms_sent`).
    form_shown: u64,
    /// The save under way: its job.
    saving: Option<u64>,
    /// The last job's number.
    jobs: u64,
    /// The song it is on, as the log says it.
    song: String,
}

/// The app running with no Activity: the music goes on, and the session's service keeps the process.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
struct Windowless {
    paused_since: Option<std::time::Instant>,
}

/// How long the app waits with no Activity and the music paused before it ends (the session's notification goes with
/// it; `playback.json` keeps where the music was).
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
const PAUSED_WINDOWLESS: std::time::Duration = std::time::Duration::from_secs(10 * 60);

/// The faceplate's texts.
#[derive(Default, PartialEq)]
struct Face {
    song: String,
    play: &'static str,
    time: String,
    sound: String,
    bit_perfect: String,
    /// What the log said of the player: its song and whether it plays (a check follows it).
    said: String,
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

/// A time in seconds as the faceplate shows it ("3:07"), "0:00" for none.
fn clock(seconds: f64) -> String {
    let shown = format_duration(Some(seconds * 1000.0));
    if shown.is_empty() { "0:00".to_owned() } else { shown }
}

/// How the song sounds, once it does: its codec, rate and depth, and how faithfully it reaches the device.
fn sound_of(now: &Now) -> String {
    if let Some(failed) = &now.failed {
        return failed.clone();
    }
    let Some(codec) = now.codec.as_deref().filter(|_| now.rate > 0) else {
        return String::new();
    };
    let rate = format!("{} kHz", f64::from(now.rate) / 1000.0);
    let mut parts = vec![codec.to_owned(), rate];
    if now.bits > 0 {
        parts.push(format!("{} bits", now.bits));
    }
    if let Some(route) = &now.route {
        parts.push(format!(
            "{} → {}",
            route.device,
            texts::text(&format!("output.fidelity.{}", route.fidelity))
        ));
    }
    parts.join(" · ")
}

/// The session in the notification (Android's): its keys answered on a thread of their own, and on another what it
/// shows kept as the player is, four times a second, whether the interface draws or not (the screen off, the app in
/// the background).
#[cfg(target_os = "android")]
fn session(remote: library::Remote) {
    let keys = remote.clone();
    android::listen(move |said| match player::Event::of(said) {
        Some(event) => {
            log!("jackbird: the session: {said}");
            player::answer(&keys, &event);
        }
        None => log!("jackbird: the session said {said}"),
    });
    std::thread::Builder::new()
        .name("jackbird-session".into())
        .spawn(move || {
            let mut told = player::Told::default();
            loop {
                std::thread::sleep(std::time::Duration::from_millis(250));
                // In the language the texts are in now (the preferences' may come after the start).
                let texts = [
                    texts::text("queue.playing"),
                    texts::text("playback.previous"),
                    texts::text("faceplate.play"),
                    texts::text("faceplate.pause"),
                    texts::text("playback.next"),
                ];
                let Some(playing) = remote.playing() else { continue };
                let now = playing.now();
                let new_song = told.new_song(&now.key);
                let Some(shown) = told.take(&now) else { continue };
                let song = shown.key.as_deref().and_then(|key| remote.describe(key));
                let (title, artist, album) = song
                    .as_ref()
                    .map_or(("", "", ""), |song| (&*song.title, &*song.artist, &*song.album));
                let shown_now = android::show(&android::Session {
                    texts,
                    key: shown.key.as_deref(),
                    title,
                    artist,
                    album,
                    cover: song
                        .as_ref()
                        .and_then(|song| song.cover.as_deref())
                        .filter(|_| new_song),
                    length: shown.length,
                    position: shown.position,
                    playing: shown.playing,
                });
                if let Err(error) = shown_now {
                    log!("jackbird: the session: {error}");
                }
            }
        })
        .expect("a thread for the session");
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
                    screen.library.send(Intent::CloseRoot { root, sure: true });
                }
                self.details = false;
            }
            Err(error) => self.ui.label(cx, ids!(notice)).set_text(cx, &error),
        }
        self.show(cx);
    }

    /// The fixed texts, in the language the texts are in now: at the start, and again when it changes.
    fn words(&mut self, cx: &mut Cx) {
        self.ui.label(cx, ids!(title)).set_text(cx, texts::text("app.name"));
        self.ui.button(cx, ids!(open)).set_text(cx, texts::text("landing.open"));
        self.ui
            .text_input(cx, ids!(search))
            .set_empty_text(cx, texts::text("search.placeholder").to_owned());
        self.ui
            .button(cx, ids!(back))
            .set_text(cx, &format!("‹ {}", texts::text("library.title")));
        for (field, _, label, example) in FIELDS {
            let widget = self.ui.widget(cx, &[field]);
            widget.label(cx, ids!(label)).set_text(cx, texts::text(label));
            // The Flutter app's placeholders: "e.g. …" for words, the example alone for numbers and genres.
            let placeholder = if matches!(
                field,
                id!(edit_title) | id!(edit_artist) | id!(edit_album_artist) | id!(edit_album)
            ) {
                texts::fill(texts::text("editor.example"), &[("value", example.to_owned())])
            } else {
                example.to_owned()
            };
            widget.text_input(cx, ids!(input)).set_empty_text(cx, placeholder);
        }
        self.ui
            .button(cx, ids!(cancel))
            .set_text(cx, texts::text("editor.cancel"));
        self.face = Face::default();
    }

    /// The texts put in the person's language, if it changed (the preferences' choice, else the system's): the fixed
    /// ones set again, and the rest drawn again.
    fn language(&mut self, cx: &mut Cx) {
        let chosen = self
            .screen
            .as_ref()
            .and_then(|screen| screen.model().preferences.as_ref())
            .map_or("", |preferences| preferences.language.as_str());
        let language = texts::choose(chosen, &self.system_language);
        if texts::set_language(language) {
            log!("jackbird: the texts in {}", language.code());
            self.words(cx);
            self.face(cx);
            if let Some(screen) = &mut self.screen {
                screen.refresh();
            }
        }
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
        // A phone shows the rows or Details; a computer both, side by side. The edit page takes their place, the
        // views' keys' and the search's while it shows.
        let editing = model.dialog.open;
        self.ui
            .widget(cx, ids!(rows_page))
            .set_visible(cx, !phone || !self.details);
        self.ui
            .widget(cx, ids!(details_page))
            .set_visible(cx, !phone || self.details);
        self.ui.widget(cx, ids!(back)).set_visible(cx, phone);
        for part in [ids!(pages), ids!(views), ids!(search)] {
            self.ui.widget(cx, part).set_visible(cx, !editing);
        }
        self.ui.widget(cx, ids!(edit_page)).set_visible(cx, editing);
        if editing {
            let song = model
                .dialog
                .targets
                .as_ref()
                .and_then(|targets| targets.first())
                .and_then(|id| model.track(id))
                .map(|track| {
                    let title = &track.metadata.title;
                    if title.is_empty() {
                        track.name.clone()
                    } else {
                        title.clone()
                    }
                })
                .unwrap_or_default();
            let heading = format!("{} · {song}", texts::text("actions.edit"));
            self.ui.label(cx, ids!(edit_heading)).set_text(cx, &heading);
            let save = if self.editing.saving.is_some() {
                "editor.saving"
            } else {
                "editor.save"
            };
            self.ui.button(cx, ids!(save)).set_text(cx, texts::text(save));
            if !self.editing.open {
                log!("jackbird: editing {song}");
                self.editing.song = song;
            }
        } else if self.editing.open {
            log!("jackbird: the edit page closed");
        }
        self.editing.open = editing;
        self.ui.redraw(cx);
        // What the screen shows, in the log when it changes and the folder is read.
        if let Some(root) = model.active().filter(|root| !root.loading) {
            // In English whatever the texts' language: the checks read it.
            let said = format!(
                "jackbird: {}: {} {}, {} rows, {} levels open, details {}",
                root.label,
                root.loaded,
                if root.loaded == 1 { "track" } else { "tracks" },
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
        if !screen.library.take() {
            return;
        }
        screen.refresh();
        self.language(cx);
        self.edited(cx);
        self.show(cx);
    }

    /// The form put in the fields when the engine sent it (what is typed is not sent back), and the save's end.
    fn edited(&mut self, cx: &mut Cx) {
        let Some(screen) = &mut self.screen else { return };
        let done = std::mem::take(&mut screen.library.model.jobs_done);
        let model = screen.model();
        if model.forms_sent != self.editing.form_shown {
            self.editing.form_shown = model.forms_sent;
            for (field, name, ..) in FIELDS {
                let input = self.ui.widget(cx, &[field]).text_input(cx, ids!(input));
                input.set_text(cx, form_value(&model.form, name));
            }
        }
        for (job, ok) in done {
            if self.editing.saving != Some(job) {
                continue;
            }
            self.editing.saving = None;
            if ok {
                let title = model
                    .dialog
                    .targets
                    .as_ref()
                    .and_then(|targets| targets.first())
                    .and_then(|id| model.track(id))
                    .map_or("", |track| track.metadata.title.as_str());
                log!("jackbird: saved {}: its title {title}", self.editing.song);
            } else {
                let why = model.notice.error.as_ref().map(texts::say).unwrap_or_default();
                log!("jackbird: not saved {}: {why}", self.editing.song);
            }
        }
    }

    /// The edit page's keys and fields: what is typed goes to the engine's form; "Save changes" writes it to the
    /// song, "Cancel" closes it.
    fn edit_keys(&mut self, cx: &mut Cx, actions: &Actions) {
        if !self.editing.open {
            return;
        }
        let mut intents = Vec::new();
        let mut next = None;
        for (at, (field, name, ..)) in FIELDS.into_iter().enumerate() {
            let input = self.ui.widget(cx, &[field]).text_input(cx, ids!(input));
            if let Some(value) = input.changed(actions) {
                intents.push(Intent::EditField {
                    field: name.to_owned(),
                    value,
                });
            }
            // The keyboard's "Next" goes to the next field.
            if input.returned(actions).is_some() {
                next = FIELDS.get(at + 1).map(|(field, ..)| *field);
            }
        }
        if let Some(field) = next {
            self.ui
                .widget(cx, &[field])
                .text_input(cx, ids!(input))
                .set_key_focus(cx);
        }
        if self.ui.button(cx, ids!(cancel)).clicked(actions) {
            intents.push(Intent::CloseDialog);
        }
        if self.ui.button(cx, ids!(save)).clicked(actions) && self.editing.saving.is_none() {
            self.editing.jobs += 1;
            self.editing.saving = Some(self.editing.jobs);
            intents.push(Intent::SaveDialog { job: self.editing.jobs });
            self.ui
                .button(cx, ids!(save))
                .set_text(cx, texts::text("editor.saving"));
        }
        for intent in intents {
            self.send(intent);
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

    /// The faceplate as the player is now: the song (its title and artist), where it is, how it sounds, and the
    /// bit-perfect key (Android's) as the preferences say.
    fn face(&mut self, cx: &mut Cx) {
        let Some(screen) = &self.screen else { return };
        let Some(playing) = screen.library.playing() else {
            return;
        };
        let now = playing.now();
        let model = screen.model();
        let song = match now.key.as_deref() {
            None => texts::text("queue.empty").to_owned(),
            Some(key) => match model.track_of(key) {
                Some(track) => {
                    let tags = &track.metadata;
                    let title = if tags.title.is_empty() {
                        &track.name
                    } else {
                        &tags.title
                    };
                    if tags.artist.is_empty() {
                        title.clone()
                    } else {
                        format!("{title} — {}", tags.artist)
                    }
                }
                None => key.split_once(':').map_or(key, |(_, track)| track).to_owned(),
            },
        };
        let on = model
            .preferences
            .as_ref()
            .is_some_and(|preferences| preferences.bit_perfect);
        let face = Face {
            said: format!("jackbird: the player: {song}, playing {}", now.playing),
            song,
            play: if now.playing { "▮▮" } else { "▶" },
            time: if now.key.is_some() {
                format!("{} / {}", clock(now.position), clock(now.duration))
            } else {
                String::new()
            },
            sound: sound_of(&now),
            bit_perfect: format!("{} {}", if on { "▪" } else { "▫" }, texts::text("output.bitPerfect")),
        };
        if face == self.face {
            return;
        }
        if face.said != self.face.said && now.key.is_some() {
            log!("{}", face.said);
        }
        self.ui.label(cx, ids!(song)).set_text(cx, &face.song);
        self.ui.button(cx, ids!(play)).set_text(cx, face.play);
        self.ui.label(cx, ids!(time)).set_text(cx, &face.time);
        self.ui.label(cx, ids!(sound)).set_text(cx, &face.sound);
        self.ui.button(cx, ids!(bit_perfect)).set_text(cx, &face.bit_perfect);
        self.face = face;
        self.ui.widget(cx, ids!(face)).redraw(cx);
    }

    /// Android's: the system destroying the Activity for good (the task removed from the recent apps) comes as a quit
    /// request, which is held while the music plays: the app runs on with no Activity, the next one takes it up
    /// again. With none, it ends once the music has been paused a while, or nothing is loaded.
    #[cfg(target_os = "android")]
    fn without_window(&mut self, cx: &mut Cx, event: &Event) {
        let playing = self
            .screen
            .as_ref()
            .and_then(|screen| screen.library.playing())
            .map(|playing| playing.now());
        match event {
            Event::QuitRequested(quit) if playing.as_ref().is_some_and(|now| now.playing) => {
                quit.handle();
                self.windowless = Some(Windowless { paused_since: None });
                log!("jackbird: the Activity is gone; the music plays on");
            }
            Event::Foreground if self.windowless.take().is_some() => {
                log!("jackbird: an Activity again");
            }
            _ if self.clock.is_event(event).is_some() => {
                let Some(windowless) = &mut self.windowless else { return };
                let now = playing.unwrap_or_default();
                if now.playing {
                    windowless.paused_since = None;
                    return;
                }
                let since = *windowless.paused_since.get_or_insert_with(std::time::Instant::now);
                if now.key.is_none() || since.elapsed() >= PAUSED_WINDOWLESS {
                    log!("jackbird: no Activity, and the music stopped: the app ends");
                    cx.quit();
                }
            }
            _ => {}
        }
    }

    /// A key of the faceplate's, answered as the session's are (`player::answer`); the bit-perfect preference
    /// turned.
    fn faceplate_keys(&mut self, cx: &mut Cx, actions: &Actions) {
        let Some(screen) = &self.screen else { return };
        let library = &screen.library;
        let pressed = if self.ui.button(cx, ids!(play)).clicked(actions) {
            let playing = library.playing().is_some_and(|playing| playing.now().playing);
            Some(if playing {
                player::Event::Pause
            } else {
                player::Event::Play
            })
        } else if self.ui.button(cx, ids!(previous)).clicked(actions) {
            Some(player::Event::Previous)
        } else if self.ui.button(cx, ids!(next)).clicked(actions) {
            Some(player::Event::Next)
        } else {
            None
        };
        if let Some(event) = pressed {
            player::answer(&library.remote(), &event);
        }
        if self.ui.button(cx, ids!(bit_perfect)).clicked(actions) {
            let on = screen
                .model()
                .preferences
                .as_ref()
                .is_some_and(|preferences| preferences.bit_perfect);
            library.send(Intent::Prefer(PreferencesChange {
                bit_perfect: Some(!on),
                ..PreferencesChange::default()
            }));
        }
        self.face(cx);
    }

    /// The Back key on a phone: from Details to the rows, then out of the last level; else Android's.
    fn back(&mut self, cx: &mut Cx, event: &Event) {
        let Some(screen) = &self.screen else { return };
        if !matches!(event, Event::BackPressed { .. }) || !screen.phone {
            return;
        }
        let last = screen.model().levels.open.last().map(|row| row.key.clone());
        if self.editing.open {
            event.back_pressed();
            self.send(Intent::CloseDialog);
        } else if self.details {
            event.back_pressed();
            self.details = false;
            self.show(cx);
        } else if let Some(row) = last {
            event.back_pressed();
            self.send(Intent::LeaveLevel { row, keep: false });
        }
    }
}

/// The phone's document provider timed on a thread of its own (`FolderBench.java`): what it finds is in the log.
fn bench_provider(folder: String, under: String) {
    #[cfg(target_os = "android")]
    std::thread::spawn(move || {
        if let Err(why) = android::bench(&folder, &under) {
            log!("JACKBIRD-BENCH error {why}");
        }
    });
    #[cfg(not(target_os = "android"))]
    let _ = (folder, under);
}

impl MatchEvent for App {
    fn handle_startup(&mut self, cx: &mut Cx) {
        // The texts in the system's language until the preferences say otherwise.
        self.system_language = texts::system_language();
        let language = texts::choose("", &self.system_language);
        texts::set_language(language);
        log!(
            "jackbird: the texts in {} (the system's: {:?})",
            language.code(),
            self.system_language
        );
        self.words(cx);
        // Bit-perfect output is a phone's, to a USB DAC: a computer chooses its output in its settings (M2's next
        // steps).
        #[cfg(not(target_os = "android"))]
        self.ui.widget(cx, ids!(bit_perfect)).set_visible(cx, false);

        let phone = cfg!(target_os = "android") || std::env::var_os("JACKBIRD_PHONE").is_some();
        let mut library = Library::start(|| Cx::post_action(Arrived));
        self.measure = Measure::from_env();
        // The player follows the queue from the engine's first patch, the one the session restores included; the
        // measure plays nothing.
        if self.measure.is_none() {
            library.play_with(player::start);
            #[cfg(target_os = "android")]
            session(library.remote());
            self.clock = cx.start_interval(0.25);
        } else {
            self.ui.widget(cx, ids!(face)).set_visible(cx, false);
        }
        // The folders open at the last start opened again, behind; the session kept from now on. Not when the launch
        // asks to time the phone's document provider: then nothing else reads its folders meanwhile, and the session
        // is left as it was for the next start.
        let bench = measure::bench_asked();
        if self.measure.is_none() {
            measure::scan_for_measure();
        }
        let reopened = if bench.is_some() {
            0
        } else {
            let session = data_dir(cx).join("session.json");
            library.restore(session, open_root)
        };
        log!("jackbird: {reopened} folders opened again");
        if let Some((folder, under)) = bench {
            bench_provider(folder, under);
        }
        if self.measure.is_none() {
            self.phone_measure = measure::PhoneMeasure::asked(reopened);
            if self.phone_measure.is_some() {
                cx.new_next_frame();
            }
        }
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
        }
        self.faceplate_keys(cx, actions);
        self.edit_keys(cx, actions);
        for (view, _) in VIEWS {
            if self.ui.button(cx, view_key(view)).clicked(actions) {
                // A phone shows the view's rows, not the Details it showed.
                self.details = false;
                self.send(Intent::SetView { view });
                self.show(cx);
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
        // A song of Details tapped: played from there. Held (a long press), or clicked with a mouse's other button:
        // its edit page.
        let sheet = self.ui.widget(cx, ids!(sheet)).portal_list(cx, ids!(list));
        let (mut tapped, mut held) = (None, None);
        for (at, item) in sheet.items_with_actions(actions) {
            let view = item.as_view();
            if let Some(up) = view.finger_up(actions).filter(|up| up.was_tap()) {
                if up.is_primary_hit() {
                    tapped = Some(at);
                } else {
                    held = Some(at);
                }
            }
            let pressed = actions.find_widget_action(view.widget_uid());
            if pressed.is_some_and(|action| matches!(action.cast(), ViewAction::FingerLongPress(_))) {
                held = Some(at);
            }
        }
        let intents = self.screen.as_ref().map(|screen| {
            [
                tapped.and_then(|at| screen.tapped_line(at)),
                held.and_then(|at| screen.held_line(at)),
            ]
        });
        for intent in intents.into_iter().flatten().flatten() {
            self.send(intent);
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
            if let (Some(measure), Some(screen)) = (&mut self.phone_measure, &self.screen)
                && measure.frame(screen.model())
            {
                cx.new_next_frame();
            }
        }
        if self.clock.is_event(event).is_some() {
            self.face(cx);
        }
        #[cfg(target_os = "android")]
        self.without_window(cx, event);
        self.match_event(cx, event);
        match &mut self.screen {
            Some(screen) => self.ui.handle_event(cx, event, &mut Scope::with_data(screen)),
            None => self.ui.handle_event(cx, event, &mut Scope::empty()),
        }
    }
}
