//! M1's small app: a folder chosen with the system's picker, its songs counted and the first one read by
//! `jackbird-core`; on Android, a notification whose keys a thread of Rust's answers.

#[cfg(target_os = "android")]
mod android;
mod songs;
mod texts;

pub use makepad_widgets;

use jackbird_core::Root;
use makepad_widgets::file_dialogs::FileDialogAction;
use makepad_widgets::*;
use std::path::PathBuf;

// The system's own fonts draw what the Latin faces lack (CJK, emoji): Makepad's own would add some 48 MB to the APK.
app_main!(App, font_set: System);

script_mod! {
    use mod.prelude.widgets.*
    startup() do #(App::script_component(vm)){
        ui: Root{
            main_window := Window{
                window.inner_size: vec2(420, 640)
                body +: {
                    padding: Inset{top: mod.widgets.SAFE_INSET_PAD_TOP right: mod.widgets.SAFE_INSET_PAD_RIGHT bottom: mod.widgets.SAFE_INSET_PAD_BOTTOM left: mod.widgets.SAFE_INSET_PAD_LEFT}
                    View{
                        width: Fill
                        height: Fill
                        flow: Down
                        spacing: 16
                        align: Center
                        title := Label{
                            text: ""
                            draw_text.text_style.font_size: 24
                        }
                        open := Button{text: ""}
                        answer := Label{text: ""}
                        first := Label{text: ""}
                        notify := Button{text: ""}
                        keys := Label{text: ""}
                    }
                }
            }
        }
    }
}

/// A folder read, away from the interface's thread.
#[derive(Debug)]
struct Counted(Result<songs::Folder, String>);

/// A key of the notification's, answered by the thread that waits for them.
#[derive(Debug)]
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
struct Pressed {
    key: String,
    count: usize,
}

#[derive(Script, ScriptHook)]
pub struct App {
    #[live]
    ui: WidgetRef,
    /// Whether the thread that waits for the notification's keys runs (Android's alone).
    #[rust]
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    listening: bool,
}

/// The folder Makepad's picker gave: a folder of paths, or on Android a `content://` address, which has none.
fn root(folder: PathBuf) -> Result<Root, String> {
    #[cfg(target_os = "android")]
    if let Some(address) = folder.to_str().filter(|address| address.starts_with("content://")) {
        return Ok(Root::tree(std::sync::Arc::new(android::PhoneFolder::new(
            address.to_owned(),
        ))));
    }
    Root::open(&folder).map_err(|error| error.to_string())
}

/// What a key of the notification's is called, in the texts it was given.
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
    fn read(&self, cx: &mut Cx, folder: PathBuf) {
        self.ui.label(cx, ids!(answer)).set_text(cx, "…");
        self.ui.label(cx, ids!(first)).set_text(cx, "");
        std::thread::spawn(move || Cx::post_action(Counted(root(folder).and_then(|root| songs::read(&root)))));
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
}

impl MatchEvent for App {
    fn handle_startup(&mut self, cx: &mut Cx) {
        self.ui.label(cx, ids!(title)).set_text(cx, texts::text("app.name"));
        self.ui.button(cx, ids!(open)).set_text(cx, texts::text("landing.open"));
        self.ui
            .button(cx, ids!(notify))
            .set_text(cx, texts::text("makepad.notify"));
        // The notification is Android's alone.
        #[cfg(not(target_os = "android"))]
        self.ui.widget(cx, ids!(notify)).set_visible(cx, false);
        // A folder given in the environment is read at once, to check the app with no hand.
        if let Some(folder) = std::env::var_os("JACKBIRD_FOLDER") {
            self.read(cx, folder.into());
        }
    }

    fn handle_actions(&mut self, cx: &mut Cx, actions: &Actions) {
        if self.ui.button(cx, ids!(open)).clicked(actions) {
            cx.open_system_openfolder_dialog();
        }
        #[cfg(target_os = "android")]
        if self.ui.button(cx, ids!(notify)).clicked(actions) {
            self.notify(cx);
        }
        for action in actions {
            if let Some(FileDialogAction::FolderSelected(folder)) = action.downcast_ref() {
                self.read(cx, folder.clone());
            }
            if let Some(Counted(answer)) = action.downcast_ref() {
                let (said, first) = match answer {
                    Ok(folder) => (
                        format!("{}: {}", folder.name, texts::counted("tracks.count", folder.songs)),
                        folder.first.as_ref().map_or_else(String::new, |song| {
                            format!(
                                "{}\n{} · {}",
                                song.title,
                                song.format,
                                &song.checksum[..song.checksum.len().min(8)]
                            )
                        }),
                    ),
                    Err(error) => (error.clone(), String::new()),
                };
                log!("{said} {first}");
                self.ui.label(cx, ids!(answer)).set_text(cx, &said);
                self.ui.label(cx, ids!(first)).set_text(cx, &first);
            }
            if let Some(Pressed { key, count }) = action.downcast_ref() {
                let said = format!("{} · {}", texts::counted("makepad.keys", *count), key_name(key));
                self.ui.label(cx, ids!(keys)).set_text(cx, &said);
            }
        }
    }
}

impl AppMain for App {
    fn script_mod(vm: &mut ScriptVm) -> ScriptValue {
        crate::makepad_widgets::script_mod(vm);
        self::script_mod(vm)
    }

    fn handle_event(&mut self, cx: &mut Cx, event: &Event) {
        self.match_event(cx, event);
        self.ui.handle_event(cx, event, &mut Scope::empty());
    }
}
