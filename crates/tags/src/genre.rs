//! A song's genres: several, as FLAC (one `GENRE` each) and ID3v2.4 (one `TCON` holding several)
//! keep them, and as one text where a format holds one (ID3v2.3, MP4, the iPod: `"Trip Hop;
//! Downtempo"`). jackbird holds them as that one text, joined by [`GENRE_SEPARATOR`], and lists them
//! with [`genres`]. Split on `;` alone: `/` is in genres' names ("Funk / Soul", Discogs').
//! RECORD/2026-12-15.song-classification.WIP.md (1a).

/// What joins a song's genres in one text.
pub const GENRE_SEPARATOR: &str = "; ";

/// A genre text's values, as written: split on `;`, each trimmed, the empty ones left out.
pub(crate) fn values(text: &str) -> Vec<&str> {
    text.split(';')
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .collect()
}

/// A genre text as it is written and read back: its values joined by [`GENRE_SEPARATOR`].
pub(crate) fn joined(text: &str) -> String {
    values(text).join(GENRE_SEPARATOR)
}

/// A song's genres, from its genre text, ID3v1's numbers named: `jackbird_id3`'s, beside its table
/// of names (moved there on 2026-12-20, for the UI engine's likeness of songs).
pub use jackbird_id3::genres;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_is_joined_as_written() {
        assert_eq!(joined("Trip Hop;Downtempo ; "), "Trip Hop; Downtempo");
        assert_eq!(joined("Rock"), "Rock");
    }
}
