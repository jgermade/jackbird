use super::*;

fn song(genres: &[&str], bpm: f64, key: &str) -> Song {
    Song {
        genres: genres.iter().map(|name| name.to_string()).collect(),
        bpm: Some(bpm),
        key: Key::parse(key),
        ..Song::default()
    }
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

#[test]
fn keys_parse_and_step_around_the_wheel() {
    assert_eq!(Key::parse("8A"), Some(Key { number: 8, minor: true }));
    assert_eq!(
        Key::parse(" 12b "),
        Some(Key {
            number: 12,
            minor: false
        })
    );
    for not in ["", "A", "0A", "13B", "8C", "8", "Am"] {
        assert_eq!(Key::parse(not), None, "{not}");
    }
    let key = |text| Key::parse(text).unwrap();
    assert_eq!(key("8A").steps(key("8A")), 0);
    assert_eq!(key("8A").steps(key("8B")), 1, "the relative");
    assert_eq!(key("8A").steps(key("9A")), 1);
    assert_eq!(key("12A").steps(key("1A")), 1, "around the wheel");
    assert_eq!(key("8A").steps(key("2B")), 7);
}

#[test]
fn names_are_keyed_alike() {
    assert_eq!(name_key("Hip-Hop"), "hiphop");
    assert_eq!(name_key("hip hop"), "hiphop");
    assert_eq!(name_key("R&B"), "rb");
    assert_eq!(name_key("Électro"), "électro");
}

#[test]
fn years_are_found_in_dates() {
    assert_eq!(year_of("1997"), Some(1997));
    assert_eq!(year_of("1997-05-01"), Some(1997));
    assert_eq!(year_of("c. 2004"), Some(2004));
    assert_eq!(year_of("97"), None);
    assert_eq!(year_of("12345"), None);
    assert_eq!(year_of(""), None);
}

#[test]
fn tempo_half_and_double_are_near() {
    assert!(near(tempo_distance(120.0, 120.0), 0.0));
    assert!(tempo_distance(120.0, 126.0) < 0.25);
    assert!(near(tempo_distance(120.0, 160.0), 1.0));
    assert!(near(tempo_distance(70.0, 140.0), 0.25));
    assert!(near(tempo_distance(140.0, 70.0), 0.25));
    assert!(tempo_distance(120.0, 126.0) < tempo_distance(60.0, 120.0));
}

#[test]
fn ranks_share_the_middle_when_equal() {
    let ranked = ranks(&[Some(-20.0), None, Some(-10.0), Some(-10.0), Some(-5.0), Some(f64::NAN)]);
    assert_eq!(ranked, [Some(0.0), None, Some(0.5), Some(0.5), Some(1.0), None]);
    assert_eq!(ranks(&[Some(3.0), None]), [Some(0.5), None]);
}

#[test]
fn a_song_is_nearest_itself() {
    let library = Library::new(&[
        song(&["House"], 124.0, "8A"),
        song(&["House"], 124.0, "8A"),
        song(&["Rock"], 90.0, "3B"),
    ]);
    // Energy, brightness and year unknown: halfway, the same for every pair.
    let floor = library.distance(0, 0);
    assert!(floor < 0.2);
    assert!(near(library.distance(0, 1), floor));
    assert!(library.distance(0, 2) > floor + 0.5);
    assert_eq!(library.len(), 3);
    assert!(!library.is_empty());
    assert!(Library::new(&[]).is_empty());
}

#[test]
fn genres_weigh_more_than_the_year() {
    let mut house_old = song(&["Deep House", "Electronic"], 122.0, "8A");
    house_old.year = Some(1995);
    let mut house_new = song(&["deep house"], 122.0, "8A");
    house_new.year = Some(2020);
    let mut rock_old = song(&["Rock"], 122.0, "8A");
    rock_old.year = Some(1995);
    let library = Library::new(&[house_old, house_new, rock_old]);
    assert_eq!(
        library.nearest(0, 5).iter().map(|(at, _)| *at).collect::<Vec<_>>(),
        [1, 2]
    );
}

#[test]
fn a_song_known_by_little_is_not_near_everything() {
    let seed = Song {
        genres: vec!["Techno".into()],
        bpm: Some(130.0),
        year: Some(2001),
        ..Song::default()
    };
    let alike = Song {
        genres: vec!["Techno".into()],
        bpm: Some(132.0),
        ..Song::default()
    };
    let only_year = Song {
        year: Some(2001),
        ..Song::default()
    };
    let library = Library::new(&[seed, alike, only_year, Song::default()]);
    assert_eq!(library.nearest(0, 1)[0].0, 1);
    // Nothing known, in a library where no pair has a part: every part halfway.
    let unknown = Library::new(&[Song::default(), Song::default()]);
    assert!(near(unknown.distance(0, 1), 0.5));
}

#[test]
fn a_missing_part_counts_as_it_typically_is() {
    // Every two genres apart, as in most libraries: a song with no genre is not nearer the seed
    // than one of another genre would typically be.
    let named = |genre: &str| Song {
        genres: vec![genre.into()],
        ..Song::default()
    };
    let mut songs: Vec<Song> = ["Rock", "Jazz", "Techno", "Folk", "Soul", "Metal"]
        .into_iter()
        .map(named)
        .collect();
    songs.push(Song::default());
    let library = Library::new(&songs);
    assert!(near(library.typical[0], 1.0), "{:?}", library.typical);
    // The rest unknown on both sides (halfway, as no pair has it): the genre, missing, as far as a
    // typical pair (1), not halfway (which would make it 0.5 in all).
    let w = Weights::default();
    let rest = w.tempo + w.key + w.energy + w.brightness + w.year;
    let expected = (w.genres + rest * 0.5) / (w.genres + rest);
    assert!(near(library.distance(0, 6), expected), "{}", library.distance(0, 6));
    assert!(library.distance(0, 6) > 0.6);
}

#[test]
fn styles_and_artists_count_only_when_both_have_them() {
    let mut a = song(&["Electronic"], 120.0, "8A");
    a.styles = vec!["Deep House".into()];
    a.artist = Some("Moodymann".into());
    let b = song(&["Electronic"], 120.0, "8A");
    let mut c = b.clone();
    c.styles = vec!["Techno".into()];
    let mut d = b.clone();
    d.artist = Some("moodymann".into());
    let library = Library::new(&[a, b, c, d]);
    let floor = library.distance(1, 1);
    assert!(near(library.distance(0, 1), floor), "no styles nor artist on one side");
    assert!(library.distance(0, 2) > floor, "styles apart");
    assert!(library.distance(0, 3) < floor, "the same artist: one more part, at 0");
}

#[test]
fn energy_and_brightness_are_ranked() {
    let loud = |energy: f64, brightness: f64| Song {
        energy: Some(energy),
        brightness: Some(brightness),
        ..Song::default()
    };
    let library = Library::new(&[loud(-8.0, 3000.0), loud(-9.0, 2800.0), loud(-20.0, 900.0)]);
    let nearest = library.nearest(0, 2);
    assert_eq!(nearest[0].0, 1);
    assert!(nearest[0].1 < nearest[1].1);
}

#[test]
fn nearest_breaks_ties_by_index_and_stops_at_the_count() {
    let library = Library::new(&vec![song(&["Pop"], 100.0, "1B"); 5]);
    assert_eq!(
        library.nearest(2, 3).iter().map(|(at, _)| *at).collect::<Vec<_>>(),
        [0, 1, 3]
    );
}

#[test]
fn weights_can_be_changed() {
    let weights = Weights {
        genres: 0.0,
        ..Weights::default()
    };
    let library = Library::with_weights(&[song(&["Rock"], 120.0, "8A"), song(&["Jazz"], 120.0, "8A")], weights);
    assert!(near(library.distance(0, 1), library.distance(0, 0)));
}

#[test]
fn genres_are_near_by_their_words_and_families() {
    let genre = |names: &[&str]| Names::of(&names.iter().map(|name| name.to_string()).collect::<Vec<_>>());
    let apart = |a: &[&str], b: &[&str]| names_distance(&genre(a), &genre(b)).unwrap();
    assert!(near(apart(&["Rock"], &["rock"]), 0.0));
    // Words: "Rock" in "Rock / Pop"; "alternativo" is "alternative".
    assert!(apart(&["Rock"], &["Rock / Pop"]) < apart(&["Rock"], &["Dance"]));
    assert!(apart(&["Alternative Metal"], &["Metal alternativo"]) < 0.5);
    assert_eq!(genre(&["Hip-Hop / Rap"]).words, ["hiphop", "rap"]);
    // Families: "Dance" and "Electronic", "Rap" and "Hip-Hop".
    assert!(near(apart(&["Dance"], &["Electronic"]), 2.0 / 3.0));
    assert!(near(apart(&["Rap"], &["Hip-Hop"]), 2.0 / 3.0));
    assert!(near(apart(&["Rock"], &["Dance"]), 1.0));
    // Names that say nothing: none.
    assert!(names_distance(&genre(&["Unknown genre", "Otros"]), &genre(&["Rock"])).is_none());
}

#[test]
fn the_songs_nearest_several_seeds_take_them_first_and_vary_their_artists() {
    let by = |genre: &str, artist: &str| Song {
        artist: Some(artist.into()),
        ..song(&[genre], 120.0, "8A")
    };
    let library = Library::new(&[
        by("House", "A"),
        by("Rock", "A"),
        by("House", "B"),
        by("Rock", "C"),
        by("Jazz", "D"),
        by("House", "A"),
    ]);
    let found: Vec<usize> = library.nearest_any(&[0, 1], 4, 2).iter().map(|(at, _)| *at).collect();
    // The seeds first, then the house and rock songs of the others (the third A held back).
    assert_eq!(found[..2], [0, 1]);
    assert_eq!(found.len(), 4);
    assert!(found.contains(&2) && found.contains(&3), "{found:?}");
    assert!(library.nearest_any(&[], 4, 2).is_empty());
}
