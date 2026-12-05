//! The people of an instance and how they get in (P5, step 2; RECORD/2026-12-03.jackbird-rust-ui-
//! engine.WIP.md), for owners and admins: the people (added with a name and a role; with sign-in
//! on, invited by email), the log of changes, email (SMTP), and for owners the instance's address,
//! the home network, and turning sign-in on (by a code sent to their own address) and off; and the
//! family library's safety (F4): its trash, its snapshots, the scrub and the export, whose progress
//! is asked again while either runs and the panel shows. The service decides what each role may;
//! this only asks, through [`Effect::Service`] on the server the account speaks to. Moved from
//! `src/lib/people.ts`.

use super::account::{Me, TokenUse};
use super::{Kind, Library, Outcome, Patch, Request};
use crate::domain::roles::Role;
use crate::wire::Text;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value, json};

/// How long the scrub's and the export's progress waits before it is asked again.
pub const FOLLOW_MS: f64 = 500.0;

/// A change in the log.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Change {
    /// When (seconds).
    pub at: f64,
    /// Who.
    pub person: String,
    /// What (`save`, `rename`…).
    pub action: String,
    /// The root.
    #[serde(default)]
    pub root: String,
    /// The file.
    #[serde(default)]
    pub path: String,
}

/// Email as the service shows it (its password never: only whether there is one).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SmtpShown {
    /// The server.
    pub host: String,
    /// Its port.
    pub port: u32,
    /// `starttls`, `tls` or `none`.
    pub security: String,
    /// Who signs in to it.
    pub username: String,
    /// Who the mail is from.
    pub from: String,
    /// Whether a password is kept.
    pub password: bool,
}

/// The instance's settings (owners).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct InstanceSettings {
    /// Whether people sign in.
    pub signin: bool,
    /// Its address for people.
    pub address: String,
    /// Whether the home network reaches it.
    pub network: bool,
    /// The proxies it trusts.
    pub proxies: Vec<String>,
}

/// A song in the family library's trash.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TrashedSong {
    /// Its id.
    pub id: u64,
    /// Where it was.
    pub path: String,
    /// Who removed it.
    pub by: String,
    /// When (seconds).
    pub at: f64,
}

/// A job in the background (the scrub, the export): under way, or how the last one ended.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase", from = "JobAnswer")]
pub struct JobState {
    /// Whether it is under way.
    pub running: bool,
    /// Done so far.
    pub done: u64,
    /// In all.
    pub total: u64,
    /// When the last one ended (ms).
    pub at: Option<f64>,
    /// Why it stopped, if it failed.
    pub error: Option<String>,
    /// What went wrong in it: the scrub's damaged files, the export's songs not written.
    pub problems: u64,
    /// The export's songs written.
    pub written: u64,
}

/// A job as the service says it, its result free-form.
#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct JobAnswer {
    running: bool,
    done: u64,
    total: u64,
    at: Option<f64>,
    error: Option<String>,
    result: Option<Value>,
    // Read back from a view sent already (the same shape).
    problems: Option<u64>,
    written: Option<u64>,
}

impl From<JobAnswer> for JobState {
    fn from(answer: JobAnswer) -> Self {
        let result = answer.result.unwrap_or_default();
        let count = |value: &Value| value.as_array().map_or(0, |list| list.len() as u64);
        let problems = match &result {
            Value::Array(_) => count(&result),
            _ => count(&result["failed"]),
        };
        JobState {
            running: answer.running,
            done: answer.done,
            total: answer.total,
            at: answer.at,
            error: answer.error,
            problems: answer.problems.unwrap_or(problems),
            written: answer
                .written
                .unwrap_or_else(|| result["written"].as_u64().unwrap_or(0)),
        }
    }
}

/// The family library's backups (owners).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Backups {
    /// Where they are kept.
    pub folder: String,
    /// Its snapshots, oldest first.
    pub snapshots: Vec<String>,
    /// The scrub.
    pub scrub: JobState,
    /// The export.
    pub export: JobState,
}

/// The people panel as the interfaces show it (the server's details' tabs).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct PeopleView {
    /// Whether it shows (its jobs are followed only then).
    pub open: bool,
    /// The people.
    pub list: Vec<Me>,
    /// The log of changes.
    pub log: Vec<Change>,
    /// Email, once set up.
    pub smtp: Option<SmtpShown>,
    /// The instance's settings (owners).
    pub settings: Option<InstanceSettings>,
    /// Whether a request of the person's is under way.
    pub busy: bool,
    /// What failed.
    pub error: Option<Text>,
    /// What was done.
    pub notice: Option<Text>,
    /// The family library's trash.
    pub trash: Vec<TrashedSong>,
    /// Its backups.
    pub backups: Option<Backups>,
    /// Turning sign-in on: the address the code went to, once asked for.
    pub setup_email: String,
    /// Whether the code was sent (it is typed back).
    pub setup_asked: bool,
}

fn some<'de, D: Deserializer<'de>>(from: D) -> Result<Option<Option<f64>>, D::Error> {
    Option::<f64>::deserialize(from).map(Some)
}

/// What an owner or admin does in the panel.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(remote = "Self", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum PeopleAct {
    /// Shown: the people, email and (owners) the settings read.
    Show,
    /// No longer shown: its jobs stop being followed.
    Hide,
    /// The people read again.
    LoadPeople,
    /// The log read.
    LoadLog,
    /// The trash read.
    LoadTrash,
    /// The backups read.
    LoadBackups,
    /// Someone added: a profile with sign-in off, an invitation by email (in `lang`) with it on.
    AddPerson {
        /// Their name.
        name: String,
        /// Their address (empty: none).
        email: String,
        /// Their role.
        role: Role,
        /// The invitation's language.
        lang: String,
    },
    /// Someone's name, address, role or quota changed (only what is given).
    UpdatePerson {
        /// Who.
        id: u64,
        /// Their name.
        #[serde(default)]
        name: Option<String>,
        /// Their address.
        #[serde(default)]
        email: Option<String>,
        /// Their role.
        #[serde(default)]
        role: Option<Role>,
        /// Their quota in bytes (given as null: none).
        #[serde(default, deserialize_with = "some", skip_serializing_if = "Option::is_none")]
        quota: Option<Option<f64>>,
        /// An invitation's language.
        lang: String,
    },
    /// Someone removed.
    RemovePerson {
        /// Who.
        id: u64,
    },
    /// Email saved (an empty password keeps the one there is).
    SaveSmtp {
        /// The server.
        host: String,
        /// Its port.
        port: u32,
        /// `starttls`, `tls` or `none`.
        security: String,
        /// Who signs in to it.
        username: String,
        /// Their password (empty: the one kept).
        password: String,
        /// Who the mail is from.
        from: String,
    },
    /// A test mail sent.
    TestSmtp {
        /// To whom.
        to: String,
    },
    /// The instance's address, or whether the home network reaches it, saved.
    SaveSettings {
        /// Its address.
        #[serde(default)]
        address: Option<String>,
        /// The home network.
        #[serde(default)]
        network: Option<bool>,
    },
    /// Turning sign-in on, first: a code to the owner's own address.
    SendSetupCode {
        /// The address.
        email: String,
        /// The mail's language.
        lang: String,
    },
    /// Turning sign-in on, then: the code typed back. Sessions end, so the page starts again.
    ConfirmSetupCode {
        /// The code.
        code: String,
        /// The language.
        lang: String,
    },
    /// Turning sign-in on given up.
    CancelSetup,
    /// Sign-in off: people are profiles again. The page starts again.
    SigninOff,
    /// A song put back from the trash.
    RestoreSong {
        /// The song.
        id: u64,
    },
    /// The trash emptied.
    EmptyTrash,
    /// A snapshot taken now.
    TakeSnapshot,
    /// The library checked for damage (followed while it runs).
    StartScrub,
    /// The library copied to a folder of the machine (followed while it runs).
    ExportLibrary {
        /// The folder.
        path: String,
    },
}
crate::tag_first::tag_first!(PeopleAct);

/// What an answer is for.
#[derive(Clone, Copy, Debug)]
pub(super) enum Step {
    /// A part read: ignored if it fails.
    List,
    Log,
    Smtp,
    Settings,
    Trash,
    Backups,
    /// Someone added, or changed (then the people read again).
    Saved,
    /// Someone removed.
    Removed,
    /// Email saved.
    SmtpSaved,
    /// The settings saved.
    SettingsSaved,
    /// A setup's code sent.
    SetupSent,
    /// Something that starts the page again once done (sign-in turned on or off).
    Restart,
    /// Something done, said with `notice`, then `then`.
    Done(Option<&'static str>, Then),
    /// A snapshot taken: the backups answered.
    Snapshot,
}

/// What follows a request done.
#[derive(Clone, Copy, Debug)]
pub(super) enum Then {
    Nothing,
    /// The trash read again.
    Trash,
    /// The backups' jobs followed.
    Follow,
}

/// The panel's state.
#[derive(Default)]
pub(super) struct People {
    view: PeopleView,
    /// The setup's attempt, while its code is typed.
    attempt: String,
    /// The setup's address, until it is answered.
    asked_email: String,
    /// The job of the act (or answer) at hand.
    job: Option<u64>,
    /// Whether the backups are being asked again.
    following: bool,
}

fn parsed<T: serde::de::DeserializeOwned>(outcome: &Outcome) -> Option<T> {
    match outcome {
        Outcome::Answered { json } => serde_json::from_value(json.clone()).ok(),
        _ => None,
    }
}

impl Library {
    pub(super) fn people_view(&self) -> PeopleView {
        self.people.view.clone()
    }

    /// A request of the panel's; the job at hand goes with it, unless it only reads.
    fn ask_people(&mut self, step: Step, path: &str, body: Option<Value>, delay_ms: f64, requests: &mut Vec<Request>) {
        let job = if matches!(
            step,
            Step::List | Step::Log | Step::Smtp | Step::Settings | Step::Trash | Step::Backups
        ) {
            None
        } else {
            self.people.job.take()
        };
        let token = if matches!(step, Step::Saved) {
            TokenUse::Keep
        } else {
            TokenUse::Send
        };
        self.ask_server(Kind::People(step, job), path, body, token, delay_ms, requests);
    }

    /// A request of the person's: busy until answered, what was said before forgotten.
    fn people_busy(&mut self, step: Step, path: &str, body: Value, requests: &mut Vec<Request>) {
        let view = &mut self.people.view;
        view.busy = true;
        view.error = None;
        view.notice = None;
        self.ask_people(step, path, Some(body), 0.0, requests);
    }

    fn read_people(&mut self, step: Step, requests: &mut Vec<Request>) {
        let path = match step {
            Step::List => "people",
            Step::Log => "log",
            Step::Smtp => "smtp",
            Step::Settings => "settings",
            Step::Trash => "library/trash",
            _ => "library/backups",
        };
        self.ask_people(step, path, None, 0.0, requests);
    }

    /// The backups asked again, after a while, unless they are asked already.
    fn follow_backups(&mut self, requests: &mut Vec<Request>) {
        if self.people.following {
            return;
        }
        self.people.following = true;
        self.ask_people(Step::Backups, "library/backups", None, FOLLOW_MS, requests);
    }

    fn end_people_job(&mut self, ok: bool) {
        if let Some(job) = self.people.job.take() {
            self.events.push(Patch::JobDone { job, ok, stale: false });
        }
    }

    /// An act of the panel's; `job`, if any, ends once its request is answered.
    pub(super) fn people_act(&mut self, act: PeopleAct, job: Option<u64>, requests: &mut Vec<Request>) {
        self.people.job = job;
        self.act_on_people(act, requests);
        self.end_people_job(true);
    }

    fn act_on_people(&mut self, act: PeopleAct, requests: &mut Vec<Request>) {
        match act {
            PeopleAct::Show => {
                let view = &mut self.people.view;
                view.open = true;
                view.error = None;
                view.notice = None;
                self.read_people(Step::List, requests);
                self.read_people(Step::Smtp, requests);
                if self.can(Role::Owner) {
                    self.read_people(Step::Settings, requests);
                }
            }
            PeopleAct::Hide => self.people.view.open = false,
            PeopleAct::LoadPeople => self.read_people(Step::List, requests),
            PeopleAct::LoadLog => self.read_people(Step::Log, requests),
            PeopleAct::LoadTrash => self.read_people(Step::Trash, requests),
            PeopleAct::LoadBackups => self.read_people(Step::Backups, requests),
            PeopleAct::AddPerson {
                name,
                email,
                role,
                lang,
            } => {
                let email = (!email.is_empty()).then_some(email);
                let body = json!({ "name": name, "email": email, "role": role, "lang": lang });
                self.people_busy(Step::Saved, "people", body, requests);
            }
            PeopleAct::UpdatePerson {
                id,
                name,
                email,
                role,
                quota,
                lang,
            } => {
                let mut body = Map::new();
                body.insert("id".into(), json!(id));
                if let Some(name) = name {
                    body.insert("name".into(), json!(name));
                }
                if let Some(email) = email {
                    body.insert("email".into(), json!(email));
                }
                if let Some(role) = role {
                    body.insert("role".into(), json!(role));
                }
                if let Some(quota) = quota {
                    body.insert("quota".into(), json!(quota));
                }
                body.insert("lang".into(), json!(lang));
                self.people_busy(Step::Saved, "people/update", Value::Object(body), requests);
            }
            PeopleAct::RemovePerson { id } => {
                self.people_busy(Step::Removed, "people/remove", json!({ "id": id }), requests)
            }
            PeopleAct::SaveSmtp {
                host,
                port,
                security,
                username,
                password,
                from,
            } => {
                let mut body =
                    json!({ "host": host, "port": port, "security": security, "username": username, "from": from });
                if !password.is_empty() {
                    body["password"] = json!(password);
                }
                self.people_busy(Step::SmtpSaved, "smtp", body, requests);
            }
            PeopleAct::TestSmtp { to } => self.people_busy(
                Step::Done(Some("smtp.sent"), Then::Nothing),
                "smtp/test",
                json!({ "to": to }),
                requests,
            ),
            PeopleAct::SaveSettings { address, network } => {
                let mut body = Map::new();
                if let Some(address) = address {
                    body.insert("address".into(), json!(address));
                }
                if let Some(network) = network {
                    body.insert("network".into(), json!(network));
                }
                self.people_busy(Step::SettingsSaved, "settings", Value::Object(body), requests);
            }
            PeopleAct::SendSetupCode { email, lang } => {
                self.people.asked_email = email.clone();
                self.people_busy(
                    Step::SetupSent,
                    "setup/email",
                    json!({ "email": email, "lang": lang }),
                    requests,
                );
            }
            PeopleAct::ConfirmSetupCode { code, lang } => {
                let body = json!({ "attempt": self.people.attempt, "code": code, "lang": lang });
                self.people_busy(Step::Restart, "setup/code", body, requests);
            }
            PeopleAct::CancelSetup => {
                self.people.attempt.clear();
                self.people.view.setup_email.clear();
                self.people.view.setup_asked = false;
            }
            PeopleAct::SigninOff => self.people_busy(Step::Restart, "signin", json!({ "on": false }), requests),
            PeopleAct::RestoreSong { id } => self.people_busy(
                Step::Done(Some("trash.restored"), Then::Trash),
                "library/trash/restore",
                json!({ "id": id }),
                requests,
            ),
            PeopleAct::EmptyTrash => self.people_busy(
                Step::Done(Some("trash.emptied"), Then::Trash),
                "library/trash/empty",
                json!({}),
                requests,
            ),
            PeopleAct::TakeSnapshot => {
                self.people_busy(Step::Snapshot, "library/backups/snapshot", json!({}), requests)
            }
            PeopleAct::StartScrub => self.people_busy(
                Step::Done(None, Then::Follow),
                "library/backups/scrub",
                json!({}),
                requests,
            ),
            PeopleAct::ExportLibrary { path } => self.people_busy(
                Step::Done(None, Then::Follow),
                "library/export",
                json!({ "path": path }),
                requests,
            ),
        }
    }

    /// A request of the panel's answered (from `server`: dropped if the account left it).
    pub(super) fn people_done(
        &mut self,
        server: String,
        step: Step,
        job: Option<u64>,
        outcome: Outcome,
        requests: &mut Vec<Request>,
    ) {
        self.people.job = job;
        let ok = !matches!(outcome, Outcome::Failed { .. });
        if matches!(step, Step::Backups) {
            self.people.following = false;
        }
        if server == self.server() {
            self.people_answered(step, outcome, requests);
        }
        self.end_people_job(ok);
    }

    fn people_answered(&mut self, step: Step, outcome: Outcome, requests: &mut Vec<Request>) {
        let failed = match &outcome {
            Outcome::Failed { message, .. } => Some(Text::plain(message)),
            _ => None,
        };
        let busy = !matches!(
            step,
            Step::List | Step::Log | Step::Smtp | Step::Settings | Step::Trash | Step::Backups
        );
        let view = &mut self.people.view;
        if busy {
            view.busy = false;
            view.error.clone_from(&failed);
        }
        match step {
            Step::List => {
                if let Some(list) = parsed(&outcome) {
                    view.list = list;
                }
            }
            Step::Log => {
                if let Some(log) = parsed(&outcome) {
                    view.log = log;
                }
            }
            Step::Smtp => {
                if failed.is_none() {
                    view.smtp = parsed(&outcome);
                }
            }
            Step::Settings => {
                if let Some(settings) = parsed(&outcome) {
                    view.settings = Some(settings);
                }
            }
            Step::Trash => {
                if let Some(trash) = parsed(&outcome) {
                    view.trash = trash;
                }
            }
            Step::Backups => {
                if let Some(backups) = parsed::<Backups>(&outcome) {
                    let running = backups.scrub.running || backups.export.running;
                    view.backups = Some(backups);
                    if running && view.open {
                        self.follow_backups(requests);
                    }
                }
            }
            Step::Saved => {
                if failed.is_none() {
                    let invited = match &outcome {
                        Outcome::Answered { json } => json["invited"].as_bool().unwrap_or(false),
                        _ => false,
                    };
                    view.notice = invited.then(|| Text::new("people.invited"));
                }
                self.end_people_job(failed.is_none());
                self.read_people(Step::List, requests);
            }
            Step::Removed => {
                self.end_people_job(failed.is_none());
                self.read_people(Step::List, requests);
            }
            Step::SmtpSaved => {
                if let Some(smtp) = parsed(&outcome) {
                    view.smtp = Some(smtp);
                    view.notice = Some(Text::new("smtp.saved"));
                }
            }
            Step::SettingsSaved => {
                if let Some(settings) = parsed(&outcome) {
                    view.settings = Some(settings);
                    view.notice = Some(Text::new("signin.saved"));
                }
            }
            Step::SetupSent => {
                if let Some(attempt) =
                    parsed::<Value>(&outcome).and_then(|answer| answer["attempt"].as_str().map(String::from))
                {
                    view.setup_email = std::mem::take(&mut self.people.asked_email);
                    view.setup_asked = true;
                    self.people.attempt = attempt;
                }
            }
            Step::Restart => {
                if failed.is_none() {
                    self.events.push(Patch::Reload);
                }
            }
            Step::Snapshot => {
                if let Some(backups) = parsed(&outcome) {
                    view.backups = Some(backups);
                    view.notice = Some(Text::new("backups.taken"));
                }
            }
            Step::Done(notice, then) => {
                if failed.is_none() {
                    view.notice = notice.map(Text::new);
                }
                match then {
                    Then::Nothing => {}
                    Then::Trash => {
                        self.end_people_job(failed.is_none());
                        self.read_people(Step::Trash, requests);
                    }
                    Then::Follow => self.follow_backups(requests),
                }
            }
        }
    }
}
