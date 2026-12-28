//! The server's own parts (P5, step 3; RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md): whom
//! one shares one's own music with there (everyone, or the people one picks: each change saved at
//! once, and put back if refused), what one's music takes there and one's quota (owners also see
//! the disk), and updating the server from the app (owners): its version, the latest release's,
//! whether it can update itself, and the update, then its version asked again until it answers
//! with the new one. Asked through [`Effect::Service`]. Moved from `src/lib/sharing.ts`,
//! `usage.ts` and `server-update.ts`; the server's details' tabs and where they show stay each
//! interface's (`src/lib/server-details.ts`).

use super::account::TokenUse;
use super::{Kind, Library, Outcome, Request};
use crate::wire::Text;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// How long the server may take to come back with the new version (Windows' Task Scheduler
/// waits a minute; its helper on Linux gives it 90 s, and as long to put the old one back), since it
/// last said it was at it.
pub const BACK_WITHIN_MS: f64 = 180_000.0;

/// How long the update waits before its version is asked again.
pub const ASK_AGAIN_MS: f64 = 2000.0;

/// Someone on the server, to share with.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ShareCandidate {
    /// Their id.
    pub id: u64,
    /// Their name.
    pub name: String,
}

/// Whom one's music is shared with ("Share my music").
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct SharingView {
    /// Read from the server.
    pub loaded: bool,
    /// With everyone, newcomers included.
    pub everyone: bool,
    /// The people chosen, when not everyone.
    pub people: Vec<u64>,
    /// Everyone else on the server, to choose from.
    pub candidates: Vec<ShareCandidate>,
    /// A change being saved.
    pub busy: bool,
    /// Why the last one was refused.
    pub error: Option<Text>,
}

/// The disk the server's music is on (owners).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Disk {
    /// Its size (bytes).
    pub total: f64,
    /// Its room (bytes).
    pub free: f64,
}

/// What one's own music takes on a server.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct UsageView {
    /// Read from the server.
    pub loaded: bool,
    /// One's songs.
    pub songs: u64,
    /// What they take (bytes).
    pub bytes: f64,
    /// What they may take (bytes; none: no limit).
    pub quota: Option<f64>,
    /// The disk (owners).
    pub disk: Option<Disk>,
}

/// Whether the server can update itself, and if not, why.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum UpdateWay {
    /// It can.
    Yes,
    /// It runs in a container: its image is updated.
    Container,
    /// A system's package: the system updates it.
    System,
    /// Installed by hand.
    Manual,
    /// Its files cannot be written.
    Readonly,
}

/// Updating the server (owners).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct UpdateView {
    /// Asked.
    pub loaded: bool,
    /// The version it runs.
    pub version: String,
    /// The latest release's (empty while not known).
    pub latest: String,
    /// Whether that is newer.
    pub newer: bool,
    /// Whether it can update itself.
    pub can: Option<UpdateWay>,
    /// What failed.
    pub error: Option<Text>,
    /// Updating, until it answers with the new version.
    pub busy: bool,
    /// The version it was just updated to.
    pub done: String,
}

/// The server's parts as the interfaces show them.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct ServerView {
    /// Sharing one's music.
    pub sharing: SharingView,
    /// One's usage.
    pub usage: UsageView,
    /// The server's update.
    pub update: UpdateView,
}

/// What the person does with the server's parts.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(remote = "Self", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum ServerAct {
    /// Whom one's music is shared with, read.
    LoadSharing,
    /// Shared with everyone, or (off) with the people chosen.
    ShareWithEveryone {
        /// With everyone.
        on: bool,
    },
    /// Shared with one person more, or one less.
    ShareWith {
        /// Who.
        person: u64,
        /// With them.
        on: bool,
    },
    /// What one's music takes on a server (none: the one the account speaks to), read.
    LoadUsage {
        /// The server's address.
        #[serde(default)]
        server: Option<String>,
    },
    /// The server's version, and what it could run, read.
    LoadUpdate,
    /// The server updated, then waited for until it answers with the new version.
    Update,
}
crate::tag_first::tag_first!(ServerAct);

/// What an answer is for.
#[derive(Clone, Debug)]
pub(super) enum Step {
    Sharing,
    /// A change saved; what it was before, put back if refused.
    Shared {
        everyone: bool,
        people: Vec<u64>,
    },
    Usage,
    Update,
    /// The update begun: the version it goes to.
    Updating,
    /// Its version asked again, waiting for `version` until `until`.
    Back {
        version: String,
        until: f64,
    },
}

/// The server's parts' state.
#[derive(Default)]
pub(super) struct Server {
    view: ServerView,
}

/// `library/usage`.
#[derive(Deserialize)]
struct Usage {
    songs: u64,
    bytes: f64,
    quota: Option<f64>,
    disk: Option<Disk>,
}

/// `update`.
#[derive(Deserialize)]
struct UpdateState {
    version: String,
    latest: Option<String>,
    newer: bool,
    can: Option<UpdateWay>,
    #[serde(default)]
    error: Option<String>,
    /// The update last asked of its helper (installed with the system, on Linux).
    #[serde(default)]
    job: Option<Job>,
}

/// An update its helper carries out (crates/service/src/helper.rs).
#[derive(Deserialize)]
struct Job {
    target: String,
    phase: String,
    #[serde(default)]
    busy: bool,
    #[serde(default)]
    error: String,
}

impl Job {
    /// How it ended, when not well.
    fn problem(&self) -> Option<Text> {
        let key = match self.phase.as_str() {
            "failed" => "server.updateFailed",
            "rolledBack" => "server.updateRolledBack",
            "rollbackFailed" => "server.updateBroken",
            "interrupted" => "server.updateLate",
            _ => return None,
        };
        Some(Text::new(key).with("version", &self.target).with("why", &self.error))
    }
}

fn answer(outcome: &Outcome) -> Option<&Value> {
    match outcome {
        Outcome::Answered { json } => Some(json),
        _ => None,
    }
}

fn parsed<T: serde::de::DeserializeOwned>(outcome: &Outcome) -> Option<T> {
    answer(outcome).and_then(|json| serde_json::from_value(json.clone()).ok())
}

fn failure(outcome: &Outcome) -> Option<Text> {
    match outcome {
        Outcome::Failed { message, .. } => Some(Text::plain(message)),
        _ => None,
    }
}

impl Library {
    pub(super) fn server_view(&self) -> ServerView {
        self.server_parts.view.clone()
    }

    fn ask_server_parts(
        &mut self,
        step: Step,
        path: &str,
        body: Option<Value>,
        delay_ms: f64,
        requests: &mut Vec<Request>,
    ) {
        self.ask_server(Kind::Server(step), path, body, TokenUse::Send, delay_ms, requests);
    }

    fn save_shares(&mut self, everyone: bool, people: Vec<u64>, requests: &mut Vec<Request>) {
        let sharing = &mut self.server_parts.view.sharing;
        let before = Step::Shared {
            everyone: sharing.everyone,
            people: std::mem::replace(&mut sharing.people, people.clone()),
        };
        sharing.everyone = everyone;
        sharing.busy = true;
        let body = json!({ "everyone": everyone, "people": people });
        self.ask_server_parts(before, "library/shares", Some(body), 0.0, requests);
    }

    pub(super) fn server_act(&mut self, act: ServerAct, requests: &mut Vec<Request>) {
        match act {
            ServerAct::LoadSharing => self.ask_server_parts(Step::Sharing, "library/shares", None, 0.0, requests),
            ServerAct::ShareWithEveryone { on } => {
                let people = self.server_parts.view.sharing.people.clone();
                self.save_shares(on, people, requests);
            }
            ServerAct::ShareWith { person, on } => {
                let mut people: Vec<u64> = self
                    .server_parts
                    .view
                    .sharing
                    .people
                    .iter()
                    .copied()
                    .filter(|one| *one != person)
                    .collect();
                if on {
                    people.push(person);
                }
                self.save_shares(false, people, requests);
            }
            ServerAct::LoadUsage { server } => {
                let server =
                    server.map_or_else(|| self.server().to_string(), |at| at.trim_end_matches('/').to_string());
                self.ask_at(
                    server,
                    Kind::Server(Step::Usage),
                    "library/usage",
                    None,
                    TokenUse::Send,
                    0.0,
                    requests,
                );
            }
            ServerAct::LoadUpdate => {
                self.server_parts.view.update.error = None;
                self.ask_server_parts(Step::Update, "update", None, 0.0, requests);
            }
            ServerAct::Update => {
                let update = &mut self.server_parts.view.update;
                update.busy = true;
                update.error = None;
                update.done.clear();
                self.ask_server_parts(Step::Updating, "update", Some(json!({})), 0.0, requests);
            }
        }
    }

    /// An answer for the server's parts (from `server`: dropped if the account left it, but for
    /// one's usage, which may be asked of another server).
    pub(super) fn server_done(&mut self, server: String, step: Step, outcome: Outcome, requests: &mut Vec<Request>) {
        if !matches!(step, Step::Usage) && server != self.server() {
            return;
        }
        let now = self.now();
        let view = &mut self.server_parts.view;
        match step {
            Step::Sharing => {
                let shares = answer(&outcome).and_then(|json| {
                    Some((
                        json["everyone"].as_bool()?,
                        serde_json::from_value::<Vec<u64>>(json["people"].clone()).ok()?,
                        serde_json::from_value::<Vec<ShareCandidate>>(json["candidates"].clone()).ok()?,
                    ))
                });
                let sharing = &mut view.sharing;
                match shares {
                    Some((everyone, people, candidates)) => {
                        sharing.everyone = everyone;
                        sharing.people = people;
                        sharing.candidates = candidates;
                        sharing.loaded = true;
                        sharing.error = None;
                    }
                    None => sharing.loaded = false,
                }
            }
            Step::Shared { everyone, people } => {
                let sharing = &mut view.sharing;
                sharing.busy = false;
                sharing.error = failure(&outcome);
                if sharing.error.is_some() {
                    sharing.everyone = everyone;
                    sharing.people = people;
                }
            }
            Step::Usage => match parsed::<Usage>(&outcome) {
                Some(got) => {
                    view.usage = UsageView {
                        loaded: true,
                        songs: got.songs,
                        bytes: got.bytes,
                        quota: got.quota,
                        disk: got.disk,
                    };
                }
                None => view.usage.loaded = false,
            },
            Step::Update => {
                let mut back = None;
                let update = &mut view.update;
                match parsed::<UpdateState>(&outcome) {
                    Some(state) => {
                        let job = state
                            .job
                            .filter(|job| state.newer && Some(&job.target) == state.latest.as_ref());
                        // Asked for elsewhere, or before the page was loaded: waited for here too.
                        if let Some(job) = job.as_ref().filter(|job| job.busy && !update.busy) {
                            update.busy = true;
                            back = Some(job.target.clone());
                        }
                        update.version = state.version;
                        update.latest = state.latest.unwrap_or_default();
                        update.newer = state.newer;
                        update.can = state.can;
                        update.error = state
                            .error
                            .filter(|error| !error.is_empty())
                            .map(|error| Text::plain(&error))
                            .or_else(|| job.as_ref().and_then(Job::problem));
                    }
                    None => update.error = failure(&outcome),
                }
                update.loaded = true;
                if let Some(version) = back {
                    let until = now + BACK_WITHIN_MS;
                    self.ask_server_parts(Step::Back { version, until }, "update", None, ASK_AGAIN_MS, requests);
                }
            }
            Step::Updating => {
                let version = answer(&outcome).and_then(|json| json["version"].as_str().map(String::from));
                match version {
                    Some(version) => {
                        let until = now + BACK_WITHIN_MS;
                        self.ask_server_parts(Step::Back { version, until }, "update", None, ASK_AGAIN_MS, requests);
                    }
                    None => {
                        view.update.busy = false;
                        view.update.error = failure(&outcome);
                    }
                }
            }
            Step::Back { version, until } => {
                // Restarting, it answers nothing for a while: asked again until it is back.
                let job = answer(&outcome)
                    .and_then(|json| serde_json::from_value::<Job>(json["job"].clone()).ok())
                    .filter(|job| job.target == version);
                let until = if job.as_ref().is_some_and(|job| job.busy) {
                    now + BACK_WITHIN_MS
                } else {
                    until
                };
                if answer(&outcome).and_then(|json| json["version"].as_str()) == Some(version.as_str()) {
                    let update = &mut view.update;
                    update.version.clone_from(&version);
                    update.newer = false;
                    update.done = version;
                    update.busy = false;
                } else if let Some(problem) = job.as_ref().and_then(Job::problem) {
                    view.update.busy = false;
                    view.update.error = Some(problem);
                } else if now < until {
                    self.ask_server_parts(Step::Back { version, until }, "update", None, ASK_AGAIN_MS, requests);
                } else {
                    view.update.busy = false;
                    view.update.error = Some(Text::new("server.updateLate"));
                }
            }
        }
    }
}
