//! A root's tracks as `jackbird_alike`'s songs, and the songs nearest one
//! (RECORD/2026-12-15.song-classification.WIP.md, phase 2). Rust alone: no TypeScript twin.

use crate::domain::filters::{bpm_of, camelot_of_track};
use crate::domain::search::fold_text;
use crate::domain::types::Track;
use jackbird_alike::{Key, Library, Song, year_of};

/// The names in a list (`A; B`), folded; the empty ones left out.
fn names(list: &str) -> Vec<String> {
    list.split(';').map(fold_text).filter(|name| !name.is_empty()).collect()
}

/// A song's genres, ID3v1's numbers named (`(9)`: "metal"), folded.
pub fn genres_of(list: &str) -> Vec<String> {
    jackbird_id3::genres(list)
        .iter()
        .map(|name| fold_text(name))
        .filter(|name| !name.is_empty())
        .collect()
}

/// What a track tells of how it sounds: its tags' genres, year and artist, its classification.
pub fn song_of(track: &Track) -> Song {
    let found = track.classification.as_ref();
    let artist = fold_text(&track.metadata.artist);
    Song {
        genres: genres_of(&track.metadata.genre),
        styles: found
            .and_then(|found| found.style.as_deref())
            .map(names)
            .unwrap_or_default(),
        bpm: bpm_of(track),
        key: camelot_of_track(track).as_deref().and_then(Key::parse),
        energy: found.and_then(|found| found.energy),
        brightness: found.and_then(|found| found.brightness),
        year: year_of(&track.metadata.year),
        artist: (!artist.is_empty()).then_some(artist),
    }
}

/// Whether a track can be compared at all: it has genres, or a classification.
pub fn comparable(track: &Track) -> bool {
    track.classification.is_some() || !genres_of(&track.metadata.genre).is_empty()
}

/// The tracks as songs to compare, in their order.
pub fn library_of(tracks: &[Track]) -> Library {
    Library::new(&tracks.iter().map(song_of).collect::<Vec<_>>())
}

/// As [`library_of`], of tracks from anywhere (several roots).
pub fn library_of_refs(tracks: &[&Track]) -> Library {
    Library::new(&tracks.iter().map(|track| song_of(track)).collect::<Vec<_>>())
}

/// The ids of the `count` tracks nearest `seed`, nearest first; none when it is not among them.
pub fn nearest_tracks(tracks: &[Track], seed: &str, count: usize) -> Vec<String> {
    let Some(at) = tracks.iter().position(|track| track.id == seed) else {
        return Vec::new();
    };
    library_of(tracks)
        .nearest(at, count)
        .into_iter()
        .map(|(other, _)| tracks[other].id.clone())
        .collect()
}

/// How many songs a "More like this" list holds, the seed's among them.
pub const LIKE_COUNT: usize = 50;

/// How many songs of one artist a "More like this" list takes after its seed, at most, the seed's
/// artist's too (the owner's library, 2026-12-20: else most of it is the seed's artist).
pub const LIKE_PER_ARTIST: usize = 3;

/// "More like this": the ids of the seed and the songs nearest it, `count` in all, at most
/// [`LIKE_PER_ARTIST`] of one artist after the seed; none when the seed is not among the tracks.
pub fn like_list(tracks: &[Track], seed: &str, count: usize) -> Vec<String> {
    let Some(at) = tracks.iter().position(|track| track.id == seed) else {
        return Vec::new();
    };
    let mut ids = vec![seed.to_owned()];
    ids.extend(
        library_of(tracks)
            .nearest_varied(at, count.saturating_sub(1), LIKE_PER_ARTIST)
            .into_iter()
            .map(|(other, _)| tracks[other].id.clone()),
    );
    ids
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::types::{Classification, TrackMetadata};

    fn track(id: &str, genre: &str, style: Option<&str>, bpm: Option<f64>, camelot: Option<&str>) -> Track {
        Track {
            id: id.into(),
            metadata: TrackMetadata {
                genre: genre.into(),
                artist: format!("Artist {id}"),
                year: "1999-01-01".into(),
                ..TrackMetadata::default()
            },
            classification: (bpm.is_some() || style.is_some()).then(|| Classification {
                bpm,
                camelot: camelot.map(Into::into),
                style: style.map(Into::into),
                energy: Some(-10.0),
                brightness: Some(1500.0),
                ..Classification::default()
            }),
            ..Track::default()
        }
    }

    #[test]
    fn a_track_becomes_a_song() {
        let song = song_of(&track(
            "a",
            "Hip-Hop; Électro",
            Some("Boom Bap"),
            Some(92.0),
            Some("8A"),
        ));
        assert_eq!(song.genres, ["hip hop", "electro"]);
        assert_eq!(song.styles, ["boom bap"]);
        assert_eq!(song.bpm, Some(92.0));
        assert_eq!(song.key, Key::parse("8A"));
        assert_eq!(song.year, Some(1999));
        assert_eq!(song.artist.as_deref(), Some("artist a"));
        assert_eq!(song.energy, Some(-10.0));
        // ID3v1's numbers, named.
        let numbered = song_of(&track("b", "(9); 17; (20)Alternative", None, None, None));
        assert_eq!(numbered.genres, ["metal", "rock", "alternative"]);
        let bare = song_of(&Track::default());
        assert_eq!(bare, Song::default());
    }

    #[test]
    fn comparable_tracks_have_genres_or_a_classification() {
        assert!(comparable(&track("a", "Rock", None, None, None)));
        assert!(comparable(&track("a", "", None, Some(120.0), None)));
        assert!(!comparable(&track("a", " ; ", None, None, None)));
    }

    #[test]
    fn a_like_list_starts_with_its_seed_and_varies_its_artists() {
        let mut tracks: Vec<Track> = (0..6)
            .map(|n| {
                let mut one = track(
                    &format!("h{n}"),
                    "House",
                    Some("Deep House"),
                    Some(122.0 + n as f64),
                    Some("8A"),
                );
                one.metadata.artist = "Same".into();
                one
            })
            .collect();
        tracks.push(track("other", "House", Some("Deep House"), Some(140.0), Some("3B")));
        let list = like_list(&tracks, "h0", 5);
        assert_eq!(list[0], "h0");
        assert_eq!(list.len(), 5);
        // The seed's artist: the seed and at most LIKE_PER_ARTIST more; then the others.
        let same = list.iter().filter(|id| id.starts_with('h')).count();
        assert_eq!(same, 1 + LIKE_PER_ARTIST, "{list:?}");
        assert!(list.contains(&"other".to_owned()));
        assert!(like_list(&tracks, "none", 5).is_empty());
    }

    #[test]
    fn the_nearest_tracks_by_id() {
        let tracks = [
            track("seed", "House", Some("Deep House"), Some(122.0), Some("8A")),
            track("rock", "Rock", None, Some(150.0), Some("2B")),
            track("house", "House", Some("Deep House"), Some(123.0), Some("9A")),
        ];
        assert_eq!(nearest_tracks(&tracks, "seed", 5), ["house", "rock"]);
        assert_eq!(nearest_tracks(&tracks, "seed", 1), ["house"]);
        assert!(nearest_tracks(&tracks, "none", 5).is_empty());
    }
}
