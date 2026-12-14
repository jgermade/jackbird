//! The songs under a folder, as `jackbird-core` walks it.

use jackbird_core::Root;
use std::path::Path;

/// The kinds of file `crates/audio` plays.
const KINDS: [&str; 4] = ["flac", "mp3", "m4a", "aac"];

/// The folder's name and how many songs are under it.
pub fn count(folder: &Path) -> Result<(String, usize), String> {
    let root = Root::open(folder).map_err(|error| error.to_string())?;
    let files = root.walk().map_err(|error| error.to_string())?;
    let songs = files.iter().filter(|file| is_song(&file.name)).count();
    Ok((root.name(), songs))
}

fn is_song(name: &str) -> bool {
    name.rsplit_once('.')
        .is_some_and(|(_, kind)| KINDS.iter().any(|known| kind.eq_ignore_ascii_case(known)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fixtures_are_counted() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/tags");
        let (name, songs) = count(&folder).unwrap();
        assert_eq!(name, "tags");
        assert!(songs > 0);
        assert!(is_song("One.FLAC") && !is_song("cover.jpg") && !is_song("flac"));
    }
}
