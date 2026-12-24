//! The family library over HTTP (F1): `jackbird-store` as a root the interface opens like any
//! other (listeners read and play; editors save, rename, delete and upload), importing a folder of
//! the machine in the background (owners), uploads streamed to disk and moved in, and songs leaving
//! with the family's tags, with byte ranges, streamed.
//!
//! Each person's music is a shelf (SH-D1, RECORD/2026-08-11.musikmatch-rust-migration.WIP.md,
//! 2026-11-13 03:33): every route takes `shelf` (a person's id; one's own by default), the
//! interface's paths are the shelf's, and the catalogue's carry its prefix (`@<person>/`). A
//! shelf shared with one is read, played and kept in one's own version; the rest is its owner's.

use std::path::PathBuf;
use std::sync::Arc;

use axum::body::Body;
use axum::extract::{Query, Request, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Extension, Json, Router};
use jackbird_analysis::Analysis;
use jackbird_analysis::mirror::Classified;
use jackbird_analysis::summary::Summary;
use jackbird_api::{AudioJson, EntryJson, InspectionJson, Metadata, StatJson, cover_ref, edit_for, metadata_of};
use jackbird_core::Entry;
use jackbird_core::Error;
use jackbird_store::{
    Imported, Library, Listed, OWN, Outgoing, Piece, Report, Saved, Scope, Viewer, is_own, on_shelf, shelf_path,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::io::AsyncReadExt;

use crate::people::{Person, Role};
use crate::{Answer, ApiError, Service, blocking};

type Shared = State<Arc<Service>>;

pub(crate) fn library(service: &Service) -> Answer<Arc<Library>> {
    service
        .library
        .clone()
        .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "no-library", "this service has no library"))
}

/// How a person sees the library: their own version, unless they chose the family's (F3).
pub(crate) fn viewer(person: &Person) -> Viewer {
    Viewer::of(person.id, person.settings.mine)
}

/// The shelf a request is on, as the person asking may see it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Shelf {
    /// Whose it is.
    owner: i64,
    /// Whether it is the asker's own.
    own: bool,
}

impl Shelf {
    /// `asked` (one's own when none), if the person may see it; refused as not found otherwise.
    pub(crate) fn of(library: &Library, person: &Person, asked: Option<i64>) -> Answer<Shelf> {
        let owner = asked.unwrap_or(person.id);
        if !library.may_see(person.id, owner) {
            return Err(ApiError::new(
                StatusCode::NOT_FOUND,
                "not-shared",
                "no such music is shared with you",
            ));
        }
        Ok(Shelf {
            owner,
            own: owner == person.id,
        })
    }

    /// A path of the shelf as the catalogue keeps it; one's own folder (F3) stays as it is (it is
    /// in every shelf one looks at, its playlists made from what one did listing that shelf's).
    fn inner(&self, path: &str) -> String {
        let path = path.trim_matches('/');
        if is_own(path) {
            path.to_owned()
        } else {
            shelf_path(self.owner, path)
        }
    }

    /// The catalogue's place of the song the person sees at `path` (their names, 2026-12-17).
    pub(crate) fn song(&self, library: &Library, person: &Person, path: &str) -> String {
        library.resolve(&self.inner(path), Some(person.id))
    }

    /// How `person` sees this shelf.
    fn viewer(&self, person: &Person) -> Viewer {
        viewer(person).on(self.owner)
    }

    /// A catalogue path as the shelf shows it; `None` when it is not on it.
    fn outer(&self, path: &str) -> Option<String> {
        if is_own(path) {
            return Some(path.to_owned());
        }
        match on_shelf(path) {
            Some((owner, inner)) if owner == self.owner && !inner.is_empty() => Some(inner.to_owned()),
            _ => None,
        }
    }

    /// The entries of the catalogue that are the shelf's, with its paths.
    fn entries(&self, entries: Vec<Entry>) -> Vec<Entry> {
        entries
            .into_iter()
            .filter_map(|entry| {
                let path = self.outer(&entry.path)?;
                Some(Entry { path, ..entry })
            })
            .collect()
    }

    /// Changing the shelf (its tags, places, files) is its owner's (SH-D4).
    fn writable(&self) -> Answer<()> {
        if self.own {
            Ok(())
        } else {
            Err(ApiError::new(
                StatusCode::FORBIDDEN,
                "not-yours",
                "this music is shared with you: only its owner changes it",
            ))
        }
    }
}

/// Writing outside one's own folder is an editor's.
fn may_write(person: &Person, path: &str) -> Answer<()> {
    if person.role >= Role::Editor || is_own(path.trim_matches('/')) {
        Ok(())
    } else {
        Err(ApiError::new(
            StatusCode::FORBIDDEN,
            "role",
            "this needs the role editor or more",
        ))
    }
}

#[derive(Deserialize)]
struct At {
    #[serde(default)]
    path: String,
    /// Whose music (one's own by default).
    shelf: Option<i64>,
}

async fn info(
    State(service): Shared,
    Extension(person): Extension<Person>,
    Query(at): Query<At>,
) -> Answer<Json<Value>> {
    let library = library(&service)?;
    let shelf = Shelf::of(&library, &person, at.shelf)?;
    let prefix = shelf_path(shelf.owner, "") + "/";
    let songs = blocking(move || library.songs())
        .await?
        .iter()
        .filter(|song| song.path.starts_with(&prefix))
        .count();
    let owner = service
        .store
        .person(shelf.owner)
        .map(|owner| owner.name)
        .unwrap_or_default();
    Ok(Json(
        json!({ "name": "Library", "songs": songs, "shelf": shelf.owner, "own": shelf.own, "owner": owner }),
    ))
}

async fn walk(
    State(service): Shared,
    Extension(person): Extension<Person>,
    Query(at): Query<At>,
) -> Answer<Json<Vec<EntryJson>>> {
    let library = library(&service)?;
    let shelf = Shelf::of(&library, &person, at.shelf)?;
    let seen = shelf.viewer(&person);
    let entries = blocking(move || library.walk_as(seen)).await?;
    Ok(Json(shelf.entries(entries).into_iter().map(Into::into).collect()))
}

async fn list(
    State(service): Shared,
    Extension(person): Extension<Person>,
    Query(at): Query<At>,
) -> Answer<Json<Vec<EntryJson>>> {
    let library = library(&service)?;
    let shelf = Shelf::of(&library, &person, at.shelf)?;
    let path = shelf.inner(&at.path);
    let seen = shelf.viewer(&person);
    let mut entries = shelf.entries(blocking(move || library.list_as(&path, seen)).await?);
    // One's own folder (F3), at the top of the shelf.
    if at.path.trim_matches('/').is_empty() {
        entries.push(Entry {
            path: OWN.to_owned(),
            name: OWN.to_owned(),
            stat: jackbird_core::Stat {
                folder: true,
                size: 0,
                mtime: 0,
            },
        });
        entries.sort_by(|a, b| a.name.cmp(&b.name));
    }
    Ok(Json(entries.into_iter().map(Into::into).collect()))
}

async fn read(State(service): Shared, Extension(person): Extension<Person>, Query(at): Query<At>) -> Answer<Response> {
    let library = library(&service)?;
    let shelf = Shelf::of(&library, &person, at.shelf)?;
    let (path, seen) = (shelf.inner(&at.path), shelf.viewer(&person));
    let bytes = blocking(move || library.read_as(&path, seen)).await?;
    Ok(([(header::CONTENT_TYPE, "application/octet-stream")], bytes).into_response())
}

async fn stat(
    State(service): Shared,
    Extension(person): Extension<Person>,
    Query(at): Query<At>,
) -> Answer<Json<Option<StatJson>>> {
    let library = library(&service)?;
    let shelf = Shelf::of(&library, &person, at.shelf)?;
    let (path, seen) = (shelf.inner(&at.path), shelf.viewer(&person));
    let stat = blocking(move || library.stat_as(&path, seen)).await?;
    Ok(Json(stat.map(Into::into)))
}

#[derive(Deserialize)]
struct Inspect {
    path: String,
    known: Option<String>,
    shelf: Option<i64>,
}

async fn inspect(
    State(service): Shared,
    Extension(person): Extension<Person>,
    Json(body): Json<Inspect>,
) -> Answer<Json<InspectionJson>> {
    let library = library(&service)?;
    let path = Shelf::of(&library, &person, body.shelf)?.song(&library, &person, &body.path);
    let found = blocking(move || library.inspect_as(&path, body.known.as_deref(), viewer(&person))).await?;
    Ok(Json(found.into()))
}

/// A song as `/library/tracks` lists it (`TrackJson` in `src/types.ts`): what `inspect` gives of
/// it, its path, the cover by reference.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TrackJson {
    path: String,
    size: u64,
    last_modified: u64,
    full_checksum: String,
    audio_checksum: String,
    metadata: Metadata,
    audio: Option<AudioJson>,
    /// Its tags' tempo, key and style, else its analysis', and the rest of its analysis (2e of
    /// RECORD/2026-12-15.song-classification.WIP.md).
    #[serde(skip_serializing_if = "Option::is_none")]
    classification: Option<Summary>,
}

impl TrackJson {
    fn of(song: Listed, path: String, analysis: Option<&Analysis>) -> TrackJson {
        let tagged = Classified {
            bpm: song.fields.bpm.clone(),
            key: song.fields.key.clone(),
            style: song.fields.style.clone(),
            ..Classified::default()
        };
        let classification = Some(Summary::of(&tagged, analysis)).filter(|found| !found.is_empty());
        TrackJson {
            classification,
            path,
            size: song.stat.size,
            last_modified: song.stat.mtime,
            full_checksum: song.full_checksum,
            audio_checksum: song.audio_checksum,
            metadata: metadata_of(song.fields, song.cover.map(|name| cover_ref(&name))),
            audio: song.audio.map(AudioJson::from),
        }
    }
}

/// Every song of a shelf as the person sees it, in one answer: the interface opens the library
/// from it instead of inspecting each song. Gzipped (the route's layer), with an `ETag` of what it
/// says, so a library opened again with nothing changed costs a `304`.
async fn tracks(
    State(service): Shared,
    Extension(person): Extension<Person>,
    Query(at): Query<At>,
    request: Request,
) -> Answer<Response> {
    let library = library(&service)?;
    let shelf = Shelf::of(&library, &person, at.shelf)?;
    let seen = viewer(&person);
    let (songs, analyses) = blocking(move || Ok((library.tracks_as(seen)?, library.analyses()?))).await?;
    let listed: Vec<TrackJson> = songs
        .into_iter()
        .filter_map(|song| {
            let path = shelf.outer(&song.path)?;
            let analysis = analyses.get(&song.audio_checksum);
            Some(TrackJson::of(song, path, analysis))
        })
        .collect();
    let body = serde_json::to_vec(&listed)
        .map_err(|error| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "io", error.to_string()))?;
    let tag = etag(&body);
    let private = HeaderValue::from_static("private, no-cache");
    let known = request
        .headers()
        .get(header::IF_NONE_MATCH)
        .and_then(|value| value.to_str().ok());
    if known.is_some_and(|known| known.split(',').any(|one| one.trim() == tag)) {
        let mut answer = StatusCode::NOT_MODIFIED.into_response();
        answer.headers_mut().insert(header::CACHE_CONTROL, private);
        if let Ok(value) = HeaderValue::from_str(&tag) {
            answer.headers_mut().insert(header::ETAG, value);
        }
        return Ok(answer);
    }
    let mut answer = Response::new(Body::from(body));
    let headers = answer.headers_mut();
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static("application/json"));
    headers.insert(header::CACHE_CONTROL, private);
    if let Ok(value) = HeaderValue::from_str(&tag) {
        headers.insert(header::ETAG, value);
    }
    Ok(answer)
}

/// An `ETag` for an answer's bytes: a hash of them, quoted.
fn etag(body: &[u8]) -> String {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    body.hash(&mut hasher);
    format!("\"{:016x}-{:x}\"", hasher.finish(), body.len())
}

/// The picture a song shows, as the person sees it: what `/library/tracks` names by reference.
/// Its address carries the picture's name (`&name=`), so it is kept by the browser as long as it
/// likes; a song with no picture is not found.
async fn cover(State(service): Shared, Extension(person): Extension<Person>, Query(at): Query<At>) -> Answer<Response> {
    let library = library(&service)?;
    let path = Shelf::of(&library, &person, at.shelf)?.song(&library, &person, &at.path);
    let shown = at.path.clone();
    let found = blocking(move || library.cover_as(&path, viewer(&person))).await?;
    let Some(picture) = found else {
        return Err(ApiError::new(
            StatusCode::NOT_FOUND,
            "not-found",
            format!("{shown} has no cover"),
        ));
    };
    let mime = if picture.mime.is_empty() {
        "image/jpeg".to_owned()
    } else {
        picture.mime
    };
    let mut answer = Response::new(Body::from(picture.data));
    let headers = answer.headers_mut();
    if let Ok(value) = HeaderValue::from_str(&mime) {
        headers.insert(header::CONTENT_TYPE, value);
    }
    headers.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, max-age=31536000, immutable"),
    );
    Ok(answer)
}

async fn suggestions(
    State(service): Shared,
    Extension(person): Extension<Person>,
    Query(at): Query<At>,
) -> Answer<Json<Value>> {
    let library = library(&service)?;
    let path = Shelf::of(&library, &person, at.shelf)?.song(&library, &person, &at.path);
    let found = blocking(move || library.suggestions(&path)).await?;
    Ok(Json(json!(found)))
}

/// What a song's tags are made of, for its Info (F3).
async fn layers(
    State(service): Shared,
    Extension(person): Extension<Person>,
    Query(at): Query<At>,
) -> Answer<Json<Value>> {
    let library = library(&service)?;
    let path = Shelf::of(&library, &person, at.shelf)?.song(&library, &person, &at.path);
    let found = blocking(move || library.layers(&path, Some(person.id))).await?;
    Ok(Json(json!(found)))
}

#[derive(Deserialize)]
struct Path {
    path: String,
    shelf: Option<i64>,
}

async fn forget_mine(
    State(service): Shared,
    Extension(person): Extension<Person>,
    Json(body): Json<Path>,
) -> Answer<StatusCode> {
    let library = library(&service)?;
    let path = Shelf::of(&library, &person, body.shelf)?.song(&library, &person, &body.path);
    blocking(move || library.forget_mine(&path, person.id)).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct Favourite {
    path: String,
    on: bool,
    shelf: Option<i64>,
}

async fn favourite(
    State(service): Shared,
    Extension(person): Extension<Person>,
    Json(body): Json<Favourite>,
) -> Answer<StatusCode> {
    let library = library(&service)?;
    let path = Shelf::of(&library, &person, body.shelf)?.song(&library, &person, &body.path);
    blocking(move || library.set_favourite(person.id, &path, body.on)).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn played(
    State(service): Shared,
    Extension(person): Extension<Person>,
    Json(body): Json<Path>,
) -> Answer<StatusCode> {
    let library = library(&service)?;
    let path = Shelf::of(&library, &person, body.shelf)?.song(&library, &person, &body.path);
    blocking(move || library.played(person.id, &path)).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn clear_history(State(service): Shared, Extension(person): Extension<Person>) -> Answer<StatusCode> {
    let library = library(&service)?;
    blocking(move || library.clear_history(person.id)).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// The one range a request asks for (`bytes=a-b`, `bytes=a-`, `bytes=-n`), within `len`.
fn range_of(headers: &HeaderMap, len: u64) -> Option<(u64, u64)> {
    let spec = headers.get(header::RANGE)?.to_str().ok()?.strip_prefix("bytes=")?;
    if spec.contains(',') {
        return None;
    }
    let (start, end) = spec.split_once('-')?;
    let (start, end) = match (start.trim(), end.trim()) {
        ("", suffix) => {
            let n: u64 = suffix.parse().ok()?;
            (len.saturating_sub(n), len)
        }
        (start, "") => (start.parse().ok()?, len),
        (start, end) => (start.parse().ok()?, end.parse::<u64>().ok()?.saturating_add(1).min(len)),
    };
    (start < end).then_some((start, end))
}

/// A song as it leaves: its head, then its blob, streamed; a range when one is asked for.
pub(crate) async fn send(out: Outgoing, headers: &HeaderMap, download: bool) -> Answer<Response> {
    let len = out.len();
    let wanted = headers.contains_key(header::RANGE);
    let (start, end) = match range_of(headers, len) {
        Some(range) => range,
        None if wanted => {
            return Ok((
                StatusCode::RANGE_NOT_SATISFIABLE,
                [(header::CONTENT_RANGE, format!("bytes */{len}"))],
            )
                .into_response());
        }
        None => (0, len),
    };
    use tokio::io::AsyncSeekExt;
    let failed = |error: std::io::Error| ApiError::from(Error::Io(error.to_string()));
    // The blob before the tags (an MPEG-4 file whose tags follow its audio), the tags, the blob
    // after them: each piece read as the body is sent.
    let mut reader: std::pin::Pin<Box<dyn tokio::io::AsyncRead + Send>> = Box::pin(tokio::io::empty());
    for piece in out.pieces(start, end) {
        reader = match piece {
            Piece::Head(range) => Box::pin(reader.chain(std::io::Cursor::new(out.head[range].to_vec()))),
            Piece::Blob(range) => {
                let mut file = tokio::fs::File::open(&out.blob).await.map_err(failed)?;
                file.seek(std::io::SeekFrom::Start(range.start)).await.map_err(failed)?;
                Box::pin(reader.chain(file.take(range.end - range.start)))
            }
        };
    }
    let body = Body::from_stream(tokio_util::io::ReaderStream::new(reader));
    let mut response = Response::new(body);
    let answer = response.headers_mut();
    answer.insert(header::CONTENT_TYPE, HeaderValue::from_static(out.mime));
    answer.insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
    answer.insert(header::CONTENT_LENGTH, HeaderValue::from(end - start));
    if download {
        let name: String = out
            .name
            .chars()
            .map(|c| {
                if c.is_ascii_graphic() && c != '"' && c != '\\' || c == ' ' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let encoded: String = out
            .name
            .bytes()
            .map(|byte| match byte {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' => (byte as char).to_string(),
                _ => format!("%{byte:02X}"),
            })
            .collect();
        if let Ok(value) =
            HeaderValue::from_str(&format!("attachment; filename=\"{name}\"; filename*=UTF-8''{encoded}"))
        {
            answer.insert(header::CONTENT_DISPOSITION, value);
        }
    }
    if wanted {
        answer.insert(
            header::CONTENT_RANGE,
            HeaderValue::from_str(&format!("bytes {start}-{}/{len}", end - 1)).expect("ascii"),
        );
        *response.status_mut() = StatusCode::PARTIAL_CONTENT;
    }
    Ok(response)
}

async fn media(
    State(service): Shared,
    Extension(person): Extension<Person>,
    Query(at): Query<At>,
    request: Request,
) -> Answer<Response> {
    let library = library(&service)?;
    let path = Shelf::of(&library, &person, at.shelf)?.song(&library, &person, &at.path);
    let out = blocking(move || library.outgoing_as(&path, viewer(&person))).await?;
    send(out, request.headers(), false).await
}

async fn download(
    State(service): Shared,
    Extension(person): Extension<Person>,
    Query(at): Query<At>,
    request: Request,
) -> Answer<Response> {
    let library = library(&service)?;
    let path = Shelf::of(&library, &person, at.shelf)?.song(&library, &person, &at.path);
    let out = blocking(move || library.outgoing_as(&path, viewer(&person))).await?;
    send(out, request.headers(), true).await
}

/// The music shared with the person asking: one entry per person whose shelf they may see.
async fn shelves(State(service): Shared, Extension(person): Extension<Person>) -> Answer<Json<Value>> {
    let library = library(&service)?;
    let me = person.id;
    let owners = blocking(move || library.shared_with(me)).await?;
    let shelves: Vec<Value> = owners
        .into_iter()
        .filter_map(|owner| service.store.person(owner))
        .map(|owner| json!({ "shelf": owner.id, "name": owner.name }))
        .collect();
    Ok(Json(json!(shelves)))
}

/// Whom one's own shelf is shared with, and everyone who could be chosen.
async fn shares(State(service): Shared, Extension(person): Extension<Person>) -> Answer<Json<Value>> {
    let library = library(&service)?;
    let me = person.id;
    let shares = blocking(move || library.shares(me)).await?;
    let people: Vec<Value> = service
        .store
        .people()
        .unwrap_or_default()
        .into_iter()
        .filter(|other| other.id != person.id)
        .map(|other| json!({ "id": other.id, "name": other.name }))
        .collect();
    Ok(Json(
        json!({ "everyone": shares.everyone, "people": shares.people, "candidates": people }),
    ))
}

#[derive(Deserialize)]
struct SetShares {
    everyone: bool,
    #[serde(default)]
    people: Vec<i64>,
}

/// Shares one's own shelf with everyone, or with these people (SH-D3).
async fn set_shares(
    State(service): Shared,
    Extension(person): Extension<Person>,
    Json(body): Json<SetShares>,
) -> Answer<StatusCode> {
    let library = library(&service)?;
    let me = person.id;
    let (everyone, people) = (body.everyone, body.people.clone());
    blocking(move || library.set_shares(me, everyone, &people)).await?;
    let with = if body.everyone {
        "everyone".to_owned()
    } else {
        format!("{} people", body.people.len())
    };
    service.store.log(&person.name, "share", "Library", &with);
    Ok(StatusCode::NO_CONTENT)
}

/// Routes of everyone with a place (listeners and up).
pub fn listeners() -> Router<Arc<Service>> {
    Router::new()
        .route("/library", get(info))
        .route("/library/shelves", get(shelves))
        .route("/library/usage", get(usage))
        .route("/library/shares", get(shares).post(set_shares))
        .route("/library/walk", get(walk))
        .route(
            "/library/tracks",
            get(tracks).layer(tower_http::compression::CompressionLayer::new()),
        )
        .route("/library/cover", get(cover))
        .route("/library/list", get(list))
        .route("/library/read", get(read))
        .route("/library/stat", get(stat))
        .route("/library/inspect", post(inspect))
        .route("/library/suggestions", get(suggestions))
        .route("/library/media", get(media))
        .route("/library/download", get(download))
        .route("/library/import", get(import_state))
        .route("/library/layers", get(layers))
        .route("/library/mine/forget", post(forget_mine))
        .route("/library/favourite", post(favourite))
        .route("/library/played", post(played))
        .route("/library/history/clear", post(clear_history))
        // Anyone writes in their own folder and saves their own layer; the rest is checked inside.
        .route("/library/write", post(write))
        .route("/library/delete", post(delete))
        .route("/library/rename", post(rename))
        .route("/library/mkdir", post(mkdir))
        .route("/library/save", post(save))
}

// ---------------------------------------------------------------------------------------------
// Editors: saves, the library's places, small files, uploads.

#[derive(Deserialize)]
struct WriteAt {
    #[serde(default)]
    path: String,
    shelf: Option<i64>,
    /// The size and date the writer read (F4): a file changed since is not written over.
    size: Option<u64>,
    mtime: Option<u64>,
}

/// A change refused because what it was made on changed since (F4).
fn stale(message: String, extra: Value) -> Response {
    let mut body = json!({ "code": "stale", "message": message });
    if let (Some(body), Some(extra)) = (body.as_object_mut(), extra.as_object()) {
        body.extend(extra.clone());
    }
    (StatusCode::CONFLICT, Json(body)).into_response()
}

async fn write(
    State(service): Shared,
    Extension(person): Extension<Person>,
    Query(at): Query<WriteAt>,
    body: axum::body::Bytes,
) -> Answer<Response> {
    may_write(&person, &at.path)?;
    let library = library(&service)?;
    let shelf = Shelf::of(&library, &person, at.shelf)?;
    shelf.writable()?;
    let path = shelf.inner(&at.path);
    let seen = shelf.viewer(&person);
    let expected = at.size.zip(at.mtime);
    if !blocking(move || library.write_checked(&path, &body, seen, expected)).await? {
        return Ok(stale(format!("{} changed since it was read", at.path), Value::Null));
    }
    if !at.path.starts_with(".meta/") && !is_own(at.path.trim_matches('/')) {
        service.store.log(&person.name, "write", "Library", &at.path);
    }
    Ok(StatusCode::NO_CONTENT.into_response())
}

async fn delete(
    State(service): Shared,
    Extension(person): Extension<Person>,
    Query(at): Query<At>,
) -> Answer<StatusCode> {
    may_write(&person, &at.path)?;
    let library = library(&service)?;
    let shelf = Shelf::of(&library, &person, at.shelf)?;
    shelf.writable()?;
    let path = shelf.inner(&at.path);
    let seen = shelf.viewer(&person);
    let (by, id) = (person.name.clone(), person.id);
    blocking(move || {
        if is_own(path.trim_matches('/')) {
            library.delete_as(&path, seen)
        } else {
            // To the trash (F4), what the person sees there (their names).
            library.delete_seen(&path, &by, Some(id))
        }
    })
    .await?;
    if !is_own(at.path.trim_matches('/')) {
        service.store.log(&person.name, "trash", "Library", &at.path);
    }
    Ok(StatusCode::NO_CONTENT)
}

async fn mkdir(
    State(service): Shared,
    Extension(person): Extension<Person>,
    Query(at): Query<At>,
) -> Answer<StatusCode> {
    let library = library(&service)?;
    let shelf = Shelf::of(&library, &person, at.shelf)?;
    // A folder of songs needs none (each one's names, 2026-12-17: a rename into a new folder asks
    // for it first); one of small files is the shelf's owner's, an editor's.
    if shelf.writable().is_err() || person.role < Role::Editor {
        return Ok(StatusCode::NO_CONTENT);
    }
    let path = shelf.inner(&at.path);
    blocking(move || library.mkdir(&path)).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct Rename {
    from: String,
    to: String,
    shelf: Option<i64>,
}

async fn rename(
    State(service): Shared,
    Extension(person): Extension<Person>,
    Json(body): Json<Rename>,
) -> Answer<StatusCode> {
    let library = library(&service)?;
    let shelf = Shelf::of(&library, &person, body.shelf)?;
    let (from, to) = (shelf.inner(&body.from), shelf.inner(&body.to));
    // Songs, and folders of them, are renamed for the person alone (their names, 2026-12-17):
    // anyone, in any music they see. The small files under a folder move with it when they are the
    // person's to move (the shelf's owner, an editor).
    let files = shelf.writable().is_ok() && person.role >= Role::Editor;
    let owned = !is_own(&body.from) && !is_own(&body.to);
    let (worker, (source, target), id) = (Arc::clone(&library), (from.clone(), to.clone()), person.id);
    let named = owned && blocking(move || worker.rename_seen(&source, &target, id, files)).await?;
    if !named {
        may_write(&person, &body.from)?;
        may_write(&person, &body.to)?;
        shelf.writable()?;
        let seen = shelf.viewer(&person);
        blocking(move || library.rename_as(&from, &to, seen)).await?;
    }
    // One's own names are one's own: only what changes for everyone goes in the log.
    if !named && !is_own(body.from.trim_matches('/')) {
        service.store.log(
            &person.name,
            "rename",
            "Library",
            &format!("{} → {}", body.from, body.to),
        );
    }
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct Save {
    path: String,
    previous: Metadata,
    metadata: Metadata,
    /// `family` (editors and up; the default) or `mine` (anyone).
    #[serde(default)]
    scope: Option<String>,
    /// The full checksum the saver read (F4): a song changed since is not saved over.
    #[serde(default)]
    expected: Option<String>,
    shelf: Option<i64>,
}

async fn save(
    State(service): Shared,
    Extension(person): Extension<Person>,
    Json(body): Json<Save>,
) -> Answer<Response> {
    let scope = match body.scope.as_deref() {
        Some("mine") => Scope::Mine(person.id),
        _ if person.role >= Role::Editor => Scope::Family,
        _ => {
            return Err(ApiError::new(
                StatusCode::FORBIDDEN,
                "role",
                "only editors save for everyone; save for yourself",
            ));
        }
    };
    let library = library(&service)?;
    let shelf = Shelf::of(&library, &person, body.shelf)?;
    // The shelf's tags are its owner's; in a shared one, one saves one's own version (SH-D4).
    if scope == Scope::Family {
        shelf.writable()?;
    }
    let edit = edit_for(&body.previous, body.metadata);
    let path = shelf.song(&library, &person, &body.path);
    let (seen, expected, by) = (viewer(&person), body.expected.clone(), person.name.clone());
    let saved = blocking(move || library.save_checked(&path, &edit, scope, seen, expected.as_deref(), &by)).await?;
    match saved {
        Saved::Done(found) => {
            if scope == Scope::Family {
                service.store.log(&person.name, "save", "Library", &body.path);
            }
            Ok(Json(InspectionJson::from(found)).into_response())
        }
        Saved::Stale(stale_save) => {
            let who = if stale_save.by.is_empty() {
                "you, elsewhere".to_owned()
            } else {
                stale_save.by.clone()
            };
            Ok(stale(
                format!("{} was changed by {who} since you opened it", body.path),
                json!({ "by": stale_save.by, "current": InspectionJson::from(stale_save.current) }),
            ))
        }
    }
}

/// What one upload did, its path the shelf's.
fn imported_json(shelf: &Shelf, imported: &Imported) -> Value {
    let shown = |path: &String| shelf.outer(path).unwrap_or_else(|| path.clone());
    match imported {
        Imported::Added(path) => json!({ "result": "added", "path": shown(path) }),
        Imported::Existing(path) => json!({ "result": "existing", "path": shown(path) }),
        Imported::Suggested(path) => json!({ "result": "suggested", "path": shown(path) }),
        Imported::Unreadable(why) => json!({ "result": "unreadable", "why": why }),
    }
}

/// What one's own music takes on the server, and one's quota; for owners, the disk's size and room
/// too (where the system says: Linux and macOS).
async fn usage(State(service): Shared, Extension(person): Extension<Person>) -> Answer<Json<Value>> {
    let library = library(&service)?;
    let disk = (person.role == Role::Owner)
        .then(|| disk_space(library.dir()))
        .flatten()
        .map(|(total, free)| json!({ "total": total, "free": free }));
    let id = person.id;
    let (songs, bytes) = blocking(move || library.shelf_usage(id)).await?;
    Ok(Json(
        json!({ "songs": songs, "bytes": bytes, "quota": person.quota, "disk": disk }),
    ))
}

/// The size and the free room of the disk `path` is on, in bytes: as POSIX `df -Pk` tells them
/// (Linux, macOS, a container's), with no unsafe code nor a crate for it; none elsewhere (Windows).
fn disk_space(path: &std::path::Path) -> Option<(u64, u64)> {
    if cfg!(windows) {
        return None;
    }
    let out = std::process::Command::new("df").arg("-Pk").arg(path).output().ok()?;
    out.status
        .success()
        .then(|| parse_df(&String::from_utf8_lossy(&out.stdout)))
        .flatten()
}

/// `df -Pk`'s answer read: the second line's 1K blocks and available ones, found from its capacity
/// (`52%`), so a disk's name or a mount point with spaces does not throw it.
pub(crate) fn parse_df(text: &str) -> Option<(u64, u64)> {
    let line = text.lines().nth(1)?;
    let fields: Vec<&str> = line.split_whitespace().collect();
    let capacity = fields
        .iter()
        .position(|field| field.ends_with('%') && field.len() > 1)?;
    let at = |back: usize| -> Option<u64> { fields.get(capacity.checked_sub(back)?)?.parse().ok() };
    Some((at(3)? * 1024, at(1)? * 1024))
}

/// Whether an upload of `coming` bytes fits in the quota of the shelf's owner; refused if not.
fn within_quota(service: &Service, library: &Library, owner: i64, coming: u64) -> Answer<()> {
    let Some(quota) = service.store.person(owner).and_then(|person| person.quota) else {
        return Ok(());
    };
    let (_, used) = library.shelf_usage(owner).map_err(ApiError::from)?;
    if used.saturating_add(coming) > quota {
        return Err(ApiError::new(
            StatusCode::INSUFFICIENT_STORAGE,
            "quota",
            format!("over the quota ({used} of {quota} bytes used)"),
        ));
    }
    Ok(())
}

/// One file from the browser, streamed to `tmp/` and moved in as `path`.
async fn upload(
    State(service): Shared,
    Extension(person): Extension<Person>,
    Query(at): Query<At>,
    request: Request,
) -> Answer<Json<Value>> {
    let library = library(&service)?;
    let shelf = Shelf::of(&library, &person, at.shelf)?;
    shelf.writable()?;
    // The quota (2026-11-19): what the upload says it brings, on top of what the shelf holds.
    let coming = request
        .headers()
        .get(header::CONTENT_LENGTH)
        .and_then(|value| value.to_str().ok()?.parse::<u64>().ok())
        .unwrap_or(0);
    within_quota(&service, &library, shelf.owner, coming)?;
    let temporary = library.upload_path();
    let written = async {
        use futures_util::StreamExt;
        use tokio::io::AsyncWriteExt;
        let mut file = tokio::fs::File::create(&temporary).await?;
        let mut stream = request.into_body().into_data_stream();
        while let Some(chunk) = stream.next().await {
            file.write_all(&chunk.map_err(std::io::Error::other)?).await?;
        }
        file.sync_all().await
    }
    .await;
    if let Err(error) = written {
        let _ = tokio::fs::remove_file(&temporary).await;
        return Err(Error::Io(format!("the upload: {error}")).into());
    }
    let (path, by, id) = (shelf.inner(&at.path), person.name.clone(), person.id);
    let source = temporary.clone();
    let imported = blocking(move || library.import_file(&source, &path, &by, Some(id), true)).await;
    let _ = tokio::fs::remove_file(&temporary).await;
    let imported = imported?;
    if let Imported::Added(path) = &imported {
        service.store.log(
            &person.name,
            "upload",
            "Library",
            shelf.outer(path).as_deref().unwrap_or(path),
        );
    }
    Ok(Json(imported_json(&shelf, &imported)))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CopyIn {
    /// A folder of this machine the service has open (`roots`), and the song's place in it.
    root: String,
    path: String,
    /// Where it goes in one's own music.
    to: String,
    /// The tags it is to have there (those it lacks filled in); none: as the file holds them.
    tags: Option<Metadata>,
}

/// A song of a folder the service has open copied into one's own music (the owner, 2026-12-20:
/// "si tengo abierta una carpeta del mismo servidor, la copia a mi carpeta no debería pasar por la
/// aplicación"): as an upload would land it, its bytes never leaving the machine. Copied aside
/// first, the tags it is to have written there (its cover kept when none is given), then moved in.
async fn copy_in(
    State(service): Shared,
    Extension(person): Extension<Person>,
    Json(body): Json<CopyIn>,
) -> Answer<Json<Value>> {
    let library = library(&service)?;
    let shelf = Shelf::of(&library, &person, None)?;
    shelf.writable()?;
    let root = service.root_as(&person, &body.root, false)?;
    let source = root.resolve(&body.path)?;
    let size = tokio::fs::metadata(&source)
        .await
        .map_err(|error| Error::Io(format!("{}: {error}", body.path)))?
        .len();
    within_quota(&service, &library, shelf.owner, size)?;
    let aside = library.upload_path();
    let (path, by, id) = (shelf.inner(&body.to), person.name.clone(), person.id);
    let (from, tags) = (body.path.clone(), body.tags);
    let work = Arc::clone(&library);
    let staged = aside.clone();
    let imported = blocking(move || -> Result<Imported, Error> {
        std::fs::create_dir_all(&staged).map_err(|error| Error::Io(format!("the copy: {error}")))?;
        let copy = staged.join("song");
        std::fs::copy(&source, &copy).map_err(|error| Error::Io(format!("{from}: {error}")))?;
        if let Some(mut wanted) = tags {
            let aside = jackbird_core::Root::open(&staged)?;
            let held = InspectionJson::from(jackbird_core::inspect(&aside, "song", None)?)
                .metadata
                .unwrap_or_default();
            if wanted.cover_data_url.is_none() {
                wanted.cover_data_url = held.cover_data_url.clone();
            }
            jackbird_core::save(&aside, "song", &edit_for(&held, wanted))?;
        }
        work.import_file(&copy, &path, &by, Some(id), true)
    })
    .await;
    let _ = tokio::fs::remove_dir_all(&aside).await;
    let imported = imported?;
    if let Imported::Added(path) = &imported {
        service.store.log(
            &person.name,
            "copy",
            "Library",
            shelf.outer(path).as_deref().unwrap_or(path),
        );
    }
    Ok(Json(imported_json(&shelf, &imported)))
}

#[derive(Deserialize)]
struct Apply {
    path: String,
    id: i64,
    shelf: Option<i64>,
}

/// Applies a suggestion to the family's version (editors, F3).
async fn apply_suggestion(
    State(service): Shared,
    Extension(person): Extension<Person>,
    Json(body): Json<Apply>,
) -> Answer<Json<InspectionJson>> {
    let library = library(&service)?;
    let shelf = Shelf::of(&library, &person, body.shelf)?;
    shelf.writable()?;
    let path = shelf.song(&library, &person, &body.path);
    let found = blocking(move || library.apply_suggestion(&path, body.id)).await?;
    service.store.log(&person.name, "save", "Library", &body.path);
    Ok(Json(found.into()))
}

#[derive(Deserialize)]
struct Adopt {
    /// Whose music they are in (shared with the asker).
    shelf: i64,
    /// Their places there.
    paths: Vec<String>,
}

/// Songs of someone's music shared with one added to one's own (2026-12-17): the same stored
/// files, no copy (`Library::adopt`); within one's quota, as an upload would be.
async fn adopt(
    State(service): Shared,
    Extension(person): Extension<Person>,
    Json(body): Json<Adopt>,
) -> Answer<Json<Report>> {
    let library = library(&service)?;
    let from = Shelf::of(&library, &person, Some(body.shelf))?;
    if from.own {
        return Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            "own",
            "this music is yours already",
        ));
    }
    let paths: Vec<String> = body
        .paths
        .iter()
        .map(|path| from.song(&library, &person, path))
        .filter(|path| !is_own(path))
        .collect();
    let coming = paths
        .iter()
        .filter_map(|path| library.song(path))
        .map(|song| song.size)
        .sum();
    within_quota(&service, &library, person.id, coming)?;
    let (to, worker) = (person.id, Arc::clone(&library));
    let report = blocking(move || worker.adopt(&paths, to)).await?;
    service.store.log(
        &person.name,
        "adopt",
        "Library",
        &format!("{} added, {} there", report.added, report.existing),
    );
    Ok(Json(report))
}

/// Routes of editors and up.
pub fn editors() -> Router<Arc<Service>> {
    Router::new()
        .route("/library/upload", post(upload))
        .route("/library/copy-in", post(copy_in))
        .route("/library/adopt", post(adopt))
        .route("/library/suggestions/apply", post(apply_suggestion))
}

// ---------------------------------------------------------------------------------------------
// Owners: importing a folder of the machine, in the background.

/// The import under way, or the last one.
#[derive(Serialize, Clone, Debug, Default)]
pub struct ImportState {
    /// Whether one is under way.
    pub running: bool,
    /// The folder's name in the library.
    pub name: String,
    /// Files done, and in all.
    pub done: usize,
    /// Files in all.
    pub total: usize,
    /// What it did, once done.
    pub report: Option<Report>,
    /// Why it stopped, if it failed.
    pub error: Option<String>,
}

async fn import_state(State(service): Shared) -> Json<ImportState> {
    Json(
        service
            .importing
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone(),
    )
}

#[derive(Deserialize)]
struct ImportFolder {
    /// The folder of the machine.
    path: String,
    /// Its name in the library; the folder's own by default.
    name: Option<String>,
}

async fn import_folder(
    State(service): Shared,
    Extension(person): Extension<Person>,
    Json(body): Json<ImportFolder>,
) -> Answer<Json<ImportState>> {
    let library = library(&service)?;
    let folder = PathBuf::from(&body.path);
    let name = body
        .name
        .clone()
        .filter(|name| !name.trim().is_empty())
        .or_else(|| folder.file_name().map(|name| name.to_string_lossy().into_owned()))
        .unwrap_or_else(|| "Imported".into());
    {
        let mut state = service
            .importing
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if state.running {
            return Err(ApiError::new(StatusCode::CONFLICT, "busy", "an import is under way"));
        }
        *state = ImportState {
            running: true,
            name: name.clone(),
            ..ImportState::default()
        };
    }
    let worker = Arc::clone(&service);
    let by = person.name.clone();
    let id = person.id;
    tokio::task::spawn_blocking(move || {
        let progress = |done, total| {
            let mut state = worker
                .importing
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            state.done = done;
            state.total = total;
        };
        // Onto the importer's shelf (SH-D1).
        let result = library.import_folder(&folder, &shelf_path(id, &name), &by, Some(id), progress);
        if let Ok(report) = &result {
            worker.store.log(
                &by,
                "import",
                "Library",
                &format!(
                    "{name}: {} added, {} there, {} suggested, {} left out",
                    report.added,
                    report.existing,
                    report.suggested,
                    report.unreadable.len()
                ),
            );
        }
        let mut state = worker
            .importing
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        state.running = false;
        match result {
            Ok(report) => state.report = Some(report),
            Err(error) => state.error = Some(error.to_string()),
        }
    });
    Ok(import_state(State(service)).await)
}

/// Routes of owners.
pub fn owners() -> Router<Arc<Service>> {
    Router::new().route("/library/import", post(import_folder))
}
