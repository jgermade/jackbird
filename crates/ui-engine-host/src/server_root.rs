//! A server's library, or a folder of its machine, as a root, asked natively
//! (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, P6 step 5, P7 step 6c): the effects of a
//! root whose music is on a server run here against the service's API, as
//! `src/lib/sources/service.ts` runs them in a browser.
//!
//! Its library (one's own, or someone's shared with one: its shelf), through `library/…`: every
//! song is listed at once (`library/tracks`) and its pictures fetched into the covers' folder the
//! embedder names; a small file (a playlist, `.meta/`) is written with the size and date it was
//! read at, so one changed since is refused (`stale`), as the page's client does.
//!
//! A folder of its machine (its `serviceSource`), by its path there, through the folder API (`walk`,
//! `read`, `inspect`, `save`… with `root=`): each song inspected; the pictures `.meta/` and the
//! songs give whole kept among the app's by reference, and put in the folder's `.meta/covers/`
//! before a `.meta/` naming them is written, as the page's `writeMetaSnapshot` does. A folder the
//! server no longer has open is opened again once (an owner may), as `restoreServiceSource` does.
//!
//! A song is played from its bytes: [`download`] writes them to a file.

use crate::library::META_FILE;
use crate::scan::COVERS_DIR;
use crate::service::{Refused, Send, call, clean};
use jackbird_api::cover_of;
use jackbird_ui_engine::domain::playlists::decode_playlist;
use jackbird_ui_engine::library::{Effect, FileText, Inspection, Listed, Outcome, WalkedFile};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// A root whose music is on a server.
#[derive(Clone, Debug)]
pub struct OnServer {
    /// The server's address.
    pub server: String,
    /// Someone's music shared with one (their id); none, one's own.
    pub shelf: Option<u64>,
    /// A folder of the server's machine, by its path there; none, its library.
    pub folder: Option<String>,
    /// The size and date each small file was read at (written back with them).
    seen: Arc<Mutex<HashMap<String, (u64, u64)>>>,
    /// The pictures a folder's `.meta/covers/` is known to have.
    held: Arc<Mutex<HashSet<String>>>,
}

impl OnServer {
    /// The music on `server`: one's own, or `shelf`'s.
    pub fn new(server: &str, shelf: Option<u64>) -> OnServer {
        OnServer {
            server: clean(server).to_string(),
            shelf,
            folder: None,
            seen: Arc::default(),
            held: Arc::default(),
        }
    }

    /// The folder of `server`'s machine at `path`.
    pub fn folder(server: &str, path: &str) -> OnServer {
        OnServer {
            folder: Some(path.to_string()),
            ..OnServer::new(server, None)
        }
    }

    /// A path of the library, on its shelf, as a query.
    fn at(&self, path: &str) -> String {
        let mut query = format!("path={}", encode(path));
        if let Some(shelf) = self.shelf {
            query.push_str(&format!("&shelf={shelf}"));
        }
        query
    }

    /// A request about a file: the folder's (`verb?root=…&path=…`), or the library's
    /// (`library/verb?path=…`).
    fn asked(&self, verb: &str, path: &str) -> String {
        match &self.folder {
            Some(root) => format!("{verb}?root={}&path={}", encode(root), encode(path)),
            None => format!("library/{verb}?{}", self.at(path)),
        }
    }

    /// Only the shelf, as a query (`?shelf=…`, or nothing).
    fn shelf_only(&self) -> String {
        self.shelf.map(|shelf| format!("?shelf={shelf}")).unwrap_or_default()
    }
}

/// A query's value, percent-encoded (as `encodeURIComponent`).
pub fn encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'!' | b'~' | b'*' | b'\'' | b'(' | b')' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// What answering an effect gave.
pub struct Answered {
    /// Its outcome; none when none is waited for.
    pub outcome: Option<Outcome>,
    /// The server asks to sign in first: the account hears.
    pub unauthorized: bool,
}

#[derive(Deserialize)]
struct Entry {
    path: String,
    stat: Stat,
}

#[derive(Deserialize)]
struct Stat {
    size: u64,
    mtime: u64,
}

/// Asks a server with a session's token: the bytes, or why not.
struct Asking<'a> {
    on: &'a OnServer,
    token: Option<&'a str>,
    unauthorized: bool,
    /// Its folder was opened again (once at most).
    reopened: bool,
}

impl Asking<'_> {
    fn call(&mut self, path: &str, send: Send) -> Result<Vec<u8>, Refused> {
        let answer = call(&self.on.server, path, send.clone(), self.token);
        // A folder the server no longer has open: opened again (an owner's), then asked again.
        if let (Err(refused), Some(folder)) = (&answer, &self.on.folder)
            && refused.code == "outside"
            && !self.reopened
        {
            self.reopened = true;
            let open = Send::Json(json!({ "path": folder }));
            if call(&self.on.server, "roots", open, self.token).is_ok() {
                return self.call(path, send);
            }
        }
        if let Err(refused) = &answer {
            self.unauthorized |= refused.unauthorized;
        }
        answer
    }

    fn json<T: for<'de> Deserialize<'de>>(&mut self, path: &str, send: Send) -> Result<T, Refused> {
        let bytes = self.call(path, send)?;
        serde_json::from_slice(&bytes).map_err(|error| Refused {
            code: "io".into(),
            message: error.to_string(),
            unauthorized: false,
        })
    }

    /// A small file's size and date, remembered for writing it back.
    fn stat(&mut self, path: &str) -> Result<Option<Stat>, Refused> {
        let found: Option<Stat> = self.json(&self.on.asked("stat", path), Send::Get)?;
        if let Some(found) = &found
            && let Ok(mut seen) = self.on.seen.lock()
        {
            seen.insert(path.to_string(), (found.size, found.mtime));
        }
        Ok(found)
    }

    fn read(&mut self, path: &str) -> Result<Vec<u8>, Refused> {
        let bytes = self.call(&self.on.asked("read", path), Send::Get)?;
        if self.on.folder.is_none() {
            let _ = self.stat(path);
        }
        Ok(bytes)
    }

    /// A small file written; in a library, unless it changed since it was read (`stale`).
    fn write(&mut self, path: &str, bytes: Vec<u8>) -> Result<(), Refused> {
        if self.on.folder.is_some() {
            self.call(&self.on.asked("write", path), Send::Bytes(bytes))?;
            return Ok(());
        }
        let read = self.on.seen.lock().ok().and_then(|seen| seen.get(path).copied());
        let version = read.map_or(String::new(), |(size, mtime)| format!("&size={size}&mtime={mtime}"));
        self.call(
            &format!("{}{version}", self.on.asked("write", path)),
            Send::Bytes(bytes),
        )?;
        let _ = self.stat(path);
        Ok(())
    }

    fn delete(&mut self, path: &str) -> Result<(), Refused> {
        self.call(&self.on.asked("delete", path), Send::Json(json!({})))?;
        Ok(())
    }

    /// Whether the folder's `.meta/covers/` has the picture `name` (asked once).
    fn folder_has(&mut self, name: &str) -> Result<bool, Refused> {
        if self.on.held.lock().is_ok_and(|held| held.contains(name)) {
            return Ok(true);
        }
        let found = self.stat(&format!("{COVERS_DIR}/{name}"))?.is_some();
        if found && let Ok(mut held) = self.on.held.lock() {
            held.insert(name.to_string());
        }
        Ok(found)
    }
}

fn failed(code: &str, message: impl Into<String>) -> Outcome {
    Outcome::Failed {
        code: code.into(),
        message: message.into(),
    }
}

/// Runs one effect of a root on a server, with the session's `token`; the covers its songs name
/// are fetched into `covers`.
pub fn answer(on: &OnServer, token: Option<&str>, effect: Effect, covers: Option<&Path>) -> Answered {
    let mut asking = Asking {
        on,
        token,
        unauthorized: false,
        reopened: false,
    };
    let outcome = if on.folder.is_some() {
        run_folder(&mut asking, effect, covers)
    } else {
        run(&mut asking, effect, covers)
    };
    Answered {
        outcome,
        unauthorized: asking.unauthorized,
    }
}

fn run(asking: &mut Asking, effect: Effect, covers: Option<&Path>) -> Option<Outcome> {
    let on = asking.on;
    let result: Result<Outcome, Refused> = match effect {
        Effect::ReadMeta { .. } => (|| {
            if asking.stat(META_FILE)?.is_none() {
                return Ok(Outcome::Meta {
                    text: None,
                    older: false,
                });
            }
            let text = String::from_utf8_lossy(&asking.read(META_FILE)?).into_owned();
            // A cover given whole: kept among the app's by its name, held by reference.
            let (text, older) = crate::library::intern_covers(&text, |url| {
                let cover = cover_of(url)?;
                let name = cover.name();
                if let Some(folder) = covers
                    && !unsafe_name(&name)
                    && !folder.join(&name).is_file()
                {
                    write_into(folder, &name, &cover.data);
                }
                Some(format!("jackbird-cover:{name}"))
            });
            Ok(Outcome::Meta {
                text: Some(text),
                older,
            })
        })(),
        Effect::Walk { .. } => asking
            .json::<Vec<Entry>>(&format!("library/walk{}", on.shelf_only()), Send::Get)
            .map(|entries| Outcome::Walked {
                files: entries
                    .into_iter()
                    .map(|entry| WalkedFile {
                        path: entry.path,
                        size: entry.stat.size as f64,
                        modified: entry.stat.mtime as f64,
                    })
                    .collect(),
            }),
        Effect::MissingCovers { names, .. } => (|| {
            let mut missing = Vec::new();
            for name in names {
                if asking.stat(&format!(".meta/covers/{name}"))?.is_none() {
                    missing.push(name);
                }
            }
            Ok(Outcome::Missing { names: missing })
        })(),
        Effect::ListTracks { .. } => {
            let listed = asking.json::<Vec<Listed>>(&format!("library/tracks{}", on.shelf_only()), Send::Get);
            match listed {
                Ok(tracks) => {
                    if let Some(folder) = covers {
                        fetch_covers(asking, &tracks, folder);
                    }
                    Ok(Outcome::Listed { tracks: Some(tracks) })
                }
                // Each song is inspected instead.
                Err(_) => Ok(Outcome::Listed { tracks: None }),
            }
        }
        Effect::Inspect { path, known, .. } => asking
            .json::<Inspection>(
                "library/inspect",
                Send::Json(json!({ "path": path, "known": known, "shelf": on.shelf })),
            )
            .map(|inspection| Outcome::Inspected { inspection }),
        Effect::SaveTags {
            path,
            previous,
            metadata,
            scope,
            expected,
            ..
        } => {
            // In someone else's music one saves one's own version (SH-D4).
            let scope = if on.shelf.is_some() {
                Value::from("mine")
            } else {
                serde_json::to_value(scope).unwrap_or(Value::from("family"))
            };
            let body = json!({
                "path": path, "previous": previous, "metadata": metadata, "scope": scope,
                "expected": expected, "shelf": on.shelf,
            });
            asking
                .json::<Inspection>("library/save", Send::Json(body))
                .map(|written| Outcome::Saved {
                    inspection: Inspection {
                        metadata: None,
                        audio: None,
                        ..written
                    },
                })
        }
        Effect::Stat { path, .. } => asking.stat(&path).map(|found| Outcome::Stat { found: found.is_some() }),
        Effect::Mkdir { path, .. } => asking
            .call(&format!("library/mkdir?{}", on.at(&path)), Send::Json(json!({})))
            .map(|_| Outcome::Finished),
        Effect::Rename { from, to, .. } => asking
            .call(
                "library/rename",
                Send::Json(json!({ "from": from, "to": to, "shelf": on.shelf })),
            )
            .map(|_| Outcome::Finished),
        // A family library deletes to the server's trash.
        Effect::Trash { path, .. } | Effect::DeletePlaylist { path, .. } => {
            asking.delete(&path).map(|_| Outcome::Finished)
        }
        Effect::Delete { paths, .. } => {
            for path in paths {
                let _ = asking.delete(&path);
            }
            return None;
        }
        Effect::ReadPlaylists { paths, .. } => {
            let mut texts = Vec::new();
            for path in paths {
                // One that cannot be read is left out.
                if let Ok(bytes) = asking.read(&path) {
                    texts.push(FileText {
                        text: decode_playlist(&bytes, &path),
                        path,
                    });
                }
            }
            Ok(Outcome::Texts { texts })
        }
        Effect::WritePlaylist { path, text, .. } => asking.write(&path, text.into_bytes()).map(|_| Outcome::Finished),
        // Its covers are the server's (each song's own), held by reference.
        Effect::WriteMeta { text, .. } => asking.write(META_FILE, text.into_bytes()).map(|_| Outcome::Finished),
        // A server's library has no bulk reading: the engine does not ask it.
        _ => Ok(failed("unsupported", "a server's library cannot do this")),
    };
    Some(result.unwrap_or_else(Refused::outcome))
}

/// Runs one effect of a folder of a server's machine, the pictures kept in `covers`.
fn run_folder(asking: &mut Asking, effect: Effect, covers: Option<&Path>) -> Option<Outcome> {
    let on = asking.on;
    let root = on.folder.clone().unwrap_or_default();
    let result: Result<Outcome, Refused> = match effect {
        Effect::ReadMeta { .. } => (|| {
            if asking.stat(META_FILE)?.is_none() {
                return Ok(Outcome::Meta {
                    text: None,
                    older: false,
                });
            }
            let text = String::from_utf8_lossy(&asking.read(META_FILE)?).into_owned();
            // A picture given whole: kept among the app's, held by reference (written back so).
            let (text, older) = crate::library::intern_covers(&text, |url| keep_whole(url, covers));
            Ok(Outcome::Meta {
                text: Some(text),
                older,
            })
        })(),
        Effect::Walk { .. } => asking
            .json::<Vec<Entry>>(&format!("walk?root={}", encode(&root)), Send::Get)
            .map(|entries| Outcome::Walked {
                files: entries
                    .into_iter()
                    .map(|entry| WalkedFile {
                        path: entry.path,
                        size: entry.stat.size as f64,
                        modified: entry.stat.mtime as f64,
                    })
                    .collect(),
            }),
        // A picture is there when the app keeps it, or the folder has it (fetched to be drawn).
        Effect::MissingCovers { names, .. } => (|| {
            let mut missing = Vec::new();
            for name in names {
                if covers.is_some_and(|folder| folder.join(&name).is_file()) {
                    continue;
                }
                if unsafe_name(&name) || !asking.folder_has(&name)? {
                    missing.push(name);
                    continue;
                }
                if let Some(folder) = covers
                    && let Ok(bytes) = asking.read(&format!("{COVERS_DIR}/{name}"))
                {
                    write_into(folder, &name, &bytes);
                }
            }
            Ok(Outcome::Missing { names: missing })
        })(),
        // A folder is not listed at once: each song is inspected.
        Effect::ListTracks { .. } => Ok(Outcome::Listed { tracks: None }),
        Effect::Inspect { path, known, .. } => asking
            .json::<Inspection>(
                "inspect",
                Send::Json(json!({ "root": root, "path": path, "known": known })),
            )
            .map(|mut inspection| {
                if let Some(metadata) = inspection.metadata.as_mut()
                    && let Some(reference) = metadata
                        .cover_data_url
                        .as_deref()
                        .and_then(|url| keep_whole(url, covers))
                {
                    metadata.cover_data_url = Some(reference);
                }
                Outcome::Inspected { inspection }
            }),
        Effect::SaveTags {
            path,
            previous,
            mut metadata,
            ..
        } => (|| {
            // A cover set by reference is sent whole: the service writes the picture it is given.
            if let Some(now) = metadata.cover_data_url.clone()
                && previous.cover_data_url.as_deref() != Some(now.as_str())
                && let Some(name) = now.strip_prefix("jackbird-cover:")
            {
                let kept = covers.and_then(|folder| std::fs::read(folder.join(name)).ok());
                let bytes = match kept {
                    Some(bytes) => bytes,
                    None => asking.read(&format!("{COVERS_DIR}/{name}"))?,
                };
                metadata.cover_data_url = Some(data_url(name, &bytes));
            }
            let body = json!({ "root": root, "path": path, "previous": previous, "metadata": metadata });
            asking
                .json::<Inspection>("save", Send::Json(body))
                .map(|written| Outcome::Saved {
                    inspection: Inspection {
                        metadata: None,
                        audio: None,
                        ..written
                    },
                })
        })(),
        Effect::Stat { path, .. } => asking.stat(&path).map(|found| Outcome::Stat { found: found.is_some() }),
        Effect::Mkdir { path, .. } => asking
            .call(&on.asked("mkdir", &path), Send::Json(json!({})))
            .map(|_| Outcome::Finished),
        Effect::Rename { from, to, .. } => asking
            .call("rename", Send::Json(json!({ "root": root, "from": from, "to": to })))
            .map(|_| Outcome::Finished),
        Effect::Trash { path, .. } | Effect::DeletePlaylist { path, .. } => {
            asking.delete(&path).map(|_| Outcome::Finished)
        }
        Effect::Delete { paths, .. } => {
            for path in paths {
                let _ = asking.delete(&path);
            }
            return None;
        }
        Effect::ReadPlaylists { paths, .. } => {
            let mut texts = Vec::new();
            for path in paths {
                if let Ok(bytes) = asking.read(&path) {
                    texts.push(FileText {
                        text: decode_playlist(&bytes, &path),
                        path,
                    });
                }
            }
            Ok(Outcome::Texts { texts })
        }
        Effect::WritePlaylist { path, text, .. } => asking.write(&path, text.into_bytes()).map(|_| Outcome::Finished),
        // The pictures it names first, in the folder's `.meta/covers/` (one the app does not
        // keep stays as it is): another app reading the folder finds them there.
        Effect::WriteMeta { text, .. } => (|| {
            for name in referenced(&text) {
                if unsafe_name(&name) || asking.folder_has(&name)? {
                    continue;
                }
                let Some(bytes) = covers.and_then(|folder| std::fs::read(folder.join(&name)).ok()) else {
                    continue;
                };
                asking.write(&format!("{COVERS_DIR}/{name}"), bytes)?;
                if let Ok(mut held) = on.held.lock() {
                    held.insert(name);
                }
            }
            asking.write(META_FILE, text.into_bytes()).map(|_| Outcome::Finished)
        })(),
        // A folder is read one song at a time: no bulk reading is asked of it.
        _ => Ok(failed("unsupported", "a server's folder cannot do this")),
    };
    Some(result.unwrap_or_else(Refused::outcome))
}

/// A picture given whole (a data URL), kept among the app's in `covers` by its name: its
/// reference; none where the app keeps none (it stays whole).
fn keep_whole(url: &str, covers: Option<&Path>) -> Option<String> {
    let folder = covers?;
    let cover = cover_of(url)?;
    let name = cover.name();
    if unsafe_name(&name) {
        return None;
    }
    if !folder.join(&name).is_file() {
        write_into(folder, &name, &cover.data);
    }
    Some(format!("jackbird-cover:{name}"))
}

/// A picture kept by `name` as a data URL, its type by its extension.
fn data_url(name: &str, bytes: &[u8]) -> String {
    let mime = match name.rsplit('.').next() {
        Some("png") => "image/png",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        Some("bmp") => "image/bmp",
        _ => "image/jpeg",
    };
    format!("data:{mime};base64,{}", jackbird_core::base64_encode(bytes))
}

/// The pictures `.meta/`'s text names by reference (`jackbird-cover:<name>`), each once.
fn referenced(text: &str) -> Vec<String> {
    const MARK: &str = "\"jackbird-cover:";
    let mut names = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find(MARK) {
        rest = &rest[at + MARK.len()..];
        let Some(end) = rest.find('"') else { break };
        let name = rest[..end].to_string();
        if !names.contains(&name) {
            names.push(name);
        }
        rest = &rest[end..];
    }
    names
}

/// A folder of a server's machine closed there as its tab closes, as the page's source does
/// (`roots/close`); a refusal (someone who may not) is no matter.
pub fn close(on: &OnServer, token: Option<&str>) {
    if let Some(root) = &on.folder {
        let _ = call(&on.server, "roots/close", Send::Json(json!({ "root": root })), token);
    }
}

/// A file put into a folder of a server's machine at `path`, unless `keep` and one is there
/// already (left as it is, as the page's `copyIntoFolder`): whether it was written. Asked as the
/// root's other requests are: once more after its folder is opened again there.
pub fn put(on: &OnServer, token: Option<&str>, path: &str, bytes: Vec<u8>, keep: bool) -> Result<bool, Refused> {
    let mut asking = Asking {
        on,
        token,
        unauthorized: false,
        reopened: false,
    };
    if keep && asking.stat(path)?.is_some() {
        return Ok(false);
    }
    asking.write(path, bytes)?;
    Ok(true)
}

/// The pictures the songs name by reference, fetched into `folder` (each once).
fn fetch_covers(asking: &mut Asking, tracks: &[Listed], folder: &Path) {
    let mut seen = HashSet::new();
    for track in tracks {
        let Some(name) = track
            .inspection
            .metadata
            .as_ref()
            .and_then(|metadata| metadata.cover_data_url.as_deref())
            .and_then(|cover| cover.strip_prefix("jackbird-cover:"))
        else {
            continue;
        };
        if !seen.insert(name.to_string()) || unsafe_name(name) || folder.join(name).is_file() {
            continue;
        }
        let asked = format!("library/cover?{}&name={}", asking.on.at(&track.path), encode(name));
        if let Ok(bytes) = asking.call(&asked, Send::Get) {
            write_into(folder, name, &bytes);
        }
    }
}

pub(crate) fn unsafe_name(name: &str) -> bool {
    name.is_empty() || name.contains(['/', '\\']) || name.starts_with('.')
}

/// A file written whole into `folder` (made if missing), never half: written aside, then moved.
pub(crate) fn write_into(folder: &Path, name: &str, bytes: &[u8]) {
    if std::fs::create_dir_all(folder).is_err() {
        return;
    }
    let aside = folder.join(format!(".{name}.part"));
    if std::fs::write(&aside, bytes).is_ok() {
        let _ = std::fs::rename(&aside, folder.join(name));
    }
}

/// A song's address as a player streams it (`media`, as the page's `openMedia`), `grant` the
/// session's media token (an element, or Media3, sends no header).
pub fn media_url(on: &OnServer, path: &str, grant: Option<&str>) -> String {
    let grant = grant.map(|grant| format!("&t={}", encode(grant))).unwrap_or_default();
    format!("{}/api/{}{grant}", on.server, on.asked("media", path))
}

/// How a song's download goes, as it goes.
#[derive(Debug, PartialEq)]
pub enum Downloading<'a> {
    /// Its bytes are about to be written.
    Started {
        /// The file they are written to (moved to where it goes once all are).
        file: &'a Path,
        /// How many there are in all, when the server told it.
        length: Option<u64>,
    },
    /// So many of its bytes are in that file now.
    Wrote(u64),
}

/// A song of the root, downloaded from `media` to `to` (written aside first, then moved there),
/// `heard` told how it goes as it goes; the file's path, or why not.
pub fn download(
    on: &OnServer,
    token: Option<&str>,
    path: &str,
    to: &Path,
    heard: &mut dyn FnMut(Downloading),
) -> Result<PathBuf, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_connect(Some(std::time::Duration::from_secs(20)))
        .build()
        .into();
    let url = format!("{}/api/{}", on.server, on.asked("media", path));
    let mut asked = agent.get(&url);
    if let Some(token) = token {
        asked = asked.header("authorization", format!("Bearer {token}"));
    }
    let mut response = asked.call().map_err(|error| error.to_string())?;
    if !response.status().is_success() {
        let text = response.body_mut().read_to_string().unwrap_or_default();
        let message = serde_json::from_str::<Value>(&text)
            .ok()
            .and_then(|json| json["message"].as_str().map(String::from))
            .unwrap_or_else(|| response.status().to_string());
        return Err(message);
    }
    if let Some(folder) = to.parent() {
        std::fs::create_dir_all(folder).map_err(|error| error.to_string())?;
    }
    // Aside, its extension kept (a song played as it comes is known by it).
    let extension = to.extension().map(|extension| extension.to_string_lossy().into_owned());
    let aside =
        to.with_extension(extension.map_or_else(|| "part".to_string(), |extension| format!("part.{extension}")));
    let length = response
        .headers()
        .get("content-length")
        .and_then(|value| value.to_str().ok()?.parse::<u64>().ok());
    let mut file = std::fs::File::create(&aside).map_err(|error| error.to_string())?;
    heard(Downloading::Started { file: &aside, length });
    let mut body = response.body_mut().with_config().limit(u64::MAX).reader();
    let mut chunk = vec![0; 64 << 10];
    let mut written = 0u64;
    let copied = loop {
        let read = match body.read(&mut chunk) {
            Ok(0) => break file.flush(),
            Ok(read) => read,
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(error) => break Err(error),
        };
        if let Err(error) = file.write_all(&chunk[..read]) {
            break Err(error);
        }
        written += read as u64;
        heard(Downloading::Wrote(written));
    };
    drop(file);
    // Not left half there.
    let moved = copied.and_then(|()| std::fs::rename(&aside, to));
    if let Err(error) = moved {
        let _ = std::fs::remove_file(&aside);
        return Err(error.to_string());
    }
    Ok(to.to_path_buf())
}

#[cfg(test)]
mod tests;
