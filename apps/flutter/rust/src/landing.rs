//! Songs landing in a folder (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, P6 step 4), as
//! `src/lib/dropping.ts` lands them in a browser: files dropped from the system read for the drop's
//! dialog (their tags, each kept under a handle), and a song written where the engine says
//! (`CopyIn`), from a file dropped or from another open folder ("Copy to…"), with the tags and the
//! cover it lands with written over what the file holds (the same bytes when they are its own).

use jackbird_api::{Metadata, cover_name, cover_ref, edit_for, metadata_of};
use jackbird_core::Root;
use jackbird_tags::{Cover, CoverEdit};
use jackbird_ui_engine::domain::formats::is_audio_file;
use jackbird_ui_engine::domain::js::base64_encode;
use jackbird_ui_engine::domain::types::TrackMetadata;
use jackbird_ui_engine::library::{CopyResult, DroppedSong, Outcome};
use std::path::{Path, PathBuf};

/// A file dropped, with its path in what was dropped (folders walked).
pub(crate) fn files_of(path: &Path, shown: &str, found: &mut Vec<(PathBuf, String)>) {
    if path.is_dir() {
        let Ok(entries) = std::fs::read_dir(path) else { return };
        let mut entries: Vec<_> = entries.flatten().map(|entry| entry.path()).collect();
        entries.sort();
        for entry in entries {
            let name = entry
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            // Hidden files (a folder's `.meta/`, `.DS_Store`) are not what was meant.
            if !name.starts_with('.') {
                files_of(&entry, &format!("{shown}/{name}"), found);
            }
        }
    } else if path.is_file() {
        found.push((path.to_path_buf(), shown.to_string()));
    }
}

/// The tags of a file of this device, its cover as a data URL.
fn tags_of(path: &Path) -> Option<(Metadata, u64)> {
    let root = Root::open(path.parent()?).ok()?;
    let name = path.file_name()?.to_string_lossy().into_owned();
    let tagged = jackbird_core::read_tags(&root, &name).ok()?;
    let (fields, cover) = tagged.tags;
    let url = cover.map(|cover| format!("data:{};base64,{}", cover.mime, base64_encode(&cover.data)));
    Some((metadata_of(fields, url), tagged.stat.size))
}

/// The engine's shape of the tags, from the interface's (the same JSON).
fn engine_of(metadata: &Metadata) -> Option<TrackMetadata> {
    serde_json::to_value(metadata)
        .ok()
        .and_then(|value| serde_json::from_value(value).ok())
}

fn ours_of(metadata: &TrackMetadata) -> Option<Metadata> {
    serde_json::to_value(metadata)
        .ok()
        .and_then(|value| serde_json::from_value(value).ok())
}

/// Files dropped, read: each song with its handle (`drop-N`, from `first`), and how many were left
/// out (not songs, or not read).
pub fn read_dropped(paths: &[String], first: u64) -> (Vec<(String, PathBuf)>, Vec<DroppedSong>, u32) {
    let mut found = Vec::new();
    for path in paths {
        let path = Path::new(path);
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        files_of(path, &name, &mut found);
    }
    let mut handles = Vec::new();
    let mut songs = Vec::new();
    let mut left_out = 0;
    for (path, from) in found {
        let read = is_audio_file(&from)
            .then(|| tags_of(&path))
            .flatten()
            .and_then(|(metadata, size)| Some((engine_of(&metadata)?, size)));
        let Some((read, size)) = read else {
            left_out += 1;
            continue;
        };
        let handle = format!("drop-{}", first + handles.len() as u64);
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        handles.push((handle.clone(), path));
        songs.push(DroppedSong {
            handle,
            name,
            size: size as f64,
            from,
            read,
        });
    }
    (handles, songs, left_out)
}

pub(crate) fn copied(result: CopyResult, why: impl Into<String>) -> Outcome {
    Outcome::Copied {
        result,
        why: why.into(),
    }
}

/// Where a song landing comes from: a file dropped (or a server's song, downloaded), or a song of
/// an open folder (a phone's too).
pub enum Source {
    Path(PathBuf),
    In(Root, String),
}

/// Where a song lands: a folder of this device (a phone's too), one's own music on a server (its
/// address), or a folder of a server's machine (its tab).
pub enum LandsIn {
    Folder(Root),
    Library(String),
    ServerFolder(String),
    /// An iPod's tab (its root), its songs staged in a folder of this computer.
    Ipod(String, Root),
}

/// A song from `source` written at `path` in `target`, with `tags` (and their cover) over its own.
/// `covers`: where a cover held by reference (`jackbird-cover:<name>`) may be found.
pub fn land(source: &Source, target: &Root, path: &str, tags: &TrackMetadata, covers: &[PathBuf]) -> Outcome {
    let read = match source {
        Source::Path(file) => std::fs::read(file).map_err(|error| error.to_string()),
        Source::In(root, song) => root.read(song).map_err(|error| error.to_string()),
    };
    let bytes = match read {
        Ok(bytes) => bytes,
        Err(error) => return copied(CopyResult::Failed, error.to_string()),
    };
    if let Err(error) = target.write(path, &bytes) {
        return copied(CopyResult::Failed, error.to_string());
    }
    match retag(target, path, tags, covers) {
        Ok(()) => copied(CopyResult::Added, ""),
        Err(why) => {
            // Not left half done.
            let _ = target.delete(path);
            copied(CopyResult::Failed, why)
        }
    }
}

/// A song landing on a server's tab: written with its tags into `aside` (a folder of its own),
/// then given to `send` as that file (uploaded, or written into the server's folder).
pub fn land_aside(
    source: &Source,
    aside: &Path,
    path: &str,
    tags: &TrackMetadata,
    covers: &[PathBuf],
    send: impl FnOnce(&Path) -> Outcome,
) -> Outcome {
    let name = path.rsplit('/').next().unwrap_or(path);
    let folder = std::fs::create_dir_all(aside)
        .map_err(|error| error.to_string())
        .and_then(|()| Root::open(aside).map_err(|error| error.to_string()));
    let folder = match folder {
        Ok(folder) => folder,
        Err(why) => return copied(CopyResult::Failed, why),
    };
    match land(source, &folder, name, tags, covers) {
        Outcome::Copied {
            result: CopyResult::Added,
            ..
        } => send(&aside.join(name)),
        other => other,
    }
}

/// A song of a folder a server has open (its path there, `folder`), copied by that server into
/// one's own music on it (`library/copy-in`, the owner, 2026-12-20: "la copia a mi carpeta no
/// debería pasar por la aplicación"): what is asked, the song's bytes never coming here. A cover
/// held by reference is sent as the picture; one not found leaves the file's.
pub fn copy_in_body(
    folder: &str,
    song: &str,
    path: &str,
    tags: &TrackMetadata,
    covers: &[PathBuf],
) -> Option<serde_json::Value> {
    let mut tags = ours_of(tags)?;
    if let Some(name) = tags
        .cover_data_url
        .as_deref()
        .and_then(|now| now.strip_prefix("jackbird-cover:"))
    {
        tags.cover_data_url =
            kept_cover(name, covers).map(|cover| format!("data:{};base64,{}", cover.mime, base64_encode(&cover.data)));
    }
    Some(serde_json::json!({ "root": folder, "path": song, "to": path, "tags": tags }))
}

/// What the server answered a song copied in (as an upload's: `{result, why?}`), as it landed.
pub fn copied_in(answer: &serde_json::Value) -> Outcome {
    match answer["result"].as_str() {
        Some("added" | "suggested") => copied(CopyResult::Added, ""),
        Some("existing") => copied(CopyResult::Existing, ""),
        _ => copied(CopyResult::Failed, answer["why"].as_str().unwrap_or_default()),
    }
}

/// The tags a song lands with written into it, unless they are the file's already.
fn retag(target: &Root, path: &str, tags: &TrackMetadata, covers: &[PathBuf]) -> Result<(), String> {
    let tagged = jackbird_core::read_tags(target, path).map_err(|error| error.to_string())?;
    let (fields, cover) = tagged.tags;
    // The file's cover, by the name a library holds it under.
    let held = cover.as_ref().map(|cover| cover_ref(&cover_name(cover)));
    let before = metadata_of(fields, held.clone());
    let mut after = ours_of(tags).ok_or("the tags could not be read")?;
    // A listing with no cover leaves the file's as it is.
    if after.cover_data_url.is_none() {
        after.cover_data_url.clone_from(&held);
    }
    let by_reference = after
        .cover_data_url
        .as_deref()
        .filter(|now| held.as_deref() != Some(*now))
        .and_then(|now| now.strip_prefix("jackbird-cover:"))
        .map(|name| kept_cover(name, covers).ok_or("the cover could not be found"))
        .transpose()?;
    let unchanged = serde_json::to_value(&before).ok() == serde_json::to_value(&after).ok();
    if unchanged {
        return Ok(());
    }
    let mut edit = edit_for(&before, after);
    // A data URL is the picture itself (`edit_for`); a reference is a picture kept by name.
    if let Some(cover) = by_reference {
        edit.cover = CoverEdit::Set(cover);
    }
    jackbird_core::save(target, path, &edit)
        .map(|_| ())
        .map_err(|error| error.to_string())
}

/// A cover kept by name in one of `covers`' folders.
fn kept_cover(name: &str, covers: &[PathBuf]) -> Option<Cover> {
    if name.contains(['/', '\\']) || name.starts_with('.') {
        return None;
    }
    let data = covers.iter().find_map(|folder| std::fs::read(folder.join(name)).ok())?;
    let mime = match name.rsplit('.').next() {
        Some("png") => "image/png",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        _ => "image/jpeg",
    };
    Some(Cover {
        data,
        mime: mime.into(),
    })
}

#[cfg(test)]
mod tests;
