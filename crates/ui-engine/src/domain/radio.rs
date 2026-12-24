//! The radio's choices (RECORD/2026-12-15.song-classification.WIP.md, 2c): the songs that follow
//! a queue, near its last songs and its seed, never one heard lately, the same artist or album too
//! soon, or one the person skipped. Pure: the chance is given. Its songs may be of several roots
//! (a server's music open in several tabs): each is known by the key the caller gives it.

use crate::domain::alike::library_of_refs;
use crate::domain::search::fold_text;
use crate::domain::types::Track;
use jackbird_alike::Library;
use std::collections::{HashMap, HashSet};

/// How many songs a radio adds at once.
pub const RADIO_BATCH: usize = 10;

/// When fewer songs than this are left after the current one, the radio adds a batch.
pub const RADIO_LOW: usize = 5;

/// A song heard within this many of the queue's last ones is not chosen again.
const NOT_AGAIN: usize = 50;

/// No two songs of one artist among this many in a row, nor of one album among `ALBUM_GAP`.
const ARTIST_GAP: usize = 4;
const ALBUM_GAP: usize = 8;

/// Chosen among this many of the best, by chance weighed by nearness.
const AMONG: usize = 40;

/// How much the seed weighs against the last songs (so the radio does not drift away).
const SEED_WEIGHT: f64 = 0.5;

/// The last songs' weights, the newest first.
const LAST_WEIGHTS: [f64; 3] = [0.5, 0.3, 0.2];

/// How much nearer a song must be to weigh e times more (the chance's breadth).
const BREADTH: f64 = 0.03;

/// A song within this of one skipped is held further off by `SKIPPED_COST`.
const NEAR_SKIPPED: f64 = 0.25;
const SKIPPED_COST: f64 = 0.15;

/// The most seeds compared (an artist's whole work is a seed too).
const SEEDS_COMPARED: usize = 20;

/// What a radio goes on from: its seed's songs and the songs skipped, by their keys.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RadioFrom<'a> {
    /// The seed's songs.
    pub seeds: &'a [String],
    /// The queue's songs, in order: the last ones are what it follows.
    pub queue: &'a [String],
    /// The songs skipped.
    pub skipped: &'a [String],
}

fn artist_of(track: &Track) -> String {
    fold_text(&track.metadata.artist)
}

fn album_of(track: &Track) -> Option<String> {
    let album = fold_text(&track.metadata.album);
    (!album.is_empty()).then(|| format!("{}\u{1}{album}", artist_of(track)))
}

/// The next `count` songs of a radio among `tracks`, each known by its key in `keys` (the same
/// order), as their keys, in the order they play; fewer when there are no more to give.
pub fn radio_next(
    tracks: &[&Track],
    keys: &[String],
    from: &RadioFrom,
    count: usize,
    chance: &mut dyn FnMut() -> f64,
) -> Vec<String> {
    if tracks.is_empty() || count == 0 || keys.len() != tracks.len() {
        return Vec::new();
    }
    let library = library_of_refs(tracks);
    let at: HashMap<&str, usize> = keys.iter().enumerate().map(|(n, key)| (key.as_str(), n)).collect();
    let places = |ids: &[String]| -> Vec<usize> { ids.iter().filter_map(|id| at.get(id.as_str()).copied()).collect() };
    let seeds: Vec<usize> = places(from.seeds).into_iter().take(SEEDS_COMPARED).collect();
    let skipped = places(from.skipped);
    let mut queue = places(from.queue);
    let mut chosen = Vec::new();
    for _ in 0..count {
        let Some(next) = pick(tracks, &library, &seeds, &queue, &skipped, chance) else {
            break;
        };
        queue.push(next);
        chosen.push(keys[next].clone());
    }
    chosen
}

/// One song: by the rules, or, none passing them (a small root), by the rules on songs heard
/// lately and skipped alone.
fn pick(
    tracks: &[&Track],
    library: &Library,
    seeds: &[usize],
    queue: &[usize],
    skipped: &[usize],
    chance: &mut dyn FnMut() -> f64,
) -> Option<usize> {
    let heard: HashSet<usize> = queue.iter().rev().take(NOT_AGAIN).copied().collect();
    let artists: HashSet<String> = queue
        .iter()
        .rev()
        .take(ARTIST_GAP - 1)
        .map(|at| artist_of(tracks[*at]))
        .filter(|artist| !artist.is_empty())
        .collect();
    let albums: HashSet<String> = queue
        .iter()
        .rev()
        .take(ALBUM_GAP - 1)
        .filter_map(|at| album_of(tracks[*at]))
        .collect();
    let last: Vec<usize> = queue.iter().rev().take(LAST_WEIGHTS.len()).copied().collect();
    let open = |at: usize| !heard.contains(&at) && !skipped.contains(&at);
    let spaced = |at: usize| {
        let track = tracks[at];
        !artists.contains(&artist_of(track)) && album_of(track).is_none_or(|album| !albums.contains(&album))
    };
    let mut scored: Vec<(usize, f64)> = (0..tracks.len())
        .filter(|at| open(*at) && spaced(*at))
        .map(|at| (at, cost(library, at, seeds, &last, skipped)))
        .collect();
    if scored.is_empty() {
        scored = (0..tracks.len())
            .filter(|at| open(*at))
            .map(|at| (at, cost(library, at, seeds, &last, skipped)))
            .collect();
    }
    scored.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
    scored.truncate(AMONG);
    let best = scored.first()?.1;
    let weights: Vec<f64> = scored
        .iter()
        .map(|(_, cost)| (-(cost - best) / BREADTH).exp())
        .collect();
    let total: f64 = weights.iter().sum();
    let mut left = chance().clamp(0.0, 1.0) * total;
    for ((at, _), weight) in scored.iter().zip(&weights) {
        if left < *weight {
            return Some(*at);
        }
        left -= weight;
    }
    scored.last().map(|(at, _)| *at)
}

/// How far a song is from where the radio is: its last songs (the newest weighing most) and its
/// seed (the nearest of the seed's songs), held off when near a song skipped.
fn cost(library: &Library, at: usize, seeds: &[usize], last: &[usize], skipped: &[usize]) -> f64 {
    let nearest = |of: &[usize]| of.iter().map(|other| library.distance(at, *other)).reduce(f64::min);
    let (sum, weight) = last
        .iter()
        .zip(LAST_WEIGHTS)
        .fold((0.0, 0.0), |(sum, weight), (other, w)| {
            (sum + w * library.distance(at, *other), weight + w)
        });
    let recent = (weight > 0.0).then_some(sum / weight);
    let seed = nearest(seeds);
    let mut cost = match (recent, seed) {
        (Some(recent), Some(seed)) => (1.0 - SEED_WEIGHT) * recent + SEED_WEIGHT * seed,
        (Some(one), None) | (None, Some(one)) => one,
        (None, None) => 1.0,
    };
    if nearest(skipped).is_some_and(|near| near < NEAR_SKIPPED) {
        cost += SKIPPED_COST;
    }
    cost
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::types::TrackMetadata;

    fn song(id: &str, artist: &str, album: &str, genre: &str) -> Track {
        Track {
            id: id.into(),
            name: id.into(),
            relative_path: id.into(),
            metadata: TrackMetadata {
                artist: artist.into(),
                album: album.into(),
                genre: genre.into(),
                ..TrackMetadata::default()
            },
            ..Track::default()
        }
    }

    /// The radio over one root's songs, each known by its id.
    fn next_of(tracks: &[Track], from: &RadioFrom, count: usize, chance: &mut dyn FnMut() -> f64) -> Vec<String> {
        let refs: Vec<&Track> = tracks.iter().collect();
        let keys: Vec<String> = tracks.iter().map(|track| track.id.clone()).collect();
        radio_next(&refs, &keys, from, count, chance)
    }

    fn ids(list: &[&str]) -> Vec<String> {
        list.iter().map(|id| id.to_string()).collect()
    }

    /// Twelve house songs by four artists, twelve rock songs by four others.
    fn root() -> Vec<Track> {
        let mut tracks = Vec::new();
        for n in 0..12 {
            tracks.push(song(&format!("h{n}"), &format!("House {}", n % 4), "", "House"));
            tracks.push(song(&format!("r{n}"), &format!("Rock {}", n % 4), "", "Rock"));
        }
        tracks
    }

    #[test]
    fn a_radio_follows_its_seed_and_spaces_its_artists() {
        let tracks = root();
        let seeds = ids(&["h0"]);
        let from = RadioFrom {
            seeds: &seeds,
            queue: &seeds,
            skipped: &[],
        };
        let mut chance = || 0.0;
        let next = next_of(&tracks, &from, 6, &mut chance);
        assert_eq!(next.len(), 6);
        assert!(next.iter().all(|id| id.starts_with('h')), "{next:?}");
        assert!(
            !next.contains(&"h0".to_owned()),
            "the seed is not heard again: {next:?}"
        );
        // Never the same artist within four songs: the seed's then the three others, round.
        let artists: Vec<String> = std::iter::once("h0")
            .chain(next.iter().map(String::as_str))
            .map(|id| tracks.iter().find(|one| one.id == id).unwrap().metadata.artist.clone())
            .collect();
        for window in artists.windows(4) {
            let set: HashSet<&String> = window.iter().collect();
            assert_eq!(set.len(), 4, "{artists:?}");
        }
    }

    #[test]
    fn a_radio_never_repeats_or_plays_a_skipped_song_and_ends_when_none_is_left() {
        let tracks = vec![
            song("a", "A", "", "House"),
            song("b", "B", "", "House"),
            song("c", "C", "", "House"),
        ];
        let seeds = ids(&["a"]);
        let skipped = ids(&["b"]);
        let from = RadioFrom {
            seeds: &seeds,
            queue: &seeds,
            skipped: &skipped,
        };
        let next = next_of(&tracks, &from, 5, &mut || 0.5);
        assert_eq!(next, ids(&["c"]));
    }

    #[test]
    fn its_chance_chooses_among_the_nearest() {
        let tracks = root();
        let seeds = ids(&["h0"]);
        let from = RadioFrom {
            seeds: &seeds,
            queue: &seeds,
            skipped: &[],
        };
        // Across the chance, the house songs nearly always (the rock ones weigh next to nothing),
        // and not always the same one.
        let picks: Vec<String> = (0..100)
            .map(|n| next_of(&tracks, &from, 1, &mut || f64::from(n) / 100.0).remove(0))
            .collect();
        let house = picks.iter().filter(|id| id.starts_with('h')).count();
        assert!(house >= 95, "{picks:?}");
        assert!(picks.iter().collect::<HashSet<_>>().len() > 3, "{picks:?}");
    }
}
