//! The types every part of the engine shares with the rest: a folder's file, its tags and audio,
//! and a text for the person. JSON with `serde` (the web page, Tauri's IPC) and Dart through
//! flutter_rust_bridge; the TypeScript is generated from these types (`src/lib/ui-engine/wire.ts`,
//! see the test). Texts that depend on the state go out as a key and its parameters, translated by
//! each interface (D4, D6). The library's own intents, effects and view models are
//! [`crate::library`]'s. (P0's first slice, whose engine had its own here, went in P6.)

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use ts_rs::TS;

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

/// The TypeScript of the wire, one declaration per type, as `src/lib/ui-engine/wire.ts` holds it.
pub fn typescript() -> String {
    let cfg = ts_rs::Config::new();
    let declarations = [
        WalkedFile::decl(&cfg),
        Metadata::decl(&cfg),
        Audio::decl(&cfg),
        Text::decl(&cfg),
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

#[cfg(test)]
mod tests {
    /// The TypeScript in `src/lib/ui-engine/wire.ts` is the wire's as it is now; `UPDATE_WIRE=1`
    /// writes it again.
    #[test]
    fn the_typescript_is_up_to_date() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../src/lib/ui-engine/wire.ts");
        let wanted = super::typescript();
        if std::env::var_os("UPDATE_WIRE").is_some() {
            std::fs::write(path, &wanted).unwrap();
        }
        let found = std::fs::read_to_string(path).unwrap_or_default();
        assert!(
            found == wanted,
            "src/lib/ui-engine/wire.ts is stale: `UPDATE_WIRE=1 cargo test -p jackbird-ui-engine`"
        );
    }
}
