//! Each person's names (the owner, 2026-12-17: "el hecho de renombrar de cada usuario se guardaría
//! para cada usuario, y serviría por si lo quisiera exportar"): a song's place in the catalogue
//! (`songs.path`) is everyone's; renaming a song, or a folder of songs, gives it a place of one's
//! own (`names`), which one sees, lists and renames again, and no one else does. Who has none
//! sees the catalogue's.
//!
//! The playlists of the library (its `.m3u`, and one's own) list songs by id as they are kept
//! (`#JACKBIRD-SONG:<id>`), so they follow a song wherever anyone names it: written, their entries
//! are read as the writer names them; read, written as the reader names them.

use std::collections::HashMap;

use rusqlite::{OptionalExtension, params};

use super::*;

pub(crate) const SCHEMA: &str = "
create table if not exists names (
  person integer not null,
  song integer not null references songs(id) on delete cascade,
  path text not null,
  primary key (person, song)
);
create index if not exists names_by_path on names (person, path);
create table if not exists migrations (
  name text primary key,
  at integer not null
);
";

/// How a playlist keeps a song of the library: by id.
const SONG_LINE: &str = "#JACKBIRD-SONG:";

/// Whether a small file is a playlist (its entries kept by id).
pub(crate) fn is_playlist(path: &str) -> bool {
    let lower = path.to_lowercase();
    (lower.ends_with(".m3u") || lower.ends_with(".m3u8")) && !path.split('/').any(|part| part == ".meta")
}

/// The folder a path is in (`""` at the top).
pub(crate) fn folder_of(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(folder, _)| folder)
}

/// An entry of a playlist in `folder`, as a path from the top: `None` when it climbs out of it.
fn joined(folder: &str, entry: &str) -> Option<String> {
    let mut parts: Vec<&str> = folder.split('/').filter(|part| !part.is_empty()).collect();
    let floor = usize::from(parts.first().is_some_and(|first| first.starts_with('@')));
    for part in entry.split(['/', '\\']) {
        match part {
            "" | "." => {}
            ".." => {
                if parts.len() <= floor {
                    return None;
                }
                parts.pop();
            }
            part => parts.push(part),
        }
    }
    (parts.len() > floor).then(|| parts.join("/"))
}

/// `path` as a playlist in `folder` names it.
fn relative(folder: &str, path: &str) -> String {
    let from: Vec<&str> = folder.split('/').filter(|part| !part.is_empty()).collect();
    let to: Vec<&str> = path.split('/').collect();
    let common = from.iter().zip(&to).take_while(|(a, b)| a == b).count();
    let mut parts: Vec<&str> = vec![".."; from.len() - common];
    parts.extend(&to[common..]);
    parts.join("/")
}

impl Library {
    /// A person's names: their place for each song they renamed, by the song's id.
    pub(crate) fn names_of(&self, person: i64) -> HashMap<i64, String> {
        let db = self.db();
        let Ok(mut query) = db.prepare("select song, path from names where person = ?1") else {
            return HashMap::new();
        };
        query
            .query_map([person], |row| Ok((row.get(0)?, row.get(1)?)))
            .and_then(|rows| rows.collect())
            .unwrap_or_default()
    }

    /// Every song, each where `person` sees it (the catalogue's place for no one).
    pub(crate) fn songs_seen(&self, person: Option<i64>) -> Result<Vec<Song>, Error> {
        let mut songs = self.songs()?;
        let Some(person) = person else { return Ok(songs) };
        let names = self.names_of(person);
        if names.is_empty() {
            return Ok(songs);
        }
        for song in &mut songs {
            if let Some(path) = names.get(&song.id) {
                song.path = path.clone();
            }
        }
        songs.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(songs)
    }

    /// Where `person` sees the song at the catalogue's `path` (itself when they did not rename it).
    pub(crate) fn seen_path(&self, path: &str, person: Option<i64>) -> String {
        let Some(person) = person else { return path.to_owned() };
        self.db()
            .query_row(
                "select names.path from names join songs on songs.id = names.song where names.person = ?1 and songs.path = ?2",
                params![person, path],
                |row| row.get(0),
            )
            .optional()
            .ok()
            .flatten()
            .unwrap_or_else(|| path.to_owned())
    }

    /// The catalogue's place of the song `person` sees at `path`; `path` itself when it is none of
    /// their names (the catalogue's, a folder, a small file).
    pub fn resolve(&self, path: &str, person: Option<i64>) -> String {
        let Some(person) = person else { return path.to_owned() };
        self.db()
            .query_row(
                "select songs.path from names join songs on songs.id = names.song where names.person = ?1 and names.path = ?2 and songs.trashed is null",
                params![person, path],
                |row| row.get(0),
            )
            .optional()
            .ok()
            .flatten()
            .unwrap_or_else(|| path.to_owned())
    }

    /// The song `person` sees at `path`, if any.
    fn song_seen(&self, path: &str, person: Option<i64>) -> Option<Song> {
        let song = self.song(&self.resolve(path, person))?;
        (self.seen_path(&song.path, person) == path).then_some(song)
    }

    /// Renames, for `person`, the song at `from` or the songs under it: their names. Small files
    /// under it move too when `files` (they are everyone's: the shelf's owner's to move). `false`
    /// when `from` names no song of theirs (a small file, one's own folder: the caller's).
    pub fn rename_seen(&self, from: &str, to: &str, person: i64, files: bool) -> Result<bool, Error> {
        let (from, to) = (clean(from)?, clean(to)?);
        let seen = self.songs_seen(Some(person))?;
        let under = format!("{from}/");
        let moving: Vec<(i64, String)> = seen
            .iter()
            .filter_map(|song| {
                let rest = if song.path == from {
                    ""
                } else {
                    song.path.strip_prefix(&under)?
                };
                let to = if rest.is_empty() {
                    to.clone()
                } else {
                    format!("{to}/{rest}")
                };
                Some((song.id, to))
            })
            .collect();
        if moving.is_empty() {
            return Ok(false);
        }
        let ids: Vec<i64> = moving.iter().map(|(id, _)| *id).collect();
        let clash = moving.iter().find(|(_, to)| {
            seen.iter()
                .any(|song| !ids.contains(&song.id) && song.path.eq_ignore_ascii_case(to))
        });
        if let Some((_, to)) = clash {
            return Err(Error::Outside(format!("{to}: a song is there already")));
        }
        for (id, to) in &moving {
            let catalogue = self.song_by_id_any(*id).map(|song| song.path).unwrap_or_default();
            let db = self.db();
            if *to == catalogue {
                db.execute("delete from names where person = ?1 and song = ?2", params![person, id])
            } else {
                db.execute(
                    "insert into names (person, song, path) values (?1, ?2, ?3)
                     on conflict (person, song) do update set path = excluded.path",
                    params![person, id, to],
                )
            }
            .map_err(store_error)?;
        }
        if files {
            match self.files.rename(&from, &to) {
                Ok(()) | Err(Error::NotFound(_)) => {}
                Err(error) => return Err(error),
            }
        }
        Ok(true)
    }

    /// Moves to the trash what `person` sees at `path`: a song or a folder of songs (F4); or deletes
    /// a small file.
    pub fn delete_seen(&self, path: &str, by: &str, person: Option<i64>) -> Result<(), Error> {
        let path = clean(path)?;
        let under = format!("{path}/");
        let ids: Vec<i64> = self
            .songs_seen(person)?
            .into_iter()
            .filter(|song| song.path == path || song.path.starts_with(&under))
            .map(|song| song.id)
            .collect();
        for id in &ids {
            self.db()
                .execute(
                    "update songs set trashed = ?2, trashed_by = ?3 where id = ?1 and trashed is null",
                    params![id, now() as i64, by],
                )
                .map_err(store_error)?;
        }
        match self.files.delete(&path) {
            Err(Error::NotFound(_)) if !ids.is_empty() => Ok(()),
            other => other,
        }
    }

    /// Gives `person` the song `id` (at the catalogue's `place`) by the name `wanted`, or the first
    /// free one like it among theirs; none kept when it is the catalogue's. The name given.
    pub(crate) fn name_for(&self, person: i64, id: i64, wanted: &str, place: &str) -> Result<String, Error> {
        if wanted == place {
            return Ok(place.to_owned());
        }
        let taken: std::collections::HashSet<String> = self
            .songs_seen(Some(person))?
            .into_iter()
            .filter(|song| song.id != id)
            .map(|song| song.path.to_lowercase())
            .collect();
        let (stem, extension) = wanted.rsplit_once('.').unwrap_or((wanted, ""));
        let name = std::iter::once(wanted.to_owned())
            .chain((2..).map(|n| format!("{stem} ({n}).{extension}")))
            .find(|name| !taken.contains(&name.to_lowercase()))
            .unwrap_or_default();
        if name != place {
            self.db()
                .execute(
                    "insert into names (person, song, path) values (?1, ?2, ?3)
                     on conflict (person, song) do update set path = excluded.path",
                    params![person, id, name],
                )
                .map_err(store_error)?;
        }
        Ok(name)
    }

    fn song_by_id_any(&self, id: i64) -> Option<Song> {
        self.db()
            .query_row(&format!("{SONG} where id = ?1"), [id], song_of)
            .optional()
            .ok()
            .flatten()
    }

    // -----------------------------------------------------------------------------------------
    // Playlists by id.

    /// A playlist's text as kept: each entry that names a song `person` sees, by its id; the rest
    /// (a song not in the library, a line of its own) as it was. `folder` is the one its entries
    /// start from (the playlist's own).
    pub(crate) fn playlist_kept(&self, folder: &str, bytes: &[u8], person: Option<i64>) -> Vec<u8> {
        let text = String::from_utf8_lossy(bytes);
        let mut out = String::new();
        for line in text.lines() {
            let entry = line.trim();
            let song = (!entry.is_empty() && !entry.starts_with('#'))
                .then(|| joined(folder, entry))
                .flatten()
                .and_then(|path| self.song_seen(&path, person));
            match song {
                Some(song) => out.push_str(&format!("{SONG_LINE}{}", song.id)),
                None => out.push_str(line),
            }
            out.push('\n');
        }
        out.into_bytes()
    }

    /// A playlist's text as `person` reads it: each song kept by id where they see it, from
    /// `folder`; a song gone is left out.
    pub(crate) fn playlist_read(&self, folder: &str, bytes: &[u8], person: Option<i64>) -> Vec<u8> {
        let text = String::from_utf8_lossy(bytes);
        if !text.contains(SONG_LINE) {
            return bytes.to_vec();
        }
        let names = person.map(|person| self.names_of(person)).unwrap_or_default();
        let mut out = String::new();
        let mut info: Option<&str> = None;
        for line in text.lines() {
            if line.starts_with("#EXTINF") {
                info = Some(line);
                continue;
            }
            let entry = match line
                .strip_prefix(SONG_LINE)
                .and_then(|id| id.trim().parse::<i64>().ok())
            {
                Some(id) => match self.song_by_id_any(id) {
                    Some(song) => relative(folder, names.get(&id).unwrap_or(&song.path)),
                    None => {
                        info = None;
                        continue;
                    }
                },
                None => line.to_owned(),
            };
            if let Some(info) = info.take() {
                out.push_str(info);
                out.push('\n');
            }
            out.push_str(&entry);
            out.push('\n');
        }
        out.into_bytes()
    }
}

#[cfg(test)]
mod paths {
    use super::{joined, relative};

    #[test]
    fn entries_join_and_come_back() {
        assert_eq!(joined("@1/Music", "../A/x.mp3").as_deref(), Some("@1/A/x.mp3"));
        assert_eq!(joined("@1/Music", "x.mp3").as_deref(), Some("@1/Music/x.mp3"));
        assert_eq!(joined("@1", "../x.mp3"), None);
        assert_eq!(joined("Music", "../x.mp3").as_deref(), Some("x.mp3"));
        assert_eq!(relative("@1/Music", "@1/A/x.mp3"), "../A/x.mp3");
        assert_eq!(relative("@1/Music", "@1/Music/x.mp3"), "x.mp3");
        assert_eq!(relative("", "A/x.mp3"), "A/x.mp3");
    }
}
