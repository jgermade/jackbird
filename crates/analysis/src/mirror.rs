//! The mirror of a folder's classifications, `.meta/analysis/`
//! (RECORD/2026-12-15.song-classification.WIP.md, 1c).
//!
//! - 256 files, named by the first byte of each song's `audio_checksum` (the SHA-1 of its audio
//!   alone, unchanged when its tags are written): `.meta/analysis/3f.json` holds the songs whose
//!   checksum starts `3f`. Few enough for a phone's document provider to list at once; many enough
//!   that a song's change rewrites a little.
//! - A song is found again when its file is renamed, moved or retagged, and the folder takes its
//!   mirror with it.
//! - Each song keeps three layers apart ([`Entry`]): what its tags said when last read, what lookups
//!   found (genres and styles), and its [`Analysis`]. What it is classified as
//!   ([`Entry::classified`]) is the tag's value, else the lookup's, else the analysis': the tag is
//!   the person's (or their DJ program's), and wins.
//! - Tags are only ever filled ([`Entry::to_write`]): a field the file already has is never
//!   overwritten.
//!
//! This module reads and writes no file: its caller does (`jackbird_core::Root`, the phone's
//! document provider).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::Analysis;

/// The folder, from the music folder's root.
pub const FOLDER: &str = ".meta/analysis";

/// The mirror's format: a shard of another is left as it is.
pub const FORMAT: u32 = 1;

/// The shard a song is kept in, from its `audio_checksum` (hex): `.meta/analysis/3f.json`; none
/// for a checksum that does not start with two hex digits.
pub fn shard_of(checksum: &str) -> Option<String> {
    let first = checksum.get(..2)?;
    first
        .bytes()
        .all(|byte| byte.is_ascii_hexdigit())
        .then(|| format!("{FOLDER}/{}.json", first.to_ascii_lowercase()))
}

/// A song's classification as its tags hold it: each field's text, empty when it has none.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Classified {
    /// Its genres, several joined by `; ` (`GENRE`, `TCON`, `©gen`).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub genre: String,
    /// Its styles, several joined by `; ` (`STYLE`).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub style: String,
    /// Its tempo, a whole number of beats a minute (`BPM`, `TBPM`, `tmpo`).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub bpm: String,
    /// Its key, as DJ programs write it: `Am`, `F#` (`INITIALKEY`, `TKEY`).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub key: String,
    /// ReplayGain 2.0's track gain: `-7.25 dB`.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub replaygain_track_gain: String,
    /// ReplayGain's track peak, full scale 1: `0.988525`.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub replaygain_track_peak: String,
}

impl Classified {
    /// What an analysis says, as tags hold it: its whole tempo, its key's name, its ReplayGain gain
    /// and peak (the true peak, as ReplayGain 2.0 has it).
    pub fn from_analysis(analysis: &Analysis) -> Self {
        Self {
            bpm: analysis
                .tempo
                .as_ref()
                .map(|tempo| tempo.whole().to_string())
                .unwrap_or_default(),
            key: analysis
                .key
                .as_ref()
                .map(|key| key.name().to_owned())
                .unwrap_or_default(),
            replaygain_track_gain: analysis
                .replay_gain()
                .map(|gain| format!("{gain:+.2} dB"))
                .unwrap_or_default(),
            replaygain_track_peak: analysis
                .true_peak
                .map(|peak| format!("{:.6}", 10f64.powf(peak / 20.0)))
                .unwrap_or_default(),
            ..Self::default()
        }
    }

    /// Each field, by its name in the mirror.
    pub fn fields(&self) -> [(&'static str, &str); 6] {
        [
            ("genre", &self.genre),
            ("style", &self.style),
            ("bpm", &self.bpm),
            ("key", &self.key),
            ("replaygainTrackGain", &self.replaygain_track_gain),
            ("replaygainTrackPeak", &self.replaygain_track_peak),
        ]
    }

    fn fields_mut(&mut self) -> [&mut String; 6] {
        [
            &mut self.genre,
            &mut self.style,
            &mut self.bpm,
            &mut self.key,
            &mut self.replaygain_track_gain,
            &mut self.replaygain_track_peak,
        ]
    }

    /// The fields as a file's tags hold them.
    pub fn of_tags(fields: &jackbird_tags::Fields) -> Self {
        Self {
            genre: fields.genre.clone(),
            style: fields.style.clone(),
            bpm: fields.bpm.clone(),
            key: fields.key.clone(),
            replaygain_track_gain: fields.replaygain_track_gain.clone(),
            replaygain_track_peak: fields.replaygain_track_peak.clone(),
        }
    }

    /// A write of its fields that have a value; the others, and the cover, left as they are.
    pub fn edit(&self) -> jackbird_tags::Edit {
        let some = |value: &String| (!value.trim().is_empty()).then(|| value.clone());
        jackbird_tags::Edit {
            genre: some(&self.genre),
            style: some(&self.style),
            bpm: some(&self.bpm),
            key: some(&self.key),
            replaygain_track_gain: some(&self.replaygain_track_gain),
            replaygain_track_peak: some(&self.replaygain_track_peak),
            ..jackbird_tags::Edit::default()
        }
    }

    /// Whether it has no field.
    pub fn is_empty(&self) -> bool {
        self.fields().iter().all(|(_, value)| value.trim().is_empty())
    }

    /// This, each empty field taken from `other`.
    pub fn or(&self, other: &Classified) -> Classified {
        let mut out = self.clone();
        for (mine, (_, theirs)) in out.fields_mut().into_iter().zip(other.fields()) {
            if mine.trim().is_empty() {
                theirs.clone_into(mine);
            }
        }
        out
    }
}

/// A song in the mirror.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Entry {
    /// What its tags said when they were last read.
    #[serde(skip_serializing_if = "Classified::is_empty")]
    pub tags: Classified,
    /// What lookups found: MusicBrainz' and Discogs' genres, Discogs' styles.
    #[serde(skip_serializing_if = "Classified::is_empty")]
    pub found: Classified,
    /// Its analysis, by the analyser's [`crate::VERSION`] it says.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub analysis: Option<Analysis>,
}

impl Entry {
    /// What it is classified as: the tags' value, else the lookups', else the analysis'.
    pub fn classified(&self) -> Classified {
        let analysed = self
            .analysis
            .as_ref()
            .map(Classified::from_analysis)
            .unwrap_or_default();
        self.tags.or(&self.found).or(&analysed)
    }

    /// What its tags are to be given, when they hold `tags`: each field they lack that it is
    /// classified with; nothing they have.
    pub fn to_write(&self, tags: &Classified) -> Classified {
        let classified = self.classified();
        let mut out = Classified::default();
        for ((slot, (_, theirs)), (_, value)) in
            out.fields_mut().into_iter().zip(tags.fields()).zip(classified.fields())
        {
            if theirs.trim().is_empty() {
                value.clone_into(slot);
            }
        }
        out
    }

    /// Whether its analysis is missing or was made by an older analyser.
    pub fn wants_analysis(&self) -> bool {
        self.analysis
            .as_ref()
            .is_none_or(|analysis| analysis.version < crate::VERSION)
    }
}

/// One of the mirror's files: its songs by their `audio_checksum`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shard {
    /// The mirror's [`FORMAT`].
    pub format: u32,
    /// Its songs, by their checksum, in order (so that the same songs write the same bytes).
    pub songs: BTreeMap<String, Entry>,
}

impl Default for Shard {
    fn default() -> Self {
        Self {
            format: FORMAT,
            songs: BTreeMap::new(),
        }
    }
}

impl Shard {
    /// A shard's text read. An unreadable one, or one of a later format, is an error: it is not
    /// to be overwritten by one that lost its songs.
    pub fn parse(text: &str) -> Result<Self, String> {
        let shard: Shard = serde_json::from_str(text).map_err(|error| error.to_string())?;
        if shard.format > FORMAT {
            return Err(format!("the mirror's format {} is newer than {FORMAT}", shard.format));
        }
        Ok(shard)
    }

    /// Its text: one line, each song's fields in order.
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    /// The song of a checksum, made when it has none.
    pub fn entry(&mut self, checksum: &str) -> &mut Entry {
        self.songs.entry(checksum.to_ascii_lowercase()).or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Key, Tempo};

    fn analysis() -> Analysis {
        Analysis {
            version: crate::VERSION,
            seconds: 200.0,
            tempo: Some(Tempo {
                bpm: 127.96,
                confidence: 0.8,
            }),
            key: Key::parse("8A"),
            loudness: Some(-10.75),
            loudness_range: Some(6.0),
            true_peak: Some(-0.1),
            rms: Some(-12.0),
            brightness: Some(700.0),
            onsets: Some(6.0),
        }
    }

    #[test]
    fn a_song_is_kept_by_its_checksums_first_byte() {
        assert_eq!(shard_of("3FA2b0").as_deref(), Some(".meta/analysis/3f.json"));
        assert_eq!(shard_of("00").as_deref(), Some(".meta/analysis/00.json"));
        assert_eq!(shard_of("z1"), None);
        assert_eq!(shard_of("a"), None);
        assert_eq!(shard_of("ñ0"), None);
    }

    #[test]
    fn an_analysis_reads_as_tags_hold_it() {
        let classified = Classified::from_analysis(&analysis());
        assert_eq!(classified.bpm, "128");
        assert_eq!(classified.key, "Am");
        assert_eq!(classified.replaygain_track_gain, "-7.25 dB");
        assert_eq!(classified.replaygain_track_peak, "0.988553");
        assert_eq!(classified.genre, "");
        let quiet = Analysis {
            loudness: Some(-20.5),
            ..analysis()
        };
        assert_eq!(Classified::from_analysis(&quiet).replaygain_track_gain, "+2.50 dB");
    }

    #[test]
    fn the_tag_wins_then_the_lookup_then_the_analysis() {
        let entry = Entry {
            tags: Classified {
                bpm: "126".into(),
                ..Classified::default()
            },
            found: Classified {
                genre: "Electronic".into(),
                style: "Deep House".into(),
                bpm: "124".into(),
                ..Classified::default()
            },
            analysis: Some(analysis()),
        };
        let classified = entry.classified();
        assert_eq!(classified.bpm, "126");
        assert_eq!(classified.genre, "Electronic");
        assert_eq!(classified.style, "Deep House");
        assert_eq!(classified.key, "Am");
        assert_eq!(classified.replaygain_track_gain, "-7.25 dB");
    }

    #[test]
    fn only_what_the_tags_lack_is_written() {
        let entry = Entry {
            found: Classified {
                genre: "Electronic".into(),
                ..Classified::default()
            },
            analysis: Some(analysis()),
            ..Entry::default()
        };
        let tags = Classified {
            genre: "House".into(),
            key: "8A".into(),
            replaygain_track_gain: " ".into(),
            ..Classified::default()
        };
        assert_eq!(
            entry.to_write(&tags),
            Classified {
                bpm: "128".into(),
                replaygain_track_gain: "-7.25 dB".into(),
                replaygain_track_peak: "0.988553".into(),
                ..Classified::default()
            }
        );
        // Once written, there is nothing more to write.
        let written = tags.or(&entry.to_write(&tags));
        assert!(
            entry
                .to_write(&written)
                .fields()
                .iter()
                .all(|(_, value)| value.is_empty() || *value == " ")
        );
    }

    #[test]
    fn a_files_tags_are_filled_and_read_back() {
        let file = jackbird_tags::Fields {
            title: "Kept".into(),
            genre: "House".into(),
            ..jackbird_tags::Fields::default()
        };
        let entry = Entry {
            analysis: Some(analysis()),
            ..Entry::default()
        };
        let tags = Classified::of_tags(&file);
        assert_eq!(tags.genre, "House");
        let edit = entry.to_write(&tags).edit();
        assert_eq!(edit.genre, None);
        assert_eq!(edit.title, None);
        assert_eq!(edit.bpm.as_deref(), Some("128"));
        assert_eq!(edit.key.as_deref(), Some("Am"));
        assert_eq!(edit.style, None);
        assert_eq!(edit.cover, jackbird_tags::CoverEdit::Keep);
    }

    #[test]
    fn an_older_analysers_result_is_analysed_again() {
        let mut entry = Entry::default();
        assert!(entry.wants_analysis());
        entry.analysis = Some(analysis());
        assert!(!entry.wants_analysis());
        entry.analysis = Some(Analysis {
            version: 0,
            ..analysis()
        });
        assert!(entry.wants_analysis());
    }

    #[test]
    fn a_shard_goes_as_json_and_comes_back() {
        let mut shard = Shard::default();
        shard.entry("3FA2").tags.bpm = "120".into();
        shard.entry("3fa2").analysis = Some(analysis());
        shard.entry("3f00").found.style = "Shoegaze".into();
        let text = shard.to_json();
        assert!(text.starts_with(
            r#"{"format":1,"songs":{"3f00":{"found":{"style":"Shoegaze"}},"3fa2":{"tags":{"bpm":"120"},"analysis":{"#
        ));
        let back = Shard::parse(&text).unwrap();
        assert_eq!(back.to_json(), text);
        assert_eq!(back.songs.len(), 2);
        assert_eq!(back.songs["3fa2"].tags.bpm, "120");
        // Fields it does not know are read past; a later format, or no JSON, is refused.
        assert!(Shard::parse(r#"{"format":1,"songs":{"aa":{"later":1}},"more":2}"#).is_ok());
        assert!(Shard::parse(r#"{"format":2,"songs":{}}"#).is_err());
        assert!(Shard::parse("{").is_err());
    }
}
