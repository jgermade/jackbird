//! What the library's songs sound like (RECORD/2026-12-15.song-classification.WIP.md, 1d part
//! three): each blob's analysis (`jackbird_analysis::Analysis`), kept in the catalogue by the blob's
//! name. A blob's audio never changes, so it is analysed once, again only by a newer analyser.
//!
//! The service analyses (`jackbird-service`'s worker); the store keeps and gives.

use std::collections::HashMap;
use std::path::PathBuf;

use jackbird_analysis::{Analysis, VERSION};
use jackbird_core::Error;
use rusqlite::{OptionalExtension, params};

use super::{Library, store_error};

pub(super) const SCHEMA: &str = "
create table if not exists analysis (
  blob text primary key,
  version integer not null,
  json text not null
);
";

/// A blob to analyse: its name, and its file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToAnalyse {
    /// Its name: the SHA-256 of its audio.
    pub blob: String,
    /// Its file.
    pub path: PathBuf,
}

impl Library {
    /// The blobs of the songs (out of the trash) with no analysis, or an older analyser's, once
    /// each, in the order they came.
    pub fn to_analyse(&self) -> Result<Vec<ToAnalyse>, Error> {
        let db = self.db();
        let mut query = db
            .prepare(
                "select blob, min(format) from songs
                 where trashed is null
                   and blob not in (select blob from analysis where version >= ?1)
                 group by blob order by min(id)",
            )
            .map_err(store_error)?;
        let found = query
            .query_map(params![VERSION], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .and_then(|rows| rows.collect::<Result<Vec<_>, _>>())
            .map_err(store_error)?;
        Ok(found
            .into_iter()
            .map(|(blob, format)| ToAnalyse {
                path: self.blob_path(&blob, &format),
                blob,
            })
            .collect())
    }

    /// Keeps a blob's analysis.
    pub fn set_analysis(&self, blob: &str, analysis: &Analysis) -> Result<(), Error> {
        let json = serde_json::to_string(analysis).map_err(|error| Error::Io(error.to_string()))?;
        self.db()
            .execute(
                "insert into analysis (blob, version, json) values (?1, ?2, ?3)
                 on conflict (blob) do update set version = excluded.version, json = excluded.json",
                params![blob, analysis.version, json],
            )
            .map_err(store_error)?;
        Ok(())
    }

    /// A blob's analysis, if it has one.
    pub fn analysis(&self, blob: &str) -> Result<Option<Analysis>, Error> {
        let json: Option<String> = self
            .db()
            .query_row("select json from analysis where blob = ?1", params![blob], |row| {
                row.get(0)
            })
            .optional()
            .map_err(store_error)?;
        Ok(json.and_then(|json| serde_json::from_str(&json).ok()))
    }

    /// Every blob's analysis, by the blob's name.
    pub fn analyses(&self) -> Result<HashMap<String, Analysis>, Error> {
        let db = self.db();
        let mut query = db.prepare("select blob, json from analysis").map_err(store_error)?;
        let found = query
            .query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)))
            .and_then(|rows| rows.collect::<Result<Vec<_>, _>>())
            .map_err(store_error)?;
        Ok(found
            .into_iter()
            .filter_map(|(blob, json)| Some((blob, serde_json::from_str(&json).ok()?)))
            .collect())
    }
}
