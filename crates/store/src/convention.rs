//! The catalogue's own place for a song: a convention, the same for everyone (the owner,
//! 2026-12-17: "usaría internamente siempre una convención"), worked out from its tags:
//!
//! `%album_artist | artist%/(%year% - )%album%/(%disc%-)(%track% - )%title%.<format>`
//!
//! the owner's `%album_artist | artist%/%year% - %album%/(%disc%-)%track% - %title%`, with the
//! year and the track left out when there is none; the disc only for an album of more than one;
//! "Unknown artist", "Unknown album" and the file's own name standing in for what is missing.
//! Each one's names (`names.rs`) are over it: an import's place is the importer's name, and the
//! catalogue's is the convention's (`conventional` moves a library from before over, once).

use std::collections::{HashMap, HashSet};

use rusqlite::params;

use super::*;

/// The convention, as a naming pattern (`jackbird_pattern`).
pub const CONVENTION: &str = "%album_artist | artist%/(%year% - )%album%/(%disc%-)(%track% - )%title%";

/// What a field's value may hold in a name: no folder breaks, nothing a file system refuses.
fn safe(text: &str) -> String {
    let cleaned: String = text
        .chars()
        .map(|c| {
            if c.is_control() || "/\\:*?\"<>|".contains(c) {
                '_'
            } else {
                c
            }
        })
        .take(100)
        .collect();
    cleaned.trim().trim_end_matches(['.', ' ']).trim().to_owned()
}

/// The number at the start of a tag ("3/12" gives 3).
fn number(tag: &str) -> Option<u32> {
    let digits: String = tag.trim().chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok()
}

/// The total of a tag ("1/2" gives 2).
fn total(tag: &str) -> Option<u32> {
    number(tag.split_once('/')?.1)
}

/// The key a song's album is known by, for its discs: the artist the convention names it under
/// and its title.
fn album_key(fields: &FieldsJson) -> (String, String) {
    let artist = if fields.album_artist.trim().is_empty() {
        &fields.artist
    } else {
        &fields.album_artist
    };
    (artist.trim().to_lowercase(), fields.album.trim().to_lowercase())
}

/// A song's place by the convention, within its shelf (no prefix): `stem` stands in for a missing
/// title (the file's own name), `many_discs` says whether its album has more than one.
pub fn conventional_path(fields: &FieldsJson, format: &str, stem: &str, many_discs: bool) -> String {
    let disc = number(&fields.disc).filter(|_| many_discs || total(&fields.disc).is_some_and(|all| all > 1));
    let named = jackbird_pattern::fill(CONVENTION, |word| {
        Some(match word {
            "album_artist" => safe(&fields.album_artist),
            "artist" => Some(safe(&fields.artist))
                .filter(|artist| !artist.is_empty())
                .unwrap_or_else(|| "Unknown artist".into()),
            "year" => number(&fields.year).map_or(String::new(), |year| year.to_string()),
            "album" => Some(safe(&fields.album))
                .filter(|album| !album.is_empty())
                .unwrap_or_else(|| "Unknown album".into()),
            "disc" => disc.map_or(String::new(), |disc| disc.to_string()),
            "track" => number(&fields.track).map_or(String::new(), |track| format!("{track:02}")),
            "title" => Some(safe(&fields.title))
                .filter(|title| !title.is_empty())
                .unwrap_or_else(|| safe(stem)),
            _ => return None,
        })
    });
    let named: Vec<String> = named
        .split('/')
        .map(|part| {
            let part = part.trim().trim_end_matches('.').trim();
            if part.is_empty() {
                "_".to_owned()
            } else {
                part.to_owned()
            }
        })
        .collect();
    format!("{}.{format}", named.join("/"))
}

/// A path's file name without its extension.
fn stem_of(path: &str) -> String {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.rsplit_once('.').map_or(name, |(stem, _)| stem).to_owned()
}

impl Library {
    /// Where the convention puts a song with these fields on the shelf `path` is on (or on none):
    /// a free place, `(2)` and on after its name when it is taken.
    pub(crate) fn conventional_place(&self, path: &str, fields: &FieldsJson, format: &str) -> String {
        let shelf = on_shelf(path).map(|(shelf, _)| shelf);
        let prefix = shelf.map_or(String::new(), |shelf| shelf_path(shelf, "") + "/");
        // An album of more than one disc: another song of it on the shelf with another disc.
        let key = album_key(fields);
        let disc = number(&fields.disc);
        let many = disc.is_some()
            && self.songs().unwrap_or_default().iter().any(|song| {
                song.path.starts_with(&prefix) && {
                    let other = song.fields();
                    album_key(&other) == key && number(&other.disc).is_some_and(|one| Some(one) != disc)
                }
            });
        let wanted = format!("{prefix}{}", conventional_path(fields, format, &stem_of(path), many));
        self.free_path(&wanted)
    }

    /// Moves a library from before the convention over to it, once: each song to its place by
    /// the convention, and its place as it was kept as the name of the shelf's owner (who put it
    /// there), so no one sees anything move but those who look at someone's music. Its playlists
    /// are kept by id first, so they follow. How many songs moved.
    pub fn conventional(&self) -> Result<usize, Error> {
        let done: bool = self
            .db()
            .query_row(
                "select count(*) > 0 from migrations where name = 'convention'",
                [],
                |row| row.get(0),
            )
            .map_err(store_error)?;
        if done {
            return Ok(0);
        }
        // The playlists by id, while the paths in them are still the songs'.
        for entry in self.files.walk()? {
            if !entry.stat.folder && names::is_playlist(&entry.path) {
                let bytes = self.files.read(&entry.path)?;
                let kept = self.playlist_kept(names::folder_of(&entry.path), &bytes, None);
                if kept != bytes {
                    self.files.write(&entry.path, &kept)?;
                }
            }
        }
        let own: Vec<(i64, String, Vec<u8>)> = {
            let db = self.db();
            let mut query = db
                .prepare("select person, path, bytes from own_files")
                .map_err(store_error)?;
            query
                .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
                .and_then(|rows| rows.collect::<Result<_, _>>())
                .map_err(store_error)?
        };
        for (person, path, bytes) in own {
            if !names::is_playlist(&path) {
                continue;
            }
            let kept = self.playlist_kept(&shelf_path(person, OWN), &bytes, None);
            if kept != bytes {
                self.db()
                    .execute(
                        "update own_files set bytes = ?3 where person = ?1 and path = ?2",
                        params![person, path, kept],
                    )
                    .map_err(store_error)?;
            }
        }
        // Each album's discs, by shelf.
        let songs = self.songs()?;
        let mut discs: HashMap<(i64, (String, String)), HashSet<u32>> = HashMap::new();
        for song in &songs {
            let Some((shelf, _)) = on_shelf(&song.path) else {
                continue;
            };
            let fields = song.fields();
            if let Some(disc) = number(&fields.disc) {
                discs.entry((shelf, album_key(&fields))).or_default().insert(disc);
            }
        }
        let mut moved = 0;
        for song in &songs {
            let Some((shelf, inner)) = on_shelf(&song.path) else {
                continue;
            };
            let fields = song.fields();
            let many = discs.get(&(shelf, album_key(&fields))).is_some_and(|all| all.len() > 1);
            let wanted = shelf_path(shelf, &conventional_path(&fields, &song.format, &stem_of(inner), many));
            if wanted == song.path {
                continue;
            }
            let place = self.free_path(&wanted);
            let db = self.db();
            db.execute(
                "insert or ignore into names (person, song, path) values (?1, ?2, ?3)",
                params![shelf, song.id, song.path],
            )
            .map_err(store_error)?;
            db.execute("update songs set path = ?2 where id = ?1", params![song.id, place])
                .map_err(store_error)?;
            moved += 1;
        }
        self.db()
            .execute(
                "insert into migrations (name, at) values ('convention', ?1)",
                [now() as i64],
            )
            .map_err(store_error)?;
        Ok(moved)
    }
}

#[cfg(test)]
mod paths {
    use super::*;

    fn fields(
        artist: &str,
        album_artist: &str,
        year: &str,
        album: &str,
        disc: &str,
        track: &str,
        title: &str,
    ) -> FieldsJson {
        FieldsJson {
            artist: artist.into(),
            album_artist: album_artist.into(),
            year: year.into(),
            album: album.into(),
            disc: disc.into(),
            track: track.into(),
            title: title.into(),
            ..FieldsJson::default()
        }
    }

    #[test]
    fn the_convention() {
        let full = fields("Ana", "", "1999-05-01", "Road", "2/2", "3/12", "Night");
        assert_eq!(
            conventional_path(&full, "flac", "x", false),
            "Ana/1999 - Road/2-03 - Night.flac"
        );
        let various = fields("Ana", "Various", "", "Hits: Vol/2", "1", "", "Night?");
        assert_eq!(
            conventional_path(&various, "mp3", "x", false),
            "Various/Hits_ Vol_2/Night_.mp3"
        );
        assert_eq!(
            conventional_path(&various, "mp3", "x", true),
            "Various/Hits_ Vol_2/1-Night_.mp3"
        );
        let bare = fields("", "", "", "", "", "", "");
        assert_eq!(
            conventional_path(&bare, "mp3", "01 track", false),
            "Unknown artist/Unknown album/01 track.mp3"
        );
    }
}
