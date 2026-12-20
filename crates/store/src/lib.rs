//! jackbird's family library (F1, RECORD/2026-08-11.musikmatch-rust-migration.WIP.md, 2026-11-09
//! 13:46): one shared library, kept by the service in a store of its own.
//!
//! - **Blobs**: each song is the file as it was imported, whole and never changed, named by the
//!   SHA-256 of its audio region (`blobs/ab/cd/<sha256>.<mp3|flac>`). The same audio imported again
//!   is not stored twice.
//! - **Layers**: the file's own tags (read once, kept in the catalogue) and the family's (what
//!   editors set, field by field, covers as blobs of their own in `covers/`). What everyone sees
//!   is the family's over the file's. A save writes the family's layer; no file is rewritten.
//! - **Out**: a song leaves (playback, downloads) as `jackbird_tags::write_head` of its head with
//!   the family's layer, then the blob from the end of its tags on (`Outgoing`).
//! - **A root**: to the interface the library is a folder like any other (walk, list, stat, inspect,
//!   save, rename, delete, small files): its songs sit at the paths they were imported with, under
//!   the import's name; renaming moves a song in the catalogue, deleting takes it out of it (its
//!   blob stays, for F4's trash). The interface's small files (`.meta/`, playlists) are kept in
//!   `files/`.
//! - **Importing** copies (a folder of the machine) or moves (an upload, already in `tmp/`) a file
//!   in; the same audio with other tags is kept beside the song as a suggestion, until F3.
//!
//! - **Analysed**: each blob's analysis (tempo, key, loudness), kept by its name (`analysed`).
//!
//! Like `jackbird-core`, it touches the file system (`AGENTS.md`); it adds SQLite
//! (`catalogue.db`, in the library's folder, so the folder is the whole library).

use std::collections::HashMap;
use std::fs;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use jackbird_core::{Entry, Error, Inspection, Root, Stat, examine, head_of, layout_by};
use jackbird_tags::{Cover, CoverEdit, Edit, Fields};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

mod analysed;
mod convention;
mod flatten;
mod keyed;
mod names;
mod own;
mod safety;
#[cfg(test)]
mod tests;

pub use analysed::ToAnalyse;
pub use convention::{CONVENTION, conventional_path};
pub use own::{FAVOURITES, Layers, OWN, RECENT, Scope, Shares, Viewer, is_own};
pub use safety::{Exported, Saved, Stale, TrashedSong, keep_backups, today};

/// The formats the library keeps (MPEG-4 audio since RECORD/2026-11-28.aac-m4a.WIP.md, A5).
pub const AUDIO: [&str; 3] = ["mp3", "flac", "m4a"];

/// The MIME type a song of this format (its `format`: `mp3`, `flac`, `m4a`) is served as.
pub fn mime_of(format: &str) -> &'static str {
    match format {
        "flac" => "audio/flac",
        "m4a" => "audio/mp4",
        _ => "audio/mpeg",
    }
}

/// Whether a path names a song (by its extension).
pub fn is_audio(path: &str) -> bool {
    path.rsplit_once('.')
        .is_some_and(|(_, extension)| AUDIO.contains(&extension.to_ascii_lowercase().as_str()))
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as u64)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn store_error(error: rusqlite::Error) -> Error {
    Error::Io(format!("the library's catalogue: {error}"))
}

/// The fields, as the catalogue keeps them. The disc, the album artist and the compilation came
/// later: a song imported before them has them empty (`serde(default)`).
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct FieldsJson {
    /// The title.
    pub title: String,
    /// The artist.
    pub artist: String,
    /// The album.
    pub album: String,
    /// The year.
    pub year: String,
    /// The genre.
    pub genre: String,
    /// The track number.
    pub track: String,
    /// The disc number.
    #[serde(default)]
    pub disc: String,
    /// The album's artist.
    #[serde(default)]
    pub album_artist: String,
    /// Part of a compilation (`1`), or empty.
    #[serde(default)]
    pub compilation: String,
    /// Who wrote the music.
    #[serde(default)]
    pub composer: String,
    /// The comment.
    #[serde(default)]
    pub comment: String,
    /// The lyrics.
    #[serde(default)]
    pub lyrics: String,
    /// Beats per minute.
    #[serde(default)]
    pub bpm: String,
    /// The musical key, as the file's tags write it (`Am`, `8A`): read since 2026-12-20
    /// (RECORD/2026-12-15.song-classification.WIP.md, 2e), filled once for the songs before
    /// (`keys_and_styles`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub key: String,
    /// The styles, several joined by `; `: read since 2026-12-20, as the key.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub style: String,
    /// An id (MusicBrainz', Discogs', jackbird's own: `jackbird_tags::Field`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub mb_album_id: String,
    /// An id (MusicBrainz', Discogs', jackbird's own: `jackbird_tags::Field`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub mb_release_group_id: String,
    /// An id (MusicBrainz', Discogs', jackbird's own: `jackbird_tags::Field`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub mb_album_artist_id: String,
    /// An id (MusicBrainz', Discogs', jackbird's own: `jackbird_tags::Field`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub mb_release_track_id: String,
    /// An id (MusicBrainz', Discogs', jackbird's own: `jackbird_tags::Field`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub mb_recording_id: String,
    /// An id (MusicBrainz', Discogs', jackbird's own: `jackbird_tags::Field`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub discogs_release_id: String,
    /// An id (MusicBrainz', Discogs', jackbird's own: `jackbird_tags::Field`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub jackbird_track_id: String,
}

impl From<&Fields> for FieldsJson {
    fn from(fields: &Fields) -> Self {
        FieldsJson {
            title: fields.title.clone(),
            artist: fields.artist.clone(),
            album: fields.album.clone(),
            year: fields.year.clone(),
            genre: fields.genre.clone(),
            track: fields.track.clone(),
            disc: fields.disc.clone(),
            album_artist: fields.album_artist.clone(),
            compilation: fields.compilation.clone(),
            composer: fields.composer.clone(),
            comment: fields.comment.clone(),
            lyrics: fields.lyrics.clone(),
            bpm: fields.bpm.clone(),
            key: fields.key.clone(),
            style: fields.style.clone(),
            mb_album_id: fields.mb_album_id.clone(),
            mb_release_group_id: fields.mb_release_group_id.clone(),
            mb_album_artist_id: fields.mb_album_artist_id.clone(),
            mb_release_track_id: fields.mb_release_track_id.clone(),
            mb_recording_id: fields.mb_recording_id.clone(),
            discogs_release_id: fields.discogs_release_id.clone(),
            jackbird_track_id: fields.jackbird_track_id.clone(),
        }
    }
}

impl From<&FieldsJson> for Fields {
    fn from(fields: &FieldsJson) -> Self {
        Fields {
            title: fields.title.clone(),
            artist: fields.artist.clone(),
            album: fields.album.clone(),
            year: fields.year.clone(),
            genre: fields.genre.clone(),
            track: fields.track.clone(),
            disc: fields.disc.clone(),
            album_artist: fields.album_artist.clone(),
            compilation: fields.compilation.clone(),
            composer: fields.composer.clone(),
            comment: fields.comment.clone(),
            lyrics: fields.lyrics.clone(),
            bpm: fields.bpm.clone(),
            key: fields.key.clone(),
            style: fields.style.clone(),
            mb_album_id: fields.mb_album_id.clone(),
            mb_release_group_id: fields.mb_release_group_id.clone(),
            mb_album_artist_id: fields.mb_album_artist_id.clone(),
            mb_release_track_id: fields.mb_release_track_id.clone(),
            mb_recording_id: fields.mb_recording_id.clone(),
            discogs_release_id: fields.discogs_release_id.clone(),
            jackbird_track_id: fields.jackbird_track_id.clone(),
            // ReplayGain: not kept by the library yet (1d).
            ..Fields::default()
        }
    }
}

/// What the family's layer does to the cover.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum CoverLayer {
    /// This cover, kept in `covers/` by the SHA-256 of its bytes.
    Set {
        /// Its name in `covers/`.
        hash: String,
        /// Its MIME type.
        mime: String,
    },
    /// No cover, though the file has one.
    Remove,
}

/// A layer: the fields it sets (`None` leaves the file's), and the cover.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct Layer {
    /// The title it sets.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// The artist it sets.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artist: Option<String>,
    /// The album it sets.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub album: Option<String>,
    /// The year it sets.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub year: Option<String>,
    /// The genre it sets.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub genre: Option<String>,
    /// The track number it sets.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub track: Option<String>,
    /// The disc number it sets.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disc: Option<String>,
    /// The album artist it sets.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub album_artist: Option<String>,
    /// The compilation mark it sets.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compilation: Option<String>,
    /// The composer it sets.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub composer: Option<String>,
    /// The comment it sets.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comment: Option<String>,
    /// The lyrics it sets.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lyrics: Option<String>,
    /// The beats per minute it sets.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bpm: Option<String>,
    /// The id it sets.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mb_album_id: Option<String>,
    /// The id it sets.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mb_release_group_id: Option<String>,
    /// The id it sets.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mb_album_artist_id: Option<String>,
    /// The id it sets.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mb_release_track_id: Option<String>,
    /// The id it sets.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mb_recording_id: Option<String>,
    /// The id it sets.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub discogs_release_id: Option<String>,
    /// The id it sets.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jackbird_track_id: Option<String>,
    /// What it does to the cover.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cover: Option<CoverLayer>,
}

impl Layer {
    /// Whether it changes nothing.
    pub fn is_empty(&self) -> bool {
        *self == Layer::default()
    }

    /// This layer over another: its fields and cover where it sets them, the other's elsewhere.
    pub fn on(&self, under: &Layer) -> Layer {
        Layer {
            title: self.title.clone().or_else(|| under.title.clone()),
            artist: self.artist.clone().or_else(|| under.artist.clone()),
            album: self.album.clone().or_else(|| under.album.clone()),
            year: self.year.clone().or_else(|| under.year.clone()),
            genre: self.genre.clone().or_else(|| under.genre.clone()),
            track: self.track.clone().or_else(|| under.track.clone()),
            disc: self.disc.clone().or_else(|| under.disc.clone()),
            album_artist: self.album_artist.clone().or_else(|| under.album_artist.clone()),
            compilation: self.compilation.clone().or_else(|| under.compilation.clone()),
            composer: self.composer.clone().or_else(|| under.composer.clone()),
            comment: self.comment.clone().or_else(|| under.comment.clone()),
            lyrics: self.lyrics.clone().or_else(|| under.lyrics.clone()),
            bpm: self.bpm.clone().or_else(|| under.bpm.clone()),
            mb_album_id: self.mb_album_id.clone().or_else(|| under.mb_album_id.clone()),
            mb_release_group_id: self
                .mb_release_group_id
                .clone()
                .or_else(|| under.mb_release_group_id.clone()),
            mb_album_artist_id: self
                .mb_album_artist_id
                .clone()
                .or_else(|| under.mb_album_artist_id.clone()),
            mb_release_track_id: self
                .mb_release_track_id
                .clone()
                .or_else(|| under.mb_release_track_id.clone()),
            mb_recording_id: self.mb_recording_id.clone().or_else(|| under.mb_recording_id.clone()),
            discogs_release_id: self
                .discogs_release_id
                .clone()
                .or_else(|| under.discogs_release_id.clone()),
            jackbird_track_id: self
                .jackbird_track_id
                .clone()
                .or_else(|| under.jackbird_track_id.clone()),
            cover: self.cover.clone().or_else(|| under.cover.clone()),
        }
    }

    /// The fields everyone sees: this layer's over the file's.
    pub fn over(&self, file: &FieldsJson) -> FieldsJson {
        let pick = |own: &Option<String>, under: &String| own.clone().unwrap_or_else(|| under.clone());
        FieldsJson {
            title: pick(&self.title, &file.title),
            artist: pick(&self.artist, &file.artist),
            album: pick(&self.album, &file.album),
            year: pick(&self.year, &file.year),
            genre: pick(&self.genre, &file.genre),
            track: pick(&self.track, &file.track),
            disc: pick(&self.disc, &file.disc),
            album_artist: pick(&self.album_artist, &file.album_artist),
            compilation: pick(&self.compilation, &file.compilation),
            composer: pick(&self.composer, &file.composer),
            comment: pick(&self.comment, &file.comment),
            lyrics: pick(&self.lyrics, &file.lyrics),
            bpm: pick(&self.bpm, &file.bpm),
            // The family's layer does not edit them yet: the file's.
            key: file.key.clone(),
            style: file.style.clone(),
            mb_album_id: pick(&self.mb_album_id, &file.mb_album_id),
            mb_release_group_id: pick(&self.mb_release_group_id, &file.mb_release_group_id),
            mb_album_artist_id: pick(&self.mb_album_artist_id, &file.mb_album_artist_id),
            mb_release_track_id: pick(&self.mb_release_track_id, &file.mb_release_track_id),
            mb_recording_id: pick(&self.mb_recording_id, &file.mb_recording_id),
            discogs_release_id: pick(&self.discogs_release_id, &file.discogs_release_id),
            jackbird_track_id: pick(&self.jackbird_track_id, &file.jackbird_track_id),
        }
    }
}

/// A song of the library.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Song {
    /// Its id.
    pub id: i64,
    /// Its place in the library.
    pub path: String,
    /// The SHA-256 of its audio region: its blob's name.
    pub blob: String,
    /// `mp3` or `flac`.
    pub format: String,
    /// Its blob's size.
    pub size: u64,
    /// When it was imported, in milliseconds since 1970.
    pub added: u64,
    /// When it last changed (its layer, its place).
    pub changed: u64,
    /// Its layer's version, one more on each save.
    pub version: i64,
    /// The file's own fields.
    pub file: FieldsJson,
    /// The family's layer.
    pub family: Layer,
}

impl Song {
    /// The fields everyone sees.
    pub fn fields(&self) -> FieldsJson {
        self.family.over(&self.file)
    }
}

/// Other tags someone brought with the same audio (kept until F3 makes them their layer).
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
pub struct Suggestion {
    /// Its id.
    pub id: i64,
    /// The fields they brought.
    pub fields: FieldsJson,
    /// Who brought them.
    pub by: String,
    /// When, in milliseconds since 1970.
    pub at: u64,
}

/// What importing one file did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Imported {
    /// A new song, at this path.
    Added(String),
    /// The library had this audio already, with the same tags, at this path.
    Existing(String),
    /// The library had this audio already, at this path; the file's other tags are a suggestion.
    Suggested(String),
    /// Not a song the engine can read, and why.
    Unreadable(String),
}

/// What an import did, file by file.
#[derive(Serialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct Report {
    /// New songs.
    pub added: usize,
    /// Songs the library had, with the same tags.
    pub existing: usize,
    /// Songs the library had, with other tags (kept as suggestions).
    pub suggested: usize,
    /// Files left out, with why.
    pub unreadable: Vec<(String, String)>,
}

impl Report {
    /// Counts one file's result.
    pub fn count(&mut self, source: &str, imported: &Imported) {
        match imported {
            Imported::Added(_) => self.added += 1,
            Imported::Existing(_) => self.existing += 1,
            Imported::Suggested(_) => self.suggested += 1,
            Imported::Unreadable(why) => self.unreadable.push((source.to_owned(), why.clone())),
        }
    }
}

/// A song on its way out: the blob's bytes `..at`, then `head`, then the blob's bytes `from..to`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outgoing {
    /// The blob's bytes before its tags: 0, but for an MPEG-4 file whose tags follow its audio.
    pub at: u64,
    /// Its tags, with the family's layer.
    pub head: Vec<u8>,
    /// Its blob.
    pub blob: PathBuf,
    /// Where in the blob the rest starts (the end of its own tags).
    pub from: u64,
    /// Where it ends (the blob's size).
    pub to: u64,
    /// Its file name, for a download.
    pub name: String,
    /// Its MIME type.
    pub mime: &'static str,
}

/// A part of a song on its way out ([`Outgoing::pieces`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Piece {
    /// These bytes of the blob.
    Blob(Range<u64>),
    /// These bytes of the head.
    Head(Range<usize>),
}

impl Outgoing {
    /// Its size.
    pub fn len(&self) -> u64 {
        self.at + self.head.len() as u64 + (self.to - self.from)
    }

    /// Whether it is empty (never, for a song).
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Where its bytes `start..end` come from, in order: the blob before the tags, the head, the
    /// blob after them; the empty ones left out.
    pub fn pieces(&self, start: u64, end: u64) -> Vec<Piece> {
        let end = end.min(self.len());
        let (at, head_end) = (self.at, self.at + self.head.len() as u64);
        let part = |from: u64, to: u64| (start.max(from), end.min(to));
        let mut out = Vec::new();
        let (a, b) = part(0, at);
        if a < b {
            out.push(Piece::Blob(a..b));
        }
        let (a, b) = part(at, head_end);
        if a < b {
            out.push(Piece::Head((a - at) as usize..(b - at) as usize));
        }
        let (a, b) = part(head_end, self.len());
        if a < b {
            out.push(Piece::Blob(self.from + a - head_end..self.from + b - head_end));
        }
        out
    }

    /// The bytes `start..end` of it, read from the head and the blob.
    pub fn read(&self, start: u64, end: u64) -> Result<Vec<u8>, Error> {
        use std::io::{Read, Seek, SeekFrom};
        let mut out = Vec::with_capacity(end.min(self.len()).saturating_sub(start) as usize);
        let shown = self.blob.display().to_string();
        let failed = |error: std::io::Error| Error::Io(format!("{shown}: {error}"));
        for piece in self.pieces(start, end) {
            match piece {
                Piece::Head(range) => out.extend_from_slice(&self.head[range]),
                Piece::Blob(range) => {
                    let mut file = fs::File::open(&self.blob).map_err(failed)?;
                    file.seek(SeekFrom::Start(range.start)).map_err(failed)?;
                    let mut rest = vec![0; (range.end - range.start) as usize];
                    file.read_exact(&mut rest).map_err(failed)?;
                    out.extend(rest);
                }
            }
        }
        Ok(out)
    }
}

const SCHEMA: &str = "
create table if not exists songs (
  id integer primary key,
  path text not null unique,
  blob text not null,
  format text not null,
  size integer not null,
  added integer not null,
  changed integer not null,
  version integer not null default 1,
  file text not null,
  family text not null default '{}'
);
create index if not exists songs_blob on songs (blob);
create table if not exists suggestions (
  id integer primary key,
  song integer not null references songs(id) on delete cascade,
  fields text not null,
  by text not null,
  at integer not null
);
";

const SONG: &str = "select id, path, blob, format, size, added, changed, version, file, family from songs";

fn song_of(row: &rusqlite::Row<'_>) -> rusqlite::Result<Song> {
    let file: String = row.get(8)?;
    let family: String = row.get(9)?;
    Ok(Song {
        id: row.get(0)?,
        path: row.get(1)?,
        blob: row.get(2)?,
        format: row.get(3)?,
        size: row.get::<_, i64>(4)? as u64,
        added: row.get::<_, i64>(5)? as u64,
        changed: row.get::<_, i64>(6)? as u64,
        version: row.get(7)?,
        file: serde_json::from_str(&file).unwrap_or_default(),
        family: serde_json::from_str(&family).unwrap_or_default(),
    })
}

/// A path as the library keeps it: relative, with `/`, no empty, `.` or `..` part.
pub fn clean(path: &str) -> Result<String, Error> {
    let parts: Vec<&str> = path
        .split(['/', '\\'])
        .filter(|part| !part.is_empty() && *part != ".")
        .collect();
    if parts.is_empty() || parts.contains(&"..") || path.starts_with('/') {
        return Err(Error::Outside(path.to_owned()));
    }
    Ok(parts.join("/"))
}

/// A path of a person's shelf as the catalogue keeps it: `@<person>/<path>` (`@<person>` for the
/// shelf itself). Each person's music is a shelf; the interface sees each as a root of its own,
/// without the prefix.
pub fn shelf_path(shelf: i64, path: &str) -> String {
    let path = path.trim_matches('/');
    if path.is_empty() {
        format!("@{shelf}")
    } else {
        format!("@{shelf}/{path}")
    }
}

/// The shelf a catalogue path is on, and the path within it; `None` for a path on no shelf (a
/// library from before shelves, or one's own folder).
pub fn on_shelf(path: &str) -> Option<(i64, &str)> {
    let rest = path.strip_prefix('@')?;
    let (shelf, inner) = rest.split_once('/').unwrap_or((rest, ""));
    Some((shelf.parse().ok()?, inner))
}

fn name_of(path: &str) -> String {
    path.rsplit('/').next().unwrap_or(path).to_owned()
}

/// The library.
pub struct Library {
    dir: PathBuf,
    files: Root,
    db: Mutex<Connection>,
    /// What each blob's head says, once read (`Library::head`): a blob's bytes never change.
    heads: Mutex<HashMap<String, Head>>,
    /// The names of the covers set in layers, by their hash, once read.
    named: Mutex<HashMap<String, String>>,
}

/// What a blob's head says, kept so the songs listed again read no file: its audio, and the name
/// of its own cover ([`Cover::name`]; none: it has no picture).
#[derive(Clone, Debug, Default)]
struct Head {
    audio: Option<jackbird_tags::Audio>,
    cover: Option<String>,
}

/// A song as [`Library::tracks_as`] lists it for someone: as [`Library::inspect_as`] finds it,
/// its cover by name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listed {
    /// Its place in the library.
    pub path: String,
    /// Its size and date.
    pub stat: Stat,
    /// Its blob's name and its layers' versions, as `inspect_as` gives it.
    pub full_checksum: String,
    /// Its blob's name.
    pub audio_checksum: String,
    /// Its tags as the person sees them.
    pub fields: Fields,
    /// The name of the cover it shows ([`Cover::name`]); none: no picture.
    pub cover: Option<String>,
    /// Its audio's length and rates, when they can be told.
    pub audio: Option<jackbird_tags::Audio>,
}

impl Library {
    /// Opens the library in `dir`, making it if it is new.
    pub fn open(dir: &Path) -> Result<Library, Error> {
        let shown = dir.display().to_string();
        for part in ["blobs", "covers", "files", "tmp"] {
            fs::create_dir_all(dir.join(part)).map_err(|error| Error::Io(format!("{shown}: {error}")))?;
        }
        let files = Root::open(dir.join("files"))?;
        let db = Connection::open(dir.join("catalogue.db")).map_err(store_error)?;
        Library::unique_blobs_go(&db).map_err(store_error)?;
        db.execute_batch("pragma foreign_keys = on; pragma journal_mode = wal;")
            .and_then(|()| db.execute_batch(SCHEMA))
            .and_then(|()| db.execute_batch(own::SCHEMA))
            .and_then(|()| db.execute_batch(names::SCHEMA))
            .and_then(|()| db.execute_batch(analysed::SCHEMA))
            .map_err(store_error)?;
        // F3: who brought a suggestion (added to F1's table).
        let _ = db.execute_batch("alter table suggestions add column person integer");
        // F4: the trash, and who last changed the family's layer.
        for column in ["trashed integer", "trashed_by text", "changed_by text"] {
            let _ = db.execute_batch(&format!("alter table songs add column {column}"));
        }
        Ok(Library {
            dir: dir.to_owned(),
            files,
            db: Mutex::new(db),
            heads: Mutex::new(HashMap::new()),
            named: Mutex::new(HashMap::new()),
        })
    }

    /// A catalogue from before shelves held each blob once (`blob ... unique`); with shelves, the
    /// same audio may be on two people's. The table is made again without it (SQLite cannot drop
    /// a constraint), its rows and ids kept.
    fn unique_blobs_go(db: &Connection) -> rusqlite::Result<()> {
        let sql: Option<String> = db
            .query_row(
                "select sql from sqlite_master where type = 'table' and name = 'songs'",
                [],
                |row| row.get(0),
            )
            .optional()?;
        if !sql.is_some_and(|sql| sql.contains("blob text not null unique")) {
            return Ok(());
        }
        let columns: Vec<String> = {
            let mut query = db.prepare("select name from pragma_table_info('songs')")?;
            query.query_map([], |row| row.get(0))?.collect::<Result<_, _>>()?
        };
        let extra: String = columns
            .iter()
            .filter(|name| matches!(name.as_str(), "trashed" | "trashed_by" | "changed_by"))
            .map(|name| format!(", {name} {}", if name == "trashed" { "integer" } else { "text" }))
            .collect();
        let list = columns.join(", ");
        db.execute_batch(&format!(
            "pragma foreign_keys = off;
             begin;
             create table songs_new (
               id integer primary key,
               path text not null unique,
               blob text not null,
               format text not null,
               size integer not null,
               added integer not null,
               changed integer not null,
               version integer not null default 1,
               file text not null,
               family text not null default '{{}}'{extra}
             );
             insert into songs_new ({list}) select {list} from songs;
             drop table songs;
             alter table songs_new rename to songs;
             commit;
             pragma foreign_keys = on;"
        ))
    }

    /// Moves a library from before shelves onto `owner`'s shelf, shared with everyone (SH-D2): its
    /// songs' paths and its small files under `@<owner>/`. Songs already on a shelf stay. How many
    /// songs moved.
    pub fn into_shelves(&self, owner: i64) -> Result<usize, Error> {
        let moved = self
            .db()
            .execute(
                "update songs set path = '@' || ?1 || '/' || path where substr(path, 1, 1) != '@'",
                [owner],
            )
            .map_err(store_error)?;
        let files = self.dir.join("files");
        let shelf = files.join(format!("@{owner}"));
        let loose: Vec<PathBuf> = fs::read_dir(&files)
            .map_err(|error| Error::Io(error.to_string()))?
            .filter_map(Result::ok)
            .filter(|entry| !entry.file_name().to_string_lossy().starts_with('@'))
            .map(|entry| entry.path())
            .collect();
        if !loose.is_empty() {
            fs::create_dir_all(&shelf).map_err(|error| Error::Io(error.to_string()))?;
            for path in loose {
                if let Some(name) = path.file_name() {
                    fs::rename(&path, shelf.join(name)).map_err(|error| Error::Io(error.to_string()))?;
                }
            }
        }
        if moved > 0 {
            self.set_shares(owner, true, &[])?;
        }
        Ok(moved)
    }

    /// Its folder.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Where uploads are written before they are imported (moved in from there).
    pub fn upload_path(&self) -> PathBuf {
        let unique = format!("{}-{}", now(), std::process::id());
        let count = UPLOADS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        self.dir.join("tmp").join(format!("upload-{unique}-{count}"))
    }

    fn db(&self) -> std::sync::MutexGuard<'_, Connection> {
        self.db.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn blob_path(&self, hash: &str, format: &str) -> PathBuf {
        self.dir
            .join("blobs")
            .join(&hash[..2])
            .join(&hash[2..4])
            .join(format!("{hash}.{format}"))
    }

    fn cover_path(&self, hash: &str) -> PathBuf {
        self.dir.join("covers").join(hash)
    }

    /// Every song, by path.
    pub fn songs(&self) -> Result<Vec<Song>, Error> {
        let db = self.db();
        let mut query = db
            .prepare(&format!("{SONG} where trashed is null order by path"))
            .map_err(store_error)?;
        let songs = query
            .query_map([], song_of)
            .and_then(|rows| rows.collect::<Result<Vec<_>, _>>())
            .map_err(store_error)?;
        Ok(songs)
    }

    /// The song at a path.
    pub fn song(&self, path: &str) -> Option<Song> {
        self.db()
            .query_row(&format!("{SONG} where path = ?1 and trashed is null"), [path], song_of)
            .optional()
            .ok()
            .flatten()
    }

    /// The song of this audio on the shelf `path` is on (or, for a path on none, on no shelf).
    fn song_by_blob(&self, blob: &str, path: &str) -> Option<Song> {
        let prefix = on_shelf(path).map_or(String::new(), |(shelf, _)| shelf_path(shelf, "") + "/");
        self.db()
            .query_row(
                &format!(
                    "{SONG} where blob = ?1 and (case when ?2 = '' then substr(path, 1, 1) != '@' else substr(path, 1, length(?2)) = ?2 end)"
                ),
                params![blob, prefix],
                song_of,
            )
            .optional()
            .ok()
            .flatten()
    }

    fn song_or_not_found(&self, path: &str) -> Result<Song, Error> {
        self.song(path).ok_or_else(|| Error::NotFound(path.to_owned()))
    }

    /// Whether a song has this path, in the trash or not.
    fn path_taken(&self, path: &str) -> bool {
        self.db()
            .query_row("select count(*) > 0 from songs where path = ?1", [path], |row| {
                row.get(0)
            })
            .unwrap_or(true)
    }

    /// A free path like `wanted`: itself, or with ` (2)`, ` (3)`… before its extension.
    fn free_path(&self, wanted: &str) -> String {
        if !self.path_taken(wanted) {
            return wanted.to_owned();
        }
        let (stem, extension) = wanted.rsplit_once('.').unwrap_or((wanted, ""));
        (2..)
            .map(|n| format!("{stem} ({n}).{extension}"))
            .find(|path| !self.path_taken(path))
            .unwrap_or_default()
    }

    // -----------------------------------------------------------------------------------------
    // Importing.

    /// What a person's shelf holds: its songs and their stored size in bytes, the trash left out.
    /// A song kept in several shelves counts in each (what each has).
    pub fn shelf_usage(&self, shelf: i64) -> Result<(u64, u64), Error> {
        let prefix = shelf_path(shelf, "") + "/";
        self.db()
            .query_row(
                "select count(*), coalesce(sum(size), 0) from songs where trashed is null and substr(path, 1, length(?1)) = ?1",
                [prefix],
                |row| Ok((row.get::<_, i64>(0)?.max(0) as u64, row.get::<_, i64>(1)?.max(0) as u64)),
            )
            .map_err(store_error)
    }

    /// Imports one file as `wanted` (a library path): copied in, or moved when `take` (an
    /// upload in `tmp/`). Never changes `source` otherwise. The same audio with other tags is a
    /// suggestion, and becomes the layer of `person` (the importer), when there is one (F3).
    pub fn import_file(
        &self,
        source: &Path,
        wanted: &str,
        by: &str,
        person: Option<i64>,
        take: bool,
    ) -> Result<Imported, Error> {
        let wanted = clean(wanted)?;
        if !is_audio(&wanted) {
            return Ok(Imported::Unreadable("not an MP3, FLAC or M4A file".into()));
        }
        let examined = match examine(source) {
            Ok(examined) if examined.layout.format.is_some() => examined,
            Ok(_) => {
                return Ok(Imported::Unreadable(
                    "not an MP3, FLAC or M4A file the engine can read".into(),
                ));
            }
            Err(error) => return Ok(Imported::Unreadable(error.to_string())),
        };
        // The format is the content's; a name that says otherwise gets the right extension.
        let format = match examined.layout.format {
            Some(jackbird_tags::Format::Flac) => "flac",
            Some(jackbird_tags::Format::Mp4) => "m4a",
            _ => "mp3",
        };
        let wanted = match wanted.rsplit_once('.') {
            Some((stem, extension)) if !extension.eq_ignore_ascii_case(format) => format!("{stem}.{format}"),
            _ => wanted,
        };
        let fields = FieldsJson::from(&examined.tags.0);
        let hash = examined.audio_sha256.clone();
        if let Some(song) = self.song_by_blob(&hash, &wanted) {
            if take {
                let _ = fs::remove_file(source);
            }
            // In the trash (F4): brought again, it comes back.
            self.db()
                .execute(
                    "update songs set trashed = null, trashed_by = null where id = ?1",
                    [song.id],
                )
                .map_err(store_error)?;
            if song.file == fields {
                return Ok(Imported::Existing(song.path));
            }
            let known: bool = self
                .db()
                .query_row(
                    "select count(*) > 0 from suggestions where song = ?1 and fields = ?2",
                    params![song.id, serde_json::to_string(&fields).unwrap_or_default()],
                    |row| row.get(0),
                )
                .map_err(store_error)?;
            if !known {
                self.db()
                    .execute(
                        "insert into suggestions (song, fields, by, at, person) values (?1, ?2, ?3, ?4, ?5)",
                        params![
                            song.id,
                            serde_json::to_string(&fields).unwrap_or_default(),
                            by,
                            now() as i64,
                            person
                        ],
                    )
                    .map_err(store_error)?;
            }
            if let Some(person) = person {
                self.take_as_own(person, &song, &fields)?;
            }
            return Ok(Imported::Suggested(song.path));
        }
        let blob = self.blob_path(&hash, format);
        if !blob.exists() {
            self.put_blob(source, &blob, &hash, take)?;
        } else if take {
            let _ = fs::remove_file(source);
        }
        let size = fs::metadata(&blob).map_err(|error| Error::Io(error.to_string()))?.len();
        // On a shelf, the catalogue's place is the convention's, and the one asked for the
        // importer's name (2026-12-17); off one (a library from before shelves), as asked.
        let shelved = on_shelf(&wanted).is_some();
        let path = if shelved {
            self.conventional_place(&wanted, &fields, format)
        } else {
            self.free_path(&wanted)
        };
        let at = now() as i64;
        let id = {
            let db = self.db();
            db.execute(
                "insert into songs (path, blob, format, size, added, changed, file) values (?1, ?2, ?3, ?4, ?5, ?5, ?6)",
                params![path, hash, format, size as i64, at, serde_json::to_string(&fields).unwrap_or_default()],
            )
            .map_err(store_error)?;
            db.last_insert_rowid()
        };
        // The importer's name; when none is told, the shelf's owner's (who put it there).
        match on_shelf(&wanted).map(|(shelf, _)| person.unwrap_or(shelf)) {
            Some(person) => Ok(Imported::Added(self.name_for(person, id, &wanted, &path)?)),
            None => Ok(Imported::Added(path)),
        }
    }

    /// Puts a blob in place: copied (or moved) into `tmp/`, its audio hashed again, renamed in.
    fn put_blob(&self, source: &Path, blob: &Path, hash: &str, take: bool) -> Result<(), Error> {
        let io = |error: std::io::Error| Error::Io(format!("{}: {error}", blob.display()));
        if let Some(parent) = blob.parent() {
            fs::create_dir_all(parent).map_err(io)?;
        }
        let temporary = self.upload_path();
        let moved = take && fs::rename(source, &temporary).is_ok();
        if !moved {
            fs::copy(source, &temporary).map_err(io)?;
            if take {
                let _ = fs::remove_file(source);
            }
        }
        let checked = examine(&temporary).map(|copy| copy.audio_sha256 == hash);
        if !matches!(checked, Ok(true)) {
            let _ = fs::remove_file(&temporary);
            return Err(Error::Io(format!("{}: the copy is not the file", blob.display())));
        }
        fs::rename(&temporary, blob).map_err(io)
    }

    /// Imports every MP3 and FLAC under a folder of the machine, as `name/<its path>`, telling
    /// `progress` how far it is (done, total).
    pub fn import_folder(
        &self,
        folder: &Path,
        name: &str,
        by: &str,
        person: Option<i64>,
        mut progress: impl FnMut(usize, usize),
    ) -> Result<Report, Error> {
        let root = Root::open(folder)?;
        let files: Vec<Entry> = root.walk()?.into_iter().filter(|entry| is_audio(&entry.path)).collect();
        let mut report = Report::default();
        for (done, entry) in files.iter().enumerate() {
            progress(done, files.len());
            let imported = self.import_file(
                &root.resolve(&entry.path)?,
                &format!("{name}/{}", entry.path),
                by,
                person,
                false,
            )?;
            report.count(&entry.path, &imported);
        }
        progress(files.len(), files.len());
        Ok(report)
    }

    /// Songs of someone's shelf shared with one added to one's own (the owner, 2026-12-17: "Añadir
    /// a mi colección"; RECORD/2026-11-03.deck-design-system.WIP.md, 2026-11-19, proposal A): each
    /// a new song on `shelf` at the same place, with the same stored file (no copy, no space) and
    /// the version the sharer's library shows as its family's. The same audio on `shelf` already:
    /// there (brought back from the trash). `paths` are the catalogue's (`@<sharer>/…`).
    pub fn adopt(&self, paths: &[String], shelf: i64) -> Result<Report, Error> {
        let mut report = Report::default();
        for path in paths {
            let Some(song) = self.song(path) else {
                report.unreadable.push((path.clone(), "not in the library".into()));
                continue;
            };
            let inner = on_shelf(&song.path).map_or(song.path.as_str(), |(_, inner)| inner);
            let wanted = shelf_path(shelf, inner);
            if let Some(there) = self.song_by_blob(&song.blob, &wanted) {
                self.db()
                    .execute(
                        "update songs set trashed = null, trashed_by = null where id = ?1",
                        [there.id],
                    )
                    .map_err(store_error)?;
                report.count(path, &Imported::Existing(there.path));
                continue;
            }
            // Its place on one's shelf by the convention (2026-12-17).
            let place = self.conventional_place(&wanted, &song.fields(), &song.format);
            let at = now() as i64;
            self.db()
                .execute(
                    "insert into songs (path, blob, format, size, added, changed, file, family) values (?1, ?2, ?3, ?4, ?5, ?5, ?6, ?7)",
                    params![
                        place,
                        song.blob,
                        song.format,
                        song.size as i64,
                        at,
                        serde_json::to_string(&song.file).unwrap_or_default(),
                        serde_json::to_string(&song.family).unwrap_or_default()
                    ],
                )
                .map_err(store_error)?;
            report.count(path, &Imported::Added(place));
        }
        Ok(report)
    }

    /// The other tags brought with a song's audio.
    pub fn suggestions(&self, path: &str) -> Result<Vec<Suggestion>, Error> {
        let song = self.song_or_not_found(path)?;
        let db = self.db();
        let mut query = db
            .prepare("select fields, by, at, id from suggestions where song = ?1 order by id")
            .map_err(store_error)?;
        let found = query
            .query_map([song.id], |row| {
                let fields: String = row.get(0)?;
                Ok(Suggestion {
                    id: row.get(3)?,
                    fields: serde_json::from_str(&fields).unwrap_or_default(),
                    by: row.get(1)?,
                    at: row.get::<_, i64>(2)? as u64,
                })
            })
            .and_then(|rows| rows.collect::<Result<Vec<_>, _>>())
            .map_err(store_error)?;
        Ok(found)
    }

    // -----------------------------------------------------------------------------------------
    // The library as a root.

    fn stat_of(song: &Song) -> Stat {
        Stat {
            folder: false,
            size: song.size,
            mtime: song.changed,
        }
    }

    /// Every file: its songs and its small files.
    pub fn walk(&self) -> Result<Vec<Entry>, Error> {
        self.walk_seen(None)
    }

    /// Every file, the songs where `person` sees them (their names).
    pub(crate) fn walk_seen(&self, person: Option<i64>) -> Result<Vec<Entry>, Error> {
        let mut out: Vec<Entry> = self
            .songs_seen(person)?
            .iter()
            .map(|song| Entry {
                path: song.path.clone(),
                name: name_of(&song.path),
                stat: Library::stat_of(song),
            })
            .collect();
        out.extend(self.files.walk()?);
        out.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(out)
    }

    /// One folder's entries.
    pub fn list(&self, relative: &str) -> Result<Vec<Entry>, Error> {
        self.list_seen(relative, None)
    }

    /// One folder's entries, the songs where `person` sees them.
    pub(crate) fn list_seen(&self, relative: &str, person: Option<i64>) -> Result<Vec<Entry>, Error> {
        let prefix = if relative.trim_matches('/').is_empty() {
            String::new()
        } else {
            format!("{}/", clean(relative)?)
        };
        let mut out: Vec<Entry> = Vec::new();
        for song in self.songs_seen(person)? {
            let Some(rest) = song.path.strip_prefix(&prefix) else {
                continue;
            };
            let entry = match rest.split_once('/') {
                Some((folder, _)) => Entry {
                    path: format!("{prefix}{folder}"),
                    name: folder.to_owned(),
                    stat: Stat {
                        folder: true,
                        size: 0,
                        mtime: song.changed,
                    },
                },
                None => Entry {
                    path: song.path.clone(),
                    name: rest.to_owned(),
                    stat: Library::stat_of(&song),
                },
            };
            if !out.iter().any(|known| known.path == entry.path) {
                out.push(entry);
            }
        }
        match self.files.list(relative) {
            Ok(entries) => {
                for entry in entries {
                    if !out.iter().any(|known| known.path == entry.path) {
                        out.push(entry);
                    }
                }
            }
            Err(Error::NotFound(_)) => {}
            Err(error) => return Err(error),
        }
        out.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(out)
    }

    /// A path's size and date: a song's, a folder of songs', or a small file's.
    pub fn stat(&self, relative: &str) -> Result<Option<Stat>, Error> {
        self.stat_seen(relative, None)
    }

    /// A path's size and date, the songs where `person` sees them.
    pub(crate) fn stat_seen(&self, relative: &str, person: Option<i64>) -> Result<Option<Stat>, Error> {
        let path = clean(relative)?;
        let seen = self.songs_seen(person)?;
        if let Some(song) = seen.iter().find(|song| song.path == path) {
            return Ok(Some(Library::stat_of(song)));
        }
        let prefix = format!("{path}/");
        if let Some(song) = seen.iter().find(|song| song.path.starts_with(&prefix)) {
            return Ok(Some(Stat {
                folder: true,
                size: 0,
                mtime: song.changed,
            }));
        }
        self.files.stat(&path)
    }

    /// A small file's bytes; songs leave through [`Library::outgoing`].
    pub fn read(&self, relative: &str) -> Result<Vec<u8>, Error> {
        if is_audio(relative) {
            return Err(Error::Outside(format!("{relative}: songs are played or downloaded")));
        }
        self.files.read(&clean(relative)?)
    }

    /// Writes a small file; songs come in by importing.
    pub fn write(&self, relative: &str, bytes: &[u8]) -> Result<(), Error> {
        if is_audio(relative) {
            return Err(Error::Outside(format!("{relative}: songs come in by importing")));
        }
        self.files.write(&clean(relative)?, bytes)
    }

    /// Makes a folder of small files (a folder of songs needs none).
    pub fn mkdir(&self, relative: &str) -> Result<(), Error> {
        self.files.mkdir(&clean(relative)?)
    }

    /// Moves a song, or a folder of songs, to the trash (F4); or deletes a small file.
    pub fn delete(&self, relative: &str) -> Result<(), Error> {
        self.delete_by(relative, "")
    }

    /// The same, saying who.
    pub fn delete_by(&self, relative: &str, by: &str) -> Result<(), Error> {
        let path = clean(relative)?;
        let taken = self
            .db()
            .execute(
                "update songs set trashed = ?2, trashed_by = ?3
                 where trashed is null and (path = ?1 or substr(path, 1, length(?1) + 1) = ?1 || '/')",
                params![path, now() as i64, by],
            )
            .map_err(store_error)?;
        match self.files.delete(&path) {
            Err(Error::NotFound(_)) if taken > 0 => Ok(()),
            other => other,
        }
    }

    /// Moves a song, or a folder of songs, in the catalogue; or renames a small file.
    pub fn rename(&self, from: &str, to: &str) -> Result<(), Error> {
        let (from, to) = (clean(from)?, clean(to)?);
        if self.path_taken(&to) {
            return Err(Error::Outside(format!("{to}: a song is there already")));
        }
        let at = now() as i64;
        let moved = self
            .db()
            .execute(
                "update songs set path = ?2 || substr(path, length(?1) + 1), changed = ?3
                 where trashed is null and (path = ?1 or substr(path, 1, length(?1) + 1) = ?1 || '/')",
                params![from, to, at],
            )
            .map_err(store_error)?;
        match self.files.rename(&from, &to) {
            Err(Error::NotFound(_)) if moved > 0 => Ok(()),
            other => other,
        }
    }

    fn file_cover(&self, song: &Song) -> Result<Option<Cover>, Error> {
        let (layout, head) = head_of(&self.blob_path(&song.blob, &song.format))?;
        Ok(jackbird_tags::read_head(&head, &layout)
            .ok()
            .and_then(|tags| tags.cover))
    }

    /// The cover a song leaves with under `layer`: the file's when the layer does not touch it,
    /// the layer's own, or, when it removes the cover shown, what is read from the song as it
    /// leaves (a file with more pictures shows its next one).
    fn cover_under(&self, song: &Song, layer: &Layer) -> Result<Option<Cover>, Error> {
        match &layer.cover {
            None => self.file_cover(song),
            Some(CoverLayer::Set { hash, mime }) => Ok(Some(Cover {
                data: fs::read(self.cover_path(hash)).map_err(|error| Error::Io(error.to_string()))?,
                mime: mime.clone(),
            })),
            Some(CoverLayer::Remove) => {
                let out = self.outgoing_under(song, layer)?;
                let (layout, head) = layout_by(out.len(), |start, end| out.read(start, end))?;
                Ok(jackbird_tags::read_head(&head, &layout)
                    .ok()
                    .and_then(|tags| tags.cover))
            }
        }
    }

    /// What a song's blob's head says, read once and kept.
    fn head(&self, song: &Song) -> Head {
        if let Some(found) = self
            .heads
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&song.blob)
        {
            return found.clone();
        }
        let head = match head_of(&self.blob_path(&song.blob, &song.format)) {
            Ok((layout, head)) => Head {
                audio: jackbird_tags::audio(&head, &layout),
                cover: jackbird_tags::read_head(&head, &layout)
                    .ok()
                    .and_then(|tags| tags.cover)
                    .map(|cover| cover.name()),
            },
            // A blob that cannot be read is listed untagged, and read again next time.
            Err(_) => return Head::default(),
        };
        self.heads
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(song.blob.clone(), head.clone());
        head
    }

    /// The name of a cover a layer sets, read once and kept.
    fn named_cover(&self, hash: &str, mime: &str) -> Option<String> {
        if let Some(found) = self.named.lock().unwrap_or_else(PoisonError::into_inner).get(hash) {
            return Some(found.clone());
        }
        let data = fs::read(self.cover_path(hash)).ok()?;
        let name = Cover {
            data,
            mime: mime.to_owned(),
        }
        .name();
        self.named
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(hash.to_owned(), name.clone());
        Some(name)
    }

    /// Every song as `viewer` sees it, in one go: what [`Library::inspect_as`] gives of each, its
    /// cover by name. Only a layer that removes the file's cover reads a song's file again.
    pub fn tracks_as(&self, viewer: Viewer) -> Result<Vec<Listed>, Error> {
        Ok(self
            .songs_seen(viewer.person)?
            .into_iter()
            .map(|song| {
                let (layer, version) = self.seen(&song, viewer);
                let head = self.head(&song);
                let cover = match &layer.cover {
                    None => head.cover,
                    Some(CoverLayer::Set { hash, mime }) => self.named_cover(hash, mime),
                    Some(CoverLayer::Remove) => {
                        self.cover_under(&song, &layer).ok().flatten().map(|cover| cover.name())
                    }
                };
                Listed {
                    stat: Library::stat_of(&song),
                    full_checksum: format!("{}-{version}", song.blob),
                    audio_checksum: song.blob.clone(),
                    fields: Fields::from(&layer.over(&song.file)),
                    cover,
                    audio: head.audio,
                    path: song.path,
                }
            })
            .collect())
    }

    /// The cover a song shows as `viewer` sees it (`None`: no picture).
    pub fn cover_as(&self, relative: &str, viewer: Viewer) -> Result<Option<Cover>, Error> {
        let song = self.song_or_not_found(&clean(relative)?)?;
        let (layer, _) = self.seen(&song, viewer);
        self.cover_under(&song, &layer)
    }

    /// The edit that writes a layer into its song's file as it leaves.
    fn edit_of(&self, layer: &Layer) -> Result<Edit, Error> {
        Ok(Edit {
            title: layer.title.clone(),
            artist: layer.artist.clone(),
            album: layer.album.clone(),
            year: layer.year.clone(),
            genre: layer.genre.clone(),
            track: layer.track.clone(),
            disc: layer.disc.clone(),
            album_artist: layer.album_artist.clone(),
            compilation: layer.compilation.clone(),
            composer: layer.composer.clone(),
            comment: layer.comment.clone(),
            lyrics: layer.lyrics.clone(),
            bpm: layer.bpm.clone(),
            mb_album_id: layer.mb_album_id.clone(),
            mb_release_group_id: layer.mb_release_group_id.clone(),
            mb_album_artist_id: layer.mb_album_artist_id.clone(),
            mb_release_track_id: layer.mb_release_track_id.clone(),
            mb_recording_id: layer.mb_recording_id.clone(),
            discogs_release_id: layer.discogs_release_id.clone(),
            jackbird_track_id: layer.jackbird_track_id.clone(),
            // Key, style and ReplayGain: no layer has them yet (1d), left as the file has them.
            key: None,
            style: None,
            replaygain_track_gain: None,
            replaygain_track_peak: None,
            cover: match &layer.cover {
                None => CoverEdit::Keep,
                Some(CoverLayer::Remove) => CoverEdit::Remove,
                Some(CoverLayer::Set { hash, mime }) => CoverEdit::Set(Cover {
                    data: fs::read(self.cover_path(hash)).map_err(|error| Error::Io(error.to_string()))?,
                    mime: mime.clone(),
                }),
            },
        })
    }

    /// A song as the interface inspects it, as everyone sees it (the family's version).
    pub fn inspect(&self, relative: &str, known: Option<&str>) -> Result<Inspection, Error> {
        self.inspect_as(relative, known, Viewer::default())
    }

    /// A song as `viewer` sees it: its tags (unless `known` is its full checksum, which changes
    /// with the layers they see), and its checksums: the blob's name, and that with the layers'
    /// versions.
    pub fn inspect_as(&self, relative: &str, known: Option<&str>, viewer: Viewer) -> Result<Inspection, Error> {
        let song = self.song_or_not_found(&clean(relative)?)?;
        let (layer, version) = self.seen(&song, viewer);
        let full_checksum = format!("{}-{version}", song.blob);
        let tags = if known == Some(full_checksum.as_str()) {
            None
        } else {
            Some((Fields::from(&layer.over(&song.file)), self.cover_under(&song, &layer)?))
        };
        // The song's audio, from its blob's first bytes (the layers change no audio).
        let audio = head_of(&self.blob_path(&song.blob, &song.format))
            .ok()
            .and_then(|(layout, head)| jackbird_tags::audio(&head, &layout));
        Ok(Inspection {
            stat: Library::stat_of(&song),
            full_checksum,
            audio_checksum: song.blob.clone(),
            tags,
            audio,
        })
    }

    /// Saves an edit into a song's family layer (see [`Library::save_as`]).
    pub fn save(&self, relative: &str, edit: &Edit) -> Result<Inspection, Error> {
        self.save_as(relative, edit, Scope::Family)
    }

    /// Saves an edit into a layer: the family's (over the file's) or a person's own (over the
    /// family's version). A field set to the value under it, or a cover that is the one under it,
    /// leaves what is under it. The edit is tried on the song's head first, so what the engine
    /// refuses for a file it refuses here. No file is written. The song as the saver sees it.
    pub fn save_as(&self, relative: &str, edit: &Edit, scope: Scope) -> Result<Inspection, Error> {
        let song = self.song_or_not_found(&clean(relative)?)?;
        let (mut layer, under, under_cover) = match scope {
            Scope::Family => (song.family.clone(), song.file.clone(), self.file_cover(&song)?),
            Scope::Mine(person) => (
                self.own_layer(person, song.id)
                    .map(|(layer, _)| layer)
                    .unwrap_or_default(),
                song.fields(),
                self.cover_under(&song, &song.family)?,
            ),
        };
        let before = layer.clone();
        let set = |own: &mut Option<String>, new: &Option<String>, under: &String| {
            if let Some(value) = new {
                *own = (value != under).then(|| value.clone());
            }
        };
        set(&mut layer.title, &edit.title, &under.title);
        set(&mut layer.artist, &edit.artist, &under.artist);
        set(&mut layer.album, &edit.album, &under.album);
        set(&mut layer.year, &edit.year, &under.year);
        set(&mut layer.genre, &edit.genre, &under.genre);
        set(&mut layer.track, &edit.track, &under.track);
        set(&mut layer.disc, &edit.disc, &under.disc);
        set(&mut layer.album_artist, &edit.album_artist, &under.album_artist);
        set(&mut layer.compilation, &edit.compilation, &under.compilation);
        set(&mut layer.composer, &edit.composer, &under.composer);
        set(&mut layer.comment, &edit.comment, &under.comment);
        set(&mut layer.lyrics, &edit.lyrics, &under.lyrics);
        set(&mut layer.bpm, &edit.bpm, &under.bpm);
        set(&mut layer.mb_album_id, &edit.mb_album_id, &under.mb_album_id);
        set(
            &mut layer.mb_release_group_id,
            &edit.mb_release_group_id,
            &under.mb_release_group_id,
        );
        set(
            &mut layer.mb_album_artist_id,
            &edit.mb_album_artist_id,
            &under.mb_album_artist_id,
        );
        set(
            &mut layer.mb_release_track_id,
            &edit.mb_release_track_id,
            &under.mb_release_track_id,
        );
        set(
            &mut layer.mb_recording_id,
            &edit.mb_recording_id,
            &under.mb_recording_id,
        );
        set(
            &mut layer.discogs_release_id,
            &edit.discogs_release_id,
            &under.discogs_release_id,
        );
        set(
            &mut layer.jackbird_track_id,
            &edit.jackbird_track_id,
            &under.jackbird_track_id,
        );
        match &edit.cover {
            CoverEdit::Keep => {}
            CoverEdit::Set(cover) => {
                if under_cover.as_ref() == Some(cover) {
                    layer.cover = None;
                } else {
                    let hash = hex(&Sha256::digest(&cover.data));
                    let path = self.cover_path(&hash);
                    if !path.exists() {
                        fs::write(&path, &cover.data).map_err(|error| Error::Io(error.to_string()))?;
                    }
                    layer.cover = Some(CoverLayer::Set {
                        hash,
                        mime: cover.mime.clone(),
                    });
                }
            }
            CoverEdit::Remove => {
                layer.cover = under_cover.map(|_| CoverLayer::Remove);
            }
        }
        let viewer = match scope {
            Scope::Family => Viewer::default(),
            Scope::Mine(person) => Viewer::mine(person),
        };
        if layer != before {
            let tried = match scope {
                Scope::Family => layer.clone(),
                Scope::Mine(_) => layer.on(&song.family),
            };
            let (file_layout, head) = head_of(&self.blob_path(&song.blob, &song.format))?;
            jackbird_tags::write_head(&head, &file_layout, &self.edit_of(&tried)?)?;
            match scope {
                Scope::Family => {
                    self.db()
                        .execute(
                            "update songs set family = ?1, version = version + 1, changed = ?2 where id = ?3",
                            params![serde_json::to_string(&layer).unwrap_or_default(), now() as i64, song.id],
                        )
                        .map_err(store_error)?;
                }
                Scope::Mine(person) => self.put_own_layer(person, song.id, &layer)?,
            }
        }
        self.inspect_as(&song.path, None, viewer)
    }

    /// A song as it leaves, with the family's version.
    pub fn outgoing(&self, relative: &str) -> Result<Outgoing, Error> {
        self.outgoing_as(relative, Viewer::default())
    }

    /// A song as it leaves for `viewer`: its head with the layers they see written in, then its
    /// blob.
    pub fn outgoing_as(&self, relative: &str, viewer: Viewer) -> Result<Outgoing, Error> {
        let song = self.song_or_not_found(&clean(relative)?)?;
        let (layer, _) = self.seen(&song, viewer);
        self.outgoing_under(&song, &layer)
    }

    fn outgoing_under(&self, song: &Song, layer: &Layer) -> Result<Outgoing, Error> {
        let blob = self.blob_path(&song.blob, &song.format);
        let (layout, head) = head_of(&blob)?;
        let (head, from) = if layer.is_empty() {
            let len = (layout.tags.end - layout.tags.start) as usize;
            (head[..len].to_vec(), layout.tags.end)
        } else {
            let splice = jackbird_tags::write_head(&head, &layout, &self.edit_of(layer)?)?;
            (splice.with, splice.replace.end)
        };
        Ok(Outgoing {
            at: layout.tags.start,
            head,
            from,
            to: song.size,
            name: name_of(&song.path),
            mime: mime_of(&song.format),
            blob,
        })
    }
}

static UPLOADS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
