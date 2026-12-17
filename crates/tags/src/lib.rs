//! jackbird's tag engine: the fields it edits (title, artist, album, year,
//! genre, track, disc, album artist, compilation) and the cover, over MP3 (ID3v2), FLAC (Vorbis
//! comments) and MPEG-4 audio (`.m4a`: iTunes' `ilst`; `RECORD/2026-11-28.aac-m4a.WIP.md`), the
//! audio region its checksums hash, and writes that keep
//! everything they do not edit.
//!
//! Every write is checked before its bytes are given back, or refused:
//!
//! 1. the result is read again, and gives the fields and cover asked for;
//! 2. its audio region (and whatever follows it: ID3v1, APEv2) is
//!    byte-identical to the source's;
//! 3. every frame (ID3v2), block and comment entry (FLAC) of the source that
//!    the edit does not touch is in the result, byte for byte, in order.
//!
//! No I/O, no dependencies but jackbird's own `jackbird-id3`, `jackbird-flac` and
//! `jackbird-mp4`. See `RECORD/2026-08-11.musikmatch-rust-migration.WIP.md`
//! (21:45 to 22:20).

mod audio;
mod flac;
mod genre;
mod mp3;
mod mp4;
pub mod mpeg;
mod region;
mod year;

use std::fmt;

pub use audio::{AUDIO_PROBE, Audio, audio};
pub use genre::{GENRE_SEPARATOR, genres};
pub use jackbird_id3::genre_name;
pub use region::{FIRST_HEAD, FileLayout, Layout, TAIL_LEN, audio_region, format_of, layout};

/// The formats the engine reads and writes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    /// MPEG audio with ID3v2 tags.
    Mp3,
    /// FLAC with Vorbis comments.
    Flac,
    /// MPEG-4 audio (`.m4a`: AAC, Apple Lossless) with iTunes' `ilst`.
    Mp4,
}

/// One of the fields.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    /// The track's title.
    Title,
    /// The track's artist.
    Artist,
    /// The album.
    Album,
    /// The year, or a date.
    Year,
    /// The genre.
    Genre,
    /// The track number, `n` or `n/total`.
    Track,
    /// The disc number, `n` or `n/total`.
    Disc,
    /// The album's artist, when it is not each track's.
    AlbumArtist,
    /// Part of a compilation: `1`, or as the file holds it (iTunes' `TCMP`,
    /// Vorbis' `COMPILATION`).
    Compilation,
    /// Who wrote the music.
    Composer,
    /// A comment: ID3's `COMM` with no description (iTunes' own, described, are not it).
    Comment,
    /// The lyrics, unsynchronised: ID3's `USLT` with no description.
    Lyrics,
    /// Beats per minute, a whole number: ID3's `TBPM`, Vorbis' `BPM`.
    Bpm,
    /// MusicBrainz' release (`TXXX:MusicBrainz Album Id`, `MUSICBRAINZ_ALBUMID`).
    MbAlbumId,
    /// MusicBrainz' release group (`TXXX:MusicBrainz Release Group Id`, `MUSICBRAINZ_RELEASEGROUPID`).
    MbReleaseGroupId,
    /// MusicBrainz' album artist (`TXXX:MusicBrainz Album Artist Id`, `MUSICBRAINZ_ALBUMARTISTID`).
    MbAlbumArtistId,
    /// MusicBrainz' track of the release (`TXXX:MusicBrainz Release Track Id`, `MUSICBRAINZ_RELEASETRACKID`).
    MbReleaseTrackId,
    /// MusicBrainz' recording (`UFID` owned by `http://musicbrainz.org`, `MUSICBRAINZ_TRACKID`).
    MbRecordingId,
    /// Discogs' release (`TXXX:DISCOGS_RELEASE_ID`, `DISCOGS_RELEASE_ID`).
    DiscogsReleaseId,
    /// jackbird's own identity of the song, given once (`TXXX:jackbird track_id`, `JACKBIRD_TRACK_ID`).
    JackbirdTrackId,
    /// The musical key, as DJ programs write it (`Am`, `F#`, or Camelot's `8A`): ID3's `TKEY`,
    /// Vorbis' `INITIALKEY`, MP4's `----:com.apple.iTunes:initialkey`.
    Key,
    /// The styles, finer than the genres (Discogs' "Deep House"), several joined by `;`: one
    /// `STYLE` each in FLAC, `TXXX:STYLE` and `----:com.apple.iTunes:STYLE` one text.
    Style,
    /// ReplayGain's track gain, `-7.25 dB`: `REPLAYGAIN_TRACK_GAIN` (`TXXX:` and `----:` alike).
    ReplayGainTrackGain,
    /// ReplayGain's track peak, `0.988525` (full scale 1): `REPLAYGAIN_TRACK_PEAK`.
    ReplayGainTrackPeak,
}

impl Field {
    /// Every field: the wire's ([`Field::WIRE`]), then those the web app does not edit.
    pub const ALL: [Field; 24] = [
        Field::Title,
        Field::Artist,
        Field::Album,
        Field::Year,
        Field::Genre,
        Field::Track,
        Field::Disc,
        Field::AlbumArtist,
        Field::Compilation,
        Field::Composer,
        Field::Comment,
        Field::Lyrics,
        Field::Bpm,
        Field::MbAlbumId,
        Field::MbReleaseGroupId,
        Field::MbAlbumArtistId,
        Field::MbReleaseTrackId,
        Field::MbRecordingId,
        Field::DiscogsReleaseId,
        Field::JackbirdTrackId,
        Field::Key,
        Field::Style,
        Field::ReplayGainTrackGain,
        Field::ReplayGainTrackPeak,
    ];

    /// The fields on the wire (`crates/tags-wasm`), in its order: the six the engine started with,
    /// then those added after them.
    pub const WIRE: [Field; 20] = {
        let mut wire = [Field::Title; 20];
        let mut index = 0;
        while index < 20 {
            wire[index] = Field::ALL[index];
            index += 1;
        }
        wire
    };
}

/// The fields as text, as jackbird's `TrackMetadata` holds them. An
/// empty string is a field the file does not have.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Fields {
    /// The track's title.
    pub title: String,
    /// The track's artist (several values joined by `/`).
    pub artist: String,
    /// The album.
    pub album: String,
    /// The year, or a date, as the file holds it.
    pub year: String,
    /// The genres, as the file holds them (`(17)` included), several joined by
    /// [`GENRE_SEPARATOR`]: FLAC's every `GENRE`, ID3v2.4's every value ([`genres`] lists them).
    pub genre: String,
    /// The track number, `n` or `n/total`.
    pub track: String,
    /// The disc number, `n` or `n/total`.
    pub disc: String,
    /// The album's artist.
    pub album_artist: String,
    /// Part of a compilation: `1`, or as the file holds it; empty when not.
    pub compilation: String,
    /// Who wrote the music.
    pub composer: String,
    /// The comment.
    pub comment: String,
    /// The lyrics.
    pub lyrics: String,
    /// Beats per minute.
    pub bpm: String,
    /// MusicBrainz' release (`TXXX:MusicBrainz Album Id`, `MUSICBRAINZ_ALBUMID`).
    pub mb_album_id: String,
    /// MusicBrainz' release group (`TXXX:MusicBrainz Release Group Id`, `MUSICBRAINZ_RELEASEGROUPID`).
    pub mb_release_group_id: String,
    /// MusicBrainz' album artist (`TXXX:MusicBrainz Album Artist Id`, `MUSICBRAINZ_ALBUMARTISTID`).
    pub mb_album_artist_id: String,
    /// MusicBrainz' track of the release (`TXXX:MusicBrainz Release Track Id`, `MUSICBRAINZ_RELEASETRACKID`).
    pub mb_release_track_id: String,
    /// MusicBrainz' recording (`UFID` owned by `http://musicbrainz.org`, `MUSICBRAINZ_TRACKID`).
    pub mb_recording_id: String,
    /// Discogs' release (`TXXX:DISCOGS_RELEASE_ID`, `DISCOGS_RELEASE_ID`).
    pub discogs_release_id: String,
    /// jackbird's own identity of the song, given once (`TXXX:jackbird track_id`, `JACKBIRD_TRACK_ID`).
    pub jackbird_track_id: String,
    /// The musical key (`TKEY`, `INITIALKEY`, `----:com.apple.iTunes:initialkey`).
    pub key: String,
    /// The styles, several joined by [`GENRE_SEPARATOR`]: FLAC's every `STYLE`.
    pub style: String,
    /// ReplayGain's track gain (`REPLAYGAIN_TRACK_GAIN`).
    pub replaygain_track_gain: String,
    /// ReplayGain's track peak (`REPLAYGAIN_TRACK_PEAK`).
    pub replaygain_track_peak: String,
}

impl Fields {
    /// One field's value.
    pub fn get(&self, field: Field) -> &str {
        match field {
            Field::Title => &self.title,
            Field::Artist => &self.artist,
            Field::Album => &self.album,
            Field::Year => &self.year,
            Field::Genre => &self.genre,
            Field::Track => &self.track,
            Field::Disc => &self.disc,
            Field::AlbumArtist => &self.album_artist,
            Field::Compilation => &self.compilation,
            Field::Composer => &self.composer,
            Field::Comment => &self.comment,
            Field::Lyrics => &self.lyrics,
            Field::Bpm => &self.bpm,
            Field::MbAlbumId => &self.mb_album_id,
            Field::MbReleaseGroupId => &self.mb_release_group_id,
            Field::MbAlbumArtistId => &self.mb_album_artist_id,
            Field::MbReleaseTrackId => &self.mb_release_track_id,
            Field::MbRecordingId => &self.mb_recording_id,
            Field::DiscogsReleaseId => &self.discogs_release_id,
            Field::JackbirdTrackId => &self.jackbird_track_id,
            Field::Key => &self.key,
            Field::Style => &self.style,
            Field::ReplayGainTrackGain => &self.replaygain_track_gain,
            Field::ReplayGainTrackPeak => &self.replaygain_track_peak,
        }
    }

    fn set(&mut self, field: Field, value: String) {
        match field {
            Field::Title => self.title = value,
            Field::Artist => self.artist = value,
            Field::Album => self.album = value,
            Field::Year => self.year = value,
            Field::Genre => self.genre = value,
            Field::Track => self.track = value,
            Field::Disc => self.disc = value,
            Field::AlbumArtist => self.album_artist = value,
            Field::Compilation => self.compilation = value,
            Field::Composer => self.composer = value,
            Field::Comment => self.comment = value,
            Field::Lyrics => self.lyrics = value,
            Field::Bpm => self.bpm = value,
            Field::MbAlbumId => self.mb_album_id = value,
            Field::MbReleaseGroupId => self.mb_release_group_id = value,
            Field::MbAlbumArtistId => self.mb_album_artist_id = value,
            Field::MbReleaseTrackId => self.mb_release_track_id = value,
            Field::MbRecordingId => self.mb_recording_id = value,
            Field::DiscogsReleaseId => self.discogs_release_id = value,
            Field::JackbirdTrackId => self.jackbird_track_id = value,
            Field::Key => self.key = value,
            Field::Style => self.style = value,
            Field::ReplayGainTrackGain => self.replaygain_track_gain = value,
            Field::ReplayGainTrackPeak => self.replaygain_track_peak = value,
        }
    }
}

/// A cover: the image's bytes and its MIME type.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cover {
    /// The image's bytes.
    pub data: Vec<u8>,
    /// Its MIME type (`image/jpeg`).
    pub mime: String,
}

impl Cover {
    /// Its name, as `coverName` (`src/helpers/cover.ts`) makes it: two 32-bit FNV-1a hashes of its
    /// bytes (one from the standard offset, one from another), its length, in hex, and its type's
    /// extension. The interface keeps each picture once by this name (`src/lib/covers.ts`).
    pub fn name(&self) -> String {
        let (mut one, mut two) = (0x811c_9dc5_u32, 0x0100_0193_u32 ^ 0x5bd1_e995);
        for byte in &self.data {
            one = (one ^ u32::from(*byte)).wrapping_mul(0x0100_0193);
            two = (two ^ u32::from(*byte)).wrapping_mul(0x0100_0193);
        }
        let mime = if self.mime.is_empty() {
            "image/jpeg".to_string()
        } else {
            self.mime.to_lowercase()
        };
        let extension = match mime.as_str() {
            "image/jpeg" | "image/jpg" => "jpg",
            "image/png" => "png",
            "image/gif" => "gif",
            "image/webp" => "webp",
            "image/bmp" => "bmp",
            _ => "img",
        };
        format!("{one:08x}{two:08x}-{:x}.{extension}", self.data.len())
    }
}

/// What a file's tags say.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tags {
    /// The file's format.
    pub format: Format,
    /// The fields.
    pub fields: Fields,
    /// The cover shown: the front cover, else the first picture.
    pub cover: Option<Cover>,
}

/// What a write does to the cover.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum CoverEdit {
    /// Leaves the pictures as they are.
    #[default]
    Keep,
    /// Replaces the picture shown (in place) with this front cover, or adds it.
    /// The cover already shown leaves the pictures as they are.
    Set(Cover),
    /// Removes the picture shown; every other picture stays. Nothing to remove
    /// leaves the pictures as they are.
    Remove,
}

/// What a write changes: `None` leaves a field as it is, an empty string
/// removes it; a field given its current value is left alone too. The cover
/// changes as its [`CoverEdit`] says.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Edit {
    /// The new title.
    pub title: Option<String>,
    /// The new artist.
    pub artist: Option<String>,
    /// The new album.
    pub album: Option<String>,
    /// The new year: `yyyy`, `yyyy-MM` or `yyyy-MM-dd` (and v2.4's times) for MP3; any text for FLAC.
    pub year: Option<String>,
    /// The new genres, several joined by `;`: one `GENRE` each in FLAC, one value each in
    /// ID3v2.4's `TCON`, one text (`"A; B"`) where the format holds one.
    pub genre: Option<String>,
    /// The new track number.
    pub track: Option<String>,
    /// The new disc number.
    pub disc: Option<String>,
    /// The new album artist.
    pub album_artist: Option<String>,
    /// The new compilation mark (`1`, or empty to remove it).
    pub compilation: Option<String>,
    /// The new composer.
    pub composer: Option<String>,
    /// The new comment.
    pub comment: Option<String>,
    /// The new lyrics.
    pub lyrics: Option<String>,
    /// The new beats per minute.
    pub bpm: Option<String>,
    /// The new mb album id.
    pub mb_album_id: Option<String>,
    /// The new mb release group id.
    pub mb_release_group_id: Option<String>,
    /// The new mb album artist id.
    pub mb_album_artist_id: Option<String>,
    /// The new mb release track id.
    pub mb_release_track_id: Option<String>,
    /// The new mb recording id.
    pub mb_recording_id: Option<String>,
    /// The new discogs release id.
    pub discogs_release_id: Option<String>,
    /// The new jackbird track id.
    pub jackbird_track_id: Option<String>,
    /// The new key.
    pub key: Option<String>,
    /// The new styles, several joined by `;`.
    pub style: Option<String>,
    /// The new ReplayGain track gain.
    pub replaygain_track_gain: Option<String>,
    /// The new ReplayGain track peak.
    pub replaygain_track_peak: Option<String>,
    /// What happens to the cover.
    pub cover: CoverEdit,
}

impl Edit {
    /// An edit setting every field to `fields` (those equal to the file's are left alone).
    pub fn all(fields: &Fields) -> Self {
        Edit {
            title: Some(fields.title.clone()),
            artist: Some(fields.artist.clone()),
            album: Some(fields.album.clone()),
            year: Some(fields.year.clone()),
            genre: Some(fields.genre.clone()),
            track: Some(fields.track.clone()),
            disc: Some(fields.disc.clone()),
            album_artist: Some(fields.album_artist.clone()),
            compilation: Some(fields.compilation.clone()),
            composer: Some(fields.composer.clone()),
            comment: Some(fields.comment.clone()),
            lyrics: Some(fields.lyrics.clone()),
            bpm: Some(fields.bpm.clone()),
            mb_album_id: Some(fields.mb_album_id.clone()),
            mb_release_group_id: Some(fields.mb_release_group_id.clone()),
            mb_album_artist_id: Some(fields.mb_album_artist_id.clone()),
            mb_release_track_id: Some(fields.mb_release_track_id.clone()),
            mb_recording_id: Some(fields.mb_recording_id.clone()),
            discogs_release_id: Some(fields.discogs_release_id.clone()),
            jackbird_track_id: Some(fields.jackbird_track_id.clone()),
            key: Some(fields.key.clone()),
            style: Some(fields.style.clone()),
            replaygain_track_gain: Some(fields.replaygain_track_gain.clone()),
            replaygain_track_peak: Some(fields.replaygain_track_peak.clone()),
            cover: CoverEdit::Keep,
        }
    }

    /// One field's new value, if the edit sets it.
    pub fn get(&self, field: Field) -> Option<&str> {
        match field {
            Field::Title => self.title.as_deref(),
            Field::Artist => self.artist.as_deref(),
            Field::Album => self.album.as_deref(),
            Field::Year => self.year.as_deref(),
            Field::Genre => self.genre.as_deref(),
            Field::Track => self.track.as_deref(),
            Field::Disc => self.disc.as_deref(),
            Field::AlbumArtist => self.album_artist.as_deref(),
            Field::Compilation => self.compilation.as_deref(),
            Field::Composer => self.composer.as_deref(),
            Field::Comment => self.comment.as_deref(),
            Field::Lyrics => self.lyrics.as_deref(),
            Field::Bpm => self.bpm.as_deref(),
            Field::MbAlbumId => self.mb_album_id.as_deref(),
            Field::MbReleaseGroupId => self.mb_release_group_id.as_deref(),
            Field::MbAlbumArtistId => self.mb_album_artist_id.as_deref(),
            Field::MbReleaseTrackId => self.mb_release_track_id.as_deref(),
            Field::MbRecordingId => self.mb_recording_id.as_deref(),
            Field::DiscogsReleaseId => self.discogs_release_id.as_deref(),
            Field::JackbirdTrackId => self.jackbird_track_id.as_deref(),
            Field::Key => self.key.as_deref(),
            Field::Style => self.style.as_deref(),
            Field::ReplayGainTrackGain => self.replaygain_track_gain.as_deref(),
            Field::ReplayGainTrackPeak => self.replaygain_track_peak.as_deref(),
        }
    }
}

/// Which of the safeguards a write failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// Reading the result does not give the fields or the cover asked for.
    Fields(String),
    /// The audio region, or what follows it, would change.
    Audio,
    /// Something the edit does not touch would be lost or changed.
    Kept(String),
}

/// Why a file could not be read or written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// Not MP3, FLAC or MPEG-4 audio.
    NotSupported,
    /// Its tag or metadata cannot be read cleanly, so a write could lose what
    /// it could not read.
    Unreadable(String),
    /// A year that is not a date the file's tag can hold.
    InvalidYear(String),
    /// An ID3v2.2 tag: read, but not written.
    Id3v22,
    /// The tag or a block would be larger than the format allows.
    TooLarge,
    /// A safeguard failed: nothing is written.
    Refused(Refusal),
}

impl Error {
    /// A stable code for the error, for the interface's translations.
    pub fn code(&self) -> &'static str {
        match self {
            Error::NotSupported => "not-supported",
            Error::Unreadable(_) => "unreadable",
            Error::InvalidYear(_) => "invalid-year",
            Error::Id3v22 => "id3v22",
            Error::TooLarge => "too-large",
            Error::Refused(Refusal::Fields(_)) => "refused-fields",
            Error::Refused(Refusal::Audio) => "refused-audio",
            Error::Refused(Refusal::Kept(_)) => "refused-kept",
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NotSupported => write!(f, "not an MP3, FLAC or M4A file"),
            Error::Unreadable(why) => write!(f, "its tags cannot be read cleanly: {why}"),
            Error::InvalidYear(year) => write!(f, "the year {year:?} is not a date this file's tag can hold"),
            Error::Id3v22 => write!(f, "ID3v2.2 tags are read but not written"),
            Error::TooLarge => write!(f, "the tags would be larger than the format allows"),
            Error::Refused(Refusal::Fields(why)) => {
                write!(f, "refused: the result would not read back as asked ({why})")
            }
            Error::Refused(Refusal::Audio) => write!(f, "refused: the audio would change"),
            Error::Refused(Refusal::Kept(what)) => write!(f, "refused: {what} would be lost or changed"),
        }
    }
}

impl std::error::Error for Error {}

/// Reads a file's fields and cover. Lenient: what cannot be read reads as
/// empty, so an MP3 with a broken tag reads as untagged.
pub fn read(bytes: &[u8]) -> Result<Tags, Error> {
    read_format(format_of(bytes).ok_or(Error::NotSupported)?, bytes)
}

fn read_format(format: Format, bytes: &[u8]) -> Result<Tags, Error> {
    match format {
        Format::Mp3 => Ok(mp3::read(bytes)),
        Format::Flac => flac::read(bytes),
        Format::Mp4 => mp4::read(bytes),
    }
}

/// The tags of a file of this layout: `head` is the file's bytes from
/// `layout.tags.start`, at least as far as `layout.tags.end` (for every file
/// but an MPEG-4 one whose tags follow its audio, its first bytes). Reads as
/// [`read`] does on the whole file.
pub fn read_head(head: &[u8], layout: &FileLayout) -> Result<Tags, Error> {
    let format = layout.format.ok_or(Error::NotSupported)?;
    read_format(format, tags_of(head, layout)?)
}

/// The file's tags (`layout.tags`), out of `head`: its bytes from `layout.tags.start`.
fn tags_of<'a>(head: &'a [u8], layout: &FileLayout) -> Result<&'a [u8], Error> {
    usize::try_from(layout.tags.end - layout.tags.start)
        .ok()
        .and_then(|len| head.get(..len))
        .ok_or_else(|| Error::Unreadable("the bytes given are shorter than the tags".into()))
}

/// What a save writes: the file's bytes in `replace` (its tags) replaced with
/// `with`. The rest of the file, its audio and whatever follows it, stays as
/// it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Splice {
    /// The bytes replaced: the layout's `tags`.
    pub replace: std::ops::Range<u64>,
    /// What replaces them: the new tags.
    pub with: Vec<u8>,
}

/// Writes `edit` into the tags of a file of this layout (`head` is its bytes
/// from `layout.tags.start`, at least as far as `layout.tags.end`) and gives
/// the splice that saves it, checked by the safeguards: (1) the new tags read
/// back as asked, (2) they end exactly where their own header or last block
/// says the audio starts (or, after the audio, where the file ends), so the
/// source's bytes outside `tags` stay where they are, unchanged, (3) every
/// frame, block and comment the edit does not touch is kept, byte for byte
/// and in order. An edit that changes nothing gives the same bytes back.
pub fn write_head(head: &[u8], layout: &FileLayout, edit: &Edit) -> Result<Splice, Error> {
    let format = layout.format.ok_or(Error::NotSupported)?;
    let source = tags_of(head, layout)?;
    let current = read_format(format, source)?;
    let mut wanted = current.fields.clone();
    let mut changes = Vec::new();
    for field in Field::ALL {
        if let Some(value) = edit.get(field).filter(|value| *value != current.fields.get(field)) {
            // Genres and styles as they read back: each trimmed, joined by `; `.
            let value = if matches!(field, Field::Genre | Field::Style) {
                genre::joined(value)
            } else {
                value.to_owned()
            };
            if value == current.fields.get(field) {
                continue;
            }
            changes.push((field, value.clone()));
            wanted.set(field, value);
        }
    }
    let cover = match &edit.cover {
        CoverEdit::Keep => None,
        CoverEdit::Set(cover) => (current.cover.as_ref() != Some(cover)).then_some(CoverChange::Set(cover)),
        CoverEdit::Remove => current.cover.is_some().then_some(CoverChange::Remove),
    };
    let splice = |with: Vec<u8>| Splice {
        replace: layout.tags.clone(),
        with,
    };
    if changes.is_empty() && cover.is_none() {
        return Ok(splice(source.to_vec()));
    }
    let out = match format {
        Format::Mp3 => mp3::write(source, &changes, cover)?,
        Format::Flac => flac::write(source, &changes, cover)?,
        Format::Mp4 => mp4::write(source, &changes, cover)?,
    };
    let change = Change {
        changes: &changes,
        cover,
        fields: &wanted,
        shown_cover: match cover {
            Some(CoverChange::Set(cover)) => Some(cover),
            _ => current.cover.as_ref(),
        },
    };
    verify_head(format, source, &out, &change)?;
    Ok(splice(out))
}

/// The layout of a whole file, given as its head and its tail.
fn layout_of(bytes: &[u8]) -> Result<FileLayout, Error> {
    match layout(bytes, bytes, bytes.len() as u64)? {
        Layout::Known(layout) => Ok(layout),
        Layout::NeedHead(_) | Layout::NeedTail(_) => Err(Error::Unreadable("the whole file is not enough".into())),
    }
}

/// Writes `edit` into a whole file and gives the new file: [`write_head`]'s
/// splice applied, then checked again on the whole (its audio region, and
/// whatever follows it, byte-identical to the source's). An edit that
/// changes nothing gives the same bytes.
pub fn write(bytes: &[u8], edit: &Edit) -> Result<Vec<u8>, Error> {
    format_of(bytes).ok_or(Error::NotSupported)?;
    let layout = layout_of(bytes)?;
    let Splice { replace, with } = write_head(&bytes[layout.tags.start as usize..], &layout, edit)?;
    let (start, end) = (replace.start as usize, replace.end as usize);
    if with == bytes[start..end] {
        return Ok(bytes.to_vec());
    }
    let mut out = bytes[..start].to_vec();
    out.extend_from_slice(&with);
    out.extend_from_slice(&bytes[end..]);
    check_audio(bytes, &out)?;
    Ok(out)
}

/// A change of the cover that a write makes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CoverChange<'a> {
    /// The picture shown replaced with this front cover, or this one added.
    Set(&'a Cover),
    /// The picture shown removed.
    Remove,
}

/// What a write was asked to do, as the safeguards check it.
pub(crate) struct Change<'a> {
    /// The fields that change, and their new values.
    pub changes: &'a [(Field, String)],
    /// The change of the cover, if it changes.
    pub cover: Option<CoverChange<'a>>,
    /// Every field as the result must read.
    pub fields: &'a Fields,
    /// The cover the result must show. Not checked when the cover is
    /// removed: safeguard 3 checks that every other picture stays, so the one
    /// shown next is the source's.
    pub shown_cover: Option<&'a Cover>,
}

/// Safeguard 1: the result reads as asked. Not the cover after a removal:
/// safeguard 3 checks that every other picture stays, so the one shown next
/// is the source's.
fn check_fields(format: Format, out: &[u8], change: &Change<'_>) -> Result<(), Error> {
    let back = read_format(format, out).map_err(|error| Error::Refused(Refusal::Fields(error.to_string())))?;
    if back.fields != *change.fields {
        return Err(Error::Refused(Refusal::Fields(format!(
            "{:?} instead of {:?}",
            back.fields, change.fields
        ))));
    }
    if change.cover != Some(CoverChange::Remove) && back.cover.as_ref() != change.shown_cover {
        return Err(Error::Refused(Refusal::Fields("the cover".into())));
    }
    Ok(())
}

/// Safeguard 2 on whole files: the audio region, and whatever follows it,
/// byte-identical.
fn check_audio(source: &[u8], out: &[u8]) -> Result<(), Error> {
    let (before, after) = (audio_region(source), audio_region(out));
    // MPEG-4 with `moov` after the audio: the audio the same bytes, and nothing before it moved
    // (`moov`, after it, is what changed, and safeguard 3 checks it).
    if format_of(source) == Some(Format::Mp4)
        && before.start == after.start
        && mp4::declared_end(source) == Some(source.len())
    {
        if source[..before.end] != out[..after.end] {
            return Err(Error::Refused(Refusal::Audio));
        }
        return Ok(());
    }
    if source[before.start..] != out[after.start..] || before.len() != after.len() {
        return Err(Error::Refused(Refusal::Audio));
    }
    Ok(())
}

/// Safeguard 3: everything untouched kept, checked by each format.
fn check_kept(format: Format, source: &[u8], out: &[u8], change: &Change<'_>) -> Result<(), Error> {
    match format {
        Format::Mp3 => mp3::check_kept(source, out, change.changes, change.cover),
        Format::Flac => flac::check_kept(source, out, change.changes, change.cover),
        Format::Mp4 => mp4::check_kept(source, out, change.changes, change.cover),
    }
}

/// The three safeguards on whole files, as the tests drive them; a save runs
/// [`verify_head`] on the tags, then [`check_audio`] on the whole.
#[cfg(test)]
pub(crate) fn verify(format: Format, source: &[u8], out: &[u8], change: &Change<'_>) -> Result<(), Error> {
    check_fields(format, out, change)?;
    check_audio(source, out)?;
    check_kept(format, source, out, change)
}

/// The safeguards on new tags alone (`out`), against the source's (`source`,
/// the bytes of its layout's `tags`): (1) and (3) as [`verify`]; (2) the new tags
/// end exactly where their own header (MP3) or last block (FLAC) says, so
/// the audio that follows them is where it was in the source.
pub(crate) fn verify_head(format: Format, source: &[u8], out: &[u8], change: &Change<'_>) -> Result<(), Error> {
    check_fields(format, out, change)?;
    if region::declared_end(out, format) != Some(out.len()) {
        return Err(Error::Refused(Refusal::Audio));
    }
    check_kept(format, source, out, change)
}

#[cfg(test)]
mod tests;
