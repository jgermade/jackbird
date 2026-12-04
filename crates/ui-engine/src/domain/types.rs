//! The interface's types the helpers share (`src/types.ts`), as the wire and the fixtures carry
//! them: camelCase, a missing optional field left out.

use serde::{Deserialize, Serialize};

/// How the library lists a root: its folders, or grouped by tags, or its playlists.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
pub enum LibraryView {
    /// Its folders.
    Files,
    /// Its playlists.
    Playlists,
    /// By artist.
    Artists,
    /// By album artist, then album.
    AlbumsByArtist,
    /// By album.
    Albums,
    /// Its compilations.
    Compilations,
}

/// What a tree row is.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum RowKind {
    /// A folder (Files) or a group (the other views).
    Album,
    /// A disc of an album.
    Disc,
    /// A song.
    Track,
}

/// One row of the library's tree (`WizardTreeRow`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct TreeRow {
    /// Unique in the tree.
    pub key: String,
    /// A folder, a disc or a song.
    pub kind: Option<RowKind>,
    /// A folder's path (Files), or a group's key (the other views): what opens and closes it.
    pub album: String,
    /// Its name.
    pub label: String,
    /// The row it is under.
    pub parent_key: Option<String>,
    /// How deep it is.
    pub depth: u32,
    /// A disc's number.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub disc: Option<String>,
    /// Open.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expanded: Option<bool>,
    /// With the songs out of the tree: a folder or group that holds no other.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub leaf: Option<bool>,
    /// A song's id.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub track_id: Option<String>,
    /// A song's number.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub track_number: Option<String>,
    /// A song's artist.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub artist: Option<String>,
    /// A song's path in the root.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub relative_path: Option<String>,
    /// A song's codec, as its mark shows it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
    /// Small text at the row's end.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub meta: Option<String>,
    /// An album's line under its name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sub: Option<String>,
    /// An album's cover, as its tracks hold it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cover: Option<String>,
    /// Drawn with a cover's room.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub framed: Option<bool>,
    /// Its picture drawn round: an artist's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub round: Option<bool>,
    /// A view's group: its tracks' ids, in the order they play.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub track_ids: Option<Vec<String>>,
    /// The view a row belongs to, when it is not Files.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub in_view: Option<LibraryView>,
    /// A playlist's path.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub playlist: Option<String>,
    /// An entry's place in its playlist.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub playlist_index: Option<u32>,
    /// The liked songs' list.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub liked: Option<bool>,
    /// "All songs".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub all_songs: Option<bool>,
    /// A playlist entry that is not in the library.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub missing: Option<bool>,
    /// A song whose tags are not read yet.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pending: Option<bool>,
}

/// A track's tags (`TrackMetadata`): the text fields, the cover, and the ids a file may carry.
/// A field a record kept before it existed reads as empty.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct TrackMetadata {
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
    /// The track, `n` or `n/total`.
    pub track_number: String,
    /// The disc, `n` or `n/total`.
    pub disc_number: String,
    /// The album's artist, when it is not each track's.
    pub album_artist: String,
    /// Part of a compilation: "1" (or as the file holds it); "" when not.
    pub compilation: String,
    /// Who wrote the music.
    pub composer: String,
    /// The comment.
    pub comment: String,
    /// The lyrics, unsynchronised.
    pub lyrics: String,
    /// Beats per minute, a whole number as text; "" when not known.
    pub bpm: String,
    /// The cover, as a data URL; none without one.
    pub cover_data_url: Option<String>,
    /// MusicBrainz' release.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mb_album_id: Option<String>,
    /// MusicBrainz' release group.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mb_release_group_id: Option<String>,
    /// MusicBrainz' album artist.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mb_album_artist_id: Option<String>,
    /// MusicBrainz' release track.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mb_release_track_id: Option<String>,
    /// MusicBrainz' recording.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mb_recording_id: Option<String>,
    /// Discogs' release.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub discogs_release_id: Option<String>,
    /// jackbird's own identity of the song.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub jackbird_track_id: Option<String>,
}

/// A text field of the tags (every field but the cover and the ids).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[serde(rename_all = "camelCase")]
#[allow(missing_docs)]
pub enum TextField {
    Title,
    Artist,
    Album,
    Year,
    Genre,
    TrackNumber,
    DiscNumber,
    AlbumArtist,
    Compilation,
    Composer,
    Comment,
    Lyrics,
    Bpm,
}

impl TrackMetadata {
    /// A text field's value.
    pub fn get(&self, field: TextField) -> &str {
        match field {
            TextField::Title => &self.title,
            TextField::Artist => &self.artist,
            TextField::Album => &self.album,
            TextField::Year => &self.year,
            TextField::Genre => &self.genre,
            TextField::TrackNumber => &self.track_number,
            TextField::DiscNumber => &self.disc_number,
            TextField::AlbumArtist => &self.album_artist,
            TextField::Compilation => &self.compilation,
            TextField::Composer => &self.composer,
            TextField::Comment => &self.comment,
            TextField::Lyrics => &self.lyrics,
            TextField::Bpm => &self.bpm,
        }
    }

    /// A text field, to change.
    pub fn get_mut(&mut self, field: TextField) -> &mut String {
        match field {
            TextField::Title => &mut self.title,
            TextField::Artist => &mut self.artist,
            TextField::Album => &mut self.album,
            TextField::Year => &mut self.year,
            TextField::Genre => &mut self.genre,
            TextField::TrackNumber => &mut self.track_number,
            TextField::DiscNumber => &mut self.disc_number,
            TextField::AlbumArtist => &mut self.album_artist,
            TextField::Compilation => &mut self.compilation,
            TextField::Composer => &mut self.composer,
            TextField::Comment => &mut self.comment,
            TextField::Lyrics => &mut self.lyrics,
            TextField::Bpm => &mut self.bpm,
        }
    }
}

/// A file's audio (`AudioProps`, crates/tags' `Audio`): its length, rates, channels and depth.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct AudioProps {
    /// Its length.
    pub duration_ms: f64,
    /// kbit/s; its average for a variable one.
    pub bitrate: f64,
    /// Hz; 0 where it is not known.
    pub sample_rate: f64,
    /// Its channels.
    pub channels: f64,
    /// Bits per sample; 0 for MP3.
    pub bits: f64,
    /// A variable bitrate.
    pub vbr: bool,
    /// Its type as an iPod's database names it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
}

/// A track of a root (`Track`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Track {
    /// Its id.
    pub id: String,
    /// Its file's name.
    pub name: String,
    /// Its path in the root.
    pub relative_path: String,
    /// Its size in bytes.
    pub size: f64,
    /// Its checksum.
    pub checksum: String,
    /// The whole file's checksum.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub full_checksum: Option<String>,
    /// Its audio's checksum.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub audio_checksum: Option<String>,
    /// When it was last changed (ms).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_modified: Option<f64>,
    /// When it was last verified.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_verified_at: Option<String>,
    /// Its tags.
    pub metadata: TrackMetadata,
    /// Its audio, when known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub audio: Option<AudioProps>,
    /// Its tags not read yet.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pending: Option<bool>,
}

/// One entry of a playlist (`PlaylistEntry`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistEntry {
    /// The track's path in the root; none when it cannot be resolved.
    pub path: Option<String>,
    /// The line as the file had it.
    pub raw: String,
    /// From `#EXTINF`, when there was one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// From `#EXTINF`, in seconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration: Option<f64>,
}

/// A playlist of a root (`Playlist`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Playlist {
    /// Its path in the root.
    pub path: String,
    /// Its file name without the extension.
    pub name: String,
    /// Its entries.
    pub entries: Vec<PlaylistEntry>,
}
