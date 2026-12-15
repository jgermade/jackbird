//! A song's genres: several, as FLAC (one `GENRE` each) and ID3v2.4 (one `TCON` holding several)
//! keep them, and as one text where a format holds one (ID3v2.3, MP4, the iPod: `"Trip Hop;
//! Downtempo"`). jackbird holds them as that one text, joined by [`GENRE_SEPARATOR`], and lists them
//! with [`genres`]. Split on `;` alone: `/` is in genres' names ("Funk / Soul", Discogs').
//! RECORD/2026-12-15.song-classification.WIP.md (1a).

use jackbird_id3::genre_name;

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

/// A song's genres, from its genre text: its values (split on `;`), ID3v1's numbers named (`17`,
/// `(17)`: "Rock"; `(17)(20)`: "Rock" and "Alternative"; `(9)Metal`, a number refined: "Metal"),
/// each once (without case), in order.
pub fn genres(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for value in values(text) {
        for genre in named(value) {
            if !out.iter().any(|known| known.eq_ignore_ascii_case(&genre)) {
                out.push(genre);
            }
        }
    }
    out
}

/// One value's genres: ID3v2.3's references, `(n)` each (`((` starts a text with a parenthesis),
/// then a refinement that names the last; or `n` alone, ID3v2.4's; or the text as it is.
fn named(value: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    let mut rest = value;
    while let Some(inside) = rest.strip_prefix('(').filter(|after| !after.starts_with('(')) {
        let Some((reference, after)) = inside.split_once(')') else {
            break;
        };
        let name = match reference {
            "RX" => Some("Remix"),
            "CR" => Some("Cover"),
            number => number.parse::<usize>().ok().and_then(genre_name),
        };
        let Some(name) = name else { break };
        found.push(name.to_string());
        rest = after;
    }
    let refinement = rest
        .strip_prefix('(')
        .filter(|after| after.starts_with('('))
        .unwrap_or(rest)
        .trim();
    if !refinement.is_empty() {
        if found.is_empty() {
            let numbered = refinement.parse::<usize>().ok().and_then(genre_name);
            return vec![numbered.unwrap_or(refinement).to_string()];
        }
        found.pop();
        found.push(refinement.to_string());
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_gives_its_genres() {
        assert_eq!(genres("Trip Hop; Downtempo"), ["Trip Hop", "Downtempo"]);
        assert_eq!(genres(" Trip Hop ;Downtempo;; "), ["Trip Hop", "Downtempo"]);
        assert_eq!(
            genres("Funk / Soul; Folk, World, & Country"),
            ["Funk / Soul", "Folk, World, & Country"]
        );
        assert_eq!(genres("Rock; rock; ROCK"), ["Rock"]);
        assert_eq!(genres(""), Vec::<String>::new());
    }

    #[test]
    fn id3v1s_numbers_are_named() {
        assert_eq!(genres("17"), ["Rock"]);
        assert_eq!(genres("(17)"), ["Rock"]);
        assert_eq!(genres("(17)(20)"), ["Rock", "Alternative"]);
        assert_eq!(genres("(9)Metal"), ["Metal"]);
        assert_eq!(genres("(17)(9)Metal"), ["Rock", "Metal"]);
        assert_eq!(genres("(RX)(17)"), ["Remix", "Rock"]);
        assert_eq!(genres("((Not a number)"), ["(Not a number)"]);
        assert_eq!(genres("(Live)"), ["(Live)"]);
        assert_eq!(genres("1979"), ["1979"]);
        assert_eq!(genres("17; Pop"), ["Rock", "Pop"]);
    }

    #[test]
    fn a_text_is_joined_as_written() {
        assert_eq!(joined("Trip Hop;Downtempo ; "), "Trip Hop; Downtempo");
        assert_eq!(joined("Rock"), "Rock");
    }
}
