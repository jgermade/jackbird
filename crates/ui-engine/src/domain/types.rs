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
