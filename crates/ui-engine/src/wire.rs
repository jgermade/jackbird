//! What crosses between the engine and the rest: the person's intents, the effects the engine asks
//! a host to run and their outcomes, and the view models the interfaces draw. JSON with `serde`
//! (the web page, Tauri's IPC) and Dart through flutter_rust_bridge; the TypeScript is generated
//! from these types (`src/lib/ui-engine/wire.ts`, see the tests). Texts that depend on the state go
//! out as a key and its parameters, translated by each interface (D4, D6).

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use ts_rs::TS;

/// One input to the engine: something the person did, or an effect finished.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Input {
    /// Something the person did.
    Intent(Intent),
    /// An effect the engine asked for, finished.
    Done(Done),
}

/// What the person did, as the interfaces report it.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq)]
#[serde(remote = "Self", rename_all = "camelCase", rename_all_fields = "camelCase")]
#[ts(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Intent {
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
crate::tag_first::tag_first!(Intent);

/// An effect for a host to run, and the id its outcome comes back with.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Request {
    /// The id the outcome is given back with (`Done::id`).
    #[ts(type = "number")]
    pub id: u64,
    /// What to do.
    pub effect: Effect,
}

/// What the engine cannot do itself: a host does it, and answers with an [`Outcome`].
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Effect {
    /// Ask the person for a folder (the system's dialog, the browser's picker, Android's): `Picked`
    /// or `Cancelled`.
    PickFolder,
    /// List a folder's audio files, under every subfolder: `Walked`.
    Walk {
        /// The folder, as its host named it (`Outcome::Picked`).
        handle: String,
    },
    /// Read these files' tags (never their audio): `Tags`.
    ReadTags {
        /// The folder, as its host named it.
        handle: String,
        /// The files, by their paths in it.
        paths: Vec<String>,
    },
    /// Forget a folder: the tab is closed. No outcome.
    Release {
        /// The folder, as its host named it.
        handle: String,
    },
}

/// An effect finished.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Done {
    /// The request's id.
    #[ts(type = "number")]
    pub id: u64,
    /// How it went.
    pub outcome: Outcome,
}

/// How an effect went.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq)]
#[serde(remote = "Self", rename_all = "camelCase", rename_all_fields = "camelCase")]
#[ts(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Outcome {
    /// A folder chosen: what the host names it by, and its name for its tab.
    Picked {
        /// The host's name for it (a path, or a handle's number in the page).
        handle: String,
        /// Its name.
        name: String,
    },
    /// The dialog closed with nothing chosen.
    Cancelled,
    /// The folder's audio files.
    Walked {
        /// Each file.
        files: Vec<WalkedFile>,
    },
    /// Tags read.
    Tags {
        /// The files read.
        tracks: Vec<ReadTrack>,
        /// The files that could not be.
        unread: Vec<Unread>,
    },
    /// The effect failed as a whole.
    Failed {
        /// A stable code (`jackbird-core`'s, or the host's).
        code: String,
        /// What happened, in English.
        message: String,
    },
    /// Nothing to say (`Release`).
    Finished,
}
crate::tag_first::tag_first!(Outcome);

/// An audio file of a folder.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct WalkedFile {
    /// Its path in the folder, with `/`.
    pub path: String,
    /// Its size in bytes.
    #[ts(type = "number")]
    pub size: u64,
    /// When it was last changed, in milliseconds since the epoch.
    #[ts(type = "number")]
    pub modified: u64,
}

/// A file's tags, as read.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ReadTrack {
    /// Its path in the folder.
    pub path: String,
    /// Its tags.
    pub metadata: Metadata,
    /// Its audio, when it can be told.
    pub audio: Option<Audio>,
}

/// A file that could not be read, and why.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Unread {
    /// Its path in the folder.
    pub path: String,
    /// Why, in English.
    pub message: String,
}

/// The tags the slice shows (the interface's `TrackMetadata`, without the cover yet).
#[derive(Serialize, Deserialize, TS, Clone, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct Metadata {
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
#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Audio {
    /// Its length.
    pub duration_ms: u32,
    /// kbit/s.
    pub bitrate: u32,
    /// Hz; 0 when not known.
    pub sample_rate: u32,
    /// Bits per sample; 0 for a lossy codec.
    pub bits: u8,
}

/// What the engine gives back for one input: effects to run, and the view models that changed.
#[derive(Serialize, Deserialize, TS, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Output {
    /// Effects for the host.
    pub requests: Vec<Request>,
    /// View models that changed, each whole.
    pub patches: Vec<Patch>,
}

/// One view model, as it is now. Made, sent and dropped: its variants' sizes do not matter.
#[allow(clippy::large_enum_variant)]
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq)]
#[serde(tag = "part", content = "value", rename_all = "camelCase")]
pub enum Patch {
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
#[derive(Serialize, Deserialize, TS, Clone, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Text {
    /// The key (`locales/en.json`); a counted text's without its `.one` or `.other`.
    pub key: String,
    /// The count, for a counted text (its `.one` and `.other` forms).
    pub n: Option<u32>,
    /// The `{placeholders}`.
    pub params: HashMap<String, String>,
    /// The `{placeholders}` filled with texts of their own, said first (a reason inside a
    /// sentence).
    pub texts: HashMap<String, Text>,
}

impl Text {
    /// A text with no count.
    pub fn new(key: &str) -> Self {
        Text {
            key: key.into(),
            n: None,
            params: HashMap::new(),
            texts: HashMap::new(),
        }
    }

    /// Words said as they are (a file's name, an error as it came): a key in no catalogue,
    /// which is shown as it is, filled.
    pub fn plain(words: &str) -> Self {
        Text::new("{text}").with("text", words)
    }

    /// A counted text (its `.one` and `.other` forms), `{count}` filled with `n`.
    pub fn counted(key: &str, n: u32) -> Self {
        Text {
            n: Some(n),
            ..Text::new(key)
        }
    }

    /// With a placeholder.
    pub fn with(mut self, name: &str, value: impl ToString) -> Self {
        self.params.insert(name.into(), value.to_string());
        self
    }

    /// With a placeholder filled by another text.
    pub fn with_text(mut self, name: &str, text: Text) -> Self {
        self.texts.insert(name.into(), text);
        self
    }
}

/// An open folder's tab.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Tab {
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
#[derive(Serialize, Deserialize, TS, Clone, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RowsView {
    /// How many rows the tree has (the list's height).
    pub count: u32,
    /// The first row given.
    pub start: u32,
    /// The rows from `start`.
    pub rows: Vec<Row>,
}

/// What a row is.
#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum RowKind {
    /// A folder.
    Folder,
    /// A track.
    Track,
}

/// One row of the tree.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Row {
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
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Details {
    /// Its id.
    pub track: String,
    /// Its path in the folder.
    pub path: String,
    /// Its codec.
    pub format: String,
    /// Its size in bytes.
    #[ts(type = "number")]
    pub size: u64,
    /// Its tags; none while not read.
    pub metadata: Option<Metadata>,
    /// Its audio, when known.
    pub audio: Option<Audio>,
}

/// The TypeScript of the wire, one declaration per type, as `src/lib/ui-engine/wire.ts` holds it.
pub fn typescript() -> String {
    let cfg = ts_rs::Config::new();
    let declarations = [
        Input::decl(&cfg),
        Intent::decl(&cfg),
        Request::decl(&cfg),
        Effect::decl(&cfg),
        Done::decl(&cfg),
        Outcome::decl(&cfg),
        WalkedFile::decl(&cfg),
        ReadTrack::decl(&cfg),
        Unread::decl(&cfg),
        Metadata::decl(&cfg),
        Audio::decl(&cfg),
        Output::decl(&cfg),
        Patch::decl(&cfg),
        Text::decl(&cfg),
        Tab::decl(&cfg),
        RowsView::decl(&cfg),
        RowKind::decl(&cfg),
        Row::decl(&cfg),
        Details::decl(&cfg),
    ];
    let mut out = String::from(
        "// Generated from crates/ui-engine/src/wire.rs: do not edit. Made again with\n\
         // `UPDATE_WIRE=1 cargo test -p jackbird-ui-engine`; a test fails while it is stale.\n",
    );
    for declaration in declarations {
        out.push_str("\nexport ");
        out.push_str(&declaration);
        out.push('\n');
    }
    out
}
