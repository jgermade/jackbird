//! M1's small app: a folder chosen with the system's picker, its songs counted by `jackbird-core`.

mod songs;
mod texts;

pub use makepad_widgets;

use makepad_widgets::file_dialogs::FileDialogAction;
use makepad_widgets::*;
use std::path::PathBuf;

app_main!(App);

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
                    }
                }
            }
        }
    }
}

/// A folder read, away from the interface's thread.
#[derive(Debug)]
struct Counted(Result<(String, usize), String>);

#[derive(Script, ScriptHook)]
pub struct App {
    #[live]
    ui: WidgetRef,
}

impl App {
    fn read(&self, cx: &mut Cx, folder: PathBuf) {
        self.ui.label(cx, ids!(answer)).set_text(cx, "…");
        std::thread::spawn(move || Cx::post_action(Counted(songs::count(&folder))));
    }
}

impl MatchEvent for App {
    fn handle_startup(&mut self, cx: &mut Cx) {
        self.ui.label(cx, ids!(title)).set_text(cx, texts::text("app.name"));
        self.ui.button(cx, ids!(open)).set_text(cx, texts::text("landing.open"));
        // A folder given in the environment is read at once, to check the app with no hand.
        if let Some(folder) = std::env::var_os("JACKBIRD_FOLDER") {
            self.read(cx, folder.into());
        }
    }

    fn handle_actions(&mut self, cx: &mut Cx, actions: &Actions) {
        if self.ui.button(cx, ids!(open)).clicked(actions) {
            cx.open_system_openfolder_dialog();
        }
        for action in actions {
            if let Some(FileDialogAction::FolderSelected(folder)) = action.downcast_ref() {
                self.read(cx, folder.clone());
            }
            if let Some(Counted(answer)) = action.downcast_ref() {
                let said = match answer {
                    Ok((name, songs)) => format!("{name}: {}", texts::counted("tracks.count", *songs)),
                    Err(error) => error.clone(),
                };
                log!("{said}");
                self.ui.label(cx, ids!(answer)).set_text(cx, &said);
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
