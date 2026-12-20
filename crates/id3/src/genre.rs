//! ID3v1's numbered genres: the 80 of ID3v1, then Winamp's additions up to 191. ID3v2 files may
//! still give a genre by its number (`17`, `(17)`), and MPEG-4's `gnre` atom gives it as the
//! number plus one.

/// The genres by number: ID3v1's 80, then Winamp's additions up to 191.
const NAMES: [&str; 192] = [
    "Blues",
    "Classic Rock",
    "Country",
    "Dance",
    "Disco",
    "Funk",
    "Grunge",
    "Hip-Hop",
    "Jazz",
    "Metal",
    "New Age",
    "Oldies",
    "Other",
    "Pop",
    "R&B",
    "Rap",
    "Reggae",
    "Rock",
    "Techno",
    "Industrial",
    "Alternative",
    "Ska",
    "Death Metal",
    "Pranks",
    "Soundtrack",
    "Euro-Techno",
    "Ambient",
    "Trip-Hop",
    "Vocal",
    "Jazz+Funk",
    "Fusion",
    "Trance",
    "Classical",
    "Instrumental",
    "Acid",
    "House",
    "Game",
    "Sound Clip",
    "Gospel",
    "Noise",
    "Alternative Rock",
    "Bass",
    "Soul",
    "Punk",
    "Space",
    "Meditative",
    "Instrumental Pop",
    "Instrumental Rock",
    "Ethnic",
    "Gothic",
    "Darkwave",
    "Techno-Industrial",
    "Electronic",
    "Pop-Folk",
    "Eurodance",
    "Dream",
    "Southern Rock",
    "Comedy",
    "Cult",
    "Gangsta",
    "Top 40",
    "Christian Rap",
    "Pop/Funk",
    "Jungle",
    "Native American",
    "Cabaret",
    "New Wave",
    "Psychedelic",
    "Rave",
    "Showtunes",
    "Trailer",
    "Lo-Fi",
    "Tribal",
    "Acid Punk",
    "Acid Jazz",
    "Polka",
    "Retro",
    "Musical",
    "Rock & Roll",
    "Hard Rock",
    "Folk",
    "Folk-Rock",
    "National Folk",
    "Swing",
    "Fast Fusion",
    "Bebop",
    "Latin",
    "Revival",
    "Celtic",
    "Bluegrass",
    "Avantgarde",
    "Gothic Rock",
    "Progressive Rock",
    "Psychedelic Rock",
    "Symphonic Rock",
    "Slow Rock",
    "Big Band",
    "Chorus",
    "Easy Listening",
    "Acoustic",
    "Humour",
    "Speech",
    "Chanson",
    "Opera",
    "Chamber Music",
    "Sonata",
    "Symphony",
    "Booty Bass",
    "Primus",
    "Porn Groove",
    "Satire",
    "Slow Jam",
    "Club",
    "Tango",
    "Samba",
    "Folklore",
    "Ballad",
    "Power Ballad",
    "Rhythmic Soul",
    "Freestyle",
    "Duet",
    "Punk Rock",
    "Drum Solo",
    "A Cappella",
    "Euro-House",
    "Dance Hall",
    "Goa",
    "Drum & Bass",
    "Club-House",
    "Hardcore Techno",
    "Terror",
    "Indie",
    "BritPop",
    "Negerpunk",
    "Polsk Punk",
    "Beat",
    "Christian Gangsta Rap",
    "Heavy Metal",
    "Black Metal",
    "Crossover",
    "Contemporary Christian",
    "Christian Rock",
    "Merengue",
    "Salsa",
    "Thrash Metal",
    "Anime",
    "Jpop",
    "Synthpop",
    "Abstract",
    "Art Rock",
    "Baroque",
    "Bhangra",
    "Big Beat",
    "Breakbeat",
    "Chillout",
    "Downtempo",
    "Dub",
    "EBM",
    "Eclectic",
    "Electro",
    "Electroclash",
    "Emo",
    "Experimental",
    "Garage",
    "Global",
    "IDM",
    "Illbient",
    "Industro-Goth",
    "Jam Band",
    "Krautrock",
    "Leftfield",
    "Lounge",
    "Math Rock",
    "New Romantic",
    "Nu-Breakz",
    "Post-Punk",
    "Post-Rock",
    "Psytrance",
    "Shoegaze",
    "Space Rock",
    "Trop Rock",
    "World Music",
    "Neoclassical",
    "Audiobook",
    "Audio Theatre",
    "Neue Deutsche Welle",
    "Podcast",
    "Indie Rock",
    "G-Funk",
    "Dubstep",
    "Garage Rock",
    "Psybient",
];

/// The name of genre `index` (`17`: `Rock`), or `None` past the table.
pub fn genre_name(index: usize) -> Option<&'static str> {
    NAMES.get(index).copied()
}

/// A song's genres, from its genre text: its values (split on `;`, each trimmed), ID3v1's numbers
/// named (`17`, `(17)`: "Rock"; `(17)(20)`: "Rock" and "Alternative"; `(9)Metal`, a number refined:
/// "Metal"), each once (without case), in order.
pub fn genres(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for value in text.split(';').map(str::trim).filter(|value| !value.is_empty()) {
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
    fn genres_by_number() {
        assert_eq!(genre_name(0), Some("Blues"));
        assert_eq!(genre_name(17), Some("Rock"));
        assert_eq!(genre_name(80), Some("Folk"));
        assert_eq!(genre_name(191), Some("Psybient"));
        assert_eq!(genre_name(192), None);
    }
}
