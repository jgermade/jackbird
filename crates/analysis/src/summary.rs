//! A song's classification as the interfaces show it: its tags' values where they have them, else
//! the analysis' (RECORD/2026-12-15.song-classification.WIP.md, 1d and 2e). Shaped as the UI
//! engine's `Classification` (camelCase, the unknown left out), so the service can send it as it
//! is and the native host map it field by field.

use serde::{Deserialize, Serialize};

use crate::Analysis;
use crate::Key;
use crate::mirror::Classified;

/// What a song sounds like and how it is classified.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Summary {
    /// Its tempo: a tag's whole number, or the analysis' to a hundredth when it rounds to it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bpm: Option<f64>,
    /// Its key, as DJ programs write it: `Am`, `F#`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    /// Its key's place on the Camelot wheel: `8A`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub camelot: Option<String>,
    /// Its styles, several joined by `; `.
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
    /// Its RMS level, in dBFS.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub energy: Option<f64>,
    /// Its spectral centroid, in Hz.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub brightness: Option<f64>,
    /// How many notes start a second.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub onsets: Option<f64>,
}

impl Summary {
    /// From what the tags (or the mirror) say and the analysis: the tags first.
    pub fn of(classified: &Classified, analysis: Option<&Analysis>) -> Summary {
        let text = |value: &str| Some(value.trim().to_owned()).filter(|value| !value.is_empty());
        let tempo = analysis.and_then(|analysis| analysis.tempo.as_ref());
        let bpm = match text(&classified.bpm).and_then(|bpm| bpm.replace(',', ".").parse::<f64>().ok()) {
            Some(tagged) => Some(match tempo {
                Some(tempo) if tempo.bpm.round() == tagged.round() => tempo.bpm,
                _ => tagged,
            }),
            None => tempo.map(|tempo| tempo.bpm),
        };
        let key = text(&classified.key)
            .and_then(|key| Key::parse(&key))
            .or_else(|| analysis.and_then(|analysis| analysis.key.clone()));
        let gain = text(&classified.replaygain_track_gain)
            .and_then(|gain| gain.trim_end_matches("dB").trim().replace(',', ".").parse::<f64>().ok())
            .or_else(|| analysis.and_then(Analysis::replay_gain));
        Summary {
            bpm,
            key: key.as_ref().map(|key| key.name().to_owned()),
            camelot: key.as_ref().map(Key::camelot),
            style: text(&classified.style),
            loudness: analysis.and_then(|analysis| analysis.loudness),
            replay_gain: gain,
            true_peak: analysis.and_then(|analysis| analysis.true_peak),
            energy: analysis.and_then(|analysis| analysis.rms),
            brightness: analysis.and_then(|analysis| analysis.brightness),
            onsets: analysis.and_then(|analysis| analysis.onsets),
        }
    }

    /// Whether nothing is known.
    pub fn is_empty(&self) -> bool {
        *self == Summary::default()
    }
}
