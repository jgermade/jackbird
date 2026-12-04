//! Covers as jackbird keeps them, references to a picture kept once (in `TrackMetadata` and in
//! `.meta/`) or data URLs (one just chosen, or as an older `.meta/` holds them), and as the tag
//! engine takes them, bytes and a MIME type; and the edit that saves a track's tags. From
//! `src/helpers/cover.ts`.

use super::js::{base64_decode, base64_encode};
use super::types::TrackMetadata;

/// A picture's bytes and MIME type.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct WireCover {
    /// Its type.
    pub mime: String,
    /// Its bytes.
    pub data: Vec<u8>,
}

/// A picture as a data URL.
pub fn cover_to_data_url(cover: &WireCover) -> String {
    let mime = if cover.mime.is_empty() {
        "image/jpeg"
    } else {
        &cover.mime
    };
    format!("data:{mime};base64,{}", base64_encode(&cover.data))
}

/// A data URL's picture, or none when it is not a base64 data URL.
pub fn data_url_to_cover(url: &str) -> Option<WireCover> {
    let rest = url.strip_prefix("data:")?;
    let mime_end = rest.find([';', ','])?;
    let (mime, rest) = rest.split_at(mime_end);
    let comma = rest.find(',')?;
    let (parameters, data) = (&rest[..comma], &rest[comma + 1..]);
    // `;a;b;base64`: the parameters, the last of them `base64`.
    if !parameters.starts_with(';') || parameters.rsplit(';').next() != Some("base64") {
        return None;
    }
    let data = base64_decode(data)?;
    Some(WireCover {
        mime: if mime.is_empty() {
            "image/jpeg".into()
        } else {
            mime.into()
        },
        data,
    })
}

/// Bytes from base64, or none when it is not base64.
pub fn from_base64(text: &str) -> Option<Vec<u8>> {
    base64_decode(text)
}

/// A reference to a cover kept once: `jackbird-cover:<name>`, in place of the picture itself.
pub const COVER_REF: &str = "jackbird-cover:";

/// Two 32-bit FNV-1a hashes of the bytes, one from the standard offset and one from another.
fn fnv(data: &[u8]) -> (u32, u32) {
    data.iter()
        .fold((0x811c_9dc5, 0x0100_0193 ^ 0x5bd1_e995), |(one, two), &byte| {
            (
                (one ^ u32::from(byte)).wrapping_mul(0x0100_0193),
                (two ^ u32::from(byte)).wrapping_mul(0x0100_0193),
            )
        })
}

/// The types a cover may be, and their extensions, in order.
const EXTENSIONS: [(&str, &str); 6] = [
    ("image/jpeg", "jpg"),
    ("image/jpg", "jpg"),
    ("image/png", "png"),
    ("image/gif", "gif"),
    ("image/webp", "webp"),
    ("image/bmp", "bmp"),
];

/// A picture's name: its hashes and length in hex, and its type's extension.
pub fn cover_name(cover: &WireCover) -> String {
    let (one, two) = fnv(&cover.data);
    let mime = if cover.mime.is_empty() {
        "image/jpeg".into()
    } else {
        cover.mime.to_lowercase()
    };
    let extension = EXTENSIONS
        .iter()
        .find(|(one, _)| *one == mime)
        .map_or("img", |(_, extension)| extension);
    format!("{one:08x}{two:08x}-{:x}.{extension}", cover.data.len())
}

/// The type a cover's name says, by its extension.
pub fn cover_mime(name: &str) -> &'static str {
    let extension = &name[name.rfind('.').map_or(0, |dot| dot + 1)..];
    EXTENSIONS
        .iter()
        .find(|(_, one)| *one == extension)
        .map_or("image/jpeg", |(mime, _)| mime)
}

/// A reference to a cover by its name.
pub fn cover_ref(name: &str) -> String {
    format!("{COVER_REF}{name}")
}

/// The name a reference points to, or none for anything else (a data URL, nothing). Only a name
/// as `cover_name` makes it: never a path.
pub fn ref_name(value: Option<&str>) -> Option<&str> {
    let name = value?.strip_prefix(COVER_REF)?;
    let (hashes, rest) = name.split_once('-')?;
    let (length, extension) = rest.split_once('.')?;
    let hex = |text: &str| !text.is_empty() && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
    let shaped = hashes.len() == 16
        && hex(hashes)
        && hex(length)
        && !extension.is_empty()
        && extension.bytes().all(|b| b.is_ascii_lowercase());
    shaped.then_some(name)
}

/// What a save does to the cover.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CoverEdit {
    /// It stays.
    Keep,
    /// It becomes this one.
    Set(WireCover),
    /// It goes.
    Remove,
}

/// What a write does: a field left out stays, "" removes it; the cover is kept, set or removed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WireEdit {
    /// The fields written, by their wire names, in the engine's order.
    pub fields: Vec<(&'static str, String)>,
    /// The cover.
    pub cover: CoverEdit,
}

/// A text field of the tags, read.
type Text = fn(&TrackMetadata) -> &String;
/// An id of the tags, read.
type Id = fn(&TrackMetadata) -> &Option<String>;

/// The edit that saves `metadata` over a track whose tags were `previous`: the first six fields
/// (the engine leaves alone those that do not change, and removes the empty ones), and the disc,
/// album artist, compilation, composer, comment, BPM and lyrics when they change, and an id given
/// when it differs; the cover kept when it is the track's own, removed when the form has none, else
/// set.
pub fn edit_for(previous: &TrackMetadata, metadata: &TrackMetadata) -> WireEdit {
    let mut fields: Vec<(&'static str, String)> = vec![
        ("title", metadata.title.clone()),
        ("artist", metadata.artist.clone()),
        ("album", metadata.album.clone()),
        ("year", metadata.year.clone()),
        ("genre", metadata.genre.clone()),
        ("track", metadata.track_number.clone()),
    ];
    // The fields that came later, only when they change: a library read before them holds them
    // empty, which must not empty the file's.
    let later: [(&'static str, Text); 7] = [
        ("disc", |m| &m.disc_number),
        ("albumArtist", |m| &m.album_artist),
        ("compilation", |m| &m.compilation),
        ("composer", |m| &m.composer),
        ("comment", |m| &m.comment),
        ("lyrics", |m| &m.lyrics),
        ("bpm", |m| &m.bpm),
    ];
    for (wire, field) in later {
        if field(metadata) != field(previous) {
            fields.push((wire, field(metadata).clone()));
        }
    }
    // The ids: only one given, and only when it differs (absent: the file's is left as it is).
    let ids: [(&'static str, Id); 7] = [
        ("mbAlbumId", |m| &m.mb_album_id),
        ("mbReleaseGroupId", |m| &m.mb_release_group_id),
        ("mbAlbumArtistId", |m| &m.mb_album_artist_id),
        ("mbReleaseTrackId", |m| &m.mb_release_track_id),
        ("mbRecordingId", |m| &m.mb_recording_id),
        ("discogsReleaseId", |m| &m.discogs_release_id),
        ("jackbirdTrackId", |m| &m.jackbird_track_id),
    ];
    for (wire, id) in ids {
        if let Some(now) = id(metadata)
            && now != id(previous).as_deref().unwrap_or_default()
        {
            fields.push((wire, now.clone()));
        }
    }
    let cover = if metadata.cover_data_url == previous.cover_data_url {
        CoverEdit::Keep
    } else {
        match &metadata.cover_data_url {
            None => CoverEdit::Remove,
            Some(url) => data_url_to_cover(url).map_or(CoverEdit::Keep, CoverEdit::Set),
        }
    };
    WireEdit { fields, cover }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_round_trips_any_length() {
        for length in 0..10u8 {
            let data: Vec<u8> = (0..length).map(|at| at.wrapping_mul(37)).collect();
            let url = cover_to_data_url(&WireCover {
                mime: "image/png".into(),
                data: data.clone(),
            });
            assert_eq!(data_url_to_cover(&url).map(|cover| cover.data), Some(data));
        }
        assert_eq!(from_base64("AQ"), Some(vec![1]));
        assert_eq!(from_base64(" A Q = = "), Some(vec![1]));
        assert_eq!(from_base64("A"), None);
    }
}
