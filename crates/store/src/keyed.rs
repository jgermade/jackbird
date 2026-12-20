//! The file's key and style in the catalogue (RECORD/2026-12-15.song-classification.WIP.md, 2e,
//! 2026-12-20): read at import since then; once, for the songs imported before, read again from
//! each blob's head. A blob never changes, so what it says is what the import would have read.

use super::*;

/// This migration's name in the catalogue's `migrations`.
const KEYS_AND_STYLES: &str = "fields-key-style";

impl Library {
    /// Once: each song's `file` takes the key and style its blob's tags have, the rest of it kept
    /// as it is; a blob that cannot be read is left as it was. Neither the song's version nor its
    /// date change: the interfaces take a song's key and style with its classification, in every
    /// list (`/library/tracks`), and need not read it again. How many songs took one.
    pub fn keys_and_styles(&self) -> Result<usize, Error> {
        if self.migrated(KEYS_AND_STYLES)? {
            return Ok(0);
        }
        let songs: Vec<(i64, String, String, String)> = {
            let db = self.db();
            let mut statement = db
                .prepare("select id, blob, format, file from songs order by id")
                .map_err(store_error)?;
            statement
                .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)))
                .and_then(|rows| rows.collect::<Result<Vec<_>, _>>())
                .map_err(store_error)?
        };
        let mut taken = Vec::new();
        for (id, blob, format, file) in songs {
            let Ok(mut fields) = serde_json::from_str::<FieldsJson>(&file) else {
                continue;
            };
            let Ok((layout, head)) = head_of(&self.blob_path(&blob, &format)) else {
                continue;
            };
            let Ok(tags) = jackbird_tags::read_head(&head, &layout) else {
                continue;
            };
            // As the import takes them (`FieldsJson::from`), so that the same file brought again
            // is the same song, not a suggestion.
            let (key, style) = (tags.fields.key, tags.fields.style);
            if (key.is_empty() && style.is_empty()) || (fields.key == key && fields.style == style) {
                continue;
            }
            fields.key = key;
            fields.style = style;
            taken.push((
                id,
                serde_json::to_string(&fields).map_err(|error| Error::Io(error.to_string()))?,
            ));
        }
        {
            let mut db = self.db();
            let batch = db.transaction().map_err(store_error)?;
            for (id, file) in &taken {
                batch
                    .execute("update songs set file = ?1 where id = ?2", params![file, id])
                    .map_err(store_error)?;
            }
            batch.commit().map_err(store_error)?;
        }
        self.mark_migrated(KEYS_AND_STYLES)?;
        Ok(taken.len())
    }
}
