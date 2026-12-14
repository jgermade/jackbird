//! The songs under a folder, as `jackbird-core` reads it: a folder of paths on a computer, a phone's through its
//! document provider (`android.rs`), the same calls either way.

use jackbird_core::Root;

/// The kinds of file `crates/audio` plays.
const KINDS: [&str; 4] = ["flac", "mp3", "m4a", "aac"];

/// What a folder holds.
#[derive(Debug)]
pub struct Folder {
    /// Its name.
    pub name: String,
    /// How many songs are under it.
    pub songs: usize,
    /// Its first song, read whole, if it has one.
    pub first: Option<Song>,
}

/// A song read whole: its tags, its format and its checksum, so the file is known to be read to its end.
#[derive(Debug)]
pub struct Song {
    /// Its title, or its path when it has none.
    pub title: String,
    /// Its format: "FLAC 24 bit · 96 kHz".
    pub format: String,
    /// The SHA-1 of the whole file, in hex.
    pub checksum: String,
}

/// The folder's songs counted, and its first one read through the folder (on a phone, through a descriptor
/// Android opened).
pub fn read(root: &Root) -> Result<Folder, String> {
    let files = root.walk().map_err(|error| error.to_string())?;
    let mut songs = files.iter().filter(|file| is_song(&file.name));
    let first = match songs.next() {
        Some(file) => Some(song(root, &file.path)?),
        None => None,
    };
    Ok(Folder {
        name: root.name(),
        songs: first.iter().count() + songs.count(),
        first,
    })
}

fn song(root: &Root, path: &str) -> Result<Song, String> {
    let read = jackbird_core::inspect(root, path, None).map_err(|error| error.to_string())?;
    let title = read
        .tags
        .map(|(fields, _)| fields.title)
        .filter(|title| !title.is_empty())
        .unwrap_or_else(|| path.to_owned());
    let kind = kind(path).unwrap_or_default().to_ascii_uppercase();
    let format = match read.audio {
        Some(audio) => format(&kind, audio.bits, audio.sample_rate),
        None => kind,
    };
    Ok(Song {
        title,
        format,
        checksum: read.full_checksum,
    })
}

/// A song's format as the page writes it (`src/helpers/output.ts`): "FLAC 24 bit · 96 kHz"; an MP3 has no depth.
fn format(kind: &str, bits: u8, rate: u32) -> String {
    let kilo = f64::from(rate) / 1000.0;
    let rate = if kilo.fract() == 0.0 {
        format!("{kilo}")
    } else {
        format!("{kilo:.1}")
    };
    if bits > 0 {
        format!("{kind} {bits} bit · {rate} kHz")
    } else {
        format!("{kind} · {rate} kHz")
    }
}

fn kind(name: &str) -> Option<&str> {
    name.rsplit_once('.').map(|(_, kind)| kind)
}

fn is_song(name: &str) -> bool {
    kind(name).is_some_and(|kind| KINDS.iter().any(|known| kind.eq_ignore_ascii_case(known)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn the_fixtures_are_read() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/tags");
        let read = read(&Root::open(&folder).unwrap()).unwrap();
        assert_eq!(read.name, "tags");
        assert!(read.songs > 0);
        let first = read.first.unwrap();
        assert!(!first.title.is_empty() && !first.format.is_empty());
        assert_eq!(first.checksum.len(), 40);
        assert!(is_song("One.FLAC") && !is_song("cover.jpg") && !is_song("flac"));
    }

    #[test]
    fn formats_are_the_pages() {
        assert_eq!(format("FLAC", 24, 96_000), "FLAC 24 bit · 96 kHz");
        assert_eq!(format("FLAC", 16, 44_100), "FLAC 16 bit · 44.1 kHz");
        assert_eq!(format("MP3", 0, 44_100), "MP3 · 44.1 kHz");
    }
}
