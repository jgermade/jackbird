//! The shared queue through the router (Q1 of `ROADMAP/2026-12-24/shared-queue.md`): one made by
//! its creator with their permissions, songs added from music one may see, each change told as an
//! event, refused when not allowed or asked of an old version, its songs heard by everyone, and
//! kept when the service starts again.

use std::time::Duration;

use super::people::family_with;
use super::*;

/// A folder of the machine with two songs.
fn two_songs() -> PathBuf {
    let folder = scratch();
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/tags");
    for name in ["mp3-v24-padded.mp3", "flac-full.flac"] {
        std::fs::copy(fixtures.join(name), folder.join(name)).unwrap();
    }
    folder
}

/// The owner imports `two_songs` into their music; gives the paths they see.
async fn imported(app: &Router, owner: &str) -> Vec<String> {
    let folder = two_songs();
    let status = call(Method::POST, "/api/library/import")
        .header("cookie", owner)
        .json(json!({ "path": folder.display().to_string(), "name": "Music" }))
        .on(app)
        .await
        .0;
    assert_eq!(status, StatusCode::OK);
    for _ in 0..200 {
        let state = call(Method::GET, "/api/library/import")
            .header("cookie", owner)
            .value(app)
            .await
            .1;
        if state["running"] == false && !state["report"].is_null() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    let walked = call(Method::GET, "/api/library/walk")
        .header("cookie", owner)
        .value(app)
        .await
        .1;
    let mut paths: Vec<String> = walked
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["path"].as_str().unwrap().to_owned())
        .filter(|path| path.ends_with(".mp3") || path.ends_with(".flac"))
        .collect();
    paths.sort();
    assert_eq!(paths.len(), 2, "{walked}");
    paths
}

async fn post(app: &Router, cookie: &str, path: &str, body: Value) -> (StatusCode, Value) {
    call(Method::POST, path)
        .header("cookie", cookie)
        .json(body)
        .value(app)
        .await
}

#[tokio::test]
async fn a_shared_queue_follows_its_creators_permissions() {
    let library = jackbird_store::Library::open(&scratch()).unwrap();
    let (service, app, _, [owner, admin, _, listener]) = family_with(Some(library)).await;
    let paths = imported(&app, &owner).await;
    let shelf = call(Method::GET, "/api/library")
        .header("cookie", &owner)
        .value(&app)
        .await
        .1["shelf"]
        .as_i64()
        .unwrap();

    // None at first; the admin makes it, with the permissions marked but pausing for anyone.
    assert_eq!(
        call(Method::GET, "/api/queue")
            .header("cookie", &listener)
            .value(&app)
            .await
            .1["queue"],
        Value::Null
    );
    let (status, made) = post(
        &app,
        &admin,
        "/api/queue",
        json!({ "permissions": { "add": "anyone", "own": "anyone", "others": "creator", "skip": "creator", "pause": "anyone" } }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{made}");
    assert_eq!(made["queue"]["inARow"], 3);
    assert_eq!(made["queue"]["creatorName"], "admin");
    assert_eq!(
        post(&app, &owner, "/api/queue", json!({})).await.0,
        StatusCode::CONFLICT
    );

    // The owner adds their song; told as an event; it plays from now.
    let mut events = service.events.follow_for_tests();
    let (status, added) = post(
        &app,
        &owner,
        "/api/queue/add",
        json!({ "version": 1, "path": paths[0] }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{added}");
    let song = &added["queue"]["songs"][0];
    assert_eq!(
        (
            song["byName"].as_str(),
            song["path"].as_str().unwrap().starts_with(&format!("@{shelf}/"))
        ),
        (Some("Owner"), true)
    );
    assert!(song["lengthMs"].as_u64().unwrap() > 0, "{song}");
    let told = events.try_recv().unwrap();
    assert_eq!(
        (told.kind.as_str(), &told.data["queue"]["version"]),
        ("queue", &json!(2))
    );

    // The listener cannot add music not shared with them; once it is, they can.
    let (status, _) = post(
        &app,
        &listener,
        "/api/queue/add",
        json!({ "version": 2, "path": paths[1], "shelf": shelf }),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    // But they hear the queue's song, whoever's music it is in.
    let item = song["id"].as_u64().unwrap();
    let (status, headers, body) = call(Method::GET, format!("/api/queue/media?item={item}"))
        .header("cookie", &listener)
        .on(&app)
        .await;
    assert_eq!(status, StatusCode::OK);
    assert!(headers["content-type"].to_str().unwrap().starts_with("audio/") && !body.is_empty());
    let shared = call(Method::POST, "/api/library/shares")
        .header("cookie", &owner)
        .json(json!({ "everyone": true }))
        .on(&app)
        .await
        .0;
    assert_eq!(shared, StatusCode::NO_CONTENT);
    // The listener sees the owner's songs under their own names (the convention's).
    let seen = call(Method::GET, format!("/api/library/walk?shelf={shelf}"))
        .header("cookie", &listener)
        .value(&app)
        .await
        .1;
    let theirs_path = seen
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["path"].as_str().unwrap())
        .find(|path| path.ends_with(".mp3"))
        .unwrap()
        .to_owned();
    let (status, added) = post(
        &app,
        &listener,
        "/api/queue/add",
        json!({ "version": 2, "path": theirs_path, "shelf": shelf }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{added}");
    let theirs = added["queue"]["songs"][1]["id"].as_u64().unwrap();

    // An old version: refused. Another's song: the creator's alone. One's own: anyone's.
    assert_eq!(
        post(
            &app,
            &listener,
            "/api/queue/remove",
            json!({ "version": 2, "item": theirs })
        )
        .await
        .0,
        StatusCode::CONFLICT
    );
    let (status, refused) = post(
        &app,
        &listener,
        "/api/queue/remove",
        json!({ "version": 3, "item": item }),
    )
    .await;
    assert_eq!(
        (status, refused["code"].as_str()),
        (StatusCode::FORBIDDEN, Some("not-allowed"))
    );
    assert_eq!(
        post(&app, &listener, "/api/queue/skip", json!({ "version": 3 }))
            .await
            .0,
        StatusCode::FORBIDDEN
    );
    // Pausing, for anyone here: for everyone, the clock held.
    let (status, paused) = post(
        &app,
        &listener,
        "/api/queue/pause",
        json!({ "version": 3, "paused": true }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(paused["queue"]["paused"].is_u64());
    let (status, skipped) = post(&app, &admin, "/api/queue/skip", json!({ "version": 4 })).await;
    assert_eq!(status, StatusCode::OK, "{skipped}");
    assert_eq!(skipped["queue"]["songs"].as_array().unwrap().len(), 1);
    // The song skipped can still be heard a while, by a device a little behind.
    assert_eq!(
        call(Method::GET, format!("/api/queue/media?item={item}"))
            .header("cookie", &listener)
            .on(&app)
            .await
            .0,
        StatusCode::OK
    );
    assert_eq!(
        call(Method::GET, "/api/queue/media?item=99")
            .header("cookie", &listener)
            .on(&app)
            .await
            .0,
        StatusCode::NOT_FOUND
    );

    // The settings and deleting it: its creator's.
    let settings = json!({ "version": 5, "permissions": { "add": "creator", "own": "anyone", "others": "creator", "skip": "creator", "pause": "nobody" }, "inARow": 0 });
    assert_eq!(
        post(&app, &listener, "/api/queue/settings", settings.clone()).await.0,
        StatusCode::FORBIDDEN
    );
    let (status, settled) = post(&app, &admin, "/api/queue/settings", settings).await;
    assert_eq!((status, &settled["queue"]["inARow"]), (StatusCode::OK, &Value::Null));
    assert_eq!(
        post(
            &app,
            &listener,
            "/api/queue/add",
            json!({ "version": 6, "path": paths[0], "shelf": shelf })
        )
        .await
        .0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        post(&app, &owner, "/api/queue/delete", json!({})).await.0,
        StatusCode::FORBIDDEN
    );

    // Kept: a service started again on the same database finds it as it was.
    let again = queue_api_load(&service);
    assert_eq!(again["songs"].as_array().unwrap().len(), 1);
    assert_eq!(again["version"], 6);
    assert_eq!(
        post(&app, &admin, "/api/queue/delete", json!({})).await.0,
        StatusCode::OK
    );
    assert_eq!(
        call(Method::GET, "/api/queue")
            .header("cookie", &listener)
            .value(&app)
            .await
            .1["queue"],
        Value::Null
    );
    assert!(service.store.queue().is_none());
}

/// The queue as the service's database keeps it.
fn queue_api_load(service: &Service) -> Value {
    serde_json::from_str(&service.store.queue().unwrap()).unwrap()
}

#[tokio::test]
async fn the_clock_tells_the_next_song_when_one_ends() {
    let library = jackbird_store::Library::open(&scratch()).unwrap();
    let (service, app, _, [owner, ..]) = family_with(Some(library)).await;
    let paths = imported(&app, &owner).await;
    post(&app, &owner, "/api/queue", json!({})).await;
    for (version, path) in paths.iter().enumerate() {
        let (status, _) = post(
            &app,
            &owner,
            "/api/queue/add",
            json!({ "version": version + 1, "path": path }),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
    }
    let first = call(Method::GET, "/api/queue")
        .header("cookie", &owner)
        .value(&app)
        .await
        .1["queue"]["songs"][0]["lengthMs"]
        .as_u64()
        .unwrap();
    // The fixtures are short: the first ends within seconds, and the clock tells it.
    assert!(first < 10_000, "{first}");
    let mut events = service.events.follow_for_tests();
    let told = tokio::time::timeout(Duration::from_millis(first + 2_000), events.recv())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(told.kind, "queue");
    assert_eq!(
        told.data["queue"]["songs"].as_array().unwrap().len(),
        1,
        "{}",
        told.data
    );
    // Moved on by the clock, not by anyone: the version is the same.
    assert_eq!(told.data["queue"]["version"], 3);
}
