//! Analyses the files given, and says what their tags already say of their tempo and key:
//!
//!   cargo run --release -p jackbird-analysis --features decode --example analyse -- <file>…

use std::time::Instant;

fn main() {
    let mut seconds = 0.0;
    let started = Instant::now();
    for path in std::env::args().skip(1) {
        let path = std::path::Path::new(&path);
        let name = path
            .file_name()
            .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
        let tags = std::fs::read(path)
            .ok()
            .and_then(|bytes| jackbird_tags::read(&bytes).ok());
        let tagged = tags.map(|tags| tags.fields.bpm).filter(|bpm| !bpm.is_empty());
        let one = Instant::now();
        match jackbird_analysis::analyse_file(path) {
            Ok(analysis) => {
                seconds += analysis.seconds;
                let tempo = analysis.tempo.as_ref().map_or("-".into(), |tempo| {
                    format!("{:6.2} ({:.2})", tempo.bpm, tempo.confidence)
                });
                let key = analysis.key.as_ref().map_or("-".into(), |key| {
                    format!("{:4} {:3} ({:.2})", key.name(), key.camelot(), key.confidence)
                });
                println!(
                    "{name:52.52} {tempo:14} {key:17} {:6.1} LUFS {:+5.1} dB peak {:+5.1} range {:4.1} bright {:5.0} onsets {:4.1}  tagged {}  {:.2} s",
                    analysis.loudness.unwrap_or(f64::NAN),
                    analysis.replay_gain().unwrap_or(f64::NAN),
                    analysis.true_peak.unwrap_or(f64::NAN),
                    analysis.loudness_range.unwrap_or(f64::NAN),
                    analysis.brightness.unwrap_or(f64::NAN),
                    analysis.onsets.unwrap_or(f64::NAN),
                    tagged.as_deref().unwrap_or("-"),
                    one.elapsed().as_secs_f64(),
                );
            }
            Err(error) => println!("{name:52.52} {error}"),
        }
    }
    let spent = started.elapsed().as_secs_f64();
    eprintln!(
        "{:.0} s of music in {spent:.1} s: {:.0}× its length",
        seconds,
        seconds / spent.max(1e-9)
    );
}
