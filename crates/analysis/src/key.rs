//! A song's key: its chromagram (each frame's spectrum, 55 Hz to 2 kHz, folded into the 12
//! semitones of an octave, each frame weighing alike), matched against Krumhansl and Kessler's
//! profiles of the 24 major and minor keys; the best correlation names it.

use serde::{Deserialize, Serialize};

use crate::spectrum;

/// The frame and the hop of the chromagram, at about 22 kHz: 0.37 s frames (2.7 Hz between bins),
/// half overlapping.
const FRAME: usize = 8192;
const HOP: usize = 4096;

/// The notes looked at: A1 to about B6.
const LOWEST: f64 = 55.0;
const HIGHEST: f64 = 2_000.0;

/// How much of a key each scale degree is, from the tonic (Krumhansl and Kessler, 1982).
const MAJOR: [f64; 12] = [6.35, 2.23, 3.48, 2.33, 4.38, 4.09, 2.52, 5.19, 2.39, 3.66, 2.29, 2.88];
const MINOR: [f64; 12] = [6.33, 2.68, 3.52, 5.38, 2.60, 3.53, 2.54, 4.75, 3.98, 2.69, 3.34, 3.17];

/// The tonics' names, by pitch class from C: majors flat where DJs write them so, minors sharp.
const MAJOR_NAMES: [&str; 12] = ["C", "Db", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B"];
const MINOR_NAMES: [&str; 12] = [
    "Cm", "C#m", "Dm", "Ebm", "Em", "Fm", "F#m", "Gm", "G#m", "Am", "Bbm", "Bm",
];

/// A song's key.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Key {
    /// Its tonic's pitch class: 0 is C, 1 C♯ or D♭, … 11 B.
    pub tonic: u8,
    /// Minor, not major.
    pub minor: bool,
    /// How much better it fits than the next key, from 0 to 1.
    pub confidence: f64,
}

impl Key {
    /// Its name as tags write it: `C`, `F#`, `Bb`, `Am`, `C#m`.
    pub fn name(&self) -> &'static str {
        let names = if self.minor { &MINOR_NAMES } else { &MAJOR_NAMES };
        names[usize::from(self.tonic % 12)]
    }

    /// Its place on the Camelot wheel: `8B` for C major, `8A` for A minor; one step round the wheel
    /// is a fifth, and a key mixes well with its neighbours and with its own number's other letter.
    pub fn camelot(&self) -> String {
        // A minor key's number is its relative major's (three semitones up).
        let major = if self.minor {
            (self.tonic + 3) % 12
        } else {
            self.tonic % 12
        };
        let number = (usize::from(major) * 7 + 7) % 12 + 1;
        format!("{number}{}", if self.minor { 'A' } else { 'B' })
    }

    /// A key from its name as tags write it (`C`, `F#m`, `Bbm`, `D♭`; `Cmin`, `Amaj`), or from its
    /// Camelot place (`8A`, `12B`); none for anything else.
    pub fn parse(text: &str) -> Option<Key> {
        let text = text.trim();
        if let Some(letter) = text
            .chars()
            .last()
            .filter(|letter| matches!(letter, 'A' | 'B' | 'a' | 'b'))
            && let Ok(number) = text[..text.len() - 1].parse::<u8>()
            && (1..=12).contains(&number)
        {
            let minor = letter.eq_ignore_ascii_case(&'a');
            let major = (0..12u8).find(|&pc| (usize::from(pc) * 7 + 7) % 12 + 1 == usize::from(number))?;
            let tonic = if minor { (major + 9) % 12 } else { major };
            return Some(Key {
                tonic,
                minor,
                confidence: 0.0,
            });
        }
        let mut chars = text.chars();
        let natural = match chars.next()?.to_ascii_uppercase() {
            'C' => 0,
            'D' => 2,
            'E' => 4,
            'F' => 5,
            'G' => 7,
            'A' => 9,
            'B' => 11,
            _ => return None,
        };
        let rest: String = chars.collect();
        let (shift, rest) = match rest.chars().next() {
            Some('#' | '♯') => (1, &rest[rest.chars().next()?.len_utf8()..]),
            Some('b' | '♭') => (11, &rest[rest.chars().next()?.len_utf8()..]),
            _ => (0, rest.as_str()),
        };
        let minor = match rest.trim().to_lowercase().as_str() {
            "" | "maj" | "major" => false,
            "m" | "min" | "minor" => true,
            _ => return None,
        };
        Some(Key {
            tonic: (natural + shift) % 12,
            minor,
            confidence: 0.0,
        })
    }
}

/// The key of `mono`, at `rate`; none when it holds no pitch.
pub(crate) fn key(mono: &[f32], rate: f64) -> Option<Key> {
    let bins = FRAME / 2 + 1;
    // Each bin's pitch class and how near its semitone it is (1 on it, 0 halfway to the next).
    let classes: Vec<Option<(usize, f32)>> = (0..bins)
        .map(|bin| {
            let hz = bin as f64 * rate / FRAME as f64;
            (LOWEST..=HIGHEST).contains(&hz).then(|| {
                let pitch = 12.0 * (hz / 440.0).log2() + 69.0;
                let nearest = pitch.round();
                let class = (nearest as i64).rem_euclid(12) as usize;
                (class, (1.0 - 2.0 * (pitch - nearest).abs()) as f32)
            })
        })
        .collect();
    let mut chroma = [0.0_f64; 12];
    let mut loudest = 0.0_f32;
    let mut frames: Vec<[f32; 12]> = Vec::new();
    spectrum::frames(mono, FRAME, HOP, |magnitudes| {
        let mut frame = [0.0_f32; 12];
        for (magnitude, class) in magnitudes.iter().zip(&classes) {
            if let Some((class, near)) = class {
                frame[*class] += magnitude * near;
            }
        }
        let most = frame.iter().copied().fold(0.0, f32::max);
        loudest = loudest.max(most);
        frames.push(frame);
    });
    // Each frame weighs alike, but those far quieter than the song's loudest (silence, a fade) not.
    for frame in &frames {
        let most = frame.iter().copied().fold(0.0, f32::max);
        if most > loudest * 0.01 && most > 1e-6 {
            for (sum, value) in chroma.iter_mut().zip(frame) {
                *sum += f64::from(value / most);
            }
        }
    }
    if chroma.iter().all(|value| *value <= 0.0) {
        return None;
    }
    let mut fits: Vec<(f64, u8, bool)> = Vec::with_capacity(24);
    for tonic in 0..12u8 {
        for (profile, minor) in [(&MAJOR, false), (&MINOR, true)] {
            let rotated: Vec<f64> = (0..12)
                .map(|class| profile[(class + 12 - usize::from(tonic)) % 12])
                .collect();
            fits.push((correlation(&chroma, &rotated), tonic, minor));
        }
    }
    fits.sort_by(|a, b| b.0.total_cmp(&a.0));
    let (best, tonic, minor) = fits[0];
    Some(Key {
        tonic,
        minor,
        confidence: ((best - fits[1].0) * 4.0).clamp(0.0, 1.0),
    })
}

/// Pearson's correlation of two series of twelve.
fn correlation(a: &[f64; 12], b: &[f64]) -> f64 {
    let mean_a = a.iter().sum::<f64>() / 12.0;
    let mean_b = b.iter().sum::<f64>() / 12.0;
    let (mut both, mut only_a, mut only_b) = (0.0, 0.0, 0.0);
    for (x, y) in a.iter().zip(b) {
        both += (x - mean_a) * (y - mean_b);
        only_a += (x - mean_a).powi(2);
        only_b += (y - mean_b).powi(2);
    }
    if only_a <= 0.0 || only_b <= 0.0 {
        0.0
    } else {
        both / (only_a * only_b).sqrt()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_named_and_placed_on_the_wheel() {
        let key = |tonic, minor| Key {
            tonic,
            minor,
            confidence: 0.0,
        };
        assert_eq!((key(0, false).name(), key(0, false).camelot()), ("C", "8B".to_string()));
        assert_eq!((key(9, true).name(), key(9, true).camelot()), ("Am", "8A".to_string()));
        assert_eq!((key(7, false).name(), key(7, false).camelot()), ("G", "9B".to_string()));
        assert_eq!((key(5, false).name(), key(5, false).camelot()), ("F", "7B".to_string()));
        assert_eq!((key(4, true).name(), key(4, true).camelot()), ("Em", "9A".to_string()));
        assert_eq!(
            (key(11, false).name(), key(11, false).camelot()),
            ("B", "1B".to_string())
        );
        assert_eq!((key(8, true).name(), key(8, true).camelot()), ("G#m", "1A".to_string()));
        assert_eq!(
            (key(6, false).name(), key(6, false).camelot()),
            ("F#", "2B".to_string())
        );
    }

    #[test]
    fn a_key_is_read_from_its_name_or_its_place() {
        for tonic in 0..12 {
            for minor in [false, true] {
                let key = Key {
                    tonic,
                    minor,
                    confidence: 0.0,
                };
                assert_eq!(Key::parse(key.name()), Some(key.clone()), "{}", key.name());
                assert_eq!(Key::parse(&key.camelot()), Some(key.clone()), "{}", key.camelot());
            }
        }
        let read = |text: &str| Key::parse(text).map(|key| key.name());
        assert_eq!(read("D♭"), Some("Db"));
        assert_eq!(read("C#"), Some("Db"));
        assert_eq!(read("A#m"), Some("Bbm"));
        assert_eq!(read("Cmin"), Some("Cm"));
        assert_eq!(read(" amaj "), Some("A"));
        assert_eq!(read("8a"), Some("Am"));
        assert_eq!(read("H"), None);
        assert_eq!(read("13B"), None);
        assert_eq!(read(""), None);
    }
}
