//! Tracks grouped into albums, and their discs. From `src/helpers/albums.ts`.

use super::metadata::is_compilation;
use super::tracks::{by_difference, infer_disc_number, track_number_order};
use super::types::Track;
use crate::text::Collator;
use serde::Serialize;
use std::collections::{BTreeMap, HashMap};

/// A disc of an album.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct AlbumDisc {
    /// Its number.
    pub number: f64,
    /// In track-number order; tracks without one last, by file name.
    pub tracks: Vec<Track>,
}

/// An album.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AlbumGroup {
    /// Who it is by and its title, without case.
    pub key: String,
    /// Its title.
    pub title: String,
    /// Its artist.
    pub artist: String,
    /// Its first year.
    pub year: String,
    /// Its first track's genre.
    pub genre: String,
    /// The first cover one of its tracks has.
    pub cover_data_url: Option<String>,
    /// In disc-number order.
    pub discs: Vec<AlbumDisc>,
}

/// Where a year tag puts an album, oldest first: its first four digits; none after them all.
pub fn year_order(year: Option<&str>) -> f64 {
    let year = year.unwrap_or_default().trim_start();
    let digits: String = year.chars().take(4).collect();
    if digits.len() == 4 && digits.bytes().all(|b| b.is_ascii_digit()) {
        digits.parse().unwrap_or(9_007_199_254_740_991.0)
    } else {
        9_007_199_254_740_991.0
    }
}

/// Tracks grouped into albums by album artist (else artist; a compilation's tracks together) and
/// album tag, ignoring case; sorted by title in `locale`, by year first with `by_year`.
pub fn group_albums<T: std::borrow::Borrow<Track>>(
    tracks: &[T],
    untitled: &str,
    locale: &str,
    by_year: bool,
    collator: &dyn Collator,
) -> Vec<AlbumGroup> {
    let mut order: Vec<String> = Vec::new();
    let mut albums: HashMap<String, (AlbumGroup, BTreeMap<u64, Vec<Track>>)> = HashMap::new();
    for track in tracks {
        let track = track.borrow();
        let tags = &track.metadata;
        let album = tags.album.trim();
        let album_artist = tags.album_artist.trim();
        let artist = if album_artist.is_empty() {
            tags.artist.trim()
        } else {
            album_artist
        };
        let by = if !album_artist.is_empty() {
            album_artist
        } else if is_compilation(tags) {
            "\u{0}compilation"
        } else {
            artist
        };
        let key = format!("{}::{}", by.to_lowercase(), album.to_lowercase());
        let (group, discs) = albums.entry(key.clone()).or_insert_with(|| {
            order.push(key.clone());
            let group = AlbumGroup {
                key: key.clone(),
                title: if album.is_empty() {
                    untitled.into()
                } else {
                    album.into()
                },
                artist: artist.into(),
                year: tags.year.clone(),
                genre: tags.genre.clone(),
                cover_data_url: tags.cover_data_url.clone(),
                discs: Vec::new(),
            };
            (group, BTreeMap::new())
        });
        if group.cover_data_url.as_deref().unwrap_or_default().is_empty()
            && tags.cover_data_url.as_deref().is_some_and(|cover| !cover.is_empty())
        {
            group.cover_data_url = tags.cover_data_url.clone();
        }
        if group.year.trim().is_empty() && !tags.year.trim().is_empty() {
            group.year = tags.year.clone();
        }
        discs
            .entry(infer_disc_number(track).to_bits())
            .or_default()
            .push(track.clone());
    }
    let mut groups: Vec<AlbumGroup> = order
        .into_iter()
        .filter_map(|key| albums.remove(&key))
        .map(|(mut group, discs)| {
            let mut numbered: Vec<(f64, Vec<Track>)> = discs
                .into_iter()
                .map(|(bits, tracks)| (f64::from_bits(bits), tracks))
                .collect();
            numbered.sort_by(|left, right| by_difference(left.0, right.0));
            group.discs = numbered
                .into_iter()
                .map(|(number, mut tracks)| {
                    tracks.sort_by(|left, right| {
                        by_difference(track_number_order(left), track_number_order(right))
                            .then_with(|| collator.compare(&left.name, &right.name, locale))
                    });
                    AlbumDisc { number, tracks }
                })
                .collect();
            group
        })
        .collect();
    groups.sort_by(|left, right| {
        let years = if by_year {
            by_difference(year_order(Some(&left.year)), year_order(Some(&right.year)))
        } else {
            std::cmp::Ordering::Equal
        };
        years.then_with(|| collator.compare(&left.title, &right.title, locale))
    });
    groups
}
