//! Measures the key found against a reference, song by song and in all, with MIREX's weighting
//! (the same key 1, a fifth away 0.5, its relative 0.3, its parallel 0.2, else 0):
//!
//!   cargo run --release -p jackbird-analysis --features decode --example keys -- <file>…
//!
//! A song's reference is its tags' key (a DJ program's `INITIALKEY`, `TKEY`), else a text file
//! beside it named as it is with `.key` in place of its extension (`song.key` for `song.mp3`), holding
//! a key as `Key::parse` reads it, or as "A minor", "Eb major" (GiantSteps' annotations): the file
//! too when the tags' key cannot be read (it says so). A song with neither is left out.

use jackbird_analysis::Key;

fn reference(path: &std::path::Path) -> Option<Key> {
    let read = |text: &str| Key::parse(&text.trim().replace(" major", "").replace(" minor", "m"));
    let tagged = std::fs::read(path)
        .ok()
        .and_then(|bytes| jackbird_tags::read(&bytes).ok())
        .map(|tags| tags.fields.key)
        .filter(|key| !key.trim().is_empty());
    if let Some(text) = &tagged {
        match read(text) {
            Some(key) => return Some(key),
            None => eprintln!("{}: its tags' key {text:?} not read", path.display()),
        }
    }
    read(&std::fs::read_to_string(path.with_extension("key")).ok()?)
}

/// How near `found` is to `known`: MIREX's weights, and its kind.
fn score(found: &Key, known: &Key) -> (f64, &'static str) {
    let (f, k) = (i32::from(found.tonic), i32::from(known.tonic));
    if found.minor == known.minor && f == k {
        return (1.0, "same");
    }
    if found.minor == known.minor && ((f - k).rem_euclid(12) == 7 || (k - f).rem_euclid(12) == 7) {
        return (0.5, "fifth");
    }
    // Its relative: a minor key's tonic three semitones under its major's.
    let relative = if known.minor { (k + 3) % 12 } else { (k + 9) % 12 };
    if found.minor != known.minor && f == relative {
        return (0.3, "relative");
    }
    if found.minor != known.minor && f == k {
        return (0.2, "parallel");
    }
    (0.0, "other")
}

fn main() {
    let mut total = 0.0;
    let mut songs = 0;
    let mut kinds: std::collections::BTreeMap<&str, usize> = std::collections::BTreeMap::new();
    for path in std::env::args().skip(1) {
        let path = std::path::Path::new(&path);
        let Some(known) = reference(path) else { continue };
        let name = path
            .file_name()
            .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
        let found = jackbird_analysis::analyse_file(path)
            .ok()
            .and_then(|analysis| analysis.key);
        let (points, kind) = found.as_ref().map_or((0.0, "none"), |found| score(found, &known));
        total += points;
        songs += 1;
        *kinds.entry(kind).or_default() += 1;
        println!(
            "{name:40.40} {:4} {:4} {kind:8} {:.2}",
            known.name(),
            found.as_ref().map_or("-", Key::name),
            found.as_ref().map_or(0.0, |found| found.confidence)
        );
    }
    let share = |count: usize| 100.0 * count as f64 / songs.max(1) as f64;
    eprintln!(
        "{songs} songs: MIREX {:.1} %; {}",
        share(1) * total,
        kinds
            .iter()
            .map(|(kind, count)| format!("{kind} {:.1} %", share(*count)))
            .collect::<Vec<_>>()
            .join(", ")
    );
}
