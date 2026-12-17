//! Who is using the service (P5, RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md): the state it
//! starts from (sign-in on or off, the profiles to pick, the person in), signing in by a code sent
//! by email or with a passkey, picking a profile on an open instance with several people, signing
//! out, and one's own account (name, sessions, passkeys, keys for other apps). With no service
//! behind the page (the browser's own folders, the desktop app's own backend) there are no people
//! and everything is allowed. Moved from `src/lib/account.ts`.
//!
//! The service is spoken to through [`Effect::Service`]: the interface's client of that server
//! sends it (its address, the session's cookie or token), and keeps the token a sign-in answers
//! with, so the token never reaches the engine. A passkey's ceremony is the browser's
//! ([`Effect::Passkey`]). The server spoken to is the one of the root in front, which the
//! interface says ([`AccountAct::FollowServer`]); answers from a server left meanwhile are dropped.

use super::{Effect, Kind, Library, Outcome, Patch, Request, Wait};
use crate::domain::roles::{Role, at_least};
use crate::wire::Text;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// The person signed in.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Me {
    /// Their id.
    pub id: u64,
    /// Their name.
    pub name: String,
    /// Their address (none on an open instance).
    #[serde(default)]
    pub email: Option<String>,
    /// Whether their address was confirmed.
    #[serde(default)]
    pub confirmed: bool,
    /// Their role.
    pub role: Role,
    /// Whether they may sign in.
    #[serde(default = "yes")]
    pub enabled: bool,
    /// How many bytes they may keep (none: no limit).
    #[serde(default)]
    pub quota: Option<f64>,
}

fn yes() -> bool {
    true
}

/// A profile to pick, on an open instance with several people.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    /// Its id.
    pub id: u64,
    /// Its name.
    pub name: String,
    /// Its role.
    pub role: Role,
}

/// One of one's sessions (a device signed in).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SessionInfo {
    /// Its id.
    pub id: u64,
    /// The browser or app it is.
    pub agent: String,
    /// When it began (ms).
    pub created: f64,
    /// When it was last seen (ms).
    pub seen: f64,
}

/// One of one's passkeys, or of one's keys for other apps.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct KeyInfo {
    /// Its id.
    pub id: u64,
    /// Its name.
    pub name: String,
    /// When it was made (ms).
    pub created: f64,
    /// When it was last used (ms).
    #[serde(default)]
    pub used: Option<f64>,
    /// A passkey's: its authenticator's AAGUID (who keeps it), when the browser said it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aaguid: Option<String>,
    /// A passkey's: the User-Agent of the browser it was added in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
}

/// The sign-in's step: the address, or the code sent to it.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum SignInStep {
    /// The address is typed.
    #[default]
    Email,
    /// The code sent to it is typed.
    Code,
}

/// The account as the interfaces show it: the sign-in dialog, the preferences' "Account".
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct AccountView {
    /// Whether the page works through a service, which has people.
    pub active: bool,
    /// Whether the server spoken to signs people in (off: an open instance).
    pub signin: bool,
    /// Who is in.
    pub me: Option<Me>,
    /// The profiles to pick (an open instance with several people).
    pub profiles: Option<Vec<Profile>>,
    /// Whether the server can send email (the code's step is offered).
    pub smtp: bool,
    /// The server's own address for people, as it says it.
    pub address: String,
    /// Whether the sign-in dialog (or the profiles) is shown.
    pub needed: bool,
    /// The sign-in's step.
    pub step: SignInStep,
    /// The address the code was asked for.
    pub email: String,
    /// Whether a request of the person's is under way.
    pub busy: bool,
    /// Whether the server's state is being read (after following another server).
    pub loading: bool,
    /// What failed.
    pub error: Option<Text>,
    /// One's sessions, passkeys and keys for other apps (read by [`AccountAct::LoadMine`]).
    pub sessions: Vec<SessionInfo>,
    /// One's passkeys.
    pub passkeys: Vec<KeyInfo>,
    /// One's keys for other apps (OpenSubsonic).
    pub keys: Vec<KeyInfo>,
    /// The key just made, shown once.
    pub new_key: String,
    /// The new address a code was sent to, to make it one's own once typed (empty: none).
    #[serde(default)]
    pub new_email: String,
}

/// What the person (or the interface) does with the account.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(remote = "Self", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum AccountAct {
    /// The page works through a service, its home server at `home` (empty: the page's own
    /// origin): who is using it is read, and sign-in asked for if no one is.
    Start {
        /// The home server's address.
        home: String,
    },
    /// The root in front is on `server` (none: on no server, the home one is spoken to, if any).
    /// Its state is read; sign-in is asked for if its session is gone, unless `quiet` (the caller
    /// asks, once it has done what comes first: [`AccountAct::AskSignIn`]).
    FollowServer {
        /// The server's address.
        server: Option<String>,
        /// Not asked to sign in yet.
        #[serde(default)]
        quiet: bool,
    },
    /// Sign-in asked for, if no one is in on the server spoken to.
    AskSignIn,
    /// Signing in given up: the account goes back to the home server
    /// ([`Patch::SignedIn`] with `done` false). The home server's own cannot be given up.
    CancelSignIn,
    /// A server refused a request: no one is signed in there (any more).
    Unauthorized {
        /// The server's address.
        server: String,
    },
    /// Picks who is listening, on an open instance with several people.
    PickProfile {
        /// The profile.
        id: u64,
    },
    /// Asks for a code at an address.
    AskCode {
        /// The address.
        email: String,
        /// The language the email is written in.
        lang: String,
    },
    /// The code sent by email, typed.
    CheckCode {
        /// The code.
        code: String,
    },
    /// Back to the address, for another one or a new code.
    OtherAddress,
    /// Signs in with a passkey, with no address first.
    PasskeySignIn,
    /// Signs out (or, open, stops being this profile): the page starts again ([`Patch::Reload`]).
    SignOut,
    /// One's own sessions, passkeys and keys read, for "Account".
    LoadMine,
    /// One's own name changed.
    RenameMe {
        /// The name.
        name: String,
    },
    /// One of one's sessions (another device) ended.
    EndSession {
        /// The session.
        id: u64,
    },
    /// A passkey added on this device.
    AddPasskey {
        /// Its name.
        name: String,
    },
    /// One of one's passkeys renamed.
    RenamePasskey {
        /// The passkey.
        id: u64,
        /// Its name.
        name: String,
    },
    /// One of one's passkeys removed.
    RemovePasskey {
        /// The passkey.
        id: u64,
    },
    /// A key for another app made; it is shown once (`newKey`).
    AddKey {
        /// Its name.
        name: String,
    },
    /// A key for another app removed.
    RemoveKey {
        /// The key.
        id: u64,
    },
    /// One's own address changed: at once on an open instance; with sign-in on, a code is sent to
    /// it first (`newEmail`), typed with [`AccountAct::CheckEmailCode`].
    ChangeEmail {
        /// The new address.
        email: String,
        /// The language the email is written in.
        lang: String,
    },
    /// The code sent to the new address, typed.
    CheckEmailCode {
        /// The code.
        code: String,
    },
    /// The new address given up: one's own stays.
    KeepEmail,
}
crate::tag_first::tag_first!(AccountAct);

/// How a request to the service treats the session's token, which whoever runs the request holds
/// for that server (the page's client of it, or the native host).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum TokenUse {
    /// Sent as the client sends every request.
    #[default]
    Send,
    /// A sign-in: the body gets `token` (whether the client keeps a token: any server but the
    /// page's own origin), and the token answered is kept.
    Ask,
    /// A token answered is kept, if the client keeps one (the one person of an open instance gets
    /// a session once a second is added).
    Keep,
    /// A sign-out: the token is forgotten after, however it went.
    Forget,
}

/// A request of the account's, waited for.
#[derive(Clone, Debug)]
pub(super) enum Step {
    /// The server's state read.
    State {
        quiet: bool,
    },
    /// Signed in (a profile, a code, a passkey): `{ me }`.
    SignIn,
    /// A code asked for at `email`: `{ attempt }`.
    Code {
        email: String,
    },
    /// A passkey's ceremony begun (adding one, named: `add`): `{ options, ceremony }`.
    PasskeyStart {
        add: Option<String>,
    },
    /// The browser's answer to a ceremony.
    Passkey {
        ceremony: String,
        add: Option<String>,
    },
    /// Signed out.
    SignOut,
    /// One's account read (`me`) and one's keys (`me/keys`).
    Mine,
    Keys,
    /// A change to one's account (then read again), and whether it makes a key.
    Change {
        key: bool,
    },
    /// A new address asked for: `{ attempt }` with sign-in on (a code was sent), nothing if done.
    NewEmail {
        email: String,
    },
    /// The new address's code typed: it is one's own now.
    EmailChecked,
}

/// The account's state.
#[derive(Default)]
pub(super) struct Account {
    /// The home server's address, and whether the page started with one.
    home: String,
    home_served: bool,
    /// The server spoken to now.
    server: String,
    view: AccountView,
    /// The code asked for, while it is typed.
    attempt: String,
    /// The code sent to a new address of one's own, while it is typed.
    email_attempt: String,
    /// The job of the act (or answer) at hand, ended when its last request is answered.
    job: Option<u64>,
}

/// What failed, as the service said it.
fn said(outcome: &Outcome) -> Option<Text> {
    match outcome {
        Outcome::Failed { message, .. } => Some(Text::plain(message)),
        _ => None,
    }
}

fn parsed<T: serde::de::DeserializeOwned>(value: &Value, field: &str) -> Option<T> {
    serde_json::from_value(value.get(field)?.clone()).ok()
}

impl Library {
    /// Whether the person may do what `role` may: always, with no service behind the page.
    pub fn can(&self, role: Role) -> bool {
        let view = &self.account.view;
        !view.active || at_least(view.me.as_ref().map(|me| me.role), role)
    }

    pub(super) fn account_view(&self) -> AccountView {
        self.account.view.clone()
    }

    /// A request to the server spoken to now.
    fn service(&mut self, step: Step, path: &str, body: Option<Value>, token: TokenUse, requests: &mut Vec<Request>) {
        // Reading one's account again is no part of the job that changed it.
        let job = if matches!(step, Step::Mine | Step::Keys) {
            None
        } else {
            self.account.job.take()
        };
        self.ask_server(Kind::Account(step, job), path, body, token, 0.0, requests);
    }

    /// A request to the server spoken to now (after `delay_ms`), its answer waited for as `kind`,
    /// under that server.
    pub(super) fn ask_server(
        &mut self,
        kind: Kind,
        path: &str,
        body: Option<Value>,
        token: TokenUse,
        delay_ms: f64,
        requests: &mut Vec<Request>,
    ) {
        let server = self.account.server.clone();
        self.ask_at(server, kind, path, body, token, delay_ms, requests);
    }

    /// A request to the server at `server` (after `delay_ms`), its answer waited for as `kind`,
    /// under that server.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn ask_at(
        &mut self,
        server: String,
        kind: Kind,
        path: &str,
        body: Option<Value>,
        token: TokenUse,
        delay_ms: f64,
        requests: &mut Vec<Request>,
    ) {
        let effect = Effect::Service {
            server: server.clone(),
            path: path.into(),
            body,
            token,
            delay_ms,
        };
        let wait = Wait {
            root: server,
            generation: 0,
            kind,
        };
        self.request(effect, Some(wait), requests);
    }

    /// The server spoken to now.
    pub(super) fn server(&self) -> &str {
        &self.account.server
    }

    /// The job at hand ended (none waits on it any more).
    fn end_job(&mut self, ok: bool) {
        if let Some(job) = self.account.job.take() {
            self.events.push(Patch::JobDone { job, ok, stale: false });
        }
    }

    /// A request of the person's: busy until answered, what failed before forgotten.
    fn ask_busy(&mut self, step: Step, path: &str, body: Value, token: TokenUse, requests: &mut Vec<Request>) {
        self.account.view.busy = true;
        self.account.view.error = None;
        self.service(step, path, Some(body), token, requests);
    }

    fn load_state(&mut self, quiet: bool, requests: &mut Vec<Request>) {
        self.account.view.loading = true;
        self.service(Step::State { quiet }, "auth/state", None, TokenUse::Send, requests);
    }

    fn load_mine(&mut self, requests: &mut Vec<Request>) {
        self.service(Step::Mine, "me", None, TokenUse::Send, requests);
        self.service(Step::Keys, "me/keys", None, TokenUse::Send, requests);
    }

    fn change(&mut self, path: &str, body: Value, requests: &mut Vec<Request>) {
        self.ask_busy(Step::Change { key: false }, path, body, TokenUse::Send, requests);
    }

    /// An act of the account's; `job`, if any, ends ([`Patch::JobDone`]) once its requests are
    /// answered, or at once if it asks for none.
    pub(super) fn account_act(&mut self, act: AccountAct, job: Option<u64>, requests: &mut Vec<Request>) {
        self.account.job = job;
        self.act_on_account(act, requests);
        self.end_job(true);
    }

    fn act_on_account(&mut self, act: AccountAct, requests: &mut Vec<Request>) {
        let account = &mut self.account;
        match act {
            AccountAct::Start { home } => {
                account.home = home.trim_end_matches('/').to_string();
                account.server = account.home.clone();
                account.home_served = true;
                account.view.active = true;
                self.load_state(false, requests);
            }
            AccountAct::FollowServer { server, quiet } => {
                let active = server.is_some() || account.home_served;
                let next = server.map_or_else(|| account.home.clone(), |at| at.trim_end_matches('/').to_string());
                if next == account.server && active == account.view.active {
                    return;
                }
                account.server = next;
                account.view.active = active;
                account.view.me = None;
                account.view.profiles = None;
                account.view.needed = false;
                account.view.loading = false;
                if active {
                    self.load_state(quiet, requests);
                }
            }
            AccountAct::AskSignIn => {
                if account.view.active && account.view.me.is_none() {
                    account.view.needed = true;
                }
            }
            AccountAct::CancelSignIn => {
                if account.server == account.home && account.view.active && account.home_served {
                    return;
                }
                account.view.needed = false;
                account.view.error = None;
                self.events.push(Patch::SignedIn { done: false });
            }
            AccountAct::Unauthorized { server } => {
                // Another server's refusal is its roots' own error, not the account's.
                if !account.view.active || server.trim_end_matches('/') != account.server {
                    return;
                }
                if account.view.me.is_some() {
                    // The session ended (signed out elsewhere, sign-in turned on or off): start again.
                    self.events.push(Patch::Reload);
                } else {
                    account.view.needed = true;
                }
            }
            AccountAct::PickProfile { id } => self.ask_busy(
                Step::SignIn,
                "auth/profile",
                json!({ "id": id }),
                TokenUse::Ask,
                requests,
            ),
            AccountAct::AskCode { email, lang } => {
                account.view.email = email.clone();
                let body = json!({ "email": email, "lang": lang });
                self.ask_busy(Step::Code { email }, "auth/code", body, TokenUse::Send, requests);
            }
            AccountAct::CheckCode { code } => {
                let body = json!({ "attempt": account.attempt, "code": code });
                self.ask_busy(Step::SignIn, "auth/code/check", body, TokenUse::Ask, requests);
            }
            AccountAct::OtherAddress => {
                account.view.step = SignInStep::Email;
                account.view.error = None;
                account.attempt.clear();
            }
            AccountAct::PasskeySignIn => self.ask_busy(
                Step::PasskeyStart { add: None },
                "auth/passkey/options",
                json!({}),
                TokenUse::Send,
                requests,
            ),
            AccountAct::SignOut => self.service(
                Step::SignOut,
                "auth/signout",
                Some(json!({})),
                TokenUse::Forget,
                requests,
            ),
            AccountAct::LoadMine => self.load_mine(requests),
            AccountAct::RenameMe { name } => self.change("me", json!({ "name": name }), requests),
            AccountAct::EndSession { id } => self.change("me/sessions/end", json!({ "id": id }), requests),
            AccountAct::AddPasskey { name } => self.ask_busy(
                Step::PasskeyStart { add: Some(name) },
                "me/passkeys/options",
                json!({}),
                TokenUse::Send,
                requests,
            ),
            AccountAct::RenamePasskey { id, name } => {
                self.change("me/passkeys/rename", json!({ "id": id, "name": name }), requests)
            }
            AccountAct::RemovePasskey { id } => self.change("me/passkeys/remove", json!({ "id": id }), requests),
            AccountAct::AddKey { name } => self.ask_busy(
                Step::Change { key: true },
                "me/keys",
                json!({ "name": name }),
                TokenUse::Send,
                requests,
            ),
            AccountAct::ChangeEmail { email, lang } => {
                let body = json!({ "email": email, "lang": lang });
                self.ask_busy(Step::NewEmail { email }, "me/email", body, TokenUse::Send, requests);
            }
            AccountAct::CheckEmailCode { code } => {
                let body = json!({ "attempt": account.email_attempt, "code": code });
                self.ask_busy(Step::EmailChecked, "me/email/check", body, TokenUse::Send, requests);
            }
            AccountAct::KeepEmail => {
                account.view.new_email.clear();
                account.view.error = None;
                account.email_attempt.clear();
            }
            AccountAct::RemoveKey { id } => {
                self.account.view.new_key.clear();
                self.change("me/keys/remove", json!({ "id": id }), requests)
            }
        }
    }

    /// Someone is in: the dialog closes, and whoever waited for it hears so.
    fn welcome(&mut self, me: Me) {
        let view = &mut self.account.view;
        view.me = Some(me);
        view.needed = false;
        view.step = SignInStep::Email;
        view.error = None;
        self.account.attempt.clear();
        self.events.push(Patch::SignedIn { done: true });
    }

    /// A request of the account's answered (from `server`: dropped if the account left it).
    pub(super) fn account_done(
        &mut self,
        server: String,
        step: Step,
        job: Option<u64>,
        outcome: Outcome,
        requests: &mut Vec<Request>,
    ) {
        self.account.job = job;
        let ok = !matches!(outcome, Outcome::Failed { .. });
        if matches!(step, Step::SignOut) {
            self.events.push(Patch::Reload);
        } else if server == self.account.server {
            self.answered(server, step, outcome, requests);
        }
        self.end_job(ok);
    }

    fn answered(&mut self, server: String, step: Step, outcome: Outcome, requests: &mut Vec<Request>) {
        let answer = match &outcome {
            Outcome::Answered { json } => Some(json.clone()),
            _ => None,
        };
        let view = &mut self.account.view;
        match step {
            Step::State { quiet } => {
                view.loading = false;
                match &answer {
                    Some(state) => {
                        view.signin = state.get("signin").and_then(Value::as_bool).unwrap_or(false);
                        view.me = parsed(state, "me");
                        view.profiles = parsed(state, "profiles");
                        view.smtp = state.get("smtp").and_then(Value::as_bool).unwrap_or(false);
                        view.address = state.get("address").and_then(Value::as_str).unwrap_or_default().into();
                    }
                    None => view.error = said(&outcome),
                }
                if view.me.is_none() && !quiet {
                    view.needed = true;
                }
            }
            Step::SignIn => {
                view.busy = false;
                match answer.as_ref().and_then(|answer| parsed::<Me>(answer, "me")) {
                    Some(me) => self.welcome(me),
                    None => view.error = said(&outcome),
                }
            }
            Step::Code { email } => {
                view.busy = false;
                match answer.as_ref().and_then(|answer| parsed::<String>(answer, "attempt")) {
                    Some(attempt) => {
                        view.email = email;
                        view.step = SignInStep::Code;
                        self.account.attempt = attempt;
                    }
                    None => view.error = said(&outcome),
                }
            }
            Step::PasskeyStart { add } => {
                let start = answer
                    .as_ref()
                    .and_then(|answer| Some((answer.get("options")?.clone(), parsed::<String>(answer, "ceremony")?)));
                let Some((options, ceremony)) = start else {
                    view.busy = false;
                    view.error = said(&outcome);
                    return;
                };
                let create = add.is_some();
                let wait = Wait {
                    root: server,
                    generation: 0,
                    kind: Kind::Account(Step::Passkey { ceremony, add }, self.account.job.take()),
                };
                self.request(Effect::Passkey { create, options }, Some(wait), requests);
            }
            Step::Passkey { ceremony, add } => {
                let credential = match outcome {
                    Outcome::Credential { credential } => credential,
                    Outcome::Failed { code, message } => {
                        view.busy = false;
                        // The browser's own refusal, said; given up by the person, nothing.
                        if code == "passkey" {
                            view.error = Some(Text::new(&message));
                        }
                        if add.is_some() {
                            self.load_mine(requests);
                        }
                        return;
                    }
                    _ => return,
                };
                match add {
                    Some(name) => {
                        // Who keeps it (helpers/passkeys.ts reads it beside the credential).
                        let aaguid = credential.get("aaguid").cloned().unwrap_or(Value::Null);
                        let body =
                            json!({ "ceremony": ceremony, "name": name, "credential": credential, "aaguid": aaguid });
                        self.service(
                            Step::Change { key: false },
                            "me/passkeys",
                            Some(body),
                            TokenUse::Send,
                            requests,
                        );
                    }
                    None => {
                        let body = json!({ "ceremony": ceremony, "credential": credential });
                        self.service(Step::SignIn, "auth/passkey", Some(body), TokenUse::Ask, requests);
                    }
                }
            }
            Step::SignOut => {}
            Step::Mine => {
                if let Some(mine) = &answer {
                    if let Some(me) = parsed(mine, "me") {
                        view.me = Some(me);
                    }
                    view.sessions = parsed(mine, "sessions").unwrap_or_default();
                    view.passkeys = parsed(mine, "passkeys").unwrap_or_default();
                }
            }
            Step::Keys => {
                view.keys = answer
                    .and_then(|keys| serde_json::from_value(keys).ok())
                    .unwrap_or_default()
            }
            Step::NewEmail { email } => {
                view.busy = false;
                view.error = said(&outcome);
                match answer.as_ref().and_then(|answer| parsed::<String>(answer, "attempt")) {
                    Some(attempt) => {
                        view.new_email = email;
                        self.account.email_attempt = attempt;
                    }
                    None => {
                        if !matches!(outcome, Outcome::Failed { .. }) {
                            self.load_mine(requests);
                        }
                    }
                }
                self.end_job(!matches!(outcome, Outcome::Failed { .. }));
            }
            Step::EmailChecked => {
                view.busy = false;
                view.error = said(&outcome);
                let done = !matches!(outcome, Outcome::Failed { .. });
                if done {
                    view.new_email.clear();
                    self.account.email_attempt.clear();
                    self.load_mine(requests);
                }
                self.end_job(done);
            }
            Step::Change { key } => {
                view.busy = false;
                view.error = said(&outcome);
                if key && let Some(secret) = answer.as_ref().and_then(|made| parsed::<String>(made, "secret")) {
                    view.new_key = secret;
                }
                self.end_job(!matches!(outcome, Outcome::Failed { .. }));
                self.load_mine(requests);
            }
        }
    }
}
