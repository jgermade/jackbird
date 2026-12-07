use super::*;
use std::sync::Arc;

/// What was kept of something said.
type Kept<T> = Arc<Mutex<Vec<T>>>;

/// The phone's player, its calls and what it heard kept; the library knows none of its songs.
fn phone() -> (Arc<Phone>, Kept<PhoneCall>, Kept<Heard>) {
    phone_describing(Box::new(|_| None))
}

/// The phone's player, its songs described by `describe`.
fn phone_describing(describe: Describe) -> (Arc<Phone>, Kept<PhoneCall>, Kept<Heard>) {
    let calls = Arc::new(Mutex::new(Vec::new()));
    let heard = Arc::new(Mutex::new(Vec::new()));
    let (sent, told) = (Arc::clone(&calls), Arc::clone(&heard));
    let phone = Phone::new(
        Box::new(move |call| sent.lock().unwrap().push(call)),
        Box::new(move |event| told.lock().unwrap().push(event)),
        describe,
    );
    (Arc::new(phone), calls, heard)
}

/// A song the library knows nothing of: its file's name.
fn named(key: &str, url: &str, title: &str) -> PhoneSong {
    PhoneSong {
        key: key.into(),
        url: url.into(),
        title: title.into(),
        artist: String::new(),
        album: String::new(),
        cover: None,
    }
}

#[test]
fn a_song_loaded_is_a_queue_of_it_and_the_one_after() {
    let (phone, calls, _) = phone();
    phone.load(Path::new("/data/songs/One.flac"), "r:A/One.flac", 12.0, true);
    phone.set_next(Some((Path::new("content://tree/Two.mp3"), "r:A/Two.mp3")));
    phone.set_transition(Way::Crossfade { seconds: 4.0 });
    phone.set_next(None);
    let calls = calls.lock().unwrap().clone();
    assert_eq!(
        calls,
        vec![
            PhoneCall::SetQueue {
                songs: vec![named("r:A/One.flac", "/data/songs/One.flac", "One")],
                at: 12.0,
                play: true,
            },
            PhoneCall::SetUpcoming {
                songs: vec![named("r:A/Two.mp3", "content://tree/Two.mp3", "Two")],
            },
            PhoneCall::SetTransition { crossfade: 4.0 },
            PhoneCall::SetUpcoming { songs: Vec::new() },
        ]
    );
    // Where it is, before the player says: where it was loaded.
    assert_eq!(phone.status().position, 12.0);
    assert_eq!(phone.status().key.as_deref(), Some("r:A/One.flac"));
}

#[test]
fn what_the_player_says_is_heard_once() {
    let (phone, _, heard) = phone();
    phone.load(Path::new("/s/One.flac"), "r:One", 0.0, true);
    phone.set_next(Some((Path::new("/s/Two.flac"), "r:Two")));
    phone.heard(PhoneEvent::State {
        key: Some("r:One".into()),
        playing: true,
        position: 1.0,
        duration: Some(200.0),
    });
    phone.heard(PhoneEvent::Sounding {
        key: "r:One".into(),
        codec: "FLAC".into(),
        rate: 96_000,
        bits: 24,
        route: None,
        offered: String::new(),
    });
    let now = phone.status();
    assert!(now.playing && now.position >= 1.0 && now.position < 2.0);
    assert_eq!((now.codec.as_deref(), now.rate, now.bits), (Some("FLAC"), 96_000, 24));
    // The next one, by itself: said once, however often the player says it.
    phone.heard(PhoneEvent::Advance {
        key: Some("r:Two".into()),
    });
    phone.heard(PhoneEvent::Advance {
        key: Some("r:Two".into()),
    });
    assert_eq!(phone.status().codec, None, "the new song's sound is told anew");
    phone.heard(PhoneEvent::Ended { key: None });
    phone.heard(PhoneEvent::Failed {
        key: Some("r:Two".into()),
        message: "ERROR_CODE_IO: gone".into(),
    });
    assert_eq!(
        heard.lock().unwrap().clone(),
        vec![
            Heard::Started { key: "r:Two".into() },
            Heard::Ended { key: "r:Two".into() },
            Heard::Failed {
                key: "r:Two".into(),
                message: "ERROR_CODE_IO: gone".into()
            },
        ]
    );
    assert!(!phone.status().playing);
}

#[test]
fn paused_it_stays_where_it_is() {
    let (phone, calls, _) = phone();
    phone.load(Path::new("/s/One.flac"), "r:One", 0.0, false);
    phone.heard(PhoneEvent::State {
        key: Some("r:One".into()),
        playing: false,
        position: 30.0,
        duration: Some(31.0),
    });
    std::thread::sleep(std::time::Duration::from_millis(20));
    assert_eq!(phone.status().position, 30.0);
    phone.seek(5.0);
    phone.stop();
    assert_eq!(phone.status(), Sounding::default());
    let calls = calls.lock().unwrap();
    assert_eq!(calls[1..], [PhoneCall::Seek { seconds: 5.0 }, PhoneCall::Stop]);
}

#[test]
fn a_servers_song_played_at_its_address_is_named_by_its_path() {
    let (phone, calls, _) = phone();
    let url = "https://music.example.org/api/library/media?path=A%2F01%20One.flac&t=g1";
    phone.load(Path::new(url), "r1:A/01 One.flac", 0.0, true);
    let calls = calls.lock().unwrap().clone();
    let PhoneCall::SetQueue { songs, .. } = &calls[0] else {
        panic!("{calls:?}")
    };
    assert_eq!(songs[0].url, url);
    assert_eq!(songs[0].title, "01 One");
}

/// The notification and the lock screen show a song as the library knows it (P7 step 9c): its
/// title, artist, album and cover; with no title in its tags, its file's name.
#[test]
fn a_song_is_sent_with_its_tags_and_cover() {
    let (phone, calls, _) = phone_describing(Box::new(|key| match key {
        "r:A/01.flac" => Some(Described {
            title: "One Song".into(),
            artist: "An Artist".into(),
            album: "An Album".into(),
            cover: Some("data:image/png;base64,iVBORw0KGgo=".into()),
        }),
        "r:A/02.flac" => Some(Described {
            title: " ".into(),
            artist: "An Artist".into(),
            ..Described::default()
        }),
        _ => None,
    }));
    phone.load(Path::new("/s/A/01.flac"), "r:A/01.flac", 0.0, true);
    phone.set_next(Some((Path::new("/s/A/02.flac"), "r:A/02.flac")));
    let calls = calls.lock().unwrap().clone();
    assert_eq!(
        calls,
        vec![
            PhoneCall::SetQueue {
                songs: vec![PhoneSong {
                    key: "r:A/01.flac".into(),
                    url: "/s/A/01.flac".into(),
                    title: "One Song".into(),
                    artist: "An Artist".into(),
                    album: "An Album".into(),
                    cover: Some("data:image/png;base64,iVBORw0KGgo=".into()),
                }],
                at: 0.0,
                play: true,
            },
            PhoneCall::SetUpcoming {
                songs: vec![PhoneSong {
                    artist: "An Artist".into(),
                    ..named("r:A/02.flac", "/s/A/02.flac", "02")
                }],
            },
        ]
    );
}

#[test]
fn its_spectrum_is_the_last_the_plugin_gave_until_it_stops() {
    let (phone, calls, _) = phone();
    assert_eq!(phone.spectrum(), None, "none given yet");
    phone.load(Path::new("/s/One.flac"), "r:One", 0.0, true);
    phone.spectrum_given(Some(vec![1, 2, 3]), 48_000);
    assert_eq!(phone.spectrum(), Some((vec![1, 2, 3], 48_000)));
    // Given without its rate: the one before.
    phone.spectrum_given(Some(vec![4, 5]), 0);
    assert_eq!(phone.spectrum(), Some((vec![4, 5], 48_000)));
    // Nothing heard now: none.
    phone.spectrum_given(None, 0);
    assert_eq!(phone.spectrum(), None);
    phone.spectrum_given(Some(vec![6]), 44_100);
    phone.stop();
    assert_eq!(phone.spectrum(), None, "stopped");
    // Asking for it calls nothing of the player.
    assert_eq!(calls.lock().unwrap().len(), 2);
}

#[test]
fn a_spectrum_without_a_rate_yet_is_none() {
    let (phone, _, _) = phone();
    phone.spectrum_given(Some(vec![1]), 0);
    assert_eq!(phone.spectrum(), None);
}

#[test]
fn bit_perfect_is_sent_as_the_output() {
    let (phone, calls, _) = phone();
    phone.set_bit_perfect(true);
    phone.set_bit_perfect(false);
    assert_eq!(
        calls.lock().unwrap().clone(),
        vec![
            PhoneCall::SetOutput { bit_perfect: true },
            PhoneCall::SetOutput { bit_perfect: false },
        ]
    );
}

#[test]
fn how_a_song_reaches_the_device_is_kept_until_another_sounds() {
    let (phone, _, _) = phone();
    phone.load(Path::new("/s/One.flac"), "r:One", 0.0, true);
    let sounding = |key: &str, device: &str, fidelity: &str, offered: &str| PhoneEvent::Sounding {
        key: key.into(),
        codec: "FLAC".into(),
        rate: 96_000,
        bits: 24,
        route: Some(PhoneRoute {
            device: device.into(),
            rate: 96_000,
            fidelity: fidelity.into(),
        }),
        offered: offered.into(),
    };
    phone.heard(sounding("r:One", "USB Audio DAC", "volume", "16/24 bit · 44.1–192 kHz"));
    assert_eq!(
        phone.status().route,
        Some(Reaching {
            device: "USB Audio DAC".into(),
            rate: 96_000,
            fidelity: "volume",
            dac: true,
        })
    );
    assert_eq!(phone.offered(), "16/24 bit · 44.1–192 kHz");
    // The phone's own output, through Android's mixer: not a DAC; an unknown way, the mixer's.
    phone.heard(sounding("r:One", "Android", "?", ""));
    let route = phone.status().route.unwrap();
    assert_eq!((route.dac, route.fidelity), (false, "mixer"));
    assert_eq!(phone.offered(), "");
    // Another song's: not this one's route.
    phone.heard(sounding("r:Two", "USB Audio DAC", "bit-perfect", ""));
    assert_eq!(phone.status().route.unwrap().device, "Android");
    // Another song playing: its way told anew.
    phone.heard(PhoneEvent::State {
        key: Some("r:Two".into()),
        playing: true,
        position: 0.0,
        duration: None,
    });
    assert_eq!(phone.status().route, None);
}
