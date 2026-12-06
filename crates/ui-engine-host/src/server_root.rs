//! A server's library as a root, asked natively (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md,
//! P6 step 5): the effects of a root whose music is on a server (one's own, or someone's shared
//! with one: its shelf) run here against the service's `library/…` API, as
//! `src/lib/sources/service.ts`'s `librarySource` runs them in a browser. Every song is listed at
//! once (`library/tracks`) and its pictures fetched into the covers' folder the embedder names;
//! a small file (a playlist, `.meta/`) is written with the size and date it was read at, so one
//! changed since is refused (`stale`), as the page's client does. A song is played from its bytes:
//! [`download`] writes them to a file.

use crate::library::META_FILE;
use crate::service::{Refused, Send, call, clean};
use jackbird_api::cover_of;
use jackbird_ui_engine::domain::playlists::decode_playlist;
use jackbird_ui_engine::library::{Effect, FileText, Inspection, Listed, Outcome, WalkedFile};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// A root whose music is on a server.
#[derive(Clone, Debug)]
pub struct OnServer {
    /// The server's address.
    pub server: String,
    /// Someone's music shared with one (their id); none, one's own.
    pub shelf: Option<u64>,
    /// The size and date each small file was read at (written back with them).
    seen: Arc<Mutex<HashMap<String, (u64, u64)>>>,
}

impl OnServer {
    /// The music on `server`: one's own, or `shelf`'s.
    pub fn new(server: &str, shelf: Option<u64>) -> OnServer {
        OnServer {
            server: clean(server).to_string(),
            shelf,
            seen: Arc::default(),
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
}

impl Asking<'_> {
    fn call(&mut self, path: &str, send: Send) -> Result<Vec<u8>, Refused> {
        let answer = call(&self.on.server, path, send, self.token);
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
        let found: Option<Stat> = self.json(&format!("library/stat?{}", self.on.at(path)), Send::Get)?;
        if let Some(found) = &found
            && let Ok(mut seen) = self.on.seen.lock()
        {
            seen.insert(path.to_string(), (found.size, found.mtime));
        }
        Ok(found)
    }

    fn read(&mut self, path: &str) -> Result<Vec<u8>, Refused> {
        let bytes = self.call(&format!("library/read?{}", self.on.at(path)), Send::Get)?;
        let _ = self.stat(path);
        Ok(bytes)
    }

    /// A small file written, unless it changed since it was read (`stale`).
    fn write(&mut self, path: &str, bytes: Vec<u8>) -> Result<(), Refused> {
        let read = self.on.seen.lock().ok().and_then(|seen| seen.get(path).copied());
        let version = read.map_or(String::new(), |(size, mtime)| format!("&size={size}&mtime={mtime}"));
        self.call(
            &format!("library/write?{}{version}", self.on.at(path)),
            Send::Bytes(bytes),
        )?;
        let _ = self.stat(path);
        Ok(())
    }

    fn delete(&mut self, path: &str) -> Result<(), Refused> {
        self.call(&format!("library/delete?{}", self.on.at(path)), Send::Json(json!({})))?;
        Ok(())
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
    };
    let outcome = run(&mut asking, effect, covers);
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

fn unsafe_name(name: &str) -> bool {
    name.is_empty() || name.contains(['/', '\\']) || name.starts_with('.')
}

/// A file written whole into `folder` (made if missing), never half: written aside, then moved.
fn write_into(folder: &Path, name: &str, bytes: &[u8]) {
    if std::fs::create_dir_all(folder).is_err() {
        return;
    }
    let aside = folder.join(format!(".{name}.part"));
    if std::fs::write(&aside, bytes).is_ok() {
        let _ = std::fs::rename(&aside, folder.join(name));
    }
}

/// A song's bytes as the server plays them (`library/media`), written to `to` (aside, then
/// moved): the player opens it.
pub fn download(on: &OnServer, token: Option<&str>, path: &str, to: &Path) -> Result<PathBuf, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_connect(Some(std::time::Duration::from_secs(20)))
        .build()
        .into();
    let url = format!("{}/api/library/media?{}", on.server, on.at(path));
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
    let aside = to.with_extension("part");
    let mut file = std::fs::File::create(&aside).map_err(|error| error.to_string())?;
    std::io::copy(&mut response.body_mut().as_reader(), &mut file).map_err(|error| error.to_string())?;
    file.flush().map_err(|error| error.to_string())?;
    drop(file);
    std::fs::rename(&aside, to).map_err(|error| error.to_string())?;
    Ok(to.to_path_buf())
}

#[cfg(test)]
mod tests;
