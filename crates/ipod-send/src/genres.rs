//! ID3v1's numbered genres, which ID3v2 files may still give as `17` or
//! `(17)`: the iPod shows the name, as Apple writes it (`Rock`). The table is `jackbird-id3`'s,
//! read through `jackbird_tags::genres`.

/// The genres' names, as the iPod shows them, in one text: `17`, `(17)` and `(17)Rock` give
/// `Rock`, and several genres are joined by `; ` (the iPod holds one text). Any other text is
/// given back as it is, trimmed.
pub fn name(genre: &str) -> String {
    jackbird_tags::genres(genre).join(jackbird_tags::GENRE_SEPARATOR)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbered_genres() {
        assert_eq!(name("17"), "Rock");
        assert_eq!(name("(17)"), "Rock");
        assert_eq!(name("(9)Metal"), "Metal");
        assert_eq!(name("(80)"), "Folk");
        assert_eq!(name("Rock Galego"), "Rock Galego");
        assert_eq!(name("999"), "999");
        assert_eq!(name("1979"), "1979");
        assert_eq!(name(" Pop "), "Pop");
        assert_eq!(name("Trip Hop; Downtempo"), "Trip Hop; Downtempo");
        assert_eq!(name("(17)(20)"), "Rock; Alternative");
    }
}
