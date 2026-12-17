//! The interface's types the helpers share (`src/types.ts`), as the wire and the fixtures carry
//! them: camelCase, a missing optional field left out.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// A number as JavaScript writes it in JSON: a whole one without a point (`1000`, not `1000.0`).
pub fn js_number<S: serde::Serializer>(number: &f64, serializer: S) -> Result<S::Ok, S::Error> {
    if number.fract() == 0.0 && number.abs() < 9_007_199_254_740_992.0 {
        serializer.serialize_i64(*number as i64)
    } else {
        serializer.serialize_f64(*number)
    }
}

/// `js_number`, for a number that may be absent.
pub fn js_number_option<S: serde::Serializer>(number: &Option<f64>, serializer: S) -> Result<S::Ok, S::Error> {
    match number {
        Some(number) => js_number(number, serializer),
        None => serializer.serialize_none(),
    }
}

/// How the library lists a root: its folders, or grouped by tags, or its playlists.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
pub enum LibraryView {
    /// Its folders.
    Files,
    /// Its playlists.
    Playlists,
    /// By album artist, then album. (A view by artist alone, "artists", is no more: the owner,
    /// 2026-12-17, "el modo sólo Artistas no hace falta"; kept as it, it opens this one.)
    #[serde(alias = "artists")]
    AlbumsByArtist,
    /// By album.
    Albums,
    /// Its compilations.
    Compilations,
}

/// What a tree row is.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum TreeRowKind {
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
    pub kind: Option<TreeRowKind>,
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

/// A text field as a record may hold it: `null` (an older or hand-made one) reads as empty, as the
/// TypeScript's `String(value ?? "")` reads it.
fn text<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<String, D::Error> {
    Ok(Option::<String>::deserialize(deserializer)?.unwrap_or_default())
}

/// What joins a song's genres in its genre text (`"Trip Hop; Downtempo"`), as `jackbird_tags`
/// reads and writes them (`GENRE_SEPARATOR` there).
pub const GENRE_SEPARATOR: &str = "; ";

/// A track's tags (`TrackMetadata`): the text fields, the cover, and the ids a file may carry.
/// A field a record kept before it existed reads as empty.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct TrackMetadata {
    /// The title.
    #[serde(deserialize_with = "text")]
    pub title: String,
    /// The artist.
    #[serde(deserialize_with = "text")]
    pub artist: String,
    /// The album.
    #[serde(deserialize_with = "text")]
    pub album: String,
    /// The year.
    #[serde(deserialize_with = "text")]
    pub year: String,
    /// The genre.
    #[serde(deserialize_with = "text")]
    pub genre: String,
    /// The track, `n` or `n/total`.
    #[serde(deserialize_with = "text")]
    pub track_number: String,
    /// The disc, `n` or `n/total`.
    #[serde(deserialize_with = "text")]
    pub disc_number: String,
    /// The album's artist, when it is not each track's.
    #[serde(deserialize_with = "text")]
    pub album_artist: String,
    /// Part of a compilation: "1" (or as the file holds it); "" when not.
    #[serde(deserialize_with = "text")]
    pub compilation: String,
    /// Who wrote the music.
    #[serde(deserialize_with = "text")]
    pub composer: String,
    /// The comment.
    #[serde(deserialize_with = "text")]
    pub comment: String,
    /// The lyrics, unsynchronised.
    #[serde(deserialize_with = "text")]
    pub lyrics: String,
    /// Beats per minute, a whole number as text; "" when not known.
    #[serde(deserialize_with = "text")]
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
    #[serde(serialize_with = "js_number")]
    pub duration_ms: f64,
    /// kbit/s; its average for a variable one.
    #[serde(serialize_with = "js_number")]
    pub bitrate: f64,
    /// Hz; 0 where it is not known.
    #[serde(serialize_with = "js_number")]
    pub sample_rate: f64,
    /// Its channels.
    #[serde(serialize_with = "js_number")]
    pub channels: f64,
    /// Bits per sample; 0 for MP3.
    #[serde(serialize_with = "js_number")]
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
    #[serde(serialize_with = "js_number")]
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
    #[serde(skip_serializing_if = "Option::is_none", serialize_with = "js_number_option")]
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
    /// What it sounds like and how it is classified, once the folder's songs are
    /// (RECORD/2026-12-15.song-classification.WIP.md, 1d). Not kept in `.meta/mp3-manager.json`:
    /// `.meta/analysis/` holds it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub classification: Option<Classification>,
}

/// What a song sounds like, and how it is classified: its tags' values where they have them, else
/// what lookups found, else what its analysis measured (`jackbird_analysis::mirror`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Classification {
    /// Its tempo, in beats a minute (a tag's whole number, or the analysis' to a hundredth).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bpm: Option<f64>,
    /// Its key, as DJ programs write it: `Am`, `F#`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    /// Its key's place on the Camelot wheel: `8A`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub camelot: Option<String>,
    /// Its styles, several joined by `; ` (Discogs' "Deep House").
    #[serde(skip_serializing_if = "Option::is_none")]
    pub style: Option<String>,
    /// EBU R128's integrated loudness, in LUFS.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub loudness: Option<f64>,
    /// ReplayGain 2.0's track gain, in dB.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub replay_gain: Option<f64>,
    /// Its true peak, in dBTP.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub true_peak: Option<f64>,
    /// Its RMS level, in dBFS: how loud it is all along.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub energy: Option<f64>,
    /// Its spectral centroid, in Hz: higher sounds brighter.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub brightness: Option<f64>,
    /// How many notes start a second.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub onsets: Option<f64>,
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

/// A map that keeps its keys in the order they came, as a JavaScript object does: a key set again
/// keeps its place, a new one goes last. Found by key through an index: `.meta/` holds a record per
/// track, 20,000 in a large library (P2, step 7).
#[derive(Clone, Debug)]
pub struct Ordered<V> {
    items: Vec<(String, V)>,
    at: HashMap<String, usize>,
}

impl<V> Default for Ordered<V> {
    fn default() -> Self {
        Ordered {
            items: Vec::new(),
            at: HashMap::new(),
        }
    }
}

impl<V: PartialEq> PartialEq for Ordered<V> {
    fn eq(&self, other: &Self) -> bool {
        self.items == other.items
    }
}

impl<V> Ordered<V> {
    /// The value of `key`.
    pub fn get(&self, key: &str) -> Option<&V> {
        self.at.get(key).map(|at| &self.items[*at].1)
    }

    /// Whether it has `key`.
    pub fn contains(&self, key: &str) -> bool {
        self.at.contains_key(key)
    }

    /// `key` set to `value`, in its place, or last.
    pub fn set(&mut self, key: &str, value: V) {
        match self.at.get(key) {
            Some(at) => self.items[*at].1 = value,
            None => {
                self.at.insert(key.into(), self.items.len());
                self.items.push((key.into(), value));
            }
        }
    }

    /// Its entries, in order.
    pub fn iter(&self) -> std::slice::Iter<'_, (String, V)> {
        self.items.iter()
    }

    /// How many entries it has.
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Whether it has none.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

/// Entries in order; a key that comes again keeps its first place and takes the last value.
impl<V> FromIterator<(String, V)> for Ordered<V> {
    fn from_iter<I: IntoIterator<Item = (String, V)>>(entries: I) -> Self {
        let mut out = Ordered::default();
        for (key, value) in entries {
            out.set(&key, value);
        }
        out
    }
}

impl<V> IntoIterator for Ordered<V> {
    type Item = (String, V);
    type IntoIter = std::vec::IntoIter<(String, V)>;

    fn into_iter(self) -> Self::IntoIter {
        self.items.into_iter()
    }
}

impl<'a, V> IntoIterator for &'a Ordered<V> {
    type Item = &'a (String, V);
    type IntoIter = std::slice::Iter<'a, (String, V)>;

    fn into_iter(self) -> Self::IntoIter {
        self.items.iter()
    }
}

impl<V: Serialize> Serialize for Ordered<V> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let mut map = serializer.serialize_map(Some(self.items.len()))?;
        for (key, value) in &self.items {
            map.serialize_entry(key, value)?;
        }
        map.end()
    }
}

impl<'de, V: Deserialize<'de>> Deserialize<'de> for Ordered<V> {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Visitor<V>(std::marker::PhantomData<V>);
        impl<'de, V: Deserialize<'de>> serde::de::Visitor<'de> for Visitor<V> {
            type Value = Ordered<V>;
            fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
                formatter.write_str("an object")
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(self, mut access: A) -> Result<Self::Value, A::Error> {
                let mut out = Ordered::default();
                while let Some((key, value)) = access.next_entry::<String, V>()? {
                    out.set(&key, value);
                }
                Ok(out)
            }
        }
        deserializer.deserialize_map(Visitor(std::marker::PhantomData))
    }
}

/// A value that may be absent, `null`, or set (`Option<Option<T>>` read so).
pub mod maybe_null {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    /// `null` as `Some(None)`; absent is the field's default, `None`.
    pub fn deserialize<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
        deserializer: D,
    ) -> Result<Option<Option<T>>, D::Error> {
        Option::<T>::deserialize(deserializer).map(Some)
    }

    /// `Some(None)` as `null` (`None` is skipped by the field).
    pub fn serialize<S: Serializer, T: Serialize>(value: &Option<Option<T>>, serializer: S) -> Result<S::Ok, S::Error> {
        match value {
            Some(inner) => inner.serialize(serializer),
            None => serializer.serialize_none(),
        }
    }
}

/// What `.meta/mp3-manager.json` keeps about one track (`MetaRecord`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct MetaRecord {
    /// Its checksum.
    pub checksum: String,
    /// The whole file's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub full_checksum: Option<String>,
    /// Its audio's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio_checksum: Option<String>,
    /// Its size.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        serialize_with = "js_number_option"
    )]
    pub size: Option<f64>,
    /// When it was last changed (ms).
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        serialize_with = "js_number_option"
    )]
    pub last_modified: Option<f64>,
    /// When it was last verified.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_verified_at: Option<String>,
    /// Its tags.
    pub metadata: TrackMetadata,
    /// Its audio; `null` when it cannot be told; absent in a record kept before it was read.
    #[serde(default, skip_serializing_if = "Option::is_none", with = "maybe_null")]
    pub audio: Option<Option<AudioProps>>,
    /// When it was written.
    pub updated_at: String,
}

/// The whole `.meta/mp3-manager.json` file (`MetaSnapshot`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct MetaSnapshot {
    /// 1.
    pub version: u32,
    /// The records, by path.
    pub tracks: Ordered<MetaRecord>,
    /// Each artist's picture, by name without case.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artists: Option<Ordered<String>>,
}
