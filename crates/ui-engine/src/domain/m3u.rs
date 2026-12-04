//! Playlists as M3U / M3U8 files: their entries, resolved inside the root, and the text of one
//! jackbird writes. From `src/helpers/m3u.ts`.

use super::types::PlaylistEntry;
use std::collections::{HashMap, HashSet};

/// The folder a path is in ("" at the root).
pub fn folder_of(path: &str) -> &str {
    path.rfind('/').map_or("", |at| &path[..at])
}

/// A playlist's name: its file name without the extension.
pub fn playlist_name(path: &str) -> String {
    let name = path.rfind('/').map_or(path, |at| &path[at + 1..]);
    match name.rfind('.') {
        Some(dot) if dot > 0 => name[..dot].into(),
        _ => name.into(),
    }
}

/// Whether `text` starts with a URL's scheme (`[a-z][a-z0-9+.-]*:`, any case).
fn has_scheme(text: &str) -> bool {
    let mut chars = text.chars();
    if !chars.next().is_some_and(|c| c.is_ascii_alphabetic()) {
        return false;
    }
    for c in chars {
        if c == ':' {
            return true;
        }
        if !(c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-')) {
            return false;
        }
    }
    false
}

/// Whether `text` starts with a drive (`C:\` or `C:/`).
fn has_drive(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.len() >= 3 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && matches!(bytes[2], b'\\' | b'/')
}

/// A path in the root from one written relative to `folder`; none for an absolute path, a URL, or
/// one leaving the root.
pub fn resolve_path(folder: &str, written: &str) -> Option<String> {
    let path = written.trim().replace('\\', "/");
    if path.is_empty() || path.starts_with('/') || has_scheme(&path) {
        return None;
    }
    let mut parts: Vec<&str> = if folder.is_empty() {
        Vec::new()
    } else {
        folder.split('/').collect()
    };
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            _ => parts.push(part),
        }
    }
    (!parts.is_empty()).then(|| parts.join("/"))
}

/// `decodeURIComponent`: none for a malformed escape or bytes that are not UTF-8.
pub fn decode_uri_component(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        if bytes[at] == b'%' {
            let hex = std::str::from_utf8(bytes.get(at + 1..at + 3)?).ok()?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            at += 3;
        } else {
            out.push(bytes[at]);
            at += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// The root's files by name (without case), for `match_path`.
pub type FileIndex = HashMap<String, Vec<String>>;

/// Indexes the root's files by name (without case).
pub fn index_files(files: &[String]) -> FileIndex {
    let mut index: FileIndex = HashMap::new();
    for file in files {
        let name = file
            .rfind('/')
            .map_or(file.as_str(), |at| &file[at + 1..])
            .to_lowercase();
        index.entry(name).or_default().push(file.clone());
    }
    index
}

/// The file of the root a path written outside it stands for (absolute, a `file:` URL, leaving
/// the root): the longest tail of the path that is one of `files`, the same case before another.
pub fn match_path(written: &str, files: &FileIndex) -> Option<String> {
    let mut path = written.trim().to_string();
    if path.len() >= 5 && path[..5].eq_ignore_ascii_case("file:") {
        let rest = &path[5..];
        let rest = match rest.strip_prefix("//") {
            Some(host) => host.find('/').map_or("", |slash| &host[slash..]),
            None => rest,
        };
        path = decode_uri_component(rest)?;
    } else if has_scheme(&path) && !has_drive(&path) {
        return None;
    }
    let mut path = path.replace('\\', "/");
    let drive = path.strip_prefix('/').unwrap_or(&path);
    if has_drive(drive) {
        path = format!("/{}", &drive[3..]);
    }
    let parts: Vec<&str> = path
        .split('/')
        .filter(|part| !matches!(*part, "" | "." | ".."))
        .collect();
    let name = parts.last()?.to_lowercase();
    let mut best: Option<(&String, usize)> = None;
    for candidate in files.get(&name).into_iter().flatten() {
        let tail: Vec<&str> = candidate.split('/').collect();
        if tail.len() > parts.len() {
            continue;
        }
        let end = &parts[parts.len() - tail.len()..];
        if !end
            .iter()
            .zip(&tail)
            .all(|(part, one)| part.to_lowercase() == one.to_lowercase())
        {
            continue;
        }
        let score = tail.len() * 2 + usize::from(end.join("/") == *candidate);
        if best.is_none_or(|(_, top)| score > top) {
            best = Some((candidate, score));
        }
    }
    best.map(|(path, _)| path.clone())
}

/// `path` (in the root) as a playlist in `folder` writes it: relative, with forward slashes.
pub fn relative_path(folder: &str, path: &str) -> String {
    let from: Vec<&str> = if folder.is_empty() {
        Vec::new()
    } else {
        folder.split('/').collect()
    };
    let to: Vec<&str> = path.split('/').collect();
    let mut shared = 0;
    while shared < from.len() && shared + 1 < to.len() && from[shared] == to[shared] {
        shared += 1;
    }
    from[shared..]
        .iter()
        .map(|_| "..")
        .chain(to[shared..].iter().copied())
        .collect::<Vec<_>>()
        .join("/")
}

/// `#EXTINF:seconds…,title`: its seconds and its title.
fn extinf(line: &str) -> Option<(f64, String)> {
    if line.len() < 8 || !line[..8].eq_ignore_ascii_case("#EXTINF:") {
        return None;
    }
    let rest = line[8..].trim_start();
    let sign = usize::from(rest.starts_with('-'));
    let digits = rest[sign..]
        .find(|c: char| !c.is_ascii_digit())
        .map_or(rest.len(), |end| end + sign);
    if digits == sign {
        return None;
    }
    let mut end = digits;
    if rest[end..].starts_with('.') {
        let fraction = rest[end + 1..]
            .find(|c: char| !c.is_ascii_digit())
            .map_or(rest.len(), |at| at + end + 1);
        if fraction > end + 1 {
            end = fraction;
        }
    }
    let comma = rest[end..].find(',')? + end;
    Some((rest[..end].parse().ok()?, rest[comma + 1..].to_string()))
}

/// The entries of a playlist file's text, at `playlist_path` in the root. With `files` (the
/// root's), a path that is not one of them is read again as a URL, and one written outside the
/// root is looked for among them.
pub fn parse_m3u(text: &str, playlist_path: &str, files: &[String]) -> Vec<PlaylistEntry> {
    let folder = folder_of(playlist_path);
    let index = index_files(files);
    let known: HashSet<&str> = files.iter().map(String::as_str).collect();
    let locate = |written: &str| -> Option<String> {
        let direct = resolve_path(folder, written);
        if let Some(direct) = &direct {
            if known.is_empty() || known.contains(direct.as_str()) {
                return Some(direct.clone());
            }
            if has_escape(direct)
                && let Some(decoded) = decode_uri_component(direct)
                && known.contains(decoded.as_str())
            {
                return Some(decoded);
            }
        }
        match_path(written, &index).or(direct)
    };
    let mut entries = Vec::new();
    let (mut title, mut duration): (Option<String>, Option<f64>) = (None, None);
    let text = text.strip_prefix('\u{FEFF}').unwrap_or(text);
    for line in text.split("\r\n").flat_map(|line| line.split(['\n', '\r'])) {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.starts_with('#') {
            if let Some((seconds, name)) = extinf(trimmed) {
                let name = name.trim();
                title = (!name.is_empty()).then(|| name.to_string());
                duration = (seconds >= 0.0).then_some(seconds);
            }
            continue;
        }
        entries.push(PlaylistEntry {
            path: locate(trimmed),
            raw: trimmed.into(),
            title: title.take(),
            duration: duration.take(),
        });
    }
    entries
}

fn has_escape(text: &str) -> bool {
    text.as_bytes()
        .windows(3)
        .any(|three| three[0] == b'%' && three[1].is_ascii_hexdigit() && three[2].is_ascii_hexdigit())
}

/// The text of a playlist at `playlist_path` holding `entries`: `#EXTM3U`, then each one's
/// `#EXTINF` (length -1 unknown) and its path relative to the playlist's folder.
pub fn serialize_m3u(entries: &[PlaylistEntry], playlist_path: &str) -> String {
    let folder = folder_of(playlist_path);
    let mut lines = vec!["#EXTM3U".to_string()];
    for entry in entries {
        if entry.title.is_some() || entry.duration.is_some() {
            let seconds = (entry.duration.unwrap_or(-1.0) + 0.5).floor();
            lines.push(format!(
                "#EXTINF:{seconds},{}",
                entry.title.as_deref().unwrap_or_default()
            ));
        }
        lines.push(match &entry.path {
            Some(path) if !path.is_empty() => relative_path(folder, path),
            _ => entry.raw.clone(),
        });
    }
    format!("{}\n", lines.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As `m3u.test.ts` has it: the index JSON cannot carry.
    #[test]
    fn a_path_from_outside_the_root_by_its_longest_tail() {
        let names = [
            "Jazz/So What.mp3",
            "Rock/So What.mp3",
            "So What.mp3",
            "Jazz/Kind of Blue/01.mp3",
            "Jazz/café.mp3",
        ];
        let files = index_files(&names.map(String::from));
        let found = |written: &str| match_path(written, &files);
        assert_eq!(
            found("/home/me/Music/Jazz/So What.mp3").as_deref(),
            Some("Jazz/So What.mp3")
        );
        assert_eq!(found("/home/me/Music/So What.mp3").as_deref(), Some("So What.mp3"));
        assert_eq!(
            found("C:\\Users\\me\\Music\\Jazz\\Kind of Blue\\01.mp3").as_deref(),
            Some("Jazz/Kind of Blue/01.mp3")
        );
        assert_eq!(
            found("\\\\nas\\Music\\Rock\\So What.mp3").as_deref(),
            Some("Rock/So What.mp3")
        );
        assert_eq!(
            found("file:///C:/Music/Jazz/caf%C3%A9.mp3").as_deref(),
            Some("Jazz/café.mp3")
        );
        assert_eq!(
            found("file://localhost/home/me/Music/Jazz/So%20What.mp3").as_deref(),
            Some("Jazz/So What.mp3")
        );
        assert_eq!(
            found("../../Music/Jazz/So What.mp3").as_deref(),
            Some("Jazz/So What.mp3")
        );
        let cased = index_files(&["a/X.mp3", "A/x.mp3"].map(String::from));
        assert_eq!(match_path("/m/A/x.mp3", &cased).as_deref(), Some("A/x.mp3"));
        assert_eq!(found("http://example.com/Jazz/So What.mp3"), None);
        assert_eq!(found("file:///Jazz/%E0%A4%A.mp3"), None);
        assert_eq!(found("/home/me/Other.mp3"), None);
        assert_eq!(found("/"), None);
    }
}
