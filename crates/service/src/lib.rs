//! jackbird's service (S1, RECORD/2026-08-11.musikmatch-rust-migration.WIP.md, 2026-11-08
//! 17:43): `jackbird-core` behind HTTP, and the web build served from the same origin; with
//! people, roles and sign-in since S3 (2026-11-09, 10:45 to 11:57).
//!
//! Open (sign-in off), it answers on the machine only:
//!
//! - it refuses a peer that is not the machine itself, and a request a proxy forwarded;
//! - every request must name the service itself as its `Host` (`localhost`, `127.0.0.1` or
//!   `[::1]`, with its port), so a page elsewhere cannot reach it by pointing its own name at
//!   127.0.0.1 ("DNS rebinding").
//!
//! With sign-in on, any name is answered (the instance's address behind a proxy, the home
//! network), since without a session nothing but signing in is. Either way:
//!
//! - a request from another site is refused (`Sec-Fetch-Site: cross-site`, or an `Origin` that is
//!   not the service's), but for a link or a redirect from it opening a page (a top-level `GET`
//!   navigation, to a document: nothing another site can read or change anything with), and one that changes anything must come from its own page (or carry an
//!   `Authorization`, which no other site can set);
//! - the desktop app's page, its interface while it is installed (S2), is the one other origin
//!   answered, with CORS for itself alone;
//! - every route asks for a role (`access.rs`), and every change to the folders is logged.
//!
//! The interface's side is `src/lib/sources/service.ts`; the JSON is `jackbird-api`'s, the same
//! the desktop app speaks.

pub mod access;
pub mod analyse;
pub mod auth;
pub mod config;
pub mod events;
#[cfg(target_os = "linux")]
pub mod helper;
pub mod install;
mod library_api;
mod machine;
pub mod mail;
mod opensubsonic;
mod passkeys;
pub mod people;
mod people_api;
#[cfg(target_os = "linux")]
pub mod provenance;
pub mod queue;
mod queue_api;
pub mod safety_api;
pub mod update;

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};

use axum::body::{Body, Bytes};
use axum::extract::{ConnectInfo, DefaultBodyLimit, Query, Request, State};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, Uri, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Extension, Json, Router};
use jackbird_api::{EntryJson, Failure, InspectionJson, Metadata, Opened, StatJson, edit_for, failure};
use jackbird_core::{Error, Root};
use serde::{Deserialize, Serialize};
use tower::ServiceExt;

use crate::access::{Client, require};
use crate::auth::{Codes, Once, Signer};
use crate::config::{Access, Config, FolderShare};
use crate::people::{Person, Role, Store};

/// The web build (`npm run build`), in the binary of a release build; read from `dist/` in a
/// debug one. Missing when the binary was built without it: the API still works.
#[derive(rust_embed::Embed)]
#[folder = "../../dist/"]
#[allow_missing = true]
struct Web;

/// What the service holds: its open roots, its settings and where they are kept, its people,
/// and what signing in needs.
pub struct Service {
    roots: RwLock<HashMap<String, Root>>,
    port: u16,
    settings: RwLock<Config>,
    config: Option<PathBuf>,
    /// The people, their sessions and passkeys, the log.
    pub store: Store,
    pub(crate) signer: Signer,
    pub(crate) codes: Codes,
    pub(crate) ceremonies: Once,
    /// The console's key (`config::console_key_path`): `Authorization: Console <key>` acts as an
    /// owner, for `jackbird-service setup` and `signin off`.
    pub(crate) console_key: String,
    /// Whether it should listen on the home network too (sign-in on and the network allowed);
    /// `main.rs` follows it.
    pub network: tokio::sync::watch::Sender<bool>,
    /// The home network's addresses it listens on now (`main.rs` keeps them as it opens and drops
    /// them): the apps send uploads there when they can reach them (`GET /api/network`).
    pub home: RwLock<Vec<std::net::SocketAddr>>,
    /// Which instance this is: a random id kept in its database, of no other use, so an app can
    /// tell it at another of its addresses (`GET /api/info`).
    instance: String,
    /// Sends email (SMTP; a fake one in tests).
    pub(crate) mailer: Box<dyn mail::Mailer>,
    /// Networks that count as this machine for an open instance (F5).
    pub(crate) machine: Vec<(std::net::IpAddr, u8)>,
    /// The family library (F1), when it could be opened.
    pub(crate) library: Option<Arc<jackbird_store::Library>>,
    /// The import from a folder of the machine under way, or the last one.
    pub(crate) importing: std::sync::Mutex<library_api::ImportState>,
    /// The export under way, or the last one (F4).
    pub(crate) exporting: std::sync::Mutex<safety_api::JobState>,
    /// The scrub under way, or the last one (F4).
    pub(crate) scrubbing: std::sync::Mutex<safety_api::JobState>,
    /// What happens on the instance, told as it happens (`GET /api/events`).
    pub events: events::Events,
    /// The shared queue (`GET /api/queue`).
    pub(crate) queue: queue_api::Shared,
}

impl Service {
    /// A service with `settings`, kept in the configuration at `config` (none in tests), with
    /// its people in `store`. The roots the settings list are opened again; one that is gone is
    /// left out.
    pub fn new(settings: Config, config: Option<PathBuf>, store: Store) -> Arc<Service> {
        Service::with_mailer(settings, config, store, Box::new(mail::SmtpMailer))
    }

    /// The same, with another way of sending email (tests), and no library.
    pub fn with_mailer(
        settings: Config,
        config: Option<PathBuf>,
        store: Store,
        mailer: Box<dyn mail::Mailer>,
    ) -> Arc<Service> {
        Service::with_library(settings, config, store, mailer, None)
    }

    /// The same, with the family library (F1).
    pub fn with_library(
        settings: Config,
        config: Option<PathBuf>,
        store: Store,
        mailer: Box<dyn mail::Mailer>,
        library: Option<jackbird_store::Library>,
    ) -> Arc<Service> {
        let open = settings
            .roots
            .iter()
            .filter_map(|path| Root::open(path).ok().map(|root| (path.clone(), root)))
            .collect();
        let signer = Signer::new(store.secret("signer"));
        let console_key = {
            use base64::Engine;
            base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(people::random::<32>())
        };
        // A library from before shelves goes onto the first owner's shelf, shared with everyone
        // (SH-D2); with no owner yet, it waits for one.
        if let Some(library) = &library {
            let owner = store.people().ok().and_then(|people| {
                people
                    .into_iter()
                    .filter(|person| person.role == people::Role::Owner)
                    .map(|person| person.id)
                    .min()
            });
            if let Some(owner) = owner
                && let Err(error) = library.into_shelves(owner)
            {
                eprintln!("jackbird-service: the library could not move onto shelves: {error}");
            }
            // Uploads at the root of one's music, no longer under `Uploads/<who>/` (2026-11-19).
            if let Err(error) = library.uploads_to_root() {
                eprintln!("jackbird-service: the uploads could not move to their library's root: {error}");
            }
            // The file's key and style, kept since 2026-12-20: once, read from the blobs before.
            if let Err(error) = library.keys_and_styles() {
                eprintln!("jackbird-service: the songs' keys and styles could not be read: {error}");
            }
            // The catalogue by the convention, each one's places kept as their names (2026-12-17):
            // once there are shelves.
            if owner.is_some()
                && let Err(error) = library.conventional()
            {
                eprintln!("jackbird-service: the library could not move to the convention: {error}");
            }
        }
        let (network, _) = tokio::sync::watch::channel(settings.signin && settings.network);
        let instance = {
            use base64::Engine;
            base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(&store.secret("instance")[..12])
        };
        let machine = config::machine_networks(&settings.machine);
        let queue = queue_api::Shared::load(&store);
        Arc::new(Service {
            roots: RwLock::new(open),
            port: settings.port,
            settings: RwLock::new(settings),
            config,
            store,
            signer,
            codes: Codes::default(),
            ceremonies: Once::default(),
            console_key,
            network,
            home: RwLock::new(Vec::new()),
            instance,
            mailer,
            machine,
            library: library.map(Arc::new),
            importing: std::sync::Mutex::new(library_api::ImportState::default()),
            exporting: std::sync::Mutex::new(safety_api::JobState::default()),
            scrubbing: std::sync::Mutex::new(safety_api::JobState::default()),
            queue,
            events: events::Events::new({
                use base64::Engine;
                base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(people::random::<6>())
            }),
        })
    }

    /// The console's key, for `main.rs` to write where the console finds it.
    pub fn console_key(&self) -> &str {
        &self.console_key
    }

    /// Its settings as they are now.
    pub fn settings(&self) -> Config {
        self.settings
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    /// Changes its settings and keeps them.
    pub(crate) fn change_settings(&self, change: impl FnOnce(&mut Config)) {
        let mut settings = self.settings.write().unwrap_or_else(std::sync::PoisonError::into_inner);
        change(&mut settings);
        self.network.send_replace(settings.signin && settings.network);
        drop(settings);
        self.save_config();
    }

    /// What `person` may do in the open folder `path`: owners anything; others as it is shared
    /// with them (with everyone, unless kept otherwise), a listener never more than listen.
    pub(crate) fn access(&self, person: &Person, path: &str) -> Access {
        if person.role == Role::Owner {
            return Access::Write;
        }
        let settings = self.settings.read().unwrap_or_else(std::sync::PoisonError::into_inner);
        let granted = settings
            .shares
            .get(path)
            .map_or(Access::Write, |share| share.of(person.id));
        if person.role == Role::Listener {
            granted.min(Access::Read)
        } else {
            granted
        }
    }

    /// An open folder, for `person` to read (`change`: to change): one not shared with them is
    /// not found, as a folder not open; one they may only listen to refuses a change.
    pub(crate) fn root_as(&self, person: &Person, path: &str, change: bool) -> Result<Root, ApiError> {
        let access = self.access(person, path);
        if access == Access::None {
            return Err(ApiError(
                StatusCode::NOT_FOUND,
                failure("outside", format!("{path:?} is not an open folder")),
            ));
        }
        let root = self.root(path)?;
        if change && access < Access::Write {
            return Err(ApiError(
                StatusCode::FORBIDDEN,
                failure("read-only", format!("{path:?} is shared with you to listen to only")),
            ));
        }
        Ok(root)
    }

    fn root(&self, path: &str) -> Result<Root, ApiError> {
        self.roots
            .read()
            .map_err(|_| ApiError::from(failure("io", "the roots' list")))?
            .get(path)
            .cloned()
            .ok_or_else(|| {
                ApiError(
                    StatusCode::NOT_FOUND,
                    failure("outside", format!("{path:?} is not an open folder")),
                )
            })
    }

    fn save_config(&self) {
        if let (Some(path), Ok(roots)) = (&self.config, self.roots.read()) {
            let mut paths: Vec<String> = roots.keys().cloned().collect();
            paths.sort();
            let mut settings = self.settings.write().unwrap_or_else(std::sync::PoisonError::into_inner);
            settings.roots = paths;
            let _ = settings.save(path);
        }
    }
}

/// An error as an HTTP answer: a status, and `jackbird-api`'s failure as JSON.
pub struct ApiError(pub(crate) StatusCode, pub(crate) Failure);

impl ApiError {
    /// An answer with a status, a code and a message.
    pub(crate) fn new(status: StatusCode, code: &str, message: impl Into<String>) -> ApiError {
        ApiError(status, failure(code, message))
    }
}

impl From<Failure> for ApiError {
    fn from(failure: Failure) -> Self {
        let status = match failure.code.as_str() {
            "outside" => StatusCode::FORBIDDEN,
            "not-found" => StatusCode::NOT_FOUND,
            "io" => StatusCode::INTERNAL_SERVER_ERROR,
            _ => StatusCode::UNPROCESSABLE_ENTITY,
        };
        ApiError(status, failure)
    }
}

impl From<Error> for ApiError {
    fn from(error: Error) -> Self {
        Failure::from(error).into()
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.0, Json(self.1)).into_response()
    }
}

pub(crate) type Answer<T> = Result<T, ApiError>;

/// Runs file work off the async threads.
pub(crate) async fn blocking<T: Send + 'static>(work: impl FnOnce() -> Result<T, Error> + Send + 'static) -> Answer<T> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|error| ApiError::from(failure("io", error.to_string())))?
        .map_err(ApiError::from)
}

#[derive(Deserialize)]
struct At {
    root: String,
    #[serde(default)]
    path: String,
}

#[derive(Serialize)]
struct Info {
    name: &'static str,
    version: &'static str,
    instance: String,
}

async fn info(State(service): State<Arc<Service>>) -> Json<Info> {
    Json(Info {
        name: "jackbird-service",
        version: env!("JACKBIRD_VERSION"),
        instance: service.instance.clone(),
    })
}

/// The home network's addresses it listens on now, as an app reaches them
/// (`http://192.168.1.20:4646`); none while the home network is off.
async fn home_network(State(service): State<Arc<Service>>) -> Json<serde_json::Value> {
    let addresses: Vec<String> = service
        .home
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .iter()
        .map(|address| format!("http://{address}"))
        .collect();
    Json(serde_json::json!({ "addresses": addresses }))
}

/// An open folder as someone sees it: its path and name, and what they may do there.
#[derive(Serialize)]
struct Listed {
    path: String,
    name: String,
    access: Access,
}

/// The open folders shared with the person asking.
async fn roots(State(service): State<Arc<Service>>, Extension(person): Extension<Person>) -> Answer<Json<Vec<Listed>>> {
    let roots = service
        .roots
        .read()
        .map_err(|_| ApiError::from(failure("io", "the roots' list")))?;
    let mut open: Vec<Listed> = roots
        .iter()
        .map(|(path, root)| Listed {
            path: path.clone(),
            name: root.name(),
            access: service.access(&person, path),
        })
        .filter(|listed| listed.access != Access::None)
        .collect();
    open.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(Json(open))
}

/// An open folder and with whom it is shared (owners).
#[derive(Serialize)]
struct Shared {
    path: String,
    name: String,
    share: FolderShare,
}

/// Every open folder with its share (owners): one never shared otherwise, with everyone.
async fn shares(State(service): State<Arc<Service>>) -> Answer<Json<Vec<Shared>>> {
    let kept = service.settings().shares;
    let roots = service
        .roots
        .read()
        .map_err(|_| ApiError::from(failure("io", "the roots' list")))?;
    let mut all: Vec<Shared> = roots
        .iter()
        .map(|(path, root)| Shared {
            path: path.clone(),
            name: root.name(),
            share: kept.get(path).cloned().unwrap_or_default(),
        })
        .collect();
    all.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(Json(all))
}

#[derive(Deserialize)]
struct ShareRoot {
    root: String,
    everyone: Access,
    #[serde(default)]
    people: BTreeMap<i64, Access>,
}

/// With whom an open folder is shared, and how (owners): kept with the settings.
async fn share_root(
    State(service): State<Arc<Service>>,
    Extension(person): Extension<Person>,
    Json(body): Json<ShareRoot>,
) -> Answer<StatusCode> {
    service.root(&body.root)?;
    let mut share = FolderShare {
        everyone: body.everyone,
        people: body.people,
    };
    // Someone as everyone is: no entry of their own.
    let everyone = share.everyone;
    share.people.retain(|_, access| *access != everyone);
    let shown = format!("everyone {:?}, {} by name", share.everyone, share.people.len());
    service.change_settings(|settings| {
        if share == FolderShare::default() {
            settings.shares.remove(&body.root);
        } else {
            settings.shares.insert(body.root.clone(), share);
        }
    });
    service.store.log(&person.name, "share", &body.root, &shown);
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct OpenRoot {
    path: String,
}

async fn open_root(
    State(service): State<Arc<Service>>,
    Extension(person): Extension<Person>,
    Json(body): Json<OpenRoot>,
) -> Answer<Json<Opened>> {
    let path = body.path.clone();
    let root = blocking(move || Root::open(&path)).await?;
    let opened = Opened {
        path: body.path.clone(),
        name: root.name(),
    };
    service
        .roots
        .write()
        .map_err(|_| ApiError::from(failure("io", "the roots' list")))?
        .insert(body.path.clone(), root);
    service.save_config();
    service.store.log(&person.name, "open", &body.path, "");
    Ok(Json(opened))
}

#[derive(Deserialize)]
struct CloseRoot {
    root: String,
}

async fn close_root(
    State(service): State<Arc<Service>>,
    Extension(person): Extension<Person>,
    Json(body): Json<CloseRoot>,
) -> Answer<StatusCode> {
    service
        .roots
        .write()
        .map_err(|_| ApiError::from(failure("io", "the roots' list")))?
        .remove(&body.root);
    service.change_settings(|settings| {
        settings.shares.remove(&body.root);
    });
    service.store.log(&person.name, "close", &body.root, "");
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct FoldersAt {
    path: Option<String>,
}

#[derive(Serialize)]
struct Folder {
    name: String,
    path: String,
}

#[derive(Serialize)]
struct Folders {
    path: String,
    parent: Option<String>,
    folders: Vec<Folder>,
}

/// The person's home folder, where the dialog starts.
fn home() -> PathBuf {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map_or_else(|| PathBuf::from("/"), PathBuf::from)
}

/// The folders in a folder of the machine, for the interface's dialog: any folder the service
/// can read (the owner's choice for S1); hidden ones left out.
fn folders_in(path: &Path) -> Result<Folders, Error> {
    let shown = path.display().to_string();
    let entries = std::fs::read_dir(path).map_err(|error| match error.kind() {
        std::io::ErrorKind::NotFound => Error::NotFound(shown.clone()),
        _ => Error::Io(format!("{shown}: {error}")),
    })?;
    let mut folders: Vec<Folder> = entries
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .map(|entry| (entry.file_name().to_string_lossy().into_owned(), entry.path()))
        .filter(|(name, _)| !name.starts_with('.'))
        .map(|(name, path)| Folder {
            name,
            path: path.display().to_string(),
        })
        .collect();
    folders.sort_by_key(|folder| folder.name.to_lowercase());
    Ok(Folders {
        path: shown,
        parent: path.parent().map(|parent| parent.display().to_string()),
        folders,
    })
}

async fn folders(Query(at): Query<FoldersAt>) -> Answer<Json<Folders>> {
    let path = at.path.map_or_else(home, PathBuf::from);
    blocking(move || folders_in(&path)).await.map(Json)
}

async fn walk(
    State(service): State<Arc<Service>>,
    Extension(person): Extension<Person>,
    Query(at): Query<At>,
) -> Answer<Json<Vec<EntryJson>>> {
    let root = service.root_as(&person, &at.root, false)?;
    let entries = blocking(move || root.walk()).await?;
    Ok(Json(entries.into_iter().map(Into::into).collect()))
}

async fn list(
    State(service): State<Arc<Service>>,
    Extension(person): Extension<Person>,
    Query(at): Query<At>,
) -> Answer<Json<Vec<EntryJson>>> {
    let root = service.root_as(&person, &at.root, false)?;
    let entries = blocking(move || root.list(&at.path)).await?;
    Ok(Json(entries.into_iter().map(Into::into).collect()))
}

async fn read(
    State(service): State<Arc<Service>>,
    Extension(person): Extension<Person>,
    Query(at): Query<At>,
) -> Answer<Response> {
    let root = service.root_as(&person, &at.root, false)?;
    let bytes = blocking(move || root.read(&at.path)).await?;
    Ok(([(header::CONTENT_TYPE, "application/octet-stream")], bytes).into_response())
}

async fn write(
    State(service): State<Arc<Service>>,
    Extension(person): Extension<Person>,
    Query(at): Query<At>,
    body: Bytes,
) -> Answer<StatusCode> {
    let root = service.root_as(&person, &at.root, true)?;
    let path = at.path.clone();
    blocking(move || root.write(&path, &body)).await?;
    // `.meta/` is the interface's own cache of the folder, not a change to the catalogue.
    if !at.path.starts_with(".meta/") {
        service.store.log(&person.name, "write", &at.root, &at.path);
    }
    Ok(StatusCode::NO_CONTENT)
}

async fn stat(
    State(service): State<Arc<Service>>,
    Extension(person): Extension<Person>,
    Query(at): Query<At>,
) -> Answer<Json<Option<StatJson>>> {
    let root = service.root_as(&person, &at.root, false)?;
    let stat = blocking(move || root.stat(&at.path)).await?;
    Ok(Json(stat.map(Into::into)))
}

async fn delete(
    State(service): State<Arc<Service>>,
    Extension(person): Extension<Person>,
    Query(at): Query<At>,
) -> Answer<StatusCode> {
    let root = service.root_as(&person, &at.root, true)?;
    let path = at.path.clone();
    blocking(move || root.delete(&path)).await?;
    service.store.log(&person.name, "delete", &at.root, &at.path);
    Ok(StatusCode::NO_CONTENT)
}

async fn mkdir(
    State(service): State<Arc<Service>>,
    Extension(person): Extension<Person>,
    Query(at): Query<At>,
) -> Answer<StatusCode> {
    let root = service.root_as(&person, &at.root, true)?;
    let path = at.path.clone();
    blocking(move || root.mkdir(&path)).await?;
    service.store.log(&person.name, "mkdir", &at.root, &at.path);
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct Rename {
    root: String,
    from: String,
    to: String,
}

async fn rename(
    State(service): State<Arc<Service>>,
    Extension(person): Extension<Person>,
    Json(body): Json<Rename>,
) -> Answer<StatusCode> {
    let root = service.root_as(&person, &body.root, true)?;
    let (from, to) = (body.from.clone(), body.to.clone());
    blocking(move || root.rename(&from, &to)).await?;
    service.store.log(
        &person.name,
        "rename",
        &body.root,
        &format!("{} → {}", body.from, body.to),
    );
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct Inspect {
    root: String,
    path: String,
    known: Option<String>,
}

async fn inspect(
    State(service): State<Arc<Service>>,
    Extension(person): Extension<Person>,
    Json(body): Json<Inspect>,
) -> Answer<Json<InspectionJson>> {
    let root = service.root_as(&person, &body.root, false)?;
    let found = blocking(move || jackbird_core::inspect(&root, &body.path, body.known.as_deref())).await?;
    Ok(Json(found.into()))
}

#[derive(Deserialize)]
struct Save {
    root: String,
    path: String,
    previous: Metadata,
    metadata: Metadata,
}

async fn save(
    State(service): State<Arc<Service>>,
    Extension(person): Extension<Person>,
    Json(body): Json<Save>,
) -> Answer<Json<InspectionJson>> {
    let root = service.root_as(&person, &body.root, true)?;
    let edit = edit_for(&body.previous, body.metadata);
    let path = body.path.clone();
    let found = blocking(move || jackbird_core::save(&root, &path, &edit)).await?;
    service.store.log(&person.name, "save", &body.root, &body.path);
    Ok(Json(found.into()))
}

/// A track's file, with byte ranges, for the `<audio>` element.
async fn media(
    State(service): State<Arc<Service>>,
    Extension(person): Extension<Person>,
    Query(at): Query<At>,
    request: Request,
) -> Answer<Response> {
    let file = service.root_as(&person, &at.root, false)?.resolve(&at.path)?;
    // ServeFile cannot fail (its error is `Infallible`): a missing file is its 404.
    let Ok(served) = tower_http::services::ServeFile::new(file).oneshot(request).await;
    Ok(served.map(Body::new))
}

/// The web build: a file of it, or its page for any other path (the app has one page).
///
/// Each answer says how long it may be kept (`cache_control`) and carries an `ETag` of its bytes,
/// so a browser asks again with `If-None-Match` and is answered `304 Not Modified` while it holds.
/// The page's files are compressed on the way (`web_compression`).
async fn web(uri: Uri, headers: HeaderMap) -> Response {
    let path = uri.path().trim_start_matches('/');
    let asked = if path.is_empty() { "index.html" } else { path };
    // A file Vite built is asked by its exact name: a missing one is a 404, never the page, which
    // would then be kept a year under that name.
    let (name, file) = match Web::get(asked) {
        Some(file) => (asked, file),
        None if asked.starts_with(ASSETS) => return StatusCode::NOT_FOUND.into_response(),
        None => match Web::get("index.html") {
            Some(file) => ("index.html", file),
            None => {
                return (
                    StatusCode::NOT_FOUND,
                    "jackbird-service was built without the web build (npm run build first)",
                )
                    .into_response();
            }
        },
    };
    let tag = web_etag(&file.metadata.sha256_hash());
    let cache = HeaderValue::from_static(cache_control(name));
    let etag = HeaderValue::from_str(&tag).expect("an ETag is hexadecimal");
    if matches_etag(&headers, &tag) {
        return (
            StatusCode::NOT_MODIFIED,
            [(header::CACHE_CONTROL, cache), (header::ETAG, etag)],
        )
            .into_response();
    }
    let mime = file.metadata.mimetype().to_owned();
    (
        [
            (
                header::CONTENT_TYPE,
                HeaderValue::from_str(&mime).unwrap_or(HeaderValue::from_static("application/octet-stream")),
            ),
            (header::CACHE_CONTROL, cache),
            (header::ETAG, etag),
        ],
        file.data.into_owned(),
    )
        .into_response()
}

/// Where Vite puts what it builds, each file named with a hash of its content (`vite.config.ts`'s
/// `build.assetsDir`, Vite's default).
const ASSETS: &str = "assets/";

/// How long a browser keeps a file of the page. One under `assets/` never changes under its name
/// (its name holds a hash of it): kept a year and never asked again. Any other (`index.html`, which
/// names those files, and what is copied as it is) is asked again each time it is used, and
/// answered `304` while it has not changed.
fn cache_control(name: &str) -> &'static str {
    if name.starts_with(ASSETS) {
        "public, max-age=31536000, immutable"
    } else {
        "no-cache"
    }
}

/// A file's `ETag`: weak (`W/`), as the same bytes go out gzipped or in brotli, and the
/// representations differ while the file does not.
fn web_etag(sha256: &[u8; 32]) -> String {
    let hex: String = sha256[..16].iter().map(|byte| format!("{byte:02x}")).collect();
    format!("W/\"{hex}\"")
}

/// Whether `If-None-Match` names this `ETag` (or is `*`), compared weakly: `W/` set aside.
fn matches_etag(headers: &HeaderMap, tag: &str) -> bool {
    let bare = |one: &str| one.trim().trim_start_matches("W/").to_owned();
    let ours = bare(tag);
    headers
        .get_all(header::IF_NONE_MATCH)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(','))
        .any(|one| one.trim() == "*" || bare(one) == ours)
}

/// The page's files compressed as they go, gzip or brotli as the browser accepts, at a quality that
/// costs little time (the WebAssembly is some megabytes). Fonts (`woff2`) are compressed already;
/// images and media are left out by the default predicate.
fn web_compression() -> tower_http::compression::CompressionLayer<impl tower_http::compression::Predicate> {
    use tower_http::compression::predicate::{DefaultPredicate, NotForContentType, Predicate};
    use tower_http::compression::{CompressionLayer, CompressionLevel};
    CompressionLayer::new()
        .quality(CompressionLevel::Precise(5))
        .compress_when(DefaultPredicate::new().and(NotForContentType::const_new("font/woff2")))
}

/// The names the service answers to.
fn own_hosts(port: u16) -> [String; 3] {
    [
        format!("localhost:{port}"),
        format!("127.0.0.1:{port}"),
        format!("[::1]:{port}"),
    ]
}

/// Whether an address is the machine itself.
fn loopback(ip: std::net::IpAddr) -> bool {
    match ip {
        std::net::IpAddr::V4(v4) => v4.is_loopback(),
        std::net::IpAddr::V6(v6) => v6.is_loopback() || v6.to_ipv4_mapped().is_some_and(|v4| v4.is_loopback()),
    }
}

/// The guards (the module's documentation).
async fn guard(State(service): State<Arc<Service>>, mut request: Request, next: Next) -> Response {
    let refuse = |why: &str| (StatusCode::FORBIDDEN, Json(failure("outside", why))).into_response();
    let settings = service.settings();
    let headers: &HeaderMap = request.headers();
    let text = |name: header::HeaderName| {
        headers
            .get(name)
            .and_then(|value| value.to_str().ok())
            .map(str::to_owned)
    };
    // No peer is known only when the router is called directly (tests): the machine itself.
    let peer = request
        .extensions()
        .get::<ConnectInfo<std::net::SocketAddr>>()
        .map_or(std::net::IpAddr::from([127, 0, 0, 1]), |info| info.0.ip());
    let forwarded = headers.contains_key("x-forwarded-for") || headers.contains_key(header::FORWARDED);
    let proxied = forwarded && settings.proxies.iter().any(|proxy| proxy.parse() == Ok(peer));
    let host = text(header::HOST).unwrap_or_default();
    let hosts = own_hosts(service.port);
    if !settings.signin {
        // In a container (F5), the networks the host reaches it from count as the machine.
        let machine = loopback(peer) || service.machine.iter().any(|network| config::in_network(peer, *network));
        if !machine || forwarded {
            return refuse("this service answers only on this machine until sign-in is turned on");
        }
        // In a container the port published on the host is not known: a loopback name with any
        // port (the name is what keeps a rebinding page out).
        let loopback_name = host.rsplit_once(':').is_some_and(|(name, port)| {
            matches!(name, "localhost" | "127.0.0.1" | "[::1]") && port.parse::<u16>().is_ok()
        });
        if !hosts.contains(&host) && !(loopback_name && !service.machine.is_empty()) {
            return refuse("this service answers only on this machine, by its own address");
        }
    } else if host.is_empty() {
        return refuse("a request without a host");
    }
    let secure = proxied && headers.get("x-forwarded-proto").map(HeaderValue::as_bytes) == Some(b"https");
    let ip = if proxied {
        text(header::HeaderName::from_static("x-forwarded-for"))
            .and_then(|list| list.split(',').next_back().map(|ip| ip.trim().to_owned()))
            .unwrap_or_else(|| peer.to_string())
    } else {
        peer.to_string()
    };
    let own_origin = format!("{}://{host}", if secure { "https" } else { "http" });
    let origin = text(header::ORIGIN);
    // The desktop app's page, which is the service's interface while it is installed (S2-D4).
    let desktop = origin
        .as_deref()
        .filter(|origin| DESKTOP_ORIGINS.contains(origin))
        .map(str::to_owned);
    // A link or a redirect from another site opening the page itself (the address bar's own
    // navigation): a top-level GET, which no other site can read nor change anything with.
    let header_is = |name: &str, value: &[u8]| headers.get(name).map(HeaderValue::as_bytes) == Some(value);
    let navigation = matches!(*request.method(), Method::GET | Method::HEAD)
        && header_is("sec-fetch-mode", b"navigate")
        && header_is("sec-fetch-dest", b"document");
    if desktop.is_none() && !navigation && header_is("sec-fetch-site", b"cross-site") {
        return refuse("a request from another site");
    }
    if origin
        .as_deref()
        .is_some_and(|origin| origin != own_origin && desktop.is_none())
    {
        return refuse("a request from another origin");
    }
    let changes = !matches!(*request.method(), Method::GET | Method::HEAD | Method::OPTIONS);
    // OpenSubsonic's apps post forms signed by their key (E6's spike): no page, no header.
    let subsonic = request.uri().path().starts_with("/rest/");
    if changes && origin.is_none() && !headers.contains_key(header::AUTHORIZATION) && !subsonic {
        return refuse("a request that changes something must come from the service's own page");
    }
    request.extensions_mut().insert(Client { ip, secure });
    if let Some(desktop) = desktop {
        let desktop = HeaderValue::from_str(&desktop).expect("a known origin");
        if request.method() == Method::OPTIONS {
            let mut answer = StatusCode::NO_CONTENT.into_response();
            let headers = answer.headers_mut();
            headers.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, desktop);
            headers.insert(
                header::ACCESS_CONTROL_ALLOW_METHODS,
                HeaderValue::from_static("GET, POST"),
            );
            headers.insert(
                header::ACCESS_CONTROL_ALLOW_HEADERS,
                HeaderValue::from_static("content-type, range, authorization"),
            );
            headers.insert(header::ACCESS_CONTROL_MAX_AGE, HeaderValue::from_static("600"));
            headers.insert(header::VARY, HeaderValue::from_static("origin"));
            return answer;
        }
        let mut answer = next.run(request).await;
        let headers = answer.headers_mut();
        headers.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, desktop);
        headers.insert(
            header::ACCESS_CONTROL_EXPOSE_HEADERS,
            HeaderValue::from_static("content-range, content-length, accept-ranges"),
        );
        headers.insert(header::VARY, HeaderValue::from_static("origin"));
        return answer;
    }
    next.run(request).await
}

/// The desktop app's page origins (Tauri v2: `tauri://localhost` on macOS and Linux,
/// `http://tauri.localhost` on Windows), answered with CORS for themselves alone.
const DESKTOP_ORIGINS: [&str; 3] = ["tauri://localhost", "http://tauri.localhost", "https://tauri.localhost"];

/// The routes of a role: the person is checked, and handed to them.
fn of(service: &Arc<Service>, role: Role, routes: Router<Arc<Service>>) -> Router<Arc<Service>> {
    routes.route_layer(middleware::from_fn_with_state((Arc::clone(service), role), require))
}

/// The service's routes, each behind the role it needs (S3-D9, 11:57), and the guards.
pub fn router(service: Arc<Service>) -> Router {
    // The shared queue's clock, where there is a runtime to run it (always but in some tests).
    if let Ok(runtime) = tokio::runtime::Handle::try_current() {
        runtime.spawn(queue_api::clock(Arc::clone(&service)));
    }
    let listener = Router::new()
        .route("/roots", get(roots))
        .route("/walk", get(walk))
        .route("/list", get(list))
        .route("/read", get(read))
        .route("/stat", get(stat))
        .route("/inspect", post(inspect))
        .route("/media", get(media))
        .route("/network", get(home_network))
        .merge(people_api::own())
        .merge(passkeys::own())
        .merge(library_api::listeners())
        .merge(events::listeners())
        .merge(queue_api::listeners());
    let editor = Router::new()
        .route("/write", post(write))
        .route("/delete", post(delete))
        .route("/mkdir", post(mkdir))
        .route("/rename", post(rename))
        .route("/save", post(save))
        .merge(library_api::editors());
    let owner = Router::new()
        .route("/roots", post(open_root))
        .route("/roots/close", post(close_root))
        .route("/roots/shares", get(shares).post(share_root))
        .route("/folders", get(folders))
        .merge(people_api::owners())
        .merge(library_api::owners())
        .merge(update::owners())
        .merge(machine::owners());
    let api = Router::new()
        .route("/info", get(info))
        .merge(people_api::open())
        .merge(passkeys::open())
        .merge(of(&service, Role::Listener, listener))
        .merge(of(&service, Role::Editor, editor))
        .merge(of(&service, Role::Admin, people_api::admins()))
        .merge(of(&service, Role::Admin, safety_api::admins()))
        .merge(of(&service, Role::Owner, safety_api::owners()))
        .merge(of(&service, Role::Owner, owner));
    Router::new()
        .nest("/api", api)
        .merge(opensubsonic::routes())
        .fallback(get(web).layer(web_compression()))
        // `.meta/` holds the covers as data URLs: larger than axum's default 2 MB.
        .layer(DefaultBodyLimit::max(512 << 20))
        .layer(middleware::from_fn_with_state(Arc::clone(&service), guard))
        .with_state(service)
}

#[cfg(test)]
mod tests;
