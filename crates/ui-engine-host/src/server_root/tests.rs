use super::*;
use jackbird_ui_engine::domain::types::TrackMetadata;
use jackbird_ui_engine::library::Scope;
use std::io::{BufRead, BufReader, Read};
use std::net::TcpListener;
use std::sync::mpsc::{Receiver, channel};
use std::thread;

/// A server answering by route: `answer(method and target, body)` gives `(status, body)`; each
/// request heard as `METHOD target` with its authorization and body.
fn server(answer: impl Fn(&str, &[u8]) -> (u16, Vec<u8>) + std::marker::Send + 'static) -> (String, Receiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let (heard, hear) = channel();
    thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(stream) = stream else { return };
            let mut reader = BufReader::new(stream);
            let mut first = String::new();
            if reader.read_line(&mut first).is_err() {
                continue;
            }
            let asked = first.split(' ').take(2).collect::<Vec<_>>().join(" ");
            let mut length = 0;
            let mut authorization = String::new();
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                let lower = line.to_ascii_lowercase();
                if let Some(value) = lower.strip_prefix("content-length:") {
                    length = value.trim().parse().unwrap();
                }
                if let Some(value) = line.strip_prefix("authorization:") {
                    authorization = value.trim().to_string();
                }
                if line == "\r\n" {
                    break;
                }
            }
            let mut body = vec![0; length];
            reader.read_exact(&mut body).unwrap();
            let (status, reply) = answer(&asked, &body);
            let _ = heard.send(format!("{asked} [{authorization}] {}", String::from_utf8_lossy(&body)));
            let head = format!(
                "HTTP/1.1 {status} X\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                reply.len()
            );
            let stream = reader.get_mut();
            let _ = stream.write_all(head.as_bytes());
            let _ = stream.write_all(&reply);
        }
    });
    (address, hear)
}

fn json_answer(value: Value) -> (u16, Vec<u8>) {
    (200, serde_json::to_vec(&value).unwrap())
}

fn scratch(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("jackbird-server-root-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    folder
}

#[test]
fn a_shelf_is_listed_at_once_and_its_pictures_fetched() {
    let (address, hear) = server(|asked, _| match asked {
        "GET /api/library/tracks?shelf=7" => json_answer(json!([
            { "path": "A/1.flac", "size": 10.0, "lastModified": 5.0, "fullChecksum": "f1", "audioChecksum": "a1",
              "metadata": { "title": "One", "coverDataUrl": "jackbird-cover:c1.jpg" } },
            { "path": "A/2.flac", "size": 11.0, "lastModified": 5.0, "fullChecksum": "f2", "audioChecksum": "a2",
              "metadata": { "title": "Two", "coverDataUrl": "jackbird-cover:c1.jpg" } },
        ])),
        "GET /api/library/cover?path=A%2F1.flac&shelf=7&name=c1.jpg" => (200, b"picture".to_vec()),
        _ => (404, br#"{"code":"not-found","message":"no"}"#.to_vec()),
    });
    let on = OnServer::new(&format!("{address}/"), Some(7));
    let covers = scratch("covers");
    let effect = Effect::ListTracks { root: "r".into() };
    let answered = answer(&on, Some("t1"), effect, Some(&covers));
    let Some(Outcome::Listed { tracks: Some(tracks) }) = answered.outcome else {
        panic!("not listed");
    };
    assert_eq!(tracks.len(), 2);
    assert_eq!(tracks[1].inspection.full_checksum, "f2");
    assert!(hear.recv().unwrap().contains("[Bearer t1]"));
    // The picture both share, fetched once.
    assert!(hear.recv().unwrap().starts_with("GET /api/library/cover?"));
    assert_eq!(std::fs::read(covers.join("c1.jpg")).unwrap(), b"picture");
    let _ = std::fs::remove_dir_all(&covers);
}

#[test]
fn a_library_that_cannot_be_listed_is_inspected_instead() {
    let (address, _hear) = server(|_, _| (500, b"{}".to_vec()));
    let on = OnServer::new(&address, None);
    let answered = answer(&on, None, Effect::ListTracks { root: "r".into() }, None);
    assert_eq!(answered.outcome, Some(Outcome::Listed { tracks: None }));
}

#[test]
fn a_playlist_is_written_with_the_version_it_was_read_at() {
    let (address, hear) = server(|asked, _| match asked {
        "GET /api/library/read?path=Playlists%2FMix.m3u8" => (200, b"#EXTM3U\nA/1.flac\n".to_vec()),
        "GET /api/library/stat?path=Playlists%2FMix.m3u8" => {
            json_answer(json!({ "kind": "file", "size": 18, "mtime": 99 }))
        }
        asked if asked.starts_with("POST /api/library/write?") => (204, Vec::new()),
        _ => (404, b"{}".to_vec()),
    });
    let on = OnServer::new(&address, None);
    let read = Effect::ReadPlaylists {
        root: "r".into(),
        paths: vec!["Playlists/Mix.m3u8".into(), "Playlists/Gone.m3u8".into()],
    };
    let Some(Outcome::Texts { texts }) = answer(&on, None, read, None).outcome else {
        panic!("not read");
    };
    assert_eq!(texts.len(), 1, "the one that could not be read is left out");
    assert!(texts[0].text.contains("A/1.flac"));
    let write = Effect::WritePlaylist {
        root: "r".into(),
        path: "Playlists/Mix.m3u8".into(),
        text: "#EXTM3U\n".into(),
    };
    assert_eq!(answer(&on, None, write, None).outcome, Some(Outcome::Finished));
    let written = hear
        .iter()
        .find(|heard| heard.starts_with("POST /api/library/write"))
        .unwrap();
    assert!(written.contains("size=18&mtime=99"), "{written}");
}

#[test]
fn a_change_refused_keeps_the_servers_code_and_a_signin_is_heard() {
    let (address, _hear) = server(|asked, _| match asked {
        "POST /api/library/write?path=.meta%2Fmp3-manager.json" => {
            (409, br#"{"code":"stale","message":"changed since"}"#.to_vec())
        }
        _ => (401, br#"{"code":"signin","message":"Sign in"}"#.to_vec()),
    });
    let on = OnServer::new(&address, None);
    let write = Effect::WriteMeta {
        root: "r".into(),
        text: "{}".into(),
    };
    let answered = answer(&on, None, write, None);
    assert!(matches!(answered.outcome, Some(Outcome::Failed { code, .. }) if code == "stale"));
    assert!(!answered.unauthorized);
    let stat = Effect::Stat {
        root: "r".into(),
        path: "x".into(),
    };
    let answered = answer(&on, None, stat, None);
    assert!(matches!(answered.outcome, Some(Outcome::Failed { code, .. }) if code == "signin"));
    assert!(answered.unauthorized);
}

#[test]
fn in_someone_elses_music_one_saves_ones_own_version() {
    let (address, hear) = server(|_, _| {
        json_answer(json!({
            "size": 12.0, "lastModified": 6.0, "fullChecksum": "f", "audioChecksum": "a",
            "metadata": { "title": "Mine" }
        }))
    });
    let on = OnServer::new(&address, Some(3));
    let save = Effect::SaveTags {
        root: "r".into(),
        path: "A/1.flac".into(),
        previous: TrackMetadata::default(),
        metadata: TrackMetadata::default(),
        scope: Scope::Family,
        expected: Some("f0".into()),
    };
    let Some(Outcome::Saved { inspection }) = answer(&on, None, save, None).outcome else {
        panic!("not saved");
    };
    assert_eq!(inspection.full_checksum, "f");
    assert_eq!(inspection.metadata, None, "the tags are those asked for");
    let heard = hear.recv().unwrap();
    assert!(heard.starts_with("POST /api/library/save"));
    assert!(
        heard.contains(r#""scope":"mine""#) && heard.contains(r#""shelf":3"#) && heard.contains(r#""expected":"f0""#)
    );
}

#[test]
fn a_song_is_downloaded_whole_to_be_played() {
    let song: Vec<u8> = (0..100_000u32).map(|at| (at % 251) as u8).collect();
    let sent = song.clone();
    let (address, hear) = server(move |asked, _| match asked {
        "GET /api/library/media?path=A%2F1%20%26%202.flac" => (200, sent.clone()),
        _ => (404, br#"{"code":"not-found","message":"no such song"}"#.to_vec()),
    });
    let on = OnServer::new(&address, None);
    let folder = scratch("songs");
    let to = folder.join("one.flac");
    let got = download(&on, Some("t9"), "A/1 & 2.flac", &to).unwrap();
    assert_eq!(std::fs::read(got).unwrap(), song);
    assert!(hear.recv().unwrap().contains("[Bearer t9]"));
    let missing = download(&on, None, "nope.flac", &folder.join("two.flac"));
    assert_eq!(missing, Err("no such song".into()));
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_query_is_encoded_as_encode_uri_component_does() {
    assert_eq!(encode("A/b c&d=é.flac"), "A%2Fb%20c%26d%3D%C3%A9.flac");
    assert_eq!(encode("it's (live)!*~"), "it's%20(live)!*~");
}
