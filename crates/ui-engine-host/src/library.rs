//! The library's engine run natively (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, P2, step
//! 7): the desktop app's, in its Rust process. A desktop folder's effects run here, over
//! `jackbird-core` (walked, its tags and checksums read in bulk, `.meta/` read and written, its
//! covers kept in `.meta/covers/`): nothing of it crosses to the page but patches. A server with an
//! address and the album lookup's requests are asked here too, and so is the music on a server
//! when the embedder says a root is (`on_server`, Flutter's: `server_root.rs`). Every other effect
//! (the page's server libraries, an iPod, the samples; the session kept, a source released) is
//! handed to the page, whose executor runs it as in a browser and gives its outcome
//! back.
//!
//! Each output carries a number: those an input gives back at once ([`LibraryHost::input`]) and
//! those the native effects' outcomes send ([`LibraryHost::start`]'s `publish`) can reach the page
//! in either order, and it applies them in theirs.

use crate::scan::{COVERS_DIR, scan_sums, scan_tags_with};
use crate::server_root::{Downloading, OnServer};
use crate::service::{KeptToken, Refused, Sessions, served_here};
use jackbird_api::{CoverJson, Metadata, cover_name, cover_of, cover_ref, edit_for, metadata_of};
use jackbird_core::Root;
use jackbird_ui_engine::domain::playlists::decode_playlist;
use jackbird_ui_engine::library::{
    AccountAct, Clock, Done, Effect, FileText, Input, Inspection, Intent, Library, Outcome, Patch, Request,
};
use jackbird_ui_engine::text::Icu;
use serde::Serialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Where a folder's library is kept.
pub const META_FILE: &str = ".meta/mp3-manager.json";

/// How many native effects run at once (a bulk scan reads on threads of its own besides).
const WORKERS: usize = 4;

/// A `.meta/` written, or not.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Written {
    /// The root.
    pub root: String,
    /// Why it was not, in English.
    pub error: Option<String>,
}

/// What the engine gave for one input, for the page.
#[derive(Serialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct Sent {
    /// Its place among the outputs.
    pub seq: u64,
    /// What changed.
    pub patches: Vec<Patch>,
    /// The effects the page runs.
    pub requests: Vec<Request>,
    /// The roots whose `.meta/` is now shown (an opening waits for it).
    pub shown: Vec<String>,
    /// The `.meta/` written (a flush waits for it).
    pub written: Vec<Written>,
    /// Covers that could not be written into their folder: the page keeps them.
    pub covers: Vec<CoverJson>,
    /// Sessions' tokens kept or forgotten by a server's answer: the page keeps them too.
    pub tokens: Vec<KeptToken>,
}

/// The system's clock.
struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> f64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0.0, |since| since.as_millis() as f64)
    }

    fn random(&self, bytes: &mut [u8; 16]) {
        // The system's random numbers; failing that (never seen), the clock's nanoseconds.
        if getrandom::fill(bytes).is_err() {
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |since| since.as_nanos());
            bytes.copy_from_slice(&nanos.to_le_bytes());
        }
    }
}

struct State {
    library: Library,
    seq: u64,
    /// The desktop folders, by the root's id.
    native: HashMap<String, Root>,
    /// Whether `.meta/` may be written (a listener may not write a folder: the page says).
    may_write: bool,
    /// The roots whose music is on a server, asked here (`server_root`), by the root's id.
    servers: HashMap<String, OnServer>,
    /// The iPods' Apple libraries, answered here (`ipod_root`), by the root's id.
    #[cfg(feature = "ipod")]
    ipods: HashMap<String, crate::ipod_root::OnIpod>,
    /// The folders being classified (`classify`), each with what stops it, by the root's id.
    classifying: HashMap<String, Arc<AtomicBool>>,
}

/// One native effect, with its folder.
struct Job {
    id: u64,
    root_id: String,
    root: Root,
    effect: Effect,
}

struct Shared {
    state: Mutex<State>,
    publish: Box<dyn Fn(Sent) + Send + Sync>,
    jobs: Mutex<Sender<Job>>,
    /// The servers' sessions, for the requests asked here.
    sessions: Sessions,
    /// Where the pictures of a server's songs are kept (the embedder's covers folder).
    covers: Mutex<Option<PathBuf>>,
    /// Each server's media token, and when it was given (the page's `mediaToken`).
    grants: Mutex<HashMap<String, (String, Instant)>>,
    /// When the songs may be classified (a phone: while charging, by the person's preference).
    power: crate::classify::Power,
}

/// The library's engine, running.
#[derive(Clone)]
pub struct LibraryHost {
    shared: Arc<Shared>,
}

/// How long a media token is used: the service's lasts 12 hours (the page's renews it after 11).
const GRANT_KEPT: Duration = Duration::from_secs(11 * 3600);

/// A lock, even if a thread that held it panicked.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn fresh() -> Library {
    Library::new(Box::new(SystemClock), Box::new(Icu::new()))
}

impl LibraryHost {
    /// Starts the engine and its workers; `publish` gets what the native effects' outcomes give.
    pub fn start(publish: impl Fn(Sent) + Send + Sync + 'static) -> LibraryHost {
        let (jobs, queue) = channel::<Job>();
        let queue = Arc::new(Mutex::new(queue));
        let shared = Arc::new(Shared {
            state: Mutex::new(State {
                library: fresh(),
                seq: 0,
                native: HashMap::new(),
                may_write: true,
                servers: HashMap::new(),
                #[cfg(feature = "ipod")]
                ipods: HashMap::new(),
                classifying: HashMap::new(),
            }),
            publish: Box::new(publish),
            jobs: Mutex::new(jobs),
            sessions: Sessions::default(),
            covers: Mutex::new(None),
            grants: Mutex::default(),
            power: crate::classify::Power::default(),
        });
        let host = LibraryHost { shared };
        for _ in 0..WORKERS {
            let queue = Arc::clone(&queue);
            let host = host.clone();
            thread::spawn(move || {
                loop {
                    let next = queue
                        .lock()
                        .map_err(|_| ())
                        .and_then(|queue| queue.recv().map_err(|_| ()));
                    let Ok(job) = next else { return };
                    host.run(job);
                }
            });
        }
        host
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.shared
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// An empty library, for a page that starts (its sources are gone with the page before).
    pub fn reset(&self) {
        let mut state = self.state();
        state.library = fresh();
        state.seq = 0;
        state.native.clear();
        state.servers.clear();
        #[cfg(feature = "ipod")]
        state.ipods.clear();
    }

    /// A root's music is on a server (one's own there, or `shelf`'s): its effects are asked there.
    /// The embedder tells the engine too (`Intent::RootOnServer`).
    pub fn on_server(&self, root_id: String, server: &str, shelf: Option<u64>) {
        self.state().servers.insert(root_id, OnServer::new(server, shelf));
    }

    /// A root is a folder of a server's machine (at `path` there): its effects are asked there.
    pub fn on_server_folder(&self, root_id: String, server: &str, path: &str) {
        self.state().servers.insert(root_id, OnServer::folder(server, path));
    }

    /// A root is the Apple library of the iPod mounted at `drive`: its effects are answered from
    /// its database (`ipod_root`), its covers kept with a server's songs' pictures.
    #[cfg(feature = "ipod")]
    pub fn on_ipod(&self, root_id: String, drive: &Path) {
        let mut state = self.state();
        state.native.remove(&root_id);
        state.ipods.insert(root_id, crate::ipod_root::OnIpod::new(drive));
    }

    /// A root is the Rockbox library of the iPod mounted at `drive` (`rockbox_root`): its drive's
    /// music files read as a folder's, its `.meta/` kept in `iPod_Control/jackbird/`. In place of
    /// its Apple library, when the same root showed that.
    #[cfg(feature = "ipod")]
    pub fn on_rockbox(&self, root_id: String, drive: &Path, name: String) -> Result<(), String> {
        let root = crate::rockbox_root::RockboxTree::open(drive, name)
            .map_err(|error| error.to_string())?
            .root();
        let mut state = self.state();
        state.ipods.remove(&root_id);
        state.native.insert(root_id, root);
        Ok(())
    }

    /// What `read` makes of a root's tracks, as the engine holds them now; none for a root not open.
    pub fn read_tracks<R>(
        &self,
        root: &str,
        read: impl FnOnce(&[jackbird_ui_engine::domain::types::Track]) -> R,
    ) -> Option<R> {
        self.state().library.tracks(root).map(read)
    }

    /// Where the pictures of a server's songs are kept, by their names (`jackbird-cover:<name>`).
    pub fn covers_at(&self, folder: Option<PathBuf>) {
        *self
            .shared
            .covers
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = folder;
    }

    /// A song of a root on a server, downloaded to `to` to be played (with the session kept for
    /// that server), `heard` told how it goes; none for another root.
    pub fn server_song(
        &self,
        root_id: &str,
        path: &str,
        to: &Path,
        heard: &mut dyn FnMut(Downloading),
    ) -> Option<Result<PathBuf, String>> {
        let on = self.state().servers.get(root_id).cloned()?;
        let token = self.shared.sessions.get(&on.server);
        Some(crate::server_root::download(&on, token.as_deref(), path, to, heard))
    }

    /// A song of a root on a server, as a player streams it: its address with the session's
    /// media token (asked once, and again before its 12 hours are up); none for another root.
    pub fn server_song_url(&self, root_id: &str, path: &str) -> Option<Result<String, String>> {
        let on = self.state().servers.get(root_id).cloned()?;
        let Some(token) = self.shared.sessions.get(&on.server) else {
            // No session (a server open to all): nothing to grant.
            return Some(Ok(crate::server_root::media_url(&on, path, None)));
        };
        let kept = lock(&self.shared.grants)
            .get(&on.server)
            .filter(|(_, given)| given.elapsed() < GRANT_KEPT)
            .map(|(grant, _)| grant.clone());
        let grant = match kept {
            Some(grant) => grant,
            None => {
                let asked = crate::service::call(&on.server, "media/token", crate::service::Send::Get, Some(&token));
                self.heard(&on.server, &asked);
                let answer: serde_json::Value = match asked {
                    Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_default(),
                    Err(refused) => return Some(Err(refused.message)),
                };
                let Some(grant) = answer["t"].as_str().map(String::from) else {
                    return Some(Err("the server gave no media token".into()));
                };
                lock(&self.shared.grants).insert(on.server.clone(), (grant.clone(), Instant::now()));
                grant
            }
        };
        Some(Ok(crate::server_root::media_url(&on, path, Some(&grant))))
    }

    /// A song of this device uploaded to one's own music on `server` as `path` (with the session
    /// kept for it), `sent` hearing how many of its bytes have gone: the service's answer
    /// (`{result, path?, why?}`), or its refusal (its code: `quota`). One asking to sign in first
    /// is told to the account.
    pub fn upload_song(
        &self,
        server: &str,
        path: &str,
        file: &Path,
        sent: &mut dyn FnMut(u64),
    ) -> Result<serde_json::Value, Refused> {
        let token = self.shared.sessions.get(server);
        let asked = format!("library/upload?path={}", crate::server_root::encode(path));
        let answer = crate::service::upload(server, &asked, file, token.as_deref(), sent);
        self.heard(server, &answer);
        answer.map(|bytes| serde_json::from_slice(&bytes).unwrap_or_default())
    }

    /// A file put into the folder of a server's machine that is the root `root_id`, at `path`,
    /// unless `keep` and one is there already: whether it was written; none for another root.
    pub fn put_on_server(
        &self,
        root_id: &str,
        path: &str,
        bytes: Vec<u8>,
        keep: bool,
    ) -> Option<Result<bool, Refused>> {
        let on = self
            .state()
            .servers
            .get(root_id)
            .filter(|on| on.folder.is_some())
            .cloned()?;
        let token = self.shared.sessions.get(&on.server);
        let put = crate::server_root::put(&on, token.as_deref(), path, bytes, keep);
        self.heard(&on.server, &put);
        Some(put)
    }

    /// A refusal asking to sign in first (or to pick a profile), told to the account.
    fn heard<T>(&self, server: &str, answer: &Result<T, Refused>) {
        if let Err(refused) = answer
            && refused.unauthorized
        {
            self.unauthorized(server.to_string());
        }
    }

    /// The account told that `server` asks to sign in first, as the page's client tells it.
    fn unauthorized(&self, server: String) {
        let act = AccountAct::Unauthorized { server };
        let sent = self.take(Input::Intent(Intent::Account { act, job: None }), Sent::default());
        (self.shared.publish)(sent);
    }

    /// A server's API asked now (a GET, with the session kept for it): its JSON, or why not.
    pub fn ask_server(&self, server: &str, path: &str) -> Result<serde_json::Value, String> {
        let token = self.shared.sessions.get(server);
        let bytes = crate::service::call(server, path, crate::service::Send::Get, token.as_deref())
            .map_err(|refused| refused.message)?;
        Ok(serde_json::from_slice(&bytes).unwrap_or_default())
    }

    /// A server's API asked now with this JSON (a POST, with the session kept for it): its JSON
    /// (none for no answer), or why not.
    pub fn send_server(&self, server: &str, path: &str, body: serde_json::Value) -> Result<serde_json::Value, String> {
        let token = self.shared.sessions.get(server);
        let bytes = crate::service::call(server, path, crate::service::Send::Json(body), token.as_deref())
            .map_err(|refused| refused.message)?;
        Ok(serde_json::from_slice(&bytes).unwrap_or_default())
    }

    /// An effect of a root on a server, asked on a thread of its own: its outcome given (when one
    /// is waited for), and a refusal that asks to sign in told to the account.
    fn remote(&self, id: u64, on: OnServer, effect: Effect) {
        let host = self.clone();
        thread::spawn(move || {
            let token = host.shared.sessions.get(&on.server);
            let covers = host
                .shared
                .covers
                .lock()
                .map(|folder| folder.clone())
                .unwrap_or_default();
            let answered = crate::server_root::answer(&on, token.as_deref(), effect, covers.as_deref());
            if let Some(outcome) = answered.outcome {
                host.give(id, outcome, Sent::default());
            }
            if answered.unauthorized {
                host.unauthorized(on.server);
            }
        });
    }

    /// An effect of an iPod's Apple library, answered on a thread of its own (a scan gives its
    /// batches as they come; its covers are kept with the server's songs' pictures).
    #[cfg(feature = "ipod")]
    fn ipod(&self, id: u64, on: crate::ipod_root::OnIpod, effect: Effect) {
        let host = self.clone();
        thread::spawn(move || {
            let covers = lock(&host.shared.covers).clone();
            crate::ipod_root::answer(&on, effect, covers.as_deref(), &mut |outcome, covers| {
                let extra = Sent {
                    covers,
                    ..Sent::default()
                };
                host.give(id, outcome, extra);
            });
        });
    }

    /// A root's effects run here: it is this desktop folder.
    pub fn native(&self, root_id: String, root: Root) {
        self.state().native.insert(root_id, root);
    }

    /// Whether `.meta/` may be written.
    pub fn may_write(&self, may: bool) {
        self.state().may_write = may;
    }

    /// Whether `.meta/` may be written now (a picture the embedder keeps asks it, as a cover does).
    pub fn writes_meta(&self) -> bool {
        self.state().may_write
    }

    /// Whether a folder's songs are classified only while the phone charges: the person's
    /// preference (`classifyOnlyCharging`) says, as the engine sends it; this, for a test.
    pub fn classify_only_while_charging(&self, only: bool) {
        self.shared.power.only_while_charging(only);
    }

    /// Whether the phone charges now: a phone's app says, as it changes. A computer's never does
    /// (none: not known, it classifies), so the preference has no say there.
    pub fn charging(&self, charging: Option<bool>) {
        self.shared.power.charging(charging);
    }

    /// The session's token the embedder keeps for a server (none: no session there).
    pub fn token(&self, server: &str, token: Option<String>) {
        self.shared.sessions.set(server, token);
    }

    /// A server asked, on a thread of its own: its answer given, the token it brings kept, and a
    /// refusal that asks to sign in told to the account, as the page's client tells it.
    fn serve(&self, id: u64, effect: Effect) {
        let Effect::Service {
            server,
            path,
            body,
            token,
            delay_ms,
        } = effect
        else {
            return;
        };
        let host = self.clone();
        thread::spawn(move || {
            let asked = host.shared.sessions.ask(&server, &path, body, token, delay_ms);
            let extra = Sent {
                tokens: asked.kept.into_iter().collect(),
                ..Sent::default()
            };
            host.give(id, asked.outcome, extra);
            if asked.unauthorized {
                host.unauthorized(server);
            }
        });
    }

    /// The album lookup's request, asked on a thread of its own (`fetch`).
    fn lookup(&self, id: u64, effect: Effect) {
        let host = self.clone();
        thread::spawn(move || {
            let outcome = match effect {
                Effect::Fetch { url, headers, delay_ms } => crate::fetch::fetch(&url, &headers, delay_ms),
                Effect::FetchCover { url, max } => crate::fetch::fetch_cover(&url, max),
                _ => return,
            };
            host.give(id, outcome, Sent::default());
        });
    }

    /// One input from the page, and what it gives at once.
    pub fn input(&self, input: Input) -> Sent {
        self.take(input, Sent::default())
    }

    /// Gives the engine an input: its native effects queued, its others and its patches returned.
    fn take(&self, input: Input, extra: Sent) -> Sent {
        let mut serve = Vec::new();
        let mut lookup = Vec::new();
        let mut remote = Vec::new();
        #[cfg(feature = "ipod")]
        let mut ipod = Vec::new();
        let mut closing = Vec::new();
        let (sent, jobs) = {
            let mut state = self.state();
            let output = state.library.input(input);
            // A phone classifies only while charging, as the person's preferences say.
            for patch in &output.patches {
                if let Patch::Preferences(preferences) = patch {
                    self.shared
                        .power
                        .only_while_charging(preferences.classify_only_charging);
                }
            }
            state.seq += 1;
            let mut sent = Sent {
                seq: state.seq,
                patches: output.patches,
                ..extra
            };
            let mut jobs = Vec::new();
            for request in output.requests {
                // A root whose music is on a server: asked there (its waits and its closing aside).
                if !matches!(request.effect, Effect::Release { .. } | Effect::Wait { .. })
                    && let Some(on) = root_of(&request.effect).and_then(|root| state.servers.get(root))
                {
                    remote.push((request.id, on.clone(), request.effect));
                    continue;
                }
                // An iPod's Apple library: answered from its database.
                #[cfg(feature = "ipod")]
                if !matches!(request.effect, Effect::Release { .. } | Effect::Wait { .. })
                    && let Some(on) = root_of(&request.effect).and_then(|root| state.ipods.get(root))
                {
                    ipod.push((request.id, on.clone(), request.effect));
                    continue;
                }
                match &request.effect {
                    Effect::Wait { ms, .. } => self.wait(request.id, *ms),
                    // A server with an address: asked here (the page's own origin is the page's).
                    Effect::Service { server, .. } if served_here(server) => serve.push(request),
                    // The album lookup's: a database's JSON, a cover scaled and written as a JPEG.
                    Effect::Fetch { .. } | Effect::FetchCover { .. } => lookup.push(request),
                    Effect::Release { root } => {
                        state.native.remove(root);
                        if let Some(stop) = state.classifying.remove(root) {
                            stop.store(true, Ordering::Relaxed);
                        }
                        #[cfg(feature = "ipod")]
                        state.ipods.remove(root);
                        // A folder of a server's machine is closed there too, as the page does.
                        if let Some(on) = state.servers.remove(root)
                            && on.folder.is_some()
                        {
                            closing.push(on);
                        }
                        sent.requests.push(request);
                    }
                    // The page's: a file for the person, a server's listing, songs landing (their
                    // bytes are the page's, dropped or read from another tab, and so is uploading),
                    // the page's own origin's requests, and a passkey (the browser's).
                    Effect::Keep { .. }
                    | Effect::Export { .. }
                    | Effect::ListTracks { .. }
                    | Effect::CopyIn { .. }
                    | Effect::SendStaged { .. }
                    | Effect::Service { .. }
                    | Effect::Passkey { .. } => {
                        sent.requests.push(request);
                    }
                    effect => {
                        let native = root_of(effect).and_then(|root| state.native.get(root).map(|found| (root, found)));
                        // A cover the page set by reference, which the folder does not have yet:
                        // only the page has its picture, and writes the tags itself.
                        let native =
                            native.filter(|(_, root)| new_cover(effect).is_none_or(|name| covered(root, name)));
                        match native {
                            Some((root_id, root)) => jobs.push(Job {
                                id: request.id,
                                root_id: root_id.to_string(),
                                root: root.clone(),
                                effect: request.effect.clone(),
                            }),
                            None => sent.requests.push(request),
                        }
                    }
                }
            }
            (sent, jobs)
        };
        if let Ok(queue) = self.shared.jobs.lock() {
            for job in jobs {
                let _ = queue.send(job);
            }
        }
        for request in serve {
            self.serve(request.id, request.effect);
        }
        for request in lookup {
            self.lookup(request.id, request.effect);
        }
        for (id, on, effect) in remote {
            self.remote(id, on, effect);
        }
        #[cfg(feature = "ipod")]
        for (id, on, effect) in ipod {
            self.ipod(id, on, effect);
        }
        for on in closing {
            let token = self.shared.sessions.get(&on.server);
            thread::spawn(move || crate::server_root::close(&on, token.as_deref()));
        }
        sent
    }

    /// An outcome of a native effect, and what it gives, published.
    fn give(&self, id: u64, outcome: Outcome, extra: Sent) {
        let sent = self.take(Input::Done(Done { id, outcome }), extra);
        (self.shared.publish)(sent);
    }

    /// The verifier's pause, on a thread of its own.
    fn wait(&self, id: u64, ms: f64) {
        let host = self.clone();
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(ms.max(0.0) as u64));
            host.give(id, Outcome::Finished, Sent::default());
        });
    }

    fn run(&self, job: Job) {
        let Job {
            id,
            root_id,
            root,
            effect,
        } = job;
        let may_write = self.state().may_write;
        match effect {
            Effect::ReadMeta { .. } => {
                let (outcome, covers) = read_meta(&root, may_write);
                let extra = Sent {
                    shown: vec![root_id],
                    covers,
                    ..Sent::default()
                };
                self.give(id, outcome, extra);
            }
            Effect::Walk { .. } => self.give(id, walk(&root), Sent::default()),
            Effect::MissingCovers { names, .. } => {
                let names = names
                    .into_iter()
                    .filter(|name| !matches!(root.stat(&format!("{COVERS_DIR}/{name}")), Ok(Some(_))))
                    .collect();
                self.give(id, Outcome::Missing { names }, Sent::default());
            }
            Effect::Inspect { path, known, .. } => {
                let (outcome, covers) = inspect(&root, &path, known.as_deref(), may_write);
                self.give(
                    id,
                    outcome,
                    Sent {
                        covers,
                        ..Sent::default()
                    },
                );
            }
            Effect::ScanTags { paths, .. } => {
                let mut ended = false;
                scan_tags_with(
                    &root,
                    paths,
                    Vec::new(),
                    |batch| {
                        ended |= batch.done;
                        let outcome = Outcome::Tags {
                            done: batch.done,
                            tracks: convert(&batch.tracks).unwrap_or_default(),
                            covered: convert(&batch.covered).unwrap_or_default(),
                            unread: convert(&batch.unread).unwrap_or_default(),
                        };
                        let extra = Sent {
                            covers: batch.covers,
                            ..Sent::default()
                        };
                        self.give(id, outcome, extra);
                    },
                    COVERS_DIR,
                );
                if !ended {
                    let outcome = Outcome::Tags {
                        done: true,
                        tracks: Vec::new(),
                        covered: Vec::new(),
                        unread: Vec::new(),
                    };
                    self.give(id, outcome, Sent::default());
                }
            }
            Effect::Sums { paths, .. } => {
                let mut ended = false;
                scan_sums(&root, paths, |batch| {
                    ended |= batch.done;
                    let outcome = Outcome::Sums {
                        done: batch.done,
                        sums: convert(&batch.sums).unwrap_or_default(),
                        unread: convert(&batch.unread).unwrap_or_default(),
                    };
                    self.give(id, outcome, Sent::default());
                });
                if !ended {
                    let outcome = Outcome::Sums {
                        done: true,
                        sums: Vec::new(),
                        unread: Vec::new(),
                    };
                    self.give(id, outcome, Sent::default());
                }
            }
            // On a thread of its own: a folder's first can take an hour.
            Effect::Classify { songs, .. } => {
                let stop = Arc::new(AtomicBool::new(false));
                if let Some(earlier) = lock(&self.shared.state)
                    .classifying
                    .insert(root_id.clone(), stop.clone())
                {
                    earlier.store(true, Ordering::Relaxed);
                }
                let host = self.clone();
                thread::spawn(move || {
                    let read = |path: &str| match inspect(&root, path, None, may_write).0 {
                        Outcome::Inspected { inspection } => Some(inspection),
                        _ => None,
                    };
                    crate::classify::classify(&root, songs, may_write, &stop, &host.shared.power, read, |outcome| {
                        host.give(id, outcome, Sent::default())
                    });
                    let mut state = lock(&host.shared.state);
                    if state
                        .classifying
                        .get(&root_id)
                        .is_some_and(|current| Arc::ptr_eq(current, &stop))
                    {
                        state.classifying.remove(&root_id);
                    }
                });
            }
            Effect::WriteMeta { text, .. } => {
                // A listener may not write the folder (S3): not kept, read again next time.
                let error = if may_write {
                    root.write(META_FILE, text.as_bytes())
                        .err()
                        .map(|error| error.to_string())
                } else {
                    None
                };
                let outcome = match &error {
                    None => Outcome::Finished,
                    Some(message) => Outcome::Failed {
                        code: "io".into(),
                        message: message.clone(),
                    },
                };
                let extra = Sent {
                    written: vec![Written { root: root_id, error }],
                    ..Sent::default()
                };
                self.give(id, outcome, extra);
            }
            Effect::SaveTags {
                path,
                previous,
                metadata,
                ..
            } => {
                let outcome = save(&root, &path, &previous, &metadata);
                self.give(id, outcome, Sent::default());
            }
            Effect::Stat { path, .. } => {
                let outcome = match root.stat(&path) {
                    Ok(found) => Outcome::Stat { found: found.is_some() },
                    Err(error) => failed(error),
                };
                self.give(id, outcome, Sent::default());
            }
            Effect::Mkdir { path, .. } => {
                let outcome = root.mkdir(&path).map_or_else(failed, |()| Outcome::Finished);
                self.give(id, outcome, Sent::default());
            }
            Effect::Rename { from, to, .. } => {
                let outcome = root.rename(&from, &to).map_or_else(failed, |()| Outcome::Finished);
                self.give(id, outcome, Sent::default());
            }
            Effect::ReadPlaylists { paths, .. } => {
                let texts = paths
                    .into_iter()
                    .filter_map(|path| match root.read(&path) {
                        Ok(bytes) => Some(FileText {
                            text: decode_playlist(&bytes, &path),
                            path,
                        }),
                        Err(error) => {
                            eprintln!("jackbird: could not read the playlist {path}: {error}");
                            None
                        }
                    })
                    .collect();
                self.give(id, Outcome::Texts { texts }, Sent::default());
            }
            Effect::WritePlaylist { path, text, .. } => {
                let outcome = root
                    .write(&path, text.as_bytes())
                    .map_or_else(failed, |()| Outcome::Finished);
                self.give(id, outcome, Sent::default());
            }
            Effect::Trash { path, .. } => {
                let outcome = root.delete(&path).map_or_else(failed, |()| Outcome::Finished);
                self.give(id, outcome, Sent::default());
            }
            Effect::DeletePlaylist { path, .. } => {
                let outcome = root.delete(&path).map_or_else(failed, |()| Outcome::Finished);
                self.give(id, outcome, Sent::default());
            }
            Effect::Delete { paths, .. } => {
                for path in paths {
                    if let Err(error) = root.delete(&path) {
                        eprintln!("jackbird: could not delete {path} from the quarantine: {error}");
                    }
                }
            }
            // Handed to the page, or run on a thread of their own (`take`).
            Effect::ListTracks { .. }
            | Effect::Export { .. }
            | Effect::CopyIn { .. }
            | Effect::SendStaged { .. }
            | Effect::Fetch { .. }
            | Effect::FetchCover { .. }
            | Effect::Service { .. }
            | Effect::Passkey { .. }
            | Effect::Wait { .. }
            | Effect::Release { .. }
            | Effect::Keep { .. } => {}
        }
    }
}

/// The root an effect is for.
fn root_of(effect: &Effect) -> Option<&str> {
    match effect {
        Effect::ReadMeta { root }
        | Effect::Walk { root }
        | Effect::MissingCovers { root, .. }
        | Effect::ListTracks { root }
        | Effect::Inspect { root, .. }
        | Effect::ScanTags { root, .. }
        | Effect::WriteMeta { root, .. }
        | Effect::Delete { root, .. }
        | Effect::ReadPlaylists { root, .. }
        | Effect::WritePlaylist { root, .. }
        | Effect::DeletePlaylist { root, .. }
        | Effect::Wait { root, .. }
        | Effect::Sums { root, .. }
        | Effect::Classify { root, .. }
        | Effect::SaveTags { root, .. }
        | Effect::Stat { root, .. }
        | Effect::Mkdir { root, .. }
        | Effect::Rename { root, .. }
        | Effect::Trash { root, .. }
        | Effect::Release { root } => Some(root),
        Effect::Keep { .. }
        | Effect::Export { .. }
        | Effect::CopyIn { .. }
        | Effect::SendStaged { .. }
        | Effect::Fetch { .. }
        | Effect::FetchCover { .. }
        | Effect::Service { .. }
        | Effect::Passkey { .. } => None,
    }
}

/// The JSON the commands send, as the engine reads it (the same shape the page passed on).
fn convert<From: Serialize, Into: serde::de::DeserializeOwned>(from: &From) -> Option<Into> {
    serde_json::to_value(from)
        .ok()
        .and_then(|value| serde_json::from_value(value).ok())
}

fn failed(error: jackbird_core::Error) -> Outcome {
    Outcome::Failed {
        code: error.code().into(),
        message: error.to_string(),
    }
}

/// The cover a save sets by reference (one the page interned), by its name.
fn new_cover(effect: &Effect) -> Option<&str> {
    let Effect::SaveTags { previous, metadata, .. } = effect else {
        return None;
    };
    let now = metadata.cover_data_url.as_deref()?;
    (previous.cover_data_url.as_deref() != Some(now))
        .then(|| now.strip_prefix("jackbird-cover:"))
        .flatten()
}

/// Whether a folder keeps a cover in its `.meta/covers/`.
fn covered(root: &Root, name: &str) -> bool {
    matches!(root.stat(&format!("{COVERS_DIR}/{name}")), Ok(Some(_)))
}

/// A cover kept in the folder's `.meta/covers/`, by its name.
fn kept_cover(root: &Root, name: &str) -> Option<jackbird_tags::Cover> {
    let data = root.read(&format!("{COVERS_DIR}/{name}")).ok()?;
    let mime = match name.rsplit('.').next() {
        Some("png") => "image/png",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        Some("bmp") => "image/bmp",
        _ => "image/jpeg",
    };
    Some(jackbird_tags::Cover {
        data,
        mime: mime.into(),
    })
}

/// New tags written into a file (`jackbird_core::save`, as the app's `save` command): the file as
/// it is after. A cover set by reference is the folder's own (`.meta/covers/`).
fn save(
    root: &Root,
    path: &str,
    previous: &jackbird_ui_engine::domain::types::TrackMetadata,
    metadata: &jackbird_ui_engine::domain::types::TrackMetadata,
) -> Outcome {
    let (Some(before), Some(after)) = (convert::<_, Metadata>(previous), convert::<_, Metadata>(metadata)) else {
        return Outcome::Failed {
            code: "engine-failed".into(),
            message: "the tags could not be read".into(),
        };
    };
    let cover = metadata
        .cover_data_url
        .as_deref()
        .filter(|now| previous.cover_data_url.as_deref() != Some(*now))
        .and_then(|now| now.strip_prefix("jackbird-cover:"))
        .and_then(|name| kept_cover(root, name));
    let mut edit = edit_for(&before, after);
    if let Some(cover) = cover {
        edit.cover = jackbird_tags::CoverEdit::Set(cover);
    }
    match jackbird_core::save(root, path, &edit) {
        Ok(found) => Outcome::Saved {
            inspection: Inspection {
                size: found.stat.size as f64,
                last_modified: Some(found.stat.mtime as f64),
                full_checksum: found.full_checksum,
                audio_checksum: found.audio_checksum,
                metadata: None,
                audio: None,
            },
        },
        Err(error) => failed(error),
    }
}

fn walk(root: &Root) -> Outcome {
    match root.walk() {
        Ok(entries) => Outcome::Walked {
            files: entries
                .into_iter()
                .map(|entry| jackbird_ui_engine::library::WalkedFile {
                    path: entry.path,
                    size: entry.stat.size as f64,
                    modified: entry.stat.mtime as f64,
                })
                .collect(),
        },
        Err(error) => failed(error),
    }
}

/// A cover kept in `.meta/covers/` (written unless there, when it may be), and its reference; one
/// that could not be is handed to the page.
fn keep_cover(root: &Root, cover: &jackbird_tags::Cover, may_write: bool, covers: &mut Vec<CoverJson>) -> String {
    let name = cover_name(cover);
    let at = format!("{COVERS_DIR}/{name}");
    let kept = matches!(root.stat(&at), Ok(Some(_))) || (may_write && root.write(&at, &cover.data).is_ok());
    if !kept && !covers.iter().any(|one| one.name == name) {
        covers.push(CoverJson {
            name: name.clone(),
            data: jackbird_core::base64_encode(&cover.data),
        });
    }
    cover_ref(&name)
}

/// `.meta/`'s text, its covers taken by reference (an older one held them whole: it is written
/// again so), as the page's `internSnapshot` did.
fn read_meta(root: &Root, may_write: bool) -> (Outcome, Vec<CoverJson>) {
    let mut covers = Vec::new();
    let text = match root.stat(META_FILE) {
        Ok(None) => None,
        Ok(Some(_)) => match root.read(META_FILE) {
            Ok(bytes) => Some(String::from_utf8_lossy(&bytes).into_owned()),
            Err(error) => return (failed(error), covers),
        },
        Err(error) => return (failed(error), covers),
    };
    let Some(text) = text else {
        return (
            Outcome::Meta {
                text: None,
                older: false,
            },
            covers,
        );
    };
    let (text, older) = intern_covers(&text, |url| {
        cover_of(url).map(|cover| keep_cover(root, &cover, may_write, &mut covers))
    });
    (
        Outcome::Meta {
            text: Some(text),
            older,
        },
        covers,
    )
}

/// `text` with each track's cover given whole (`"coverDataUrl": "data:…"`) replaced by what
/// `keep` gives for it, and whether any was.
pub fn intern_covers(text: &str, mut keep: impl FnMut(&str) -> Option<String>) -> (String, bool) {
    const KEY: &str = "\"coverDataUrl\"";
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    let mut changed = false;
    while let Some(at) = rest.find(KEY) {
        let after_key = at + KEY.len();
        out.push_str(&rest[..after_key]);
        rest = &rest[after_key..];
        let value_at = rest
            .char_indices()
            .find(|(_, char)| !matches!(char, ':' | ' ' | '\n' | '\r' | '\t'))
            .map_or(rest.len(), |(at, _)| at);
        let value = &rest[value_at..];
        if let Some(url) = value.strip_prefix("\"data:")
            && let Some(end) = url.find('"')
        {
            let whole = format!("data:{}", url[..end].replace("\\/", "/"));
            if let Some(reference) = keep(&whole) {
                out.push_str(&rest[..value_at]);
                out.push('"');
                out.push_str(&reference);
                out.push('"');
                rest = &url[end + 1..];
                changed = true;
                continue;
            }
        }
        out.push_str(&rest[..value_at]);
        rest = value;
    }
    out.push_str(rest);
    (out, changed)
}

/// A file inspected, its cover by reference.
fn inspect(root: &Root, path: &str, known: Option<&str>, may_write: bool) -> (Outcome, Vec<CoverJson>) {
    let mut covers = Vec::new();
    let found = match jackbird_core::inspect(root, path, known) {
        Ok(found) => found,
        Err(error) => return (failed(error), covers),
    };
    let metadata = found.tags.map(|(fields, cover)| {
        let reference = cover.map(|cover| keep_cover(root, &cover, may_write, &mut covers));
        metadata_of(fields, reference)
    });
    let inspection = Inspection {
        size: found.stat.size as f64,
        last_modified: Some(found.stat.mtime as f64),
        full_checksum: found.full_checksum,
        audio_checksum: found.audio_checksum,
        metadata: metadata.as_ref().and_then(convert),
        audio: found
            .audio
            .map(jackbird_api::AudioJson::from)
            .as_ref()
            .and_then(convert),
    };
    (Outcome::Inspected { inspection }, covers)
}

#[cfg(test)]
mod tests {
    use super::*;
    use jackbird_ui_engine::library::{Caps, Intent, RootView};
    use std::path::PathBuf;
    use std::sync::mpsc::Receiver;

    /// The tag fixtures, copied into a folder of their own (`.meta/` is written into it).
    fn folder(name: &str) -> PathBuf {
        let from = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/tags"));
        let at = std::env::temp_dir().join(format!("jackbird-library-host-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&at);
        std::fs::create_dir_all(&at).unwrap();
        for entry in std::fs::read_dir(&from).unwrap().filter_map(Result::ok) {
            let name = entry.file_name().to_string_lossy().to_string();
            if [".mp3", ".flac", ".m4a"].iter().any(|end| name.ends_with(end)) {
                std::fs::copy(entry.path(), at.join(&name)).unwrap();
            }
        }
        at
    }

    fn audio_files(at: &PathBuf) -> usize {
        std::fs::read_dir(at)
            .unwrap()
            .filter_map(Result::ok)
            .filter(|entry| entry.path().is_file())
            .count()
    }

    #[test]
    fn a_servers_song_is_streamed_at_its_address_with_the_media_token_asked_once() {
        use std::io::{BufRead, BufReader, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let (heard, hear) = std::sync::mpsc::channel();
        thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(stream) = stream else { return };
                let mut reader = BufReader::new(stream);
                let mut asked = String::new();
                loop {
                    let mut line = String::new();
                    if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                        break;
                    }
                    asked.push_str(&line);
                }
                let _ = heard.send(asked.to_ascii_lowercase());
                let body = r#"{"t":"g/1"}"#;
                let reply = format!(
                    "HTTP/1.1 200 OK\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = reader.get_mut().write_all(reply.as_bytes());
            }
        });
        let host = LibraryHost::start(|_| {});
        host.on_server("r".into(), &address, Some(7));
        host.on_server_folder("f".into(), &address, "/srv/music");
        assert_eq!(host.server_song_url("other", "a.mp3"), None);
        // No session kept (a server open to all): nothing granted, nothing asked.
        assert_eq!(
            host.server_song_url("r", "A/1.flac"),
            Some(Ok(format!("{address}/api/library/media?path=A%2F1.flac&shelf=7")))
        );
        host.token(&address, Some("s1".into()));
        assert_eq!(
            host.server_song_url("r", "A/1.flac"),
            Some(Ok(format!(
                "{address}/api/library/media?path=A%2F1.flac&shelf=7&t=g%2F1"
            )))
        );
        assert_eq!(
            host.server_song_url("f", "B/2.mp3"),
            Some(Ok(format!(
                "{address}/api/media?root=%2Fsrv%2Fmusic&path=B%2F2.mp3&t=g%2F1"
            )))
        );
        let asked = hear.recv().unwrap();
        assert!(asked.starts_with("get /api/media/token ") && asked.contains("authorization: bearer s1"));
        assert!(hear.try_recv().is_err(), "the token asked once");
    }

    fn add(host: &LibraryHost) -> Sent {
        host.input(Input::Intent(Intent::AddRoot {
            id: Some("r".into()),
            label: "Music".into(),
            caps: Caps {
                bulk: true,
                sums: true,
                ..Caps::default()
            },
            view: None,
            expanded_albums: vec![],
            active_row_key: None,
            activate: true,
        }))
    }

    /// Takes what the host sends (answering the effects handed to a page as a page would) until
    /// `done` says so; what was shown and written meanwhile.
    fn until(
        host: &LibraryHost,
        first: Sent,
        sent: &Receiver<Sent>,
        done: impl Fn(&RootView) -> bool,
    ) -> (Vec<String>, Vec<Written>) {
        let (mut shown, mut written) = (Vec::new(), Vec::new());
        let mut finished = false;
        let mut next = vec![first];
        loop {
            let one = match next.pop() {
                Some(one) => one,
                None => sent
                    .recv_timeout(Duration::from_secs(20))
                    .expect("the host stopped sending"),
            };
            shown.extend(one.shown);
            written.extend(one.written);
            for request in one.requests {
                let outcome = match request.effect {
                    Effect::ReadPlaylists { .. } => Outcome::Texts { texts: vec![] },
                    _ => Outcome::Finished,
                };
                next.push(host.input(Input::Done(Done {
                    id: request.id,
                    outcome,
                })));
            }
            finished |= one.patches.iter().any(|patch| match patch {
                Patch::Roots { roots } => roots.first().is_some_and(&done),
                _ => false,
            });
            if finished && !written.is_empty() {
                return (shown, written);
            }
        }
    }

    /// The fixture iPod (`fixtures/ipod/web`: three songs, one cover), copied to a drive of its own.
    #[cfg(feature = "ipod")]
    pub(crate) fn ipod_drive(name: &str) -> PathBuf {
        fn copy(from: &Path, to: &Path) {
            std::fs::create_dir_all(to).unwrap();
            for entry in std::fs::read_dir(from).unwrap().filter_map(Result::ok) {
                let at = to.join(entry.file_name());
                if entry.path().is_dir() {
                    copy(&entry.path(), &at);
                } else {
                    std::fs::copy(entry.path(), at).unwrap();
                }
            }
        }
        let from = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/ipod/web"));
        let at = std::env::temp_dir().join(format!("jackbird-ipod-host-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&at);
        copy(&from, &at);
        at
    }

    /// Reads what the host sends until `done` says so: each track put, by its path, with its title.
    #[cfg(feature = "ipod")]
    fn until_loaded(
        first: Sent,
        sent: &Receiver<Sent>,
        tracks: &mut std::collections::BTreeMap<String, String>,
        done: impl Fn(&std::collections::BTreeMap<String, String>) -> bool,
    ) {
        let mut next = Some(first);
        let mut loaded = false;
        while !(loaded && done(tracks)) {
            let one = next.take().unwrap_or_else(|| {
                sent.recv_timeout(Duration::from_secs(20))
                    .expect("the host stopped sending")
            });
            for patch in one.patches {
                match patch {
                    Patch::Tracks {
                        put, removed, reset, ..
                    } => {
                        if reset {
                            tracks.clear();
                        }
                        for path in removed {
                            tracks.remove(&path);
                        }
                        for track in put {
                            tracks.insert(track.relative_path.clone(), track.metadata.title.clone());
                        }
                    }
                    Patch::Roots { roots } => loaded = roots.first().is_some_and(|root| !root.loading),
                    _ => {}
                }
            }
        }
    }

    #[cfg(feature = "ipod")]
    #[test]
    fn an_ipods_rockbox_library_shows_in_its_tab_its_meta_kept_in_apples_folder() {
        let drive = ipod_drive("rockbox");
        std::fs::create_dir_all(drive.join(".rockbox")).unwrap();
        let music = drive.join("Music/Someone");
        std::fs::create_dir_all(&music).unwrap();
        let from = folder("rockbox-songs");
        let mut songs = 0;
        for entry in std::fs::read_dir(&from).unwrap().filter_map(Result::ok) {
            std::fs::copy(entry.path(), music.join(entry.file_name())).unwrap();
            songs += 1;
        }
        let before = files_under(&drive);
        let (publish, sent) = channel();
        let host = LibraryHost::start(move |one| {
            let _ = publish.send(one);
        });
        host.may_write(true);
        let apple = Caps {
            bulk: true,
            read_only: true,
            ipod: true,
            ipod_apple: true,
            all_tracks: true,
            ..Caps::default()
        };
        let add = |caps: Caps| {
            host.input(Input::Intent(Intent::AddRoot {
                id: Some("r".into()),
                label: "IPOD".into(),
                caps,
                view: None,
                expanded_albums: vec![],
                active_row_key: None,
                activate: true,
            }))
        };
        host.on_ipod("r".into(), &drive);
        let mut tracks = std::collections::BTreeMap::new();
        until_loaded(add(apple), &sent, &mut tracks, |tracks| tracks.len() == 3);
        assert!(
            tracks.keys().all(|path| path.starts_with("iPod_Control/Music/")),
            "{tracks:?}"
        );

        // Its Rockbox library, in the same tab: the drive's music files, not Apple's.
        host.on_rockbox("r".into(), &drive, "IPOD".into()).unwrap();
        let rockbox = Caps {
            bulk: true,
            read_only: true,
            ipod: true,
            ..Caps::default()
        };
        let first = add(rockbox);
        assert!(first.requests.is_empty(), "its folder's effects run here");
        until_loaded(first, &sent, &mut tracks, |tracks| {
            tracks.len() == songs && tracks.keys().all(|path| path.starts_with("Music/"))
        });
        assert_eq!(host.read_tracks("r", <[_]>::len), Some(songs));
        // Its `.meta/` written in Apple's folder, which Rockbox's library leaves out.
        let meta = drive.join("iPod_Control/jackbird/mp3-manager.json");
        for _ in 0..100 {
            if meta.exists() {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(meta.exists(), "{:?}", files_under(&drive.join("iPod_Control")));
        // Nothing else on the drive written.
        let after: Vec<(PathBuf, u64)> = files_under(&drive)
            .into_iter()
            .filter(|(path, _)| !path.starts_with(drive.join("iPod_Control/jackbird")))
            .collect();
        assert_eq!(after, before);

        // Apple's again: its database's songs.
        host.on_ipod("r".into(), &drive);
        until_loaded(add(apple), &sent, &mut tracks, |tracks| {
            tracks.len() == 3 && tracks.keys().all(|path| path.starts_with("iPod_Control/Music/"))
        });
        let _ = std::fs::remove_dir_all(&drive);
        let _ = std::fs::remove_dir_all(&from);
    }

    /// Every file under `at`, with its size.
    #[cfg(feature = "ipod")]
    fn files_under(at: &Path) -> Vec<(PathBuf, u64)> {
        let mut out = Vec::new();
        for entry in std::fs::read_dir(at).unwrap().filter_map(Result::ok) {
            if entry.path().is_dir() {
                out.extend(files_under(&entry.path()));
            } else {
                out.push((entry.path(), entry.metadata().unwrap().len()));
            }
        }
        out.sort();
        out
    }

    #[cfg(feature = "ipod")]
    #[test]
    fn an_ipods_songs_are_read_from_its_database_and_their_covers_kept_with_the_apps() {
        let drive = ipod_drive("read");
        let before = files_under(&drive);
        let covers = std::env::temp_dir().join(format!("jackbird-ipod-host-covers-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&covers);
        let (publish, sent) = channel();
        let host = LibraryHost::start(move |one| {
            let _ = publish.send(one);
        });
        host.covers_at(Some(covers.clone()));
        host.on_ipod("r".into(), &drive);
        let first = host.input(Input::Intent(Intent::AddRoot {
            id: Some("r".into()),
            label: "IPOD".into(),
            caps: Caps {
                bulk: true,
                read_only: true,
                ipod: true,
                ipod_apple: true,
                all_tracks: true,
                ..Caps::default()
            },
            view: None,
            expanded_albums: vec![],
            active_row_key: None,
            activate: true,
        }));
        // Nothing of the iPod is handed to the page: its effects are answered here.
        assert!(first.requests.is_empty(), "{:?}", first.requests.len());
        let mut tracks = std::collections::BTreeMap::new();
        let mut titles = std::collections::BTreeMap::new();
        let mut next = Some(first);
        let mut loaded = false;
        while !(loaded && tracks.values().any(|cover: &Option<String>| cover.is_some())) {
            let one = next.take().unwrap_or_else(|| {
                sent.recv_timeout(Duration::from_secs(20))
                    .expect("the host stopped sending")
            });
            for patch in one.patches {
                match patch {
                    Patch::Tracks { put, .. } => {
                        for track in put {
                            titles.insert(track.relative_path.clone(), track.metadata.title.clone());
                            tracks.insert(track.relative_path.clone(), track.metadata.cover_data_url.clone());
                        }
                    }
                    Patch::Roots { roots } => loaded |= roots.first().is_some_and(|root| !root.loading),
                    _ => {}
                }
            }
        }
        // Its three songs, by their files on its drive, as its database names them.
        assert_eq!(tracks.len(), 3, "{tracks:?}");
        assert!(
            tracks.keys().all(|path| path.starts_with("iPod_Control/Music/")),
            "{tracks:?}"
        );
        assert_eq!(titles["iPod_Control/Music/F00/AAAA.mp3"], "First song");
        // Its cover made once, among the app's, named for this iPod; held by reference.
        let kept: Vec<String> = std::fs::read_dir(&covers)
            .unwrap()
            .filter_map(Result::ok)
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(kept.len(), 1, "{kept:?}");
        assert!(kept[0].ends_with(".png"));
        let reference = format!("jackbird-cover:{}", kept[0]);
        assert!(
            tracks
                .values()
                .any(|cover| cover.as_deref() == Some(reference.as_str())),
            "{tracks:?}"
        );
        // Nothing written on the iPod.
        assert_eq!(files_under(&drive), before);
        let _ = std::fs::remove_dir_all(&drive);
        let _ = std::fs::remove_dir_all(&covers);
    }

    #[test]
    fn a_desktop_folder_is_read_and_its_meta_written_here() {
        let at = folder("read");
        let (publish, sent) = channel();
        let host = LibraryHost::start(move |one| {
            let _ = publish.send(one);
        });
        host.native("r".into(), Root::open(&at).unwrap());
        let first = add(&host);
        // Nothing of the folder is handed to the page: its effects run here.
        assert!(first.requests.is_empty(), "{:?}", first.requests.len());
        let (shown, written) = until(&host, first, &sent, |root| !root.loading);
        assert_eq!(shown, vec!["r".to_string()]);
        assert_eq!(
            written[0],
            Written {
                root: "r".into(),
                error: None
            }
        );
        let meta = std::fs::read_to_string(at.join(META_FILE)).unwrap();
        // Its covers by reference, each kept in `.meta/covers/`.
        assert!(!meta.contains("data:image"));
        assert!(meta.contains("jackbird-cover:"));
        assert!(std::fs::read_dir(at.join(COVERS_DIR)).unwrap().count() > 0);
        let files = audio_files(&at);
        let tracks = meta.matches("\"checksum\"").count();
        assert_eq!(tracks, files);

        // Opened again (a page started again): shown from `.meta/` at once.
        host.reset();
        host.native("r".into(), Root::open(&at).unwrap());
        let first = add(&host);
        let mut count = 0;
        let mut next = Some(first);
        while count == 0 {
            let one = next
                .take()
                .unwrap_or_else(|| sent.recv_timeout(Duration::from_secs(20)).unwrap());
            for patch in &one.patches {
                if let Patch::Tracks { put, .. } = patch {
                    count = count.max(put.len());
                }
            }
        }
        assert_eq!(count, files);
        let _ = std::fs::remove_dir_all(&at);
    }

    #[test]
    fn a_folders_songs_are_classified_here_and_the_library_takes_them() {
        let at = folder("classify");
        let (publish, sent) = channel();
        let host = LibraryHost::start(move |one| {
            let _ = publish.send(one);
        });
        host.native("r".into(), Root::open(&at).unwrap());
        let first = add(&host);
        // Read, checksummed, then classified: every song comes back with its classification.
        let files = audio_files(&at);
        let mut classified = std::collections::BTreeMap::new();
        let mut next = Some(first);
        let started = Instant::now();
        while classified.len() < files {
            assert!(
                started.elapsed() < Duration::from_secs(120),
                "{} of {files} classified",
                classified.len()
            );
            let one = next.take().unwrap_or_else(|| {
                sent.recv_timeout(Duration::from_secs(60))
                    .expect("the host stopped sending")
            });
            for request in one.requests {
                let outcome = match request.effect {
                    Effect::ReadPlaylists { .. } => Outcome::Texts { texts: vec![] },
                    _ => Outcome::Finished,
                };
                next = Some(host.input(Input::Done(Done {
                    id: request.id,
                    outcome,
                })));
            }
            for patch in one.patches {
                if let Patch::Tracks { put, .. } = patch {
                    for track in put {
                        if let Some(found) = track.classification {
                            classified.insert(track.relative_path.clone(), (found, track.metadata));
                        }
                    }
                }
            }
        }
        // Each analysed (the fixtures' audio is a short tone: a loudness, a gain), its tags filled
        // where they lacked a gain, kept where they had one.
        for (path, (found, _)) in &classified {
            assert!(
                found.loudness.is_some() && found.replay_gain.is_some(),
                "{path}: {found:?}"
            );
        }
        let fields = |path: &str| {
            jackbird_core::read_tags(&Root::open(&at).unwrap(), path)
                .unwrap()
                .tags
                .0
        };
        assert!(fields("flac-no-comments.flac").replaygain_track_gain.ends_with(" dB"));
        assert_eq!(fields("flac-full.flac").replaygain_track_gain, "-6.50 dB");
        // The mirror, beside `.meta/mp3-manager.json`.
        assert!(std::fs::read_dir(at.join(".meta/analysis")).unwrap().count() > 0);
        let _ = std::fs::remove_dir_all(&at);
    }

    #[test]
    fn a_phone_unplugged_classifies_nothing_until_it_charges() {
        let at = folder("charging");
        let (publish, sent) = channel();
        let host = LibraryHost::start(move |one| {
            let _ = publish.send(one);
        });
        // A phone, only while charging (the preference), unplugged.
        host.classify_only_while_charging(true);
        host.charging(Some(false));
        host.native("r".into(), Root::open(&at).unwrap());
        let files = audio_files(&at);
        let mut classified = std::collections::BTreeSet::new();
        let mut next = Some(add(&host));
        // Read and checksummed as ever; then nothing classified for a while.
        let mut quiet = Instant::now();
        let mut plugged = false;
        let started = Instant::now();
        while classified.len() < files {
            assert!(
                started.elapsed() < Duration::from_secs(180),
                "{} of {files}",
                classified.len()
            );
            if !plugged && quiet.elapsed() > Duration::from_secs(5) {
                assert!(classified.is_empty(), "classified unplugged: {classified:?}");
                host.charging(Some(true));
                plugged = true;
            }
            let one = match next.take() {
                Some(one) => one,
                None => match sent.recv_timeout(Duration::from_millis(500)) {
                    Ok(one) => one,
                    Err(_) => continue,
                },
            };
            if !one.requests.is_empty() {
                quiet = Instant::now();
            }
            for request in one.requests {
                let outcome = match request.effect {
                    Effect::ReadPlaylists { .. } => Outcome::Texts { texts: vec![] },
                    _ => Outcome::Finished,
                };
                next = Some(host.input(Input::Done(Done {
                    id: request.id,
                    outcome,
                })));
            }
            for patch in one.patches {
                if let Patch::Tracks { put, .. } = patch {
                    for track in put.into_iter().filter(|track| track.classification.is_some()) {
                        classified.insert(track.relative_path);
                    }
                }
            }
        }
        assert!(plugged, "classified only once charging");
        let _ = std::fs::remove_dir_all(&at);
    }

    #[test]
    fn tags_are_written_here_and_the_library_follows() {
        let at = folder("save");
        let (publish, sent) = channel();
        let host = LibraryHost::start(move |one| {
            let _ = publish.send(one);
        });
        host.native("r".into(), Root::open(&at).unwrap());
        let first = add(&host);
        until(&host, first, &sent, |root| !root.loading);
        let track = host
            .state()
            .library
            .tracks("r")
            .unwrap()
            .iter()
            .find(|track| track.relative_path.ends_with(".mp3"))
            .cloned()
            .expect("an MP3");
        let mut metadata = track.metadata.clone();
        metadata.title = "Written Natively".into();
        let mut next = Some(host.input(Input::Intent(Intent::SaveTags {
            job: 9,
            root: "r".into(),
            items: vec![jackbird_ui_engine::library::SaveItem {
                track: track.id.clone(),
                metadata,
            }],
            scope: jackbird_ui_engine::library::Scope::Family,
        })));
        let ended = loop {
            let one = next
                .take()
                .unwrap_or_else(|| sent.recv_timeout(Duration::from_secs(20)).expect("the save's end"));
            assert!(one.requests.is_empty(), "nothing of it handed to the page");
            let end = one.patches.iter().find_map(|patch| match patch {
                Patch::JobDone { job, ok, .. } => Some((*job, *ok)),
                _ => None,
            });
            if let Some(end) = end {
                break end;
            }
        };
        assert_eq!(ended, (9, true));
        let file = jackbird_core::inspect(&Root::open(&at).unwrap(), &track.relative_path, None).unwrap();
        let (fields, _) = file.tags.expect("its tags");
        assert_eq!(fields.title, "Written Natively");
        assert_eq!(fields.jackbird_track_id.len(), 36, "jackbird's own id given");
        let held = host
            .state()
            .library
            .tracks("r")
            .unwrap()
            .iter()
            .find(|one| one.id == track.id)
            .cloned()
            .unwrap();
        assert_eq!(held.full_checksum.as_deref(), Some(file.full_checksum.as_str()));
        let meta = std::fs::read_to_string(at.join(META_FILE)).unwrap();
        assert!(meta.contains("Written Natively"));
        let _ = std::fs::remove_dir_all(&at);
    }

    #[test]
    fn files_are_renamed_here_into_a_folder_the_pattern_names() {
        let at = folder("rename");
        let (publish, sent) = channel();
        let host = LibraryHost::start(move |one| {
            let _ = publish.send(one);
        });
        host.native("r".into(), Root::open(&at).unwrap());
        let first = add(&host);
        until(&host, first, &sent, |root| !root.loading);
        let track = host
            .state()
            .library
            .tracks("r")
            .unwrap()
            .iter()
            .find(|track| track.relative_path.ends_with(".mp3"))
            .cloned()
            .expect("an MP3");
        host.input(Input::Intent(Intent::PickMany {
            tracks: vec![track.id.clone()],
            on: true,
        }));
        host.input(Input::Intent(Intent::OpenDialog {
            tab: jackbird_ui_engine::library::DialogTab::Rename,
            track: None,
        }));
        host.input(Input::Intent(Intent::RenamePattern {
            pattern: "Moved/%filename% (renamed)".into(),
        }));
        let mut next = Some(host.input(Input::Intent(Intent::RenameTracks { job: 4 })));
        let ended = loop {
            let one = next
                .take()
                .unwrap_or_else(|| sent.recv_timeout(Duration::from_secs(20)).expect("the renaming's end"));
            assert!(one.requests.is_empty(), "nothing of it handed to the page");
            let end = one.patches.iter().find_map(|patch| match patch {
                Patch::JobDone { job, ok, .. } => Some((*job, *ok)),
                _ => None,
            });
            if let Some(end) = end {
                break end;
            }
        };
        assert_eq!(ended, (4, true));
        let stem = track.name.trim_end_matches(".mp3");
        let to = format!("Moved/{stem} (renamed).mp3");
        assert!(at.join(&to).is_file(), "moved into the new folder");
        assert!(!at.join(&track.relative_path).exists());
        let ids: Vec<String> = host
            .state()
            .library
            .tracks("r")
            .unwrap()
            .iter()
            .map(|one| one.id.clone())
            .collect();
        assert!(ids.contains(&to));
        let meta = std::fs::read_to_string(at.join(META_FILE)).unwrap();
        assert!(meta.contains(&to));
        let _ = std::fs::remove_dir_all(&at);
    }

    #[test]
    fn a_song_deleted_here_goes_into_the_folders_quarantine() {
        let at = folder("delete");
        let (publish, sent) = channel();
        let host = LibraryHost::start(move |one| {
            let _ = publish.send(one);
        });
        host.native("r".into(), Root::open(&at).unwrap());
        let first = add(&host);
        until(&host, first, &sent, |root| !root.loading);
        let track = host
            .state()
            .library
            .tracks("r")
            .unwrap()
            .iter()
            .find(|track| track.relative_path.ends_with(".mp3"))
            .cloned()
            .expect("an MP3");
        host.input(Input::Intent(Intent::PickMany {
            tracks: vec![track.id.clone()],
            on: true,
        }));
        host.input(Input::Intent(Intent::OpenDialog {
            tab: jackbird_ui_engine::library::DialogTab::Danger,
            track: None,
        }));
        let mut next = Some(host.input(Input::Intent(Intent::DeleteTracks { job: 5 })));
        let ended = loop {
            let one = next
                .take()
                .unwrap_or_else(|| sent.recv_timeout(Duration::from_secs(20)).expect("the deleting's end"));
            assert!(one.requests.is_empty(), "nothing of it handed to the page");
            let end = one.patches.iter().find_map(|patch| match patch {
                Patch::JobDone { job, ok, .. } => Some((*job, *ok)),
                _ => None,
            });
            if let Some(end) = end {
                break end;
            }
        };
        assert_eq!(ended, (5, true));
        assert!(!at.join(&track.relative_path).exists(), "gone from its place");
        let day = std::fs::read_dir(at.join(".jackbird-trash"))
            .unwrap()
            .next()
            .expect("the day's folder")
            .unwrap()
            .path();
        assert!(day.join(&track.relative_path).is_file(), "in the quarantine");
        let held = host
            .state()
            .library
            .tracks("r")
            .unwrap()
            .iter()
            .any(|one| one.id == track.id);
        assert!(!held, "out of the library");
        let _ = std::fs::remove_dir_all(&at);
    }

    #[test]
    fn a_listener_writes_no_meta() {
        let at = folder("listener");
        let (publish, sent) = channel();
        let host = LibraryHost::start(move |one| {
            let _ = publish.send(one);
        });
        host.may_write(false);
        host.native("r".into(), Root::open(&at).unwrap());
        let first = add(&host);
        let (_, written) = until(&host, first, &sent, |root| !root.loading);
        assert_eq!(written[0].error, None);
        assert!(!at.join(META_FILE).exists());
        let _ = std::fs::remove_dir_all(&at);
    }

    #[test]
    fn the_roots_of_a_page_are_handed_to_it() {
        let (publish, _sent) = channel();
        let host = LibraryHost::start(move |one| {
            let _ = publish.send(one);
        });
        let first = add(&host);
        assert_eq!(first.seq, 1);
        assert!(matches!(first.requests[0].effect, Effect::ReadMeta { .. }));
        // Every output numbered, in the order the engine gave them.
        let second = host.input(Input::Intent(Intent::Search { query: "a".into() }));
        assert_eq!(second.seq, 2);
    }

    #[test]
    fn covers_given_whole_are_taken_by_reference() {
        let text = r#"{"tracks":{"a.mp3":{"metadata":{"coverDataUrl": "data:image/png;base64,AAA\/B"}},"b.mp3":{"metadata":{"coverDataUrl":"jackbird-cover:x.jpg"}},"c.mp3":{"metadata":{"coverDataUrl":null}}}}"#;
        let mut seen = Vec::new();
        let (out, changed) = intern_covers(text, |url| {
            seen.push(url.to_string());
            Some("jackbird-cover:y.png".into())
        });
        assert!(changed);
        assert_eq!(seen, vec!["data:image/png;base64,AAA/B".to_string()]);
        assert_eq!(
            out,
            r#"{"tracks":{"a.mp3":{"metadata":{"coverDataUrl": "jackbird-cover:y.png"}},"b.mp3":{"metadata":{"coverDataUrl":"jackbird-cover:x.jpg"}},"c.mp3":{"metadata":{"coverDataUrl":null}}}}"#
        );
        let (same, changed) = intern_covers(&out, |_| None);
        assert!(!changed);
        assert_eq!(same, out);
    }
}

#[cfg(test)]
mod bench {
    use super::*;
    use jackbird_ui_engine::library::{Caps, Intent};
    use std::time::Instant;

    /// `JACKBIRD_BENCH_FOLDER`: the host alone on a large folder, its times printed; in a new
    /// folder's view (by album artist), or in Files with `JACKBIRD_BENCH_FILES`.
    #[test]
    #[ignore]
    fn a_large_folder() {
        let Some(at) = std::env::var_os("JACKBIRD_BENCH_FOLDER") else {
            return;
        };
        let (publish, sent) = channel();
        let host = LibraryHost::start(move |one| {
            let _ = publish.send(one);
        });
        host.native("r".into(), Root::open(std::path::PathBuf::from(at)).unwrap());
        let start = Instant::now();
        let mut pending =
            vec![
                host.input(Input::Intent(Intent::AddRoot {
                    id: Some("r".into()),
                    label: "Music".into(),
                    caps: Caps {
                        bulk: true,
                        sums: true,
                        ..Caps::default()
                    },
                    view: std::env::var_os("JACKBIRD_BENCH_FILES")
                        .map(|_| jackbird_ui_engine::domain::types::LibraryView::Files),
                    expanded_albums: vec![],
                    active_row_key: None,
                    activate: true,
                })),
            ];
        let (mut bytes, mut outputs) = (0usize, 0usize);
        let mut read_once = false;
        loop {
            let one = pending
                .pop()
                .unwrap_or_else(|| sent.recv_timeout(Duration::from_secs(120)).unwrap());
            outputs += 1;
            bytes += serde_json::to_string(&one).unwrap().len();
            for request in one.requests {
                let outcome = match request.effect {
                    Effect::ReadPlaylists { .. } => Outcome::Texts { texts: vec![] },
                    _ => Outcome::Finished,
                };
                pending.push(host.input(Input::Done(Done {
                    id: request.id,
                    outcome,
                })));
            }
            if !one.shown.is_empty() {
                eprintln!("shown: {:?}", start.elapsed());
            }
            let done = one.patches.iter().any(
                |patch| matches!(patch, Patch::Roots { roots } if roots.first().is_some_and(|root| !root.loading)),
            );
            if !one.written.is_empty() {
                eprintln!("written: {:?}", start.elapsed());
                return;
            }
            if done && !read_once {
                read_once = true;
                eprintln!(
                    "read: {:?}, {outputs} outputs, {} MB of JSON",
                    start.elapsed(),
                    bytes / 1_000_000
                );
            }
        }
    }
}
