//! One's own music in the family library (P5, step 4; RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md):
//! one's favourites (the "My playlists/Favourites.m3u" the service keeps in each music, read with
//! the root's playlists), a play counted on the root's own server, what a song's tags are made of
//! (one's own fields, the suggestions) with "back to the family's" and, for editors, "apply to
//! everyone", one's history cleared, and one's settings kept with one on the service (the theme
//! and the language each interface applies and follows; which version one sees). Asked through
//! [`Effect::Service`](super::Effect::Service). Moved from `src/lib/mine.ts`.

use super::account::TokenUse;
use super::{Kind, Library, Outcome, Patch, Request, Root};
use crate::domain::lists::SmartList;
use crate::wire::Text;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

/// Where the service keeps one's favourites, in each music.
pub const FAVOURITES: &str = "My playlists/Favourites.m3u";

/// A layer's fields, in the order the service has them: one's own are named in this order.
const FIELDS: [&str; 21] = [
    "title",
    "artist",
    "album",
    "year",
    "genre",
    "track",
    "disc",
    "album_artist",
    "compilation",
    "composer",
    "comment",
    "lyrics",
    "bpm",
    "mb_album_id",
    "mb_release_group_id",
    "mb_album_artist_id",
    "mb_release_track_id",
    "mb_recording_id",
    "discogs_release_id",
    "jackbird_track_id",
    "cover",
];

/// The server a root's music is on, and whose music it is.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Served {
    /// The server's address.
    pub server: String,
    /// Someone's music shared with one (their id); none, one's own.
    pub shelf: Option<u64>,
}

/// One's settings, kept with one on the service.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MySettings {
    /// The theme ("light", "dark"; none: the system's).
    #[serde(default)]
    pub theme: Option<String>,
    /// The language (none: the device's).
    #[serde(default)]
    pub language: Option<String>,
    /// Whether one sees one's own version of the songs (else the family's).
    #[serde(default = "yes")]
    pub mine: bool,
    /// One's smart lists as the service keeps them; none until kept there.
    #[serde(default)]
    pub smart_lists: Option<Vec<SmartList>>,
}

fn yes() -> bool {
    true
}

impl Default for MySettings {
    fn default() -> Self {
        Self {
            theme: None,
            language: None,
            mine: true,
            smart_lists: None,
        }
    }
}

/// Other tags brought with a song's audio.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LayerSuggestion {
    /// Its id, to apply it.
    pub id: u64,
    /// The title it brought.
    pub title: String,
    /// The artist it brought.
    pub artist: String,
    /// The album it brought.
    pub album: String,
    /// Who brought it.
    pub by: String,
    /// When (milliseconds since 1970).
    pub at: f64,
}

/// What a song's tags are made of, for its Info.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct SongLayers {
    /// The fields one's own version sets.
    pub own_fields: Vec<String>,
    /// The suggestions.
    pub suggestions: Vec<LayerSuggestion>,
    /// Whether it is one of one's favourites.
    pub favourite: bool,
}

/// One's own as the interfaces show it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MineView {
    /// One's settings as the service keeps them, once read (each interface applies the theme and
    /// the language then, and saves them as they change).
    pub settings: Option<MySettings>,
    /// Whether one sees one's own version (else the family's).
    pub own_version: bool,
    /// The song whose layers are asked ("" none).
    pub layers_path: String,
    /// Its layers, once read.
    pub layers: Option<SongLayers>,
    /// What failed last.
    pub error: Option<Text>,
}

impl Default for MineView {
    fn default() -> Self {
        Self {
            settings: None,
            own_version: true,
            layers_path: String::new(),
            layers: None,
            error: None,
        }
    }
}

/// What the person does with their own.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(remote = "Self", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum MineAct {
    /// Someone is in: their settings read.
    Start,
    /// A song of the music in view made a favourite, or no longer one.
    ToggleFavourite {
        /// Its path in the root.
        path: String,
    },
    /// What a song of the music in view is made of, read (none: forgotten).
    LoadLayers {
        /// Its path in the root.
        #[serde(default)]
        path: Option<String>,
    },
    /// Back to the family's version of a song.
    BackToFamily {
        /// Its path in the root.
        path: String,
    },
    /// A suggestion applied to the family's version (editors).
    ApplySuggestion {
        /// The song's path in the root.
        path: String,
        /// The suggestion.
        id: u64,
    },
    /// One's history cleared.
    ClearHistory,
    /// The theme or the language saved with one (if someone is in).
    SaveSettings {
        /// The theme (none: the system's).
        #[serde(default)]
        theme: Option<String>,
        /// The language.
        #[serde(default)]
        language: Option<String>,
    },
    /// One's own version seen, or the family's: the page starts again if the library is open.
    ShowOwnVersion {
        /// One's own.
        on: bool,
    },
}
crate::tag_first::tag_first!(MineAct);

/// What an answer is for.
#[derive(Clone, Debug)]
pub(super) enum Step {
    Settings,
    Saved,
    OwnVersion {
        on: bool,
    },
    Layers {
        path: String,
    },
    Favourite {
        root: String,
        path: String,
        on: bool,
    },
    /// One's version forgotten, or a suggestion applied: the song read again.
    Changed {
        root: String,
        path: String,
    },
    Cleared,
    Played,
}

/// One's own's state.
#[derive(Default)]
pub(super) struct Mine {
    view: MineView,
    /// The job of the act (or answer) at hand.
    job: Option<u64>,
}

/// The fields a layer sets, in the service's order (a field it does not know, last).
fn own_fields(layer: Option<&Map<String, Value>>) -> Vec<String> {
    let Some(layer) = layer else { return Vec::new() };
    let set = |key: &str| layer.get(key).is_some_and(|value| !value.is_null());
    let mut fields: Vec<String> = FIELDS
        .iter()
        .filter(|key| set(key))
        .map(|key| key.to_string())
        .collect();
    fields.extend(
        layer
            .keys()
            .filter(|key| !FIELDS.contains(&key.as_str()) && set(key))
            .cloned(),
    );
    fields
}

fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_string()
}

/// `library/layers`, as Info shows it.
fn song_layers(json: &Value) -> Option<SongLayers> {
    let suggestions = json["suggestions"]
        .as_array()?
        .iter()
        .filter_map(|one| {
            let fields = &one["fields"];
            Some(LayerSuggestion {
                id: one["id"].as_u64()?,
                title: text(&fields["title"]),
                artist: text(&fields["artist"]),
                album: text(&fields["album"]),
                by: text(&one["by"]),
                at: one["at"].as_f64().unwrap_or_default(),
            })
        })
        .collect();
    Some(SongLayers {
        own_fields: own_fields(json["mine"].as_object()),
        suggestions,
        favourite: json["favourite"].as_bool().unwrap_or_default(),
    })
}

impl Root {
    /// Whether a song (its path in the root) is one of one's favourites.
    pub(super) fn is_favourite(&self, path: &str) -> bool {
        self.playlists
            .iter()
            .find(|playlist| playlist.path == FAVOURITES)
            .is_some_and(|playlist| playlist.entries.iter().any(|entry| entry.path.as_deref() == Some(path)))
    }
}

impl Library {
    pub(super) fn mine_view(&self) -> MineView {
        self.mine.view.clone()
    }

    /// The music the person acts on: the root in view if it is on the server spoken to now, else
    /// one's own music there.
    pub(super) fn mine_root(&self) -> Option<&Root> {
        let here = |root: &&Root| {
            root.served
                .as_ref()
                .is_some_and(|served| served.server == self.server())
        };
        self.active_root().filter(here).or_else(|| {
            self.roots
                .iter()
                .filter(here)
                .find(|root| root.served.as_ref().is_some_and(|served| served.shelf.is_none()))
        })
    }

    /// A root's music is on a server (or, none, on no server).
    pub(super) fn root_on_server(&mut self, id: &str, served: Option<Served>) {
        if let Some(root) = self.root_mut(id) {
            root.served = served.map(|served| Served {
                server: served.server.trim_end_matches('/').to_string(),
                shelf: served.shelf,
            });
        }
    }

    fn end_mine_job(&mut self, ok: bool) {
        if let Some(job) = self.mine.job.take() {
            self.events.push(Patch::JobDone { job, ok, stale: false });
        }
    }

    /// A request about a root's music, to its own server; the job at hand goes with it.
    fn ask_mine(&mut self, served: &Served, step: Step, path: &str, body: Option<Value>, requests: &mut Vec<Request>) {
        let job = self.mine.job.take();
        let kind = Kind::Mine(step, job);
        self.ask_at(served.server.clone(), kind, path, body, TokenUse::Send, 0.0, requests);
    }

    /// The music in view's id and server, if it is on one.
    fn in_view(&self) -> Option<(String, Served)> {
        self.mine_root()
            .and_then(|root| Some((root.id.clone(), root.served.clone()?)))
    }

    /// A song of a root made a favourite, or no longer one.
    pub(super) fn toggle_favourite(&mut self, id: &str, path: String, requests: &mut Vec<Request>) {
        let Some(root) = self.root(id) else { return };
        let Some(served) = root.served.clone() else { return };
        let on = !root.is_favourite(&path);
        let body = json!({ "path": path, "on": on, "shelf": served.shelf });
        let step = Step::Favourite {
            root: id.into(),
            path,
            on,
        };
        self.ask_mine(&served, step, "library/favourite", Some(body), requests);
    }

    /// A play of a song of a root counted on the root's own server (none on no server).
    pub(super) fn note_played(&mut self, id: &str, path: &str, requests: &mut Vec<Request>) {
        let Some(served) = self.root(id).and_then(|root| root.served.clone()) else {
            return;
        };
        let body = json!({ "path": path, "shelf": served.shelf });
        let server = served.server.clone();
        let kind = Kind::Mine(Step::Played, None);
        self.ask_at(
            server,
            kind,
            "library/played",
            Some(body),
            TokenUse::Send,
            0.0,
            requests,
        );
    }

    /// A root's playlists read again (one's favourites, one's history changed).
    fn relist(&mut self, id: &str, requests: &mut Vec<Request>) {
        if let Some(root) = self.root_mut(id) {
            root.relist = true;
        }
        self.resync(id, requests);
    }

    fn load_layers(&mut self, path: Option<String>, requests: &mut Vec<Request>) {
        if path.as_deref().unwrap_or_default() == self.mine.view.layers_path {
            return;
        }
        self.mine.view.layers_path = path.clone().unwrap_or_default();
        self.mine.view.layers = None;
        let (Some(path), Some((_, served))) = (path, self.in_view()) else {
            return;
        };
        let mut query = format!("library/layers?path={}", crate::domain::js::encode_uri_component(&path));
        if let Some(shelf) = served.shelf {
            query.push_str(&format!("&shelf={shelf}"));
        }
        let server = served.server.clone();
        let kind = Kind::Mine(Step::Layers { path }, None);
        self.ask_at(server, kind, &query, None, TokenUse::Send, 0.0, requests);
    }

    /// An act of one's own; `job`, if any, ends once its request is answered.
    pub(super) fn mine_act(&mut self, act: MineAct, job: Option<u64>, requests: &mut Vec<Request>) {
        self.mine.job = job;
        let me = self.account_view().me.is_some();
        match act {
            MineAct::Start => {
                if me {
                    let server = self.server().to_string();
                    let kind = Kind::Mine(Step::Settings, None);
                    self.ask_at(server, kind, "me", None, TokenUse::Send, 0.0, requests);
                }
            }
            MineAct::ToggleFavourite { path } => {
                if let Some((id, _)) = self.in_view() {
                    self.toggle_favourite(&id, path, requests);
                }
            }
            MineAct::LoadLayers { path } => self.load_layers(path, requests),
            MineAct::BackToFamily { path } => {
                if let Some((root, served)) = self.in_view() {
                    let body = json!({ "path": path, "shelf": served.shelf });
                    self.ask_mine(
                        &served,
                        Step::Changed { root, path },
                        "library/mine/forget",
                        Some(body),
                        requests,
                    );
                }
            }
            MineAct::ApplySuggestion { path, id } => {
                if let Some((root, served)) = self.in_view() {
                    let body = json!({ "path": path, "id": id, "shelf": served.shelf });
                    let step = Step::Changed { root, path };
                    self.ask_mine(&served, step, "library/suggestions/apply", Some(body), requests);
                }
            }
            MineAct::ClearHistory => {
                let served = Served {
                    server: self.server().to_string(),
                    shelf: None,
                };
                self.ask_mine(
                    &served,
                    Step::Cleared,
                    "library/history/clear",
                    Some(json!({})),
                    requests,
                );
            }
            MineAct::SaveSettings { theme, language } => {
                if me {
                    let served = Served {
                        server: self.server().to_string(),
                        shelf: None,
                    };
                    let body = json!({ "theme": theme, "language": language });
                    self.ask_mine(&served, Step::Saved, "me/settings", Some(body), requests);
                }
            }
            MineAct::ShowOwnVersion { on } => {
                let served = Served {
                    server: self.server().to_string(),
                    shelf: None,
                };
                let body = json!({ "mine": on });
                self.ask_mine(&served, Step::OwnVersion { on }, "me/settings", Some(body), requests);
            }
        }
        // An act that asked nothing: its job ends at once.
        self.end_mine_job(true);
    }

    /// One's smart lists as the service keeps them, once read: they are the ones (the lists go
    /// with one, as the theme does); none kept there yet, those of this device are kept there.
    fn smart_lists_heard(&mut self, kept: Option<Vec<SmartList>>, requests: &mut Vec<Request>) {
        match kept {
            Some(lists) => {
                if self.prefs.now.smart_lists != lists {
                    self.prefs.now.smart_lists = lists;
                    self.shelf_dirty = true;
                }
            }
            None if !self.prefs.now.smart_lists.is_empty() => self.keep_smart_lists(requests),
            None => {}
        }
    }

    /// One's smart lists as the service keeps them, if read.
    pub(super) fn kept_smart_lists(&self) -> Option<Vec<SmartList>> {
        self.mine
            .view
            .settings
            .as_ref()
            .and_then(|kept| kept.smart_lists.clone())
    }

    /// The smart lists kept on the service, signed in (the whole list, as it is now).
    pub(super) fn keep_smart_lists(&mut self, requests: &mut Vec<Request>) {
        if self.account_view().me.is_none() {
            return;
        }
        let server = self.server().to_string();
        let body = json!({ "smartLists": self.prefs.now.smart_lists });
        if let Some(settings) = self.mine.view.settings.as_mut() {
            settings.smart_lists = Some(self.prefs.now.smart_lists.clone());
        }
        let kind = Kind::Mine(Step::Saved, None);
        self.ask_at(server, kind, "me/settings", Some(body), TokenUse::Send, 0.0, requests);
    }

    /// An answer about one's own (from `server`).
    pub(super) fn mine_done(
        &mut self,
        server: String,
        step: Step,
        job: Option<u64>,
        outcome: Outcome,
        requests: &mut Vec<Request>,
    ) {
        self.mine.job = job;
        let failed = match &outcome {
            Outcome::Failed { message, .. } => Some(Text::plain(message)),
            _ => None,
        };
        let json = match &outcome {
            Outcome::Answered { json } => Some(json),
            _ => None,
        };
        // What the person did says why it failed; a play counted, a setting kept, say nothing.
        let said = !matches!(step, Step::Played | Step::Saved | Step::Settings | Step::Layers { .. });
        match step {
            Step::Settings => {
                if server == self.server() {
                    let settings = json
                        .and_then(|json| serde_json::from_value::<MySettings>(json["settings"].clone()).ok())
                        .unwrap_or_default();
                    self.mine.view.own_version = settings.mine;
                    self.smart_lists_heard(settings.smart_lists.clone(), requests);
                    self.mine.view.settings = Some(settings);
                }
            }
            Step::Saved | Step::Played => {}
            Step::OwnVersion { on } => {
                if failed.is_none() {
                    self.mine.view.own_version = on;
                    // One's own music, open: read again as the version chosen.
                    let open = self.roots.iter().any(|root| {
                        root.served
                            .as_ref()
                            .is_some_and(|served| served.server == server && served.shelf.is_none())
                    });
                    if open {
                        self.events.push(Patch::Reload);
                    }
                }
            }
            Step::Layers { path } => {
                if self.mine.view.layers_path == path {
                    self.mine.view.layers = json.and_then(song_layers);
                }
            }
            Step::Favourite { root, path, on } => {
                if failed.is_none() {
                    if let Some(layers) = self
                        .mine
                        .view
                        .layers
                        .as_mut()
                        .filter(|_| self.mine.view.layers_path == path)
                    {
                        layers.favourite = on;
                    }
                    self.relist(&root, requests);
                }
            }
            Step::Changed { root, path } => {
                if failed.is_none() {
                    self.mine.view.layers_path.clear();
                    self.load_layers(Some(path), requests);
                    self.resync(&root, requests);
                }
            }
            Step::Cleared => {
                if failed.is_none() {
                    let ids: Vec<String> = self
                        .roots
                        .iter()
                        .filter(|root| root.served.as_ref().is_some_and(|served| served.server == server))
                        .map(|root| root.id.clone())
                        .collect();
                    for id in ids {
                        self.relist(&id, requests);
                    }
                }
            }
        }
        if said {
            self.mine.view.error = failed.clone();
        }
        self.end_mine_job(failed.is_none());
    }
}
