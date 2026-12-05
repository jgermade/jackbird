//! The wire's types as Dart sees them (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, P1):
//! flutter_rust_bridge's mirrors of `jackbird_ui_engine::wire`, from which it generates the Dart
//! classes (an enum with data as a sealed class). The bridge cannot read the engine's crate for
//! them: it makes every enum with fields from another crate opaque. They cannot drift: the
//! generated code builds and takes apart each type field by field and variant by variant, so a
//! field or variant that differs from the engine's fails to compile.

#![allow(dead_code, non_camel_case_types, missing_docs)]

use flutter_rust_bridge::frb;
use std::collections::HashMap;

pub use jackbird_ui_engine::{Audio, Details, Intent, Metadata, Patch, Row, RowKind, RowsView, Tab, Text};

/// What the person did, as the interfaces report it.
#[frb(mirror(Intent))]
pub enum _Intent {
    /// "Open folder": the host's folder dialog, then the folder as a tab.
    OpenFolder,
    /// A tab chosen.
    SelectRoot {
        /// The tab's root (`Tab::id`).
        root: String,
    },
    /// A tab closed.
    CloseRoot {
        /// The tab's root (`Tab::id`).
        root: String,
    },
    /// A folder of the tree opened or closed.
    ToggleFolder {
        /// The folder's path in the root (`Row::folder`).
        path: String,
    },
    /// The rows a list has on screen: from `start`, `count` of them. The engine sends those alone.
    ShowRows {
        /// The first row shown.
        start: u32,
        /// How many rows fit.
        count: u32,
    },
    /// A track picked: its details shown.
    PickTrack {
        /// The track (`Row::track`).
        track: String,
    },
}

/// One view model, as it is now. Made, sent and dropped: its variants' sizes do not matter.
#[frb(mirror(Patch))]
pub enum _Patch {
    /// The tabs (the open folders).
    Tabs(Vec<Tab>),
    /// The rows of the library on screen.
    Rows(RowsView),
    /// The track picked, or none.
    Details(Option<Details>),
    /// A word for the person, or none.
    Notice(Option<Text>),
}

/// A text by its key in the catalogues, and its parameters.
#[frb(mirror(Text))]
pub struct _Text {
    /// The key (`locales/en.json`).
    pub key: String,
    /// The count, for a counted text (its `.one` and `.other` forms).
    pub n: Option<u32>,
    /// The `{placeholders}`.
    pub params: HashMap<String, String>,
    /// The `{placeholders}` filled with texts of their own, said first.
    pub texts: HashMap<String, Text>,
}

/// An open folder's tab.
#[frb(mirror(Tab))]
pub struct _Tab {
    /// The engine's id for it.
    pub id: String,
    /// Its name.
    pub label: String,
    /// The tab in front.
    pub active: bool,
    /// Its tags still being read.
    pub loading: bool,
    /// Tracks read.
    pub loaded: u32,
    /// Tracks found.
    pub total: u32,
}

/// The library's rows on screen: a window of the tree's.
#[frb(mirror(RowsView))]
pub struct _RowsView {
    /// How many rows the tree has (the list's height).
    pub count: u32,
    /// The first row given.
    pub start: u32,
    /// The rows from `start`.
    pub rows: Vec<Row>,
}

/// What a row is.
#[frb(mirror(RowKind))]
pub enum _RowKind {
    /// A folder.
    Folder,
    /// A track.
    Track,
}

/// One row of the tree.
#[frb(mirror(Row))]
pub struct _Row {
    /// Unique in the tree.
    pub key: String,
    /// A folder or a track.
    pub kind: RowKind,
    /// How deep it is.
    pub depth: u32,
    /// Its name.
    pub label: String,
    /// A folder's path (what `ToggleFolder` takes).
    pub folder: Option<String>,
    /// A folder open.
    pub expanded: bool,
    /// A track's id (what `PickTrack` takes).
    pub track: Option<String>,
    /// A track's number.
    pub track_number: String,
    /// A track's artist.
    pub artist: String,
    /// A track's codec ("MP3", "FLAC", "AAC", "ALAC").
    pub format: String,
    /// A track whose tags are not read yet.
    pub pending: bool,
    /// The track picked.
    pub picked: bool,
}

/// The track picked.
#[frb(mirror(Details))]
pub struct _Details {
    /// Its id.
    pub track: String,
    /// Its path in the folder.
    pub path: String,
    /// Its codec.
    pub format: String,
    /// Its size in bytes.
    pub size: u64,
    /// Its tags; none while not read.
    pub metadata: Option<Metadata>,
    /// Its audio, when known.
    pub audio: Option<Audio>,
}

/// The tags the slice shows (the interface's `TrackMetadata`, without the cover yet).
#[frb(mirror(Metadata))]
pub struct _Metadata {
    /// The title.
    pub title: String,
    /// The artist.
    pub artist: String,
    /// The album.
    pub album: String,
    /// The album's artist.
    pub album_artist: String,
    /// The year.
    pub year: String,
    /// The genre.
    pub genre: String,
    /// The track, `n` or `n/total`.
    pub track_number: String,
    /// The disc, `n` or `n/total`.
    pub disc_number: String,
}

/// A file's audio (crates/tags `Audio`).
#[frb(mirror(Audio))]
pub struct _Audio {
    /// Its length.
    pub duration_ms: u32,
    /// kbit/s.
    pub bitrate: u32,
    /// Hz; 0 when not known.
    pub sample_rate: u32,
    /// Bits per sample; 0 for a lossy codec.
    pub bits: u8,
}
