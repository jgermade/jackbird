//! The engine's `Classify` effect run natively (RECORD/2026-12-15.song-classification.WIP.md, 1d):
//! `jackbird_analysis::pass` over a folder, on a thread of its own, its songs sent back in batches
//! (`Outcome::Classified`), until the root is closed.
//!
//! - Each song's classification: its tags' values where they have them, else the analysis'
//!   (`Classification`).
//! - A song whose tags the pass wrote is read again whole (`inspect`), so the library records the
//!   file as it now is.
//! - A listener, who may not write the folder, has nothing classified there: neither tags nor
//!   `.meta/analysis/`.

use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use jackbird_analysis::mirror::Classified;
use jackbird_analysis::pass::{self, Options, Report, Song};
use jackbird_analysis::{Analysis, Key};
use jackbird_core::Root;
use jackbird_ui_engine::domain::types::Classification;
use jackbird_ui_engine::library::{ClassifiedFound, Outcome, ToClassify, Unread};

/// How often a batch goes to the engine while the work goes on, at most.
const EVERY: Duration = Duration::from_millis(500);
/// How many songs a batch holds at most.
const BATCH: usize = 64;

/// A song's classification, from the mirror's text and its analysis.
pub fn classification_of(classified: &Classified, analysis: Option<&Analysis>) -> Classification {
    let text = |value: &str| Some(value.trim().to_owned()).filter(|value| !value.is_empty());
    let tempo = analysis.and_then(|analysis| analysis.tempo.as_ref());
    // A tag's whole tempo, or the analysis' to a hundredth when it rounds to it.
    let bpm = match text(&classified.bpm).and_then(|bpm| bpm.replace(',', ".").parse::<f64>().ok()) {
        Some(tagged) => Some(match tempo {
            Some(tempo) if tempo.bpm.round() == tagged.round() => tempo.bpm,
            _ => tagged,
        }),
        None => tempo.map(|tempo| tempo.bpm),
    };
    let key = text(&classified.key).and_then(|key| Key::parse(&key));
    let gain = text(&classified.replaygain_track_gain)
        .and_then(|gain| gain.trim_end_matches("dB").trim().replace(',', ".").parse::<f64>().ok())
        .or_else(|| analysis.and_then(Analysis::replay_gain));
    Classification {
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

/// Classifies `songs` in `root` until done or `stop`, giving the engine each batch; `read` reads a
/// song again whole once its tags are written (the host's `inspect`). `write` false: nothing
/// classified (a listener's).
pub fn classify(
    root: &Root,
    songs: Vec<ToClassify>,
    write: bool,
    stop: &Arc<AtomicBool>,
    read: impl Fn(&str) -> Option<jackbird_ui_engine::library::Inspection>,
    mut give: impl FnMut(Outcome),
) {
    if !write {
        give(Outcome::Classified {
            done: true,
            songs: Vec::new(),
            unread: Vec::new(),
        });
        return;
    }
    let songs: Vec<Song> = songs
        .into_iter()
        .map(|song| Song {
            path: song.path,
            checksum: song.audio_checksum,
        })
        .collect();
    let mut found = Vec::new();
    let mut unread = Vec::new();
    let mut sent = Instant::now();
    pass::run(root, &songs, Options::default(), stop, |report: Report| {
        if let Some(message) = &report.error {
            unread.push(Unread {
                path: report.path.clone(),
                message: message.clone(),
            });
        }
        if !report.classified.is_empty() || report.analysis.is_some() {
            found.push(ClassifiedFound {
                classification: classification_of(&report.classified, report.analysis.as_ref()),
                tagged: report.tagged.then(|| read(&report.path)).flatten(),
                path: report.path,
            });
        }
        if found.len() >= BATCH || sent.elapsed() >= EVERY {
            sent = Instant::now();
            give(Outcome::Classified {
                done: false,
                songs: std::mem::take(&mut found),
                unread: std::mem::take(&mut unread),
            });
        }
    });
    give(Outcome::Classified {
        done: true,
        songs: found,
        unread,
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use jackbird_analysis::Tempo;

    #[test]
    fn a_tags_values_win_and_the_analysis_fills_the_rest() {
        let analysis = Analysis {
            version: jackbird_analysis::VERSION,
            seconds: 200.0,
            tempo: Some(Tempo {
                bpm: 127.96,
                confidence: 0.8,
            }),
            key: Key::parse("8A"),
            loudness: Some(-10.75),
            loudness_range: Some(5.0),
            true_peak: Some(-0.2),
            rms: Some(-12.5),
            brightness: Some(800.0),
            onsets: Some(6.5),
        };
        // From the analysis alone.
        let from_mirror = Classified::from_analysis(&analysis);
        let found = classification_of(&from_mirror, Some(&analysis));
        assert_eq!(found.bpm, Some(127.96));
        assert_eq!(found.key.as_deref(), Some("Am"));
        assert_eq!(found.camelot.as_deref(), Some("8A"));
        assert_eq!(found.replay_gain, Some(-7.25));
        assert_eq!(found.energy, Some(-12.5));
        // A tag of another tempo and key wins; one that rounds alike keeps the analysis' hundredths.
        let tagged = Classified {
            bpm: "64".into(),
            key: "11B".into(),
            style: "Deep House".into(),
            replaygain_track_gain: "-6,50 dB".into(),
            ..Classified::default()
        };
        let found = classification_of(&tagged, Some(&analysis));
        assert_eq!(found.bpm, Some(64.0));
        assert_eq!(found.key.as_deref(), Some("A"));
        assert_eq!(found.camelot.as_deref(), Some("11B"));
        assert_eq!(found.style.as_deref(), Some("Deep House"));
        assert_eq!(found.replay_gain, Some(-6.5));
        let rounds = Classified {
            bpm: "128".into(),
            ..Classified::default()
        };
        assert_eq!(classification_of(&rounds, Some(&analysis)).bpm, Some(127.96));
        // Nothing known: nothing said.
        assert_eq!(
            classification_of(&Classified::default(), None),
            Classification::default()
        );
    }
}
