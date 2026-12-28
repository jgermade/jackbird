//! The shared queue in the service (Q1 of `ROADMAP/2026-12-24/shared-queue.md`): one per
//! instance, kept in its database, its rules in `queue.rs`. For listeners and up:
//!
//! - `GET /api/queue`: the queue (`null` when there is none), with the service's clock.
//! - `POST /api/queue`: makes it, with its creator's permissions and limit of songs in a row.
//! - `POST /api/queue/settings`, `/add`, `/remove`, `/move`, `/skip`, `/pause`, `/clear`: each with
//!   the version it read; refused when another change came first (`stale`), or when its creator
//!   does not let the person do it (`not-allowed`).
//! - `POST /api/queue/delete`: its creator, or an admin when its creator is no longer on the
//!   instance.
//! - `GET /api/queue/media?item=`: a song of the queue, for anyone on the instance: adding a song
//!   to the queue lets everyone listening hear it, whoever's music it is in.
//!
//! Each change, and each song ending (a task wakes when the song playing ends), is told to
//! everyone as a `queue` event (`events.rs`) carrying the whole queue.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use axum::extract::{Query, Request, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::sync::Notify;

use crate::events::Audience;
use crate::library_api::{Shelf, library, send, viewer};
use crate::people::{Person, Role};
use crate::queue::{DEFAULT_IN_A_ROW, Item, Permissions, Queue, Refused};
use crate::{Answer, ApiError, Service, blocking};

/// How many songs that were in the queue can still be fetched: a device a little behind, or one
/// reading its song in ranges, still hears a song the queue moved past.
const HEARD: usize = 64;

/// The queue as the service holds it, the songs it held lately, and the bell that wakes its clock.
#[derive(Default)]
pub struct Shared {
    queue: Mutex<Option<Queue>>,
    heard: Mutex<VecDeque<(u64, String)>>,
    changed: Notify,
}

impl Shared {
    /// The queue kept in `store`, if there is one.
    pub fn load(store: &crate::people::Store) -> Shared {
        let queue = store.queue().and_then(|text| serde_json::from_str(&text).ok());
        let shared = Shared {
            queue: Mutex::new(queue),
            ..Shared::default()
        };
        if let Some(queue) = shared.lock().as_ref() {
            shared.remember(queue);
        }
        shared
    }

    /// Keeps the queue's songs fetchable, the last [`HEARD`] of them.
    fn remember(&self, queue: &Queue) {
        let mut heard = self.heard.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        for item in &queue.songs {
            if !heard.iter().any(|(id, _)| *id == item.id) {
                if heard.len() == HEARD {
                    heard.pop_front();
                }
                heard.push_back((item.id, item.path.clone()));
            }
        }
    }

    /// A song the queue holds, or held lately.
    fn heard(&self, item: u64) -> Option<String> {
        let heard = self.heard.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        heard.iter().find(|(id, _)| *id == item).map(|(_, path)| path.clone())
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Option<Queue>> {
        self.queue.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

/// Milliseconds since 1970, by the service's clock.
fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

/// The queue as the pages see it: each song with who added it by name, and the service's clock.
fn view(service: &Service, queue: Option<&Queue>, now: u64) -> Value {
    let Some(queue) = queue else {
        return json!({ "queue": null, "now": now });
    };
    let name = |id: i64| service.store.person(id).map(|person| person.name);
    let songs: Vec<Value> = queue
        .songs
        .iter()
        .map(|item| {
            let mut song = serde_json::to_value(item).unwrap_or(Value::Null);
            song["byName"] = json!(name(item.by));
            song
        })
        .collect();
    json!({
        "queue": {
            "creator": queue.creator,
            "creatorName": name(queue.creator),
            "permissions": queue.permissions,
            "inARow": queue.in_a_row,
            "songs": songs,
            "started": queue.started,
            "paused": queue.paused,
            "position": queue.position_at(now),
            "version": queue.version,
        },
        "now": now,
    })
}

/// Keeps the queue, tells everyone, and wakes the clock.
fn changed(service: &Service, queue: Option<&Queue>) {
    let text = queue.and_then(|queue| serde_json::to_string(queue).ok());
    if let Err(error) = service.store.put_queue(text.as_deref()) {
        eprintln!("jackbird-service: the shared queue could not be kept: {error}");
    }
    if let Some(queue) = queue {
        service.queue.remember(queue);
    } else {
        // A new queue numbers its songs from 1 again.
        service
            .queue
            .heard
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clear();
    }
    service
        .events
        .send("queue", view(service, queue, now_ms()), Audience::Everyone);
    service.queue.changed.notify_one();
}

/// The queue's clock: wakes when the song playing ends (or the queue changes), moves the queue on,
/// and tells it. Runs as long as the service.
pub async fn clock(service: Arc<Service>) {
    loop {
        let ends = service.queue.lock().as_ref().and_then(Queue::ends);
        let wait = ends.map(|ends| ends.saturating_sub(now_ms()));
        match wait {
            Some(ms) => {
                tokio::select! {
                    () = tokio::time::sleep(std::time::Duration::from_millis(ms)) => {}
                    () = service.queue.changed.notified() => continue,
                }
            }
            None => {
                service.queue.changed.notified().await;
                continue;
            }
        }
        let mut guard = service.queue.lock();
        if let Some(queue) = guard.as_mut()
            && queue.advance(now_ms())
        {
            let queue = queue.clone();
            drop(guard);
            changed(&service, Some(&queue));
        }
    }
}

/// The routes, for listeners.
pub fn listeners() -> Router<Arc<Service>> {
    Router::new()
        .route("/queue", get(read).post(make))
        .route("/queue/settings", post(settings))
        .route("/queue/add", post(add))
        .route("/queue/remove", post(remove))
        .route("/queue/move", post(move_song))
        .route("/queue/skip", post(skip))
        .route("/queue/pause", post(pause))
        .route("/queue/clear", post(clear))
        .route("/queue/delete", post(delete))
        .route("/queue/media", get(media))
}

type Here = State<Arc<Service>>;

fn refused(why: Refused) -> ApiError {
    match why {
        Refused::NotAllowed => ApiError::new(
            StatusCode::FORBIDDEN,
            "not-allowed",
            "the queue's creator does not let you do that",
        ),
        Refused::NotFound => ApiError::new(StatusCode::NOT_FOUND, "not-found", "that song is not in the queue"),
        Refused::Stale => ApiError::new(StatusCode::CONFLICT, "stale", "the queue changed since you read it"),
    }
}

fn no_queue() -> ApiError {
    ApiError::new(StatusCode::NOT_FOUND, "no-queue", "there is no shared queue")
}

/// Runs `change` on the queue; on success keeps it, tells it, and answers with it.
fn change(service: &Service, change: impl FnOnce(&mut Queue, u64) -> Result<(), Refused>) -> Answer<Json<Value>> {
    let now = now_ms();
    let mut guard = service.queue.lock();
    let queue = guard.as_mut().ok_or_else(no_queue)?;
    change(queue, now).map_err(refused)?;
    let queue = queue.clone();
    drop(guard);
    changed(service, Some(&queue));
    Ok(Json(view(service, Some(&queue), now)))
}

async fn read(State(service): Here) -> Json<Value> {
    let now = now_ms();
    let mut guard = service.queue.lock();
    if let Some(queue) = guard.as_mut() {
        queue.advance(now);
    }
    Json(view(&service, guard.as_ref(), now))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Making {
    #[serde(default)]
    permissions: Option<Permissions>,
    /// The limit of songs in a row; 0: none. Missing: the one marked.
    #[serde(default)]
    in_a_row: Option<u32>,
}

async fn make(
    State(service): Here,
    Extension(person): Extension<Person>,
    Json(making): Json<Making>,
) -> Answer<Json<Value>> {
    let now = now_ms();
    let mut guard = service.queue.lock();
    if guard.is_some() {
        return Err(ApiError::new(
            StatusCode::CONFLICT,
            "exists",
            "there is a shared queue already",
        ));
    }
    let queue = Queue::new(
        person.id,
        making.permissions.unwrap_or_default(),
        Some(making.in_a_row.unwrap_or(DEFAULT_IN_A_ROW)),
    );
    *guard = Some(queue.clone());
    drop(guard);
    changed(&service, Some(&queue));
    Ok(Json(view(&service, Some(&queue), now)))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Settings {
    version: u64,
    permissions: Permissions,
    /// 0: no limit.
    in_a_row: u32,
}

async fn settings(
    State(service): Here,
    Extension(person): Extension<Person>,
    Json(asked): Json<Settings>,
) -> Answer<Json<Value>> {
    change(&service, |queue, _| {
        queue.settle(asked.permissions, Some(asked.in_a_row), person.id, asked.version)
    })
}

#[derive(Deserialize)]
struct Adding {
    version: u64,
    /// The song, as the person sees it on `shelf` (their own when none).
    path: String,
    shelf: Option<i64>,
}

async fn add(
    State(service): Here,
    Extension(person): Extension<Person>,
    Json(asked): Json<Adding>,
) -> Answer<Json<Value>> {
    // Asked first, so that someone who may not add is told so, not that the song is not found.
    match service.queue.lock().as_ref() {
        None => return Err(no_queue()),
        Some(queue) if !queue.may(queue.permissions.add, person.id) => return Err(refused(Refused::NotAllowed)),
        Some(_) => {}
    }
    let library = library(&service)?;
    let path = Shelf::of(&library, &person, asked.shelf)?.song(&library, &person, &asked.path);
    let seen = viewer(&person);
    let (place, inspection) = {
        let library = Arc::clone(&library);
        blocking(move || {
            library
                .inspect_as(&path, None, seen)
                .map(|inspection| (path, inspection))
        })
        .await?
    };
    let length_ms = inspection
        .audio
        .as_ref()
        .map_or(0, |audio| u64::from(audio.duration_ms));
    if length_ms == 0 {
        return Err(ApiError::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            "no-length",
            "that song's length cannot be told",
        ));
    }
    let (title, artist) = inspection
        .tags
        .map(|(fields, _)| (fields.title, fields.artist))
        .unwrap_or_default();
    let item = Item {
        id: 0,
        path: place,
        title,
        artist,
        length_ms,
        by: person.id,
        added: now_ms(),
    };
    change(&service, |queue, now| queue.add(item, asked.version, now).map(|_| ()))
}

#[derive(Deserialize)]
struct Removing {
    version: u64,
    item: u64,
}

async fn remove(
    State(service): Here,
    Extension(person): Extension<Person>,
    Json(asked): Json<Removing>,
) -> Answer<Json<Value>> {
    change(&service, |queue, now| {
        queue.remove(asked.item, person.id, asked.version, now)
    })
}

#[derive(Deserialize)]
struct Moving {
    version: u64,
    item: u64,
    /// The song it goes after; none: first of those to come.
    after: Option<u64>,
}

async fn move_song(
    State(service): Here,
    Extension(person): Extension<Person>,
    Json(asked): Json<Moving>,
) -> Answer<Json<Value>> {
    change(&service, |queue, now| {
        queue.move_after(asked.item, asked.after, person.id, asked.version, now)
    })
}

#[derive(Deserialize)]
struct Versioned {
    version: u64,
}

async fn skip(
    State(service): Here,
    Extension(person): Extension<Person>,
    Json(asked): Json<Versioned>,
) -> Answer<Json<Value>> {
    change(&service, |queue, now| queue.skip(person.id, asked.version, now))
}

#[derive(Deserialize)]
struct Pausing {
    version: u64,
    paused: bool,
}

async fn pause(
    State(service): Here,
    Extension(person): Extension<Person>,
    Json(asked): Json<Pausing>,
) -> Answer<Json<Value>> {
    change(&service, |queue, now| {
        queue.pause(asked.paused, person.id, asked.version, now)
    })
}

async fn clear(
    State(service): Here,
    Extension(person): Extension<Person>,
    Json(asked): Json<Versioned>,
) -> Answer<Json<Value>> {
    change(&service, |queue, _| queue.clear(person.id, asked.version))
}

async fn delete(State(service): Here, Extension(person): Extension<Person>) -> Answer<Json<Value>> {
    let mut guard = service.queue.lock();
    let queue = guard.as_ref().ok_or_else(no_queue)?;
    let creator_gone = service.store.person(queue.creator).is_none();
    let admin = matches!(person.role, Role::Admin | Role::Owner);
    if person.id != queue.creator && !(admin && creator_gone) {
        return Err(refused(Refused::NotAllowed));
    }
    *guard = None;
    drop(guard);
    changed(&service, None);
    Ok(Json(view(&service, None, now_ms())))
}

#[derive(Deserialize)]
struct Of {
    item: u64,
}

async fn media(State(service): Here, Query(of): Query<Of>, request: Request) -> Answer<Response> {
    let library = library(&service)?;
    let path = service.queue.heard(of.item).ok_or_else(|| refused(Refused::NotFound))?;
    // The family's version: the song as everyone hears it, whoever's music it is in.
    let out = blocking(move || library.outgoing(&path)).await?;
    send(out, request.headers(), false).await
}
