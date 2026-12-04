//! What a track's information shows, in groups: its tags, where it is, its quality, its file and
//! its ids. From `src/helpers/track-facts.ts`. A time is the host's to write (its zone, its
//! language): `track_facts` is given the function.

use super::format::{decimal, format_bytes, format_duration};
use super::formats::codec_label;
use super::types::{Track, TrackMetadata};
use serde::{Deserialize, Serialize};

/// One fact: its label, its text, and where it can be looked at.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Fact {
    /// Its label.
    pub label: String,
    /// Its text.
    pub text: String,
    /// In a monospaced face.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mono: Option<bool>,
    /// Long: on lines of its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub long: Option<bool>,
    /// Its page in a database.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub href: Option<String>,
}

impl Fact {
    fn new(label: String, text: impl Into<String>) -> Self {
        Fact {
            label,
            text: text.into(),
            mono: None,
            long: None,
            href: None,
        }
    }

    fn mono(self) -> Self {
        Fact {
            mono: Some(true),
            ..self
        }
    }

    fn long(self) -> Self {
        Fact {
            long: Some(true),
            ..self
        }
    }
}

/// A track's facts, by group.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct TrackFacts {
    /// Its tags.
    pub tags: Vec<Fact>,
    /// Where it is.
    #[serde(rename = "where")]
    pub place: Vec<Fact>,
    /// Its quality.
    pub quality: Vec<Fact>,
    /// Its file.
    pub file: Vec<Fact>,
    /// Its ids.
    pub ids: Vec<Fact>,
}

/// `encodeURIComponent`.
fn encode_uri_component(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&byte) {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// The ids a track carries, and only those: a link to each one's page, jackbird's own without.
pub fn id_facts(metadata: &TrackMetadata, t: &dyn Fn(&str) -> String) -> Vec<Fact> {
    let pages: [(&str, &Option<String>, Option<&str>); 7] = [
        (
            "mbAlbumId",
            &metadata.mb_album_id,
            Some("https://musicbrainz.org/release/"),
        ),
        (
            "mbReleaseGroupId",
            &metadata.mb_release_group_id,
            Some("https://musicbrainz.org/release-group/"),
        ),
        (
            "mbAlbumArtistId",
            &metadata.mb_album_artist_id,
            Some("https://musicbrainz.org/artist/"),
        ),
        (
            "mbReleaseTrackId",
            &metadata.mb_release_track_id,
            Some("https://musicbrainz.org/track/"),
        ),
        (
            "mbRecordingId",
            &metadata.mb_recording_id,
            Some("https://musicbrainz.org/recording/"),
        ),
        (
            "discogsReleaseId",
            &metadata.discogs_release_id,
            Some("https://www.discogs.com/release/"),
        ),
        ("jackbirdTrackId", &metadata.jackbird_track_id, None),
    ];
    pages
        .into_iter()
        .filter_map(|(field, id, page)| {
            let id = id.as_deref()?.trim();
            (!id.is_empty()).then(|| Fact {
                href: page.map(|page| format!("{page}{}", encode_uri_component(id))),
                ..Fact::new(t(&format!("id.{field}")), id).mono()
            })
        })
        .collect()
}

/// A track's facts, labelled by `t`, numbers in `language`'s way, its last verification written by
/// `when`; `common.none` where one is unknown.
pub fn track_facts(
    track: &Track,
    t: &dyn Fn(&str) -> String,
    language: &str,
    when: &dyn Fn(&str) -> String,
) -> TrackFacts {
    let none = t("common.none");
    let or_none = |text: &str| {
        if text.is_empty() {
            none.clone()
        } else {
            text.to_string()
        }
    };
    let tags = &track.metadata;
    let audio = track.audio.as_ref();
    let channels = match audio.map_or(0.0, |audio| audio.channels) {
        0.0 => none.clone(),
        1.0 => t("info.mono"),
        2.0 => t("info.stereo"),
        other => format!("{other}"),
    };
    let fact = |label: &str, text: String| Fact::new(t(label), text);
    let mut quality = vec![
        fact("info.format", or_none(&codec_label(&track.relative_path, audio))),
        fact(
            "info.duration",
            or_none(&format_duration(audio.map(|audio| audio.duration_ms))),
        ),
        fact(
            "info.bitrate",
            match audio.filter(|audio| audio.bitrate != 0.0) {
                Some(audio) => format!(
                    "{} kbps{}",
                    audio.bitrate,
                    if audio.vbr && audio.bits == 0.0 { " (VBR)" } else { "" }
                ),
                None => none.clone(),
            },
        ),
        fact(
            "info.sampleRate",
            match audio.filter(|audio| audio.sample_rate != 0.0) {
                Some(audio) => format!("{} kHz", decimal(audio.sample_rate / 1000.0, language, 1)),
                None => none.clone(),
            },
        ),
        fact("info.channels", channels),
    ];
    if let Some(audio) = audio.filter(|audio| audio.bits != 0.0) {
        quality.push(fact("info.bits", format!("{} bits", audio.bits)));
    }
    let full = track
        .full_checksum
        .as_deref()
        .filter(|sum| !sum.is_empty())
        .unwrap_or(&track.checksum);
    TrackFacts {
        tags: vec![
            fact("field.title", or_none(&tags.title)),
            fact("field.artist", or_none(&tags.artist)),
            fact("field.album", or_none(&tags.album)),
            fact("field.albumArtist", or_none(&tags.album_artist)),
            fact("field.track", or_none(&tags.track_number)),
            fact("field.disc", or_none(&tags.disc_number)),
            fact(
                "field.compilation",
                t(if tags.compilation.trim() == "1" {
                    "common.yes"
                } else {
                    "common.no"
                }),
            ),
            fact("field.year", or_none(&tags.year)),
            fact("field.genre", or_none(&tags.genre)),
            fact("field.composer", or_none(&tags.composer)),
            fact("field.bpm", or_none(&tags.bpm)),
            fact("field.comment", or_none(&tags.comment)).long(),
            fact("field.lyrics", or_none(&tags.lyrics)).long(),
        ],
        place: vec![
            fact("info.relativePath", track.relative_path.clone()).mono(),
            fact("info.fileName", track.name.clone()),
        ],
        quality,
        file: vec![
            fact("editor.size", format_bytes(track.size)),
            fact("info.fullChecksum", or_none(full)).mono(),
            fact(
                "info.audioChecksum",
                or_none(track.audio_checksum.as_deref().unwrap_or_default()),
            )
            .mono(),
            fact(
                "info.lastVerified",
                track
                    .last_verified_at
                    .as_deref()
                    .filter(|at| !at.is_empty())
                    .map_or_else(|| none.clone(), when),
            ),
        ],
        ids: id_facts(tags, t),
    }
}

/// A track's facts in one list, in the selection dialog's order: tags, where, quality, file, ids.
pub fn all_facts(facts: &TrackFacts) -> Vec<Fact> {
    [&facts.tags, &facts.place, &facts.quality, &facts.file, &facts.ids]
        .into_iter()
        .flatten()
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::types::AudioProps;

    /// As `track-facts.test.ts` has it: the key itself as its text.
    fn t(key: &str) -> String {
        key.into()
    }

    fn text_of<'a>(facts: &'a [Fact], label: &str) -> Option<&'a str> {
        facts
            .iter()
            .find(|fact| fact.label == label)
            .map(|fact| fact.text.as_str())
    }

    fn track(path: &str) -> Track {
        Track {
            id: path.into(),
            name: path.rsplit('/').next().unwrap_or(path).into(),
            relative_path: path.into(),
            ..Track::default()
        }
    }

    fn song() -> Track {
        let mut song = track("Jazz/Kind of Blue/01 So What.flac");
        song.metadata.title = "So What".into();
        song.metadata.artist = "Miles Davis".into();
        song.metadata.compilation = "1".into();
        song.size = 2048.0;
        song.full_checksum = Some("full".into());
        song.audio_checksum = Some("audio".into());
        song.last_verified_at = Some("2026-11-17T03:00:00.000Z".into());
        song.audio = Some(AudioProps {
            duration_ms: 545000.0,
            bitrate: 900.0,
            sample_rate: 44100.0,
            channels: 2.0,
            bits: 16.0,
            vbr: true,
            kind: None,
        });
        song
    }

    fn facts(track: &Track) -> TrackFacts {
        track_facts(track, &t, "en", &|at| format!("at {at}"))
    }

    #[test]
    fn its_quality() {
        let quality = facts(&song()).quality;
        assert_eq!(text_of(&quality, "info.format"), Some("FLAC"));
        assert_eq!(text_of(&quality, "info.duration"), Some("9:05"));
        assert_eq!(text_of(&quality, "info.bitrate"), Some("900 kbps"));
        assert_eq!(text_of(&quality, "info.sampleRate"), Some("44.1 kHz"));
        assert_eq!(text_of(&quality, "info.channels"), Some("info.stereo"));
        assert_eq!(text_of(&quality, "info.bits"), Some("16 bits"));
        assert_eq!(
            text_of(&track_facts(&song(), &t, "es", &t).quality, "info.sampleRate"),
            Some("44,1 kHz")
        );
    }

    #[test]
    fn its_tags_where_it_is_and_its_file() {
        let facts = facts(&song());
        assert_eq!(text_of(&facts.tags, "field.title"), Some("So What"));
        assert_eq!(text_of(&facts.tags, "field.compilation"), Some("common.yes"));
        assert_eq!(text_of(&facts.tags, "field.year"), Some("common.none"));
        assert_eq!(
            facts
                .tags
                .iter()
                .find(|fact| fact.label == "field.lyrics")
                .and_then(|fact| fact.long),
            Some(true)
        );
        assert_eq!(
            facts.place[0],
            Fact::new("info.relativePath".into(), "Jazz/Kind of Blue/01 So What.flac").mono()
        );
        assert_eq!(text_of(&facts.file, "info.fullChecksum"), Some("full"));
        assert_eq!(text_of(&facts.file, "info.audioChecksum"), Some("audio"));
        assert_eq!(
            text_of(&facts.file, "info.lastVerified"),
            Some("at 2026-11-17T03:00:00.000Z")
        );
    }

    #[test]
    fn what_is_not_known_and_an_mp3s_varying_bitrate() {
        let bare = track("a.mp3");
        let facts = facts(&bare);
        for label in ["info.duration", "info.bitrate", "info.sampleRate", "info.channels"] {
            assert_eq!(text_of(&facts.quality, label), Some("common.none"), "{label}");
        }
        assert_eq!(text_of(&facts.quality, "info.bits"), None);
        assert_eq!(text_of(&facts.tags, "field.compilation"), Some("common.no"));
        assert_eq!(text_of(&facts.file, "info.fullChecksum"), Some("common.none"));
        assert_eq!(text_of(&facts.file, "info.lastVerified"), Some("common.none"));
        let mut vbr = bare.clone();
        vbr.audio = Some(AudioProps {
            duration_ms: 1000.0,
            bitrate: 190.0,
            sample_rate: 48000.0,
            channels: 1.0,
            bits: 0.0,
            vbr: true,
            kind: None,
        });
        let quality = super::track_facts(&vbr, &t, "en", &t).quality;
        assert_eq!(text_of(&quality, "info.bitrate"), Some("190 kbps (VBR)"));
        assert_eq!(text_of(&quality, "info.channels"), Some("info.mono"));
        vbr.audio.as_mut().unwrap().channels = 6.0;
        assert_eq!(
            text_of(&super::track_facts(&vbr, &t, "en", &t).quality, "info.channels"),
            Some("6")
        );
    }

    #[test]
    fn all_of_them_in_the_selections_order() {
        let facts = facts(&song());
        let all = all_facts(&facts);
        assert_eq!(
            all.len(),
            facts.tags.len() + facts.place.len() + facts.quality.len() + facts.file.len()
        );
        let labels: Vec<&str> = all[12..16].iter().map(|fact| fact.label.as_str()).collect();
        assert_eq!(
            labels,
            ["field.lyrics", "info.relativePath", "info.fileName", "info.format"]
        );
    }

    #[test]
    fn its_ids_each_linked_to_its_page() {
        let metadata = TrackMetadata {
            mb_album_id: Some("6a09041b".into()),
            mb_recording_id: Some(" 4a7fea2e ".into()),
            discogs_release_id: Some("1475007".into()),
            jackbird_track_id: Some("j-1".into()),
            mb_release_group_id: Some(String::new()),
            ..TrackMetadata::default()
        };
        let link = |label: &str, text: &str, href: &str| Fact {
            href: Some(href.into()),
            ..Fact::new(label.into(), text).mono()
        };
        assert_eq!(
            id_facts(&metadata, &t),
            [
                link("id.mbAlbumId", "6a09041b", "https://musicbrainz.org/release/6a09041b"),
                link(
                    "id.mbRecordingId",
                    "4a7fea2e",
                    "https://musicbrainz.org/recording/4a7fea2e"
                ),
                link(
                    "id.discogsReleaseId",
                    "1475007",
                    "https://www.discogs.com/release/1475007"
                ),
                Fact::new("id.jackbirdTrackId".into(), "j-1").mono(),
            ]
        );
        assert!(id_facts(&TrackMetadata::default(), &t).is_empty());
        let mut song = track("a.mp3");
        song.metadata.mb_album_id = Some("x".into());
        assert_eq!(
            all_facts(&facts(&song)).last().map(|fact| fact.label.as_str()),
            Some("id.mbAlbumId")
        );
        assert_eq!(encode_uri_component("a b/ü"), "a%20b%2F%C3%BC");
    }
}
