//! A song's tempo told natively (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, P7 step 3), for
//! the edit dialog's "Calculate": the page decodes the file in the browser, mono at 11 025 Hz, and
//! tells its tempo with `src/helpers/bpm.ts` (`src/lib/bpm.ts`); the Flutter app has no browser, so
//! the file is decoded here (`jackbird-audio`), made one channel at the same rate, and its tempo
//! told by the helper's twin in the engine (`domain::bpm`).

use jackbird_audio::{Source, mono};
use jackbird_ui_engine::domain::bpm::detect_bpm;
use std::fs::File;

/// The rate the audio is looked at, as the page decodes it: enough for a beat.
pub const RATE: u32 = 11_025;

/// The tempo of a song's samples, one channel at [`RATE`]: a whole number as text, rounded as
/// JavaScript's `Math.round` does; "" when no beat can be told.
pub fn bpm_of(samples: &[f32]) -> String {
    detect_bpm(samples, f64::from(RATE)).map_or_else(String::new, |bpm| format!("{}", (bpm + 0.5).floor()))
}

/// The tempo of the song in `file` (`extension`: its name's, a hint of its format). Fails when it
/// cannot be decoded.
pub fn tempo(file: File, extension: Option<&str>) -> Result<String, String> {
    let mut source = Source::from_file(file, extension)?;
    Ok(bpm_of(&mono(&mut source, RATE)?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use jackbird_audio::{Mono, PcmFormat};

    /// `seconds` of clicks at `bpm` (a short burst of noise on each beat), stereo at 44.1 kHz, as
    /// the decoder gives them: 16-bit samples.
    fn clicks(bpm: f64, seconds: u32) -> Vec<i32> {
        let rate = 44_100u32;
        let beat = (f64::from(rate) * 60.0 / bpm).round() as u32;
        let mut seed = 1u32;
        (0..rate * seconds)
            .flat_map(|frame| {
                seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
                let noise = ((seed >> 16) as i32 & 0x7fff) - 0x4000;
                let into = frame % beat;
                let value = if into < 441 {
                    noise * (441 - into as i32) / 441
                } else {
                    0
                };
                [value; 2]
            })
            .collect()
    }

    #[test]
    fn clicks_at_120_bpm_are_told_120() {
        let format = PcmFormat {
            rate: 44_100,
            channels: 2,
            bits: 16,
        };
        let mut mono = Mono::new(format, RATE).expect("made");
        for block in clicks(120.0, 30).chunks(4608) {
            mono.push(block);
        }
        assert_eq!(bpm_of(&mono.finish()), "120");
    }

    #[test]
    fn silence_has_no_tempo() {
        assert_eq!(bpm_of(&vec![0.0; RATE as usize * 10]), "");
    }

    /// The tempo of each song of a folder, to set beside the page's (`src/lib/bpm.ts` in a browser).
    #[test]
    #[ignore = "tells the tempos of a folder given by JACKBIRD_BPM_FOLDER"]
    fn tempos_of_a_folder() {
        let folder = std::env::var("JACKBIRD_BPM_FOLDER").expect("JACKBIRD_BPM_FOLDER");
        let mut paths: Vec<_> = std::fs::read_dir(folder)
            .unwrap()
            .flatten()
            .map(|entry| entry.path())
            .collect();
        paths.sort();
        for path in paths {
            let extension = path.extension().and_then(|extension| extension.to_str());
            if !matches!(extension, Some("mp3" | "flac" | "m4a")) {
                continue;
            }
            let found = tempo(File::open(&path).unwrap(), extension);
            println!("{}\t{found:?}", path.file_name().unwrap().to_string_lossy());
        }
    }

    #[test]
    fn a_file_that_is_not_audio_is_refused() {
        let path = std::env::temp_dir().join("jackbird-bpm-not-audio.mp3");
        std::fs::write(&path, b"not audio at all").unwrap();
        assert!(tempo(File::open(&path).unwrap(), Some("mp3")).is_err());
        let _ = std::fs::remove_file(path);
    }
}
