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
fn a_song_is_downloaded_aside_as_it_comes_then_moved() {
    let song: Vec<u8> = (0..100_000u32).map(|at| (at % 251) as u8).collect();
    let sent = song.clone();
    let (address, hear) = server(move |asked, _| match asked {
        "GET /api/library/media?path=A%2F1%20%26%202.flac" => (200, sent.clone()),
        _ => (404, br#"{"code":"not-found","message":"no such song"}"#.to_vec()),
    });
    let on = OnServer::new(&address, None);
    let folder = scratch("songs");
    let to = folder.join("one.flac");
    let mut heard = Vec::new();
    let got = download(&on, Some("t9"), "A/1 & 2.flac", &to, &mut |going| {
        heard.push(match going {
            Downloading::Started { file, length } => format!("{} {length:?}", file.display()),
            Downloading::Wrote(written) => written.to_string(),
        })
    })
    .unwrap();
    assert_eq!(std::fs::read(got).unwrap(), song);
    assert!(hear.recv().unwrap().contains("[Bearer t9]"));
    // Written aside as it comes, its extension kept, its length told; then moved.
    assert_eq!(
        heard[0],
        format!("{} Some(100000)", folder.join("one.part.flac").display())
    );
    assert_eq!(heard.last().map(String::as_str), Some("100000"));
    assert!(heard.len() > 2, "told as it goes: {heard:?}");
    assert!(!folder.join("one.part.flac").exists());
    let missing = download(&on, None, "nope.flac", &folder.join("two.flac"), &mut |_| {});
    assert_eq!(missing, Err("no such song".into()));
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_query_is_encoded_as_encode_uri_component_does() {
    assert_eq!(encode("A/b c&d=é.flac"), "A%2Fb%20c%26d%3D%C3%A9.flac");
    assert_eq!(encode("it's (live)!*~"), "it's%20(live)!*~");
}

/// A picture as a data URL, and its name as the app keeps it.
fn picture() -> (String, String) {
    let bytes = b"\x89PNG picture".to_vec();
    let url = format!("data:image/png;base64,{}", jackbird_core::base64_encode(&bytes));
    let name = cover_of(&url).unwrap().name();
    (url, name)
}

#[test]
fn a_folders_meta_is_read_with_its_pictures_kept_and_written_with_them_put_in_it_first() {
    let (url, name) = picture();
    let meta = json!({ "tracks": { "A/1.mp3": { "metadata": { "title": "One", "coverDataUrl": url } } } }).to_string();
    let covers_written = format!("POST /api/write?root=%2Fsrv%2Fmusic&path=.meta%2Fcovers%2F{name}");
    let (address, hear) = server(move |asked, _| match asked {
        "GET /api/stat?root=%2Fsrv%2Fmusic&path=.meta%2Fmp3-manager.json" => {
            json_answer(json!({ "kind": "file", "size": 10, "mtime": 5 }))
        }
        "GET /api/read?root=%2Fsrv%2Fmusic&path=.meta%2Fmp3-manager.json" => (200, meta.clone().into_bytes()),
        asked if asked.starts_with("GET /api/stat?") => json_answer(Value::Null),
        asked if asked.starts_with("POST /api/write?") => (204, Vec::new()),
        _ => (404, br#"{"code":"not-found","message":"no"}"#.to_vec()),
    });
    let on = OnServer::folder(&address, "/srv/music");
    let covers = scratch("folder-meta");
    let read = answer(&on, Some("t"), Effect::ReadMeta { root: "r".into() }, Some(&covers));
    let Some(Outcome::Meta {
        text: Some(text),
        older,
    }) = read.outcome
    else {
        panic!("not read");
    };
    assert!(older, "held whole: written again by reference");
    assert!(text.contains(&format!("jackbird-cover:{name}")), "{text}");
    assert_eq!(std::fs::read(covers.join(&name)).unwrap(), b"\x89PNG picture");

    let write = Effect::WriteMeta { root: "r".into(), text };
    assert_eq!(
        answer(&on, Some("t"), write, Some(&covers)).outcome,
        Some(Outcome::Finished)
    );
    let heard: Vec<String> = hear.try_iter().collect();
    let picture_at = heard
        .iter()
        .position(|one| one.starts_with(&covers_written))
        .expect("the picture put");
    let meta_at = heard
        .iter()
        .position(|one| one.starts_with("POST /api/write?root=%2Fsrv%2Fmusic&path=.meta%2Fmp3-manager.json"))
        .expect("the meta written");
    assert!(picture_at < meta_at, "the picture before the meta naming it");
    assert!(!heard[meta_at].contains("size="), "a folder's write names no version");
    let _ = std::fs::remove_dir_all(&covers);
}

#[test]
fn a_folders_song_is_inspected_its_cover_kept_and_saved_with_a_new_cover_whole() {
    let (url, name) = picture();
    let covers = scratch("folder-songs");
    std::fs::create_dir_all(&covers).unwrap();
    std::fs::write(covers.join("new.jpg"), b"new picture").unwrap();
    let inspected = json!({
        "size": 12, "lastModified": 6, "fullChecksum": "f", "audioChecksum": "a",
        "metadata": { "title": "One", "coverDataUrl": url }
    });
    let (address, hear) = server(move |asked, _| match asked {
        "POST /api/inspect" | "POST /api/save" => json_answer(inspected.clone()),
        "GET /api/walk?root=%2Fsrv%2Fmusic" => json_answer(json!([
            { "name": "1.mp3", "path": "A/1.mp3", "stat": { "kind": "file", "size": 12, "mtime": 6 } }
        ])),
        _ => (404, br#"{"code":"not-found","message":"no"}"#.to_vec()),
    });
    let on = OnServer::folder(&address, "/srv/music");
    let walked = answer(&on, None, Effect::Walk { root: "r".into() }, Some(&covers));
    let Some(Outcome::Walked { files }) = walked.outcome else {
        panic!("not walked");
    };
    assert_eq!((files[0].path.as_str(), files[0].size), ("A/1.mp3", 12.0));
    assert!(hear.recv().unwrap().starts_with("GET /api/walk?root=%2Fsrv%2Fmusic"));

    let inspect = Effect::Inspect {
        root: "r".into(),
        path: "A/1.mp3".into(),
        known: None,
    };
    let Some(Outcome::Inspected { inspection }) = answer(&on, None, inspect, Some(&covers)).outcome else {
        panic!("not inspected");
    };
    let reference = format!("jackbird-cover:{name}");
    assert_eq!(inspection.metadata.unwrap().cover_data_url, Some(reference.clone()));
    assert!(covers.join(&name).is_file());
    let heard = hear.recv().unwrap();
    assert!(
        heard.contains(r#""root":"/srv/music""#) && heard.contains(r#""path":"A/1.mp3""#),
        "{heard}"
    );

    let save = Effect::SaveTags {
        root: "r".into(),
        path: "A/1.mp3".into(),
        previous: TrackMetadata {
            cover_data_url: Some(reference),
            ..TrackMetadata::default()
        },
        metadata: TrackMetadata {
            cover_data_url: Some("jackbird-cover:new.jpg".into()),
            ..TrackMetadata::default()
        },
        scope: Scope::Family,
        expected: None,
    };
    let Some(Outcome::Saved { inspection }) = answer(&on, None, save, Some(&covers)).outcome else {
        panic!("not saved");
    };
    assert_eq!(inspection.metadata, None);
    let heard = hear.recv().unwrap();
    let whole = format!(
        "data:image/jpeg;base64,{}",
        jackbird_core::base64_encode(b"new picture")
    );
    assert!(heard.starts_with("POST /api/save") && heard.contains(&whole), "{heard}");
    let _ = std::fs::remove_dir_all(&covers);
}

#[test]
fn a_folder_the_server_no_longer_has_open_is_opened_again_once() {
    let opened = Arc::new(Mutex::new(false));
    let open = Arc::clone(&opened);
    let (address, hear) = server(move |asked, body| match asked {
        "POST /api/roots" if serde_json::from_slice::<Value>(body).ok() == Some(json!({ "path": "/srv/music" })) => {
            *open.lock().unwrap() = true;
            json_answer(json!({ "path": "/srv/music", "name": "music" }))
        }
        "POST /api/roots" => (404, br#"{"code":"not-found","message":"no such folder"}"#.to_vec()),
        "GET /api/stat?root=%2Fsrv%2Fmusic&path=x" if *open.lock().unwrap() => {
            json_answer(json!({ "kind": "file", "size": 1, "mtime": 1 }))
        }
        _ => (
            404,
            br#"{"code":"outside","message":"\"/srv/music\" is not an open folder"}"#.to_vec(),
        ),
    });
    let on = OnServer::folder(&address, "/srv/music");
    let stat = || Effect::Stat {
        root: "r".into(),
        path: "x".into(),
    };
    assert_eq!(
        answer(&on, None, stat(), None).outcome,
        Some(Outcome::Stat { found: true })
    );
    let heard: Vec<String> = hear.try_iter().collect();
    assert_eq!(heard.len(), 3, "asked, opened, asked again: {heard:?}");

    // Gone for good: opened once more at most, then said.
    let gone = OnServer::folder(&address, "/srv/gone");
    let answered = answer(&gone, None, stat(), None);
    assert!(matches!(answered.outcome, Some(Outcome::Failed { code, .. }) if code == "outside"));
    let heard: Vec<String> = hear.try_iter().collect();
    assert_eq!(heard.len(), 2, "asked, and an opening refused: {heard:?}");
    assert!(*opened.lock().unwrap(), "the first one stays open");
}

#[test]
fn a_folders_song_is_downloaded_from_its_media_and_the_folder_closed_with_its_tab() {
    let (address, hear) = server(|asked, _| match asked {
        "GET /api/media?root=%2Fsrv%2Fmusic&path=A%2F1.mp3" => (200, b"sound".to_vec()),
        "POST /api/roots/close" => (204, Vec::new()),
        _ => (404, br#"{"code":"not-found","message":"no"}"#.to_vec()),
    });
    let on = OnServer::folder(&address, "/srv/music");
    let folder = scratch("folder-media");
    let got = download(&on, None, "A/1.mp3", &folder.join("one.mp3"), &mut |_| {}).unwrap();
    assert_eq!(std::fs::read(got).unwrap(), b"sound");
    assert!(hear.recv().unwrap().starts_with("GET /api/media?root="));
    close(&on, Some("t"));
    let heard = hear.recv().unwrap();
    assert!(heard.starts_with("POST /api/roots/close [Bearer t]") && heard.contains(r#""root":"/srv/music""#));
    // A library is not closed.
    close(&OnServer::new(&address, None), None);
    assert!(hear.recv_timeout(std::time::Duration::from_millis(200)).is_err());
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_song_is_put_into_a_folder_one_there_left_as_it_is() {
    let (address, hear) = server(|asked, _| match asked {
        "GET /api/stat?root=%2Fsrv%2Fmusic&path=A%2Fthere.mp3" => json_answer(json!({ "size": 3, "mtime": 9 })),
        "GET /api/stat?root=%2Fsrv%2Fmusic&path=A%2Fnew.mp3" => json_answer(Value::Null),
        "POST /api/write?root=%2Fsrv%2Fmusic&path=A%2Fnew.mp3" => (204, Vec::new()),
        "POST /api/write?root=%2Fsrv%2Fmusic&path=B%2Fcopied.mp3" => (204, Vec::new()),
        _ => (404, br#"{"code":"not-found","message":"no"}"#.to_vec()),
    });
    let on = OnServer::folder(&address, "/srv/music");
    assert!(matches!(
        put(&on, Some("t1"), "A/there.mp3", b"one".to_vec(), true),
        Ok(false)
    ));
    assert_eq!(
        hear.recv().unwrap(),
        "GET /api/stat?root=%2Fsrv%2Fmusic&path=A%2Fthere.mp3 [Bearer t1] "
    );
    assert!(matches!(
        put(&on, Some("t1"), "A/new.mp3", b"two".to_vec(), true),
        Ok(true)
    ));
    hear.recv().unwrap();
    assert_eq!(
        hear.recv().unwrap(),
        "POST /api/write?root=%2Fsrv%2Fmusic&path=A%2Fnew.mp3 [Bearer t1] two"
    );
    // Its path made free already (a song landing): written without asking.
    assert!(matches!(
        put(&on, None, "B/copied.mp3", b"three".to_vec(), false),
        Ok(true)
    ));
    assert_eq!(
        hear.recv().unwrap(),
        "POST /api/write?root=%2Fsrv%2Fmusic&path=B%2Fcopied.mp3 [] three"
    );
}
