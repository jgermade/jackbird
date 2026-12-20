//! The family library through the router (F1): an owner imports a folder of the machine in the
//! background, an editor uploads a song and retitles one, a listener sees the new title, plays a
//! range and downloads a file carrying it; what each role may not do is refused; the files on the
//! machine are never written. Since shelves (2026-11-13): each one's music is their own, read by
//! those it is shared with (`shelf=<id>`), changed by its owner alone.

use std::time::Duration;

/// Where the convention puts `two_songs`'s FLAC: what anyone but who imported it sees.
const CONVENTION_FLAC: &str = "Album Artist/1959 - Album/03 - Before.flac";

use super::people::family_with;
use super::*;

/// A folder of the machine with two songs of different audio.
fn two_songs() -> PathBuf {
    let folder = scratch();
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/tags");
    for name in ["mp3-v24-padded.mp3", "flac-full.flac"] {
        std::fs::copy(fixtures.join(name), folder.join(name)).unwrap();
    }
    folder
}

/// The id of the shelf of the person behind `cookie` (their own music).
async fn own_shelf(app: &Router, cookie: &str) -> i64 {
    call(Method::GET, "/api/library")
        .header("cookie", cookie)
        .value(app)
        .await
        .1["shelf"]
        .as_i64()
        .unwrap()
}

/// The paths a walk gives (`query`: `?shelf=…`, or nothing for one's own).
async fn walked(app: &Router, cookie: &str, query: &str) -> Vec<String> {
    call(Method::GET, format!("/api/library/walk{query}"))
        .header("cookie", cookie)
        .value(app)
        .await
        .1
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["path"].as_str().unwrap().to_owned())
        .collect()
}

/// The owner shares their music with everyone.
async fn share_with_everyone(app: &Router, cookie: &str) {
    let status = call(Method::POST, "/api/library/shares")
        .header("cookie", cookie)
        .json(json!({ "everyone": true }))
        .on(app)
        .await
        .0;
    assert_eq!(status, StatusCode::NO_CONTENT);
}

fn tags_of(bytes: &[u8]) -> jackbird_tags::Tags {
    let tail = &bytes[bytes.len().saturating_sub(jackbird_tags::TAIL_LEN)..];
    let jackbird_tags::Layout::Known(layout) = jackbird_tags::layout(bytes, tail, bytes.len() as u64).unwrap() else {
        panic!("no layout")
    };
    jackbird_tags::read_head(bytes, &layout).unwrap()
}

#[tokio::test]
async fn a_family_library_imports_plays_and_shares_an_edit() {
    let library = jackbird_store::Library::open(&scratch()).unwrap();
    let (_, app, _, [owner, admin, editor, listener]) = family_with(Some(library)).await;
    let folder = two_songs();
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/tags");

    // Only an owner imports a folder of the machine.
    for cookie in [&admin, &editor, &listener] {
        let status = call(Method::POST, "/api/library/import")
            .header("cookie", cookie)
            .json(json!({ "path": folder.display().to_string(), "name": "Music" }))
            .on(&app)
            .await
            .0;
        assert_eq!(status, StatusCode::FORBIDDEN);
    }
    let (status, started) = call(Method::POST, "/api/library/import")
        .header("cookie", &owner)
        .json(json!({ "path": folder.display().to_string(), "name": "Music" }))
        .value(&app)
        .await;
    assert_eq!(status, StatusCode::OK, "{started}");
    let mut state = Value::Null;
    for _ in 0..100 {
        state = call(Method::GET, "/api/library/import")
            .header("cookie", &listener)
            .value(&app)
            .await
            .1;
        if state["running"] == false {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert_eq!(state["report"]["added"], 2, "{state}");
    // Onto the owner's shelf, shared with no one yet: the listener sees nothing of it.
    let shelf = own_shelf(&app, &owner).await;
    let (status, body) = call(Method::GET, format!("/api/library/walk?shelf={shelf}"))
        .header("cookie", &listener)
        .value(&app)
        .await;
    assert_eq!(
        (status, body["code"].as_str()),
        (StatusCode::NOT_FOUND, Some("not-shared"))
    );
    share_with_everyone(&app, &owner).await;

    // An editor uploads a song; a listener may not.
    let song = std::fs::read(fixtures.join("mp3-v24-ape.mp3")).unwrap();
    let upload = |cookie: &str| {
        call(Method::POST, "/api/library/upload?path=Uploads%2FLuis%2Fape.mp3")
            .header("cookie", cookie)
            .header("content-type", "application/octet-stream")
    };
    let mut refused = upload(&listener);
    refused.body = Body::from(song.clone());
    assert_eq!(refused.on(&app).await.0, StatusCode::FORBIDDEN);
    let mut request = upload(&editor);
    request.body = Body::from(song.clone());
    let (status, uploaded) = request.value(&app).await;
    assert_eq!(
        (status, uploaded["result"].as_str()),
        (StatusCode::OK, Some("added")),
        "{uploaded}"
    );
    let mut again = upload(&editor);
    again.body = Body::from(song);
    assert_eq!(again.value(&app).await.1["result"], "existing");

    // Everyone sees the owner's shelf as a root; the editor's upload is on the editor's own, which
    // is shared with no one.
    let songs = |walked: Value| -> Vec<String> {
        walked
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| entry["path"].as_str().unwrap().to_owned())
            .filter(|path| jackbird_store::is_audio(path))
            .collect()
    };
    let (_, walked) = call(Method::GET, format!("/api/library/walk?shelf={shelf}"))
        .header("cookie", &listener)
        .value(&app)
        .await;
    // Not theirs: where the convention puts them (the owner sees them by the names they gave).
    assert_eq!(
        songs(walked),
        [CONVENTION_FLAC, "Album Artist/1959 - Album/1-03 - Before.mp3"]
    );
    let (_, walked) = call(Method::GET, "/api/library/walk")
        .header("cookie", &editor)
        .value(&app)
        .await;
    assert_eq!(songs(walked), ["Uploads/Luis/ape.mp3"]);
    let editors = own_shelf(&app, &editor).await;
    assert_eq!(
        call(Method::GET, format!("/api/library/walk?shelf={editors}"))
            .header("cookie", &listener)
            .on(&app)
            .await
            .0,
        StatusCode::NOT_FOUND
    );
    let (_, shared) = call(Method::GET, "/api/library/shelves")
        .header("cookie", &listener)
        .value(&app)
        .await;
    assert_eq!(shared, json!([{ "shelf": shelf, "name": "Owner" }]));

    // Its owner retitles a song; the editor and the listener may not (it is not theirs); the
    // listener sees the new title.
    let path = CONVENTION_FLAC;
    let (_, before) = call(Method::POST, "/api/library/inspect")
        .header("cookie", &listener)
        .json(json!({ "path": path, "shelf": shelf }))
        .value(&app)
        .await;
    let mut metadata = before["metadata"].clone();
    metadata["title"] = json!("Retitled by Luis");
    let save = json!({ "path": path, "previous": before["metadata"], "metadata": metadata, "shelf": shelf });
    assert_eq!(
        call(Method::POST, "/api/library/save")
            .header("cookie", &listener)
            .json(save.clone())
            .on(&app)
            .await
            .0,
        StatusCode::FORBIDDEN
    );
    let (status, refused) = call(Method::POST, "/api/library/save")
        .header("cookie", &editor)
        .json(save.clone())
        .value(&app)
        .await;
    assert_eq!(
        (status, refused["code"].as_str()),
        (StatusCode::FORBIDDEN, Some("not-yours"))
    );
    let (status, saved) = call(Method::POST, "/api/library/save")
        .header("cookie", &owner)
        .json(save)
        .value(&app)
        .await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    let (_, after) = call(Method::POST, "/api/library/inspect")
        .header("cookie", &listener)
        .json(json!({ "path": path, "shelf": shelf }))
        .value(&app)
        .await;
    assert_eq!(after["metadata"]["title"], "Retitled by Luis");
    assert_ne!(after["fullChecksum"], before["fullChecksum"]);

    // Played by ranges, downloaded whole with the new title, the audio as it was.
    let (status, headers, first) = call(
        Method::GET,
        format!("/api/library/media?path={}&shelf={shelf}", enc(path)),
    )
    .header("cookie", &listener)
    .header("range", "bytes=0-99")
    .on(&app)
    .await;
    assert_eq!(status, StatusCode::PARTIAL_CONTENT);
    assert_eq!(first.len(), 100);
    let total: usize = headers[header::CONTENT_RANGE]
        .to_str()
        .unwrap()
        .rsplit('/')
        .next()
        .unwrap()
        .parse()
        .unwrap();
    let (status, headers, file) = call(
        Method::GET,
        format!("/api/library/download?path={}&shelf={shelf}", enc(path)),
    )
    .header("cookie", &listener)
    .on(&app)
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(file.len(), total);
    assert_eq!(&file[..100], &first[..]);
    assert!(
        headers[header::CONTENT_DISPOSITION]
            .to_str()
            .unwrap()
            .contains("03 - Before.flac")
    );
    assert_eq!(tags_of(&file).fields.title, "Retitled by Luis");
    let (status, _, tail) = call(
        Method::GET,
        format!("/api/library/media?path={}&shelf={shelf}", enc(path)),
    )
    .header("cookie", &listener)
    .header("range", "bytes=-10")
    .on(&app)
    .await;
    assert_eq!(
        (status, &tail[..]),
        (StatusCode::PARTIAL_CONTENT, &file[file.len() - 10..])
    );
    assert_eq!(
        call(
            Method::GET,
            format!("/api/library/media?path={}&shelf={shelf}", enc(path))
        )
        .header("cookie", &listener)
        .header("range", format!("bytes={}-", total + 5).as_str())
        .on(&app)
        .await
        .0,
        StatusCode::RANGE_NOT_SATISFIABLE
    );
    // The folder on the machine was never written.
    assert_eq!(
        std::fs::read(folder.join("flac-full.flac")).unwrap(),
        std::fs::read(fixtures.join("flac-full.flac")).unwrap()
    );

    // Renames are each one's own (their names, 2026-12-17): anyone renames a song for themselves,
    // and no one else sees it so.
    for (cookie, to) in [(&listener, "Music/Kids.flac"), (&editor, "Theirs/Full.flac")] {
        assert_eq!(
            call(Method::POST, "/api/library/rename")
                .header("cookie", cookie)
                .json(json!({ "from": path, "to": to, "shelf": shelf }))
                .on(&app)
                .await
                .0,
            StatusCode::NO_CONTENT
        );
        assert!(
            super::library::walked(&app, cookie, &format!("?shelf={shelf}"))
                .await
                .contains(&to.to_owned())
        );
    }
    // The owner sees it by the name they gave it.
    let owners = "Music/flac-full.flac";
    assert!(
        super::library::walked(&app, &owner, "")
            .await
            .contains(&owners.to_owned())
    );
    assert_eq!(
        call(Method::POST, "/api/library/rename")
            .header("cookie", &owner)
            .json(json!({ "from": owners, "to": "Music/Full.flac" }))
            .on(&app)
            .await
            .0,
        StatusCode::NO_CONTENT
    );
    assert!(
        super::library::walked(&app, &owner, "")
            .await
            .contains(&"Music/Full.flac".to_owned())
    );
    assert!(
        super::library::walked(&app, &listener, &format!("?shelf={shelf}"))
            .await
            .contains(&"Music/Kids.flac".to_owned())
    );
    let (_, log) = call(Method::GET, "/api/log").header("cookie", &owner).value(&app).await;
    let actions: Vec<(&str, &str)> = log
        .as_array()
        .unwrap()
        .iter()
        .map(|change| (change["person"].as_str().unwrap(), change["action"].as_str().unwrap()))
        .collect();
    for expected in [
        ("Owner", "import"),
        ("Owner", "share"),
        ("editor", "upload"),
        ("Owner", "save"),
    ] {
        assert!(actions.contains(&expected), "{expected:?} in {actions:?}");
    }
    // Signed out: nothing.
    assert_eq!(
        call(Method::GET, "/api/library/walk").on(&app).await.0,
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn without_a_library_its_routes_say_so() {
    let (_, app, _) = super::people::instance();
    let (status, body) = call(Method::GET, "/api/library").value(&app).await;
    assert_eq!(
        (status, body["code"].as_str()),
        (StatusCode::NOT_FOUND, Some("no-library"))
    );
}

/// F3: each person's own, through the router.
#[tokio::test]
async fn each_person_has_their_own_version_favourites_plays_and_playlists() {
    let library = jackbird_store::Library::open(&scratch()).unwrap();
    let (_, app, _, [owner, _, editor, listener]) = family_with(Some(library)).await;
    let folder = two_songs();
    call(Method::POST, "/api/library/import")
        .header("cookie", &owner)
        .json(json!({ "path": folder.display().to_string(), "name": "Music" }))
        .on(&app)
        .await;
    for _ in 0..100 {
        let state = call(Method::GET, "/api/library/import")
            .header("cookie", &owner)
            .value(&app)
            .await
            .1;
        if state["running"] == false {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let shelf = own_shelf(&app, &owner).await;
    share_with_everyone(&app, &owner).await;
    let path = CONVENTION_FLAC;
    let inspect = |cookie: &str| {
        call(Method::POST, "/api/library/inspect")
            .header("cookie", cookie)
            .json(json!({ "path": path, "shelf": shelf }))
    };
    let title_for = |value: Value| value["metadata"]["title"].as_str().unwrap_or_default().to_owned();
    let before = inspect(&editor).value(&app).await.1;
    let retitled = |title: &str, scope: &str| {
        let mut metadata = before["metadata"].clone();
        metadata["title"] = json!(title);
        json!({ "path": path, "previous": before["metadata"], "metadata": metadata, "scope": scope, "shelf": shelf })
    };
    // Its owner saves for everyone; the listener, for themselves only.
    let (status, _) = call(Method::POST, "/api/library/save")
        .header("cookie", &owner)
        .json(retitled("The family's", "family"))
        .value(&app)
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        call(Method::POST, "/api/library/save")
            .header("cookie", &listener)
            .json(retitled("Not allowed", "family"))
            .on(&app)
            .await
            .0,
        StatusCode::FORBIDDEN
    );
    let (status, saved) = call(Method::POST, "/api/library/save")
        .header("cookie", &listener)
        .json(retitled("The kids' own", "mine"))
        .value(&app)
        .await;
    assert_eq!((status, title_for(saved)), (StatusCode::OK, "The kids' own".to_owned()));
    // Two people, the same song, two titles; the family's untouched.
    assert_eq!(title_for(inspect(&listener).value(&app).await.1), "The kids' own");
    assert_eq!(title_for(inspect(&editor).value(&app).await.1), "The family's");
    assert_eq!(title_for(inspect(&owner).value(&app).await.1), "The family's");
    let (_, layers) = call(
        Method::GET,
        format!("/api/library/layers?path={}&shelf={shelf}", enc(path)),
    )
    .header("cookie", &listener)
    .value(&app)
    .await;
    assert_eq!(layers["mine"]["title"], "The kids' own");
    assert_eq!(layers["family"]["title"], "The family's");
    // The switch: the family's version; and back.
    let (_, settings) = call(Method::POST, "/api/me/settings")
        .header("cookie", &listener)
        .json(json!({ "mine": false, "theme": "dark", "language": "es" }))
        .value(&app)
        .await;
    assert_eq!(
        (settings["mine"].as_bool(), settings["theme"].as_str()),
        (Some(false), Some("dark"))
    );
    assert_eq!(title_for(inspect(&listener).value(&app).await.1), "The family's");
    let (_, me) = call(Method::GET, "/api/me")
        .header("cookie", &listener)
        .value(&app)
        .await;
    assert_eq!(me["settings"]["language"], "es");
    assert!(me["settings"].get("smartLists").is_none(), "none until kept");
    // Smart lists: the whole list, kept as sent, one of a name, none empty; what is not sent stays.
    let (_, settings) = call(Method::POST, "/api/me/settings")
        .header("cookie", &listener)
        .json(json!({ "smartLists": [
            { "name": "bpm:120-130", "query": " bpm:120-130 " },
            { "name": "bpm:120-130", "query": "again" },
            { "name": "", "query": "year:1999" },
            { "name": "Calm", "query": "energy:low" },
        ] }))
        .value(&app)
        .await;
    assert_eq!(
        settings["smartLists"],
        json!([
            { "name": "bpm:120-130", "query": "bpm:120-130" },
            { "name": "Calm", "query": "energy:low" },
        ])
    );
    let (_, me) = call(Method::GET, "/api/me")
        .header("cookie", &listener)
        .value(&app)
        .await;
    assert_eq!(me["settings"]["smartLists"][1]["name"], "Calm");
    assert_eq!(me["settings"]["language"], "es");
    call(Method::POST, "/api/me/settings")
        .header("cookie", &listener)
        .json(json!({ "mine": true }))
        .on(&app)
        .await;
    assert_eq!(title_for(inspect(&listener).value(&app).await.1), "The kids' own");
    // Downloads as each sees it.
    let (_, _, theirs) = call(
        Method::GET,
        format!("/api/library/download?path={}&shelf={shelf}", enc(path)),
    )
    .header("cookie", &listener)
    .on(&app)
    .await;
    assert_eq!(tags_of(&theirs).fields.title, "The kids' own");
    call(Method::POST, "/api/library/mine/forget")
        .header("cookie", &listener)
        .json(json!({ "path": path, "shelf": shelf }))
        .on(&app)
        .await;
    assert_eq!(title_for(inspect(&listener).value(&app).await.1), "The family's");

    // Favourites and plays, the listener's own; their playlists in their own folder.
    assert_eq!(
        call(Method::POST, "/api/library/favourite")
            .header("cookie", &listener)
            .json(json!({ "path": path, "on": true, "shelf": shelf }))
            .on(&app)
            .await
            .0,
        StatusCode::NO_CONTENT
    );
    call(Method::POST, "/api/library/played")
        .header("cookie", &listener)
        .json(json!({ "path": path, "shelf": shelf }))
        .on(&app)
        .await;
    // In the owner's shelf, as the listener looks at it: what they did there.
    let read = |cookie: &str, file: &str| {
        call(
            Method::GET,
            format!("/api/library/read?path={}&shelf={shelf}", enc(file)),
        )
        .header("cookie", cookie)
    };
    let (_, _, favourites) = read(&listener, "My playlists/Favourites.m3u").on(&app).await;
    assert_eq!(
        String::from_utf8(favourites).unwrap(),
        format!("#EXTM3U\n../{CONVENTION_FLAC}\n")
    );
    let (_, _, recent) = read(&listener, "My playlists/Recently played.m3u").on(&app).await;
    assert!(String::from_utf8(recent).unwrap().contains(CONVENTION_FLAC));
    let (_, _, editors) = read(&editor, "My playlists/Favourites.m3u").on(&app).await;
    assert_eq!(String::from_utf8(editors).unwrap(), "#EXTM3U\n");
    let write = |cookie: &str, file: &str| {
        let mut request = call(Method::POST, format!("/api/library/write?path={}", enc(file))).header("cookie", cookie);
        request.body = Body::from("#EXTM3U\n../Music/mp3-v24-padded.mp3\n");
        request
    };
    assert_eq!(
        write(&listener, "My playlists/Road.m3u").on(&app).await.0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        write(&listener, "Music/Shared.m3u").on(&app).await.0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        write(&owner, "Music/Shared.m3u").on(&app).await.0,
        StatusCode::NO_CONTENT
    );
    // The listener's playlist, on their own shelf; the owner's shared one, on the owner's.
    assert!(
        walked(&app, &listener, "")
            .await
            .contains(&"My playlists/Road.m3u".to_owned())
    );
    let there = walked(&app, &listener, &format!("?shelf={shelf}")).await;
    assert!(there.contains(&"Music/Shared.m3u".to_owned()) && !there.contains(&"My playlists/Road.m3u".to_owned()));
    assert!(
        !walked(&app, &editor, "")
            .await
            .contains(&"My playlists/Road.m3u".to_owned())
    );
    // Their history, cleared.
    call(Method::POST, "/api/library/history/clear")
        .header("cookie", &listener)
        .on(&app)
        .await;
    let (_, _, recent) = read(&listener, "My playlists/Recently played.m3u").on(&app).await;
    assert_eq!(String::from_utf8(recent).unwrap(), "#EXTM3U\n");
    // Suggestions are applied by editors only.
    assert_eq!(
        call(Method::POST, "/api/library/suggestions/apply")
            .header("cookie", &listener)
            .json(json!({ "path": path, "id": 1, "shelf": shelf }))
            .on(&app)
            .await
            .0,
        StatusCode::FORBIDDEN
    );
}

/// F4: stale saves and writes, the trash, snapshots, the scrub and the export, through the router.
#[tokio::test]
async fn edits_on_old_versions_are_refused_and_the_library_is_kept_safe() {
    let dir = scratch();
    let library = jackbird_store::Library::open(&dir).unwrap();
    let (_, app, _, [owner, admin, editor, listener]) = family_with(Some(library)).await;
    let folder = two_songs();
    call(Method::POST, "/api/library/import")
        .header("cookie", &owner)
        .json(json!({ "path": folder.display().to_string(), "name": "Music" }))
        .on(&app)
        .await;
    for _ in 0..100 {
        let state = call(Method::GET, "/api/library/import")
            .header("cookie", &owner)
            .value(&app)
            .await
            .1;
        if state["running"] == false {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let shelf = own_shelf(&app, &owner).await;
    share_with_everyone(&app, &owner).await;
    let path = CONVENTION_FLAC;
    let (_, read) = call(Method::POST, "/api/library/inspect")
        .header("cookie", &editor)
        .json(json!({ "path": path, "shelf": shelf }))
        .value(&app)
        .await;
    let save = |title: &str, expected: &Value| {
        let mut metadata = read["metadata"].clone();
        metadata["title"] = json!(title);
        json!({ "path": path, "previous": read["metadata"], "metadata": metadata, "expected": expected, "shelf": shelf })
    };
    // The owner saves; a save made on what was read before (the owner's own, in another window)
    // is refused. The editor may not save the owner's music at all.
    let (status, _) = call(Method::POST, "/api/library/save")
        .header("cookie", &owner)
        .json(save("The owner's", &read["fullChecksum"]))
        .value(&app)
        .await;
    assert_eq!(status, StatusCode::OK);
    let (status, refused) = call(Method::POST, "/api/library/save")
        .header("cookie", &editor)
        .json(save("The editor's", &read["fullChecksum"]))
        .value(&app)
        .await;
    assert_eq!(
        (status, refused["code"].as_str()),
        (StatusCode::FORBIDDEN, Some("not-yours"))
    );
    let (status, refused) = call(Method::POST, "/api/library/save")
        .header("cookie", &owner)
        .json(save("Again, from before", &read["fullChecksum"]))
        .value(&app)
        .await;
    assert_eq!(
        (status, refused["code"].as_str()),
        (StatusCode::CONFLICT, Some("stale"))
    );
    assert_eq!(refused["by"], "Owner");
    assert_eq!(refused["current"]["metadata"]["title"], "The owner's");
    assert!(refused["message"].as_str().unwrap().contains("Owner"));

    // A shared playlist changed since it was read is not written over.
    let write = |cookie: &str, query: String, text: &'static str| {
        let mut request = call(Method::POST, format!("/api/library/write?{query}")).header("cookie", cookie);
        request.body = Body::from(text);
        request
    };
    let list = "path=Music%2FShared.m3u";
    assert_eq!(
        write(&owner, list.into(), "#EXTM3U\n").on(&app).await.0,
        StatusCode::NO_CONTENT
    );
    let (_, stat) = call(Method::GET, format!("/api/library/stat?{list}"))
        .header("cookie", &owner)
        .value(&app)
        .await;
    let read_at = format!("{list}&size={}&mtime={}", stat["size"], stat["mtime"]);
    assert_eq!(
        write(&owner, read_at.clone(), "#EXTM3U\n../a.mp3\n").on(&app).await.0,
        StatusCode::NO_CONTENT
    );
    let (status, body) = write(&owner, read_at, "#EXTM3U\n../b.mp3\n../c.mp3\n")
        .value(&app)
        .await;
    assert_eq!((status, body["code"].as_str()), (StatusCode::CONFLICT, Some("stale")));

    // Deleted into the trash by its owner (not by the editor: not theirs): admins restore it,
    // listeners and editors may not.
    assert_eq!(
        call(
            Method::POST,
            format!("/api/library/delete?path={}&shelf={shelf}", enc(path))
        )
        .header("cookie", &editor)
        .on(&app)
        .await
        .0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        call(Method::POST, "/api/library/delete?path=Music%2Fflac-full.flac")
            .header("cookie", &owner)
            .on(&app)
            .await
            .0,
        StatusCode::NO_CONTENT
    );
    for cookie in [&listener, &editor] {
        assert_eq!(
            call(Method::GET, "/api/library/trash")
                .header("cookie", cookie)
                .on(&app)
                .await
                .0,
            StatusCode::FORBIDDEN
        );
    }
    let (_, trash) = call(Method::GET, "/api/library/trash")
        .header("cookie", &admin)
        .value(&app)
        .await;
    assert_eq!(
        (
            trash[0]["path"].as_str(),
            trash[0]["owner"].as_str(),
            trash[0]["by"].as_str()
        ),
        (Some(path), Some("Owner"), Some("Owner"))
    );
    let (status, restored) = call(Method::POST, "/api/library/trash/restore")
        .header("cookie", &admin)
        .json(json!({ "id": trash[0]["id"] }))
        .value(&app)
        .await;
    assert_eq!((status, restored["path"].as_str()), (StatusCode::OK, Some(path)));
    let (_, trash) = call(Method::GET, "/api/library/trash")
        .header("cookie", &admin)
        .value(&app)
        .await;
    assert!(trash.as_array().unwrap().is_empty());

    // Snapshots, the scrub and the export are owners'.
    for cookie in [&admin, &editor] {
        assert_eq!(
            call(Method::POST, "/api/library/backups/snapshot")
                .header("cookie", cookie)
                .on(&app)
                .await
                .0,
            StatusCode::FORBIDDEN
        );
    }
    let (status, backups) = call(Method::POST, "/api/library/backups/snapshot")
        .header("cookie", &owner)
        .value(&app)
        .await;
    assert_eq!(status, StatusCode::OK, "{backups}");
    let snapshot = dir.join("backups").join(backups["snapshots"][0].as_str().unwrap());
    assert!(snapshot.join("catalogue.db").exists() && snapshot.join("jackbird.db").exists());
    call(Method::POST, "/api/library/backups/scrub")
        .header("cookie", &owner)
        .on(&app)
        .await;
    let to = scratch();
    call(Method::POST, "/api/library/export")
        .header("cookie", &owner)
        .json(json!({ "path": to.display().to_string() }))
        .on(&app)
        .await;
    let mut state = Value::Null;
    for _ in 0..200 {
        state = call(Method::GET, "/api/library/backups")
            .header("cookie", &owner)
            .value(&app)
            .await
            .1;
        if state["export"]["running"] == false && state["scrub"]["running"] == false && !state["scrub"]["at"].is_null()
        {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert_eq!(state["export"]["result"]["written"], 2, "{state}");
    assert_eq!(state["scrub"]["result"], json!([]), "{state}");
}

/// Quotas (2026-11-19): owners and admins set them (admins for those they manage); one's usage and
/// quota, and the disk for owners; an upload past the quota is refused, under it taken.
#[tokio::test]
async fn quotas_are_set_by_owners_and_admins_and_refuse_uploads_past_them() {
    let library = jackbird_store::Library::open(&scratch()).unwrap();
    let (service, app, _, [owner, admin, editor, _listener]) = family_with(Some(library)).await;
    let id_of = |name: &str| {
        service
            .store
            .people()
            .unwrap()
            .into_iter()
            .find(|person| person.name == name)
            .unwrap()
            .id
    };
    let (editor_id, admin_id) = (id_of("editor"), id_of("admin"));
    let set = |cookie: &str, id: i64, quota: Value| {
        call(Method::POST, "/api/people/update")
            .header("cookie", cookie)
            .json(json!({ "id": id, "quota": quota }))
    };
    // An editor sets none; an admin sets an editor's, not another admin's; an owner anyone's.
    assert_eq!(
        set(&editor, editor_id, json!(1)).on(&app).await.0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(set(&admin, admin_id, json!(1)).on(&app).await.0, StatusCode::FORBIDDEN);
    assert_eq!(
        set(&admin, editor_id, json!("lots")).on(&app).await.0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let (status, changed) = set(&admin, editor_id, json!(1000)).value(&app).await;
    assert_eq!(
        (status, &changed["person"]["quota"]),
        (StatusCode::OK, &json!(1000)),
        "{changed}"
    );
    assert_eq!(set(&owner, admin_id, json!(5_000_000)).on(&app).await.0, StatusCode::OK);

    // Nothing uploaded yet: no usage; the quota shown; the disk for owners alone.
    let usage = |cookie: &str| call(Method::GET, "/api/library/usage").header("cookie", cookie);
    let mine = usage(&editor).value(&app).await.1;
    assert_eq!(
        (&mine["songs"], &mine["bytes"], &mine["quota"]),
        (&json!(0), &json!(0), &json!(1000)),
        "{mine}"
    );
    assert!(mine["disk"].is_null());
    let owners = usage(&owner).value(&app).await.1;
    assert!(owners["quota"].is_null(), "{owners}");
    if cfg!(unix) {
        assert!(
            owners["disk"]["total"].as_u64().is_some_and(|total| total > 0),
            "{owners}"
        );
    }

    // A song bigger than the editor's 1000 bytes: refused, nothing kept.
    let song =
        std::fs::read(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/tags/mp3-v24-ape.mp3")).unwrap();
    let upload = |cookie: &str| {
        let mut request = call(Method::POST, "/api/library/upload?path=Uploads%2Fx%2Fape.mp3")
            .header("cookie", cookie)
            .header("content-type", "application/octet-stream")
            .header("content-length", &song.len().to_string());
        request.body = Body::from(song.clone());
        request
    };
    let (status, refused) = upload(&editor).value(&app).await;
    assert_eq!(
        (status, refused["code"].as_str()),
        (StatusCode::INSUFFICIENT_STORAGE, Some("quota")),
        "{refused}"
    );
    assert_eq!(usage(&editor).value(&app).await.1["songs"], 0);
    // Room for it: taken, and counted.
    assert_eq!(set(&owner, editor_id, Value::Null).on(&app).await.0, StatusCode::OK);
    let (status, added) = upload(&editor).value(&app).await;
    assert_eq!(
        (status, added["result"].as_str()),
        (StatusCode::OK, Some("added")),
        "{added}"
    );
    let after = usage(&editor).value(&app).await.1;
    assert_eq!(after["songs"], 1);
    assert!(after["bytes"].as_u64().is_some_and(|bytes| bytes > 1000), "{after}");
    assert!(after["quota"].is_null());
}

#[test]
fn df_is_read_from_its_capacity() {
    let text = "Filesystem     1024-blocks      Used Available Capacity Mounted on\n/dev/sda1         41152812  20123456  19012345      52% /\n";
    assert_eq!(
        crate::library_api::parse_df(text),
        Some((41_152_812 * 1024, 19_012_345 * 1024))
    );
    let spaced = "Filesystem 1024-blocks Used Available Capacity Mounted on\nmy disk 100 40 60 40% /Volumes/My Music\n";
    assert_eq!(crate::library_api::parse_df(spaced), Some((100 * 1024, 60 * 1024)));
    assert_eq!(crate::library_api::parse_df("Filesystem\n"), None);
}

/// The owner imports `folder` as "Music", and waits for it.
async fn import_music(app: &Router, owner: &str, folder: &std::path::Path) {
    let (status, started) = call(Method::POST, "/api/library/import")
        .header("cookie", owner)
        .json(json!({ "path": folder.display().to_string(), "name": "Music" }))
        .value(app)
        .await;
    assert_eq!(status, StatusCode::OK, "{started}");
    for _ in 0..100 {
        let state = call(Method::GET, "/api/library/import")
            .header("cookie", owner)
            .value(app)
            .await
            .1;
        if state["running"] == false {
            return;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("the import did not end");
}

/// A song tagged with a key and a style: `flac-full.flac`'s, alone in a folder.
fn a_tagged_song(key: &str, style: &str) -> PathBuf {
    let folder = scratch();
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/tags");
    let mut bytes = std::fs::read(fixtures.join("flac-full.flac")).unwrap();
    let tail = bytes[bytes.len().saturating_sub(jackbird_tags::TAIL_LEN)..].to_vec();
    let jackbird_tags::Layout::Known(layout) = jackbird_tags::layout(&bytes, &tail, bytes.len() as u64).unwrap() else {
        panic!("no layout")
    };
    let edit = jackbird_tags::Edit {
        key: Some(key.into()),
        style: Some(style.into()),
        ..jackbird_tags::Edit::default()
    };
    let splice = jackbird_tags::write_head(&bytes[layout.tags.start as usize..], &layout, &edit).unwrap();
    bytes.splice(splice.replace.start as usize..splice.replace.end as usize, splice.with);
    std::fs::write(folder.join("tagged.flac"), bytes).unwrap();
    folder
}

#[tokio::test]
async fn a_songs_tagged_key_and_style_go_with_its_classification() {
    let library = jackbird_store::Library::open(&scratch()).unwrap();
    let (service, app, _, [owner, ..]) = family_with(Some(library)).await;
    // `11B`: not what the analysis finds in the fixture's audio (silence, or near it).
    import_music(&app, &owner, &a_tagged_song("11B", "Deep House; Minimal")).await;
    let listed = || async {
        let (_, songs) = call(Method::GET, "/api/library/tracks")
            .header("cookie", &owner)
            .value(&app)
            .await;
        songs[0]["classification"].clone()
    };
    // Before it is analysed: the tags alone.
    let found = listed().await;
    assert_eq!(found["camelot"], "11B", "{found}");
    assert_eq!(found["style"], "Deep House; Minimal", "{found}");
    assert!(found.get("loudness").is_none(), "{found}");
    // Analysed: the tags' key still, the analysis' measures beside it.
    let catalogue = service.library.clone().unwrap();
    let mut failed = std::collections::HashSet::new();
    assert_eq!(crate::analyse::analyse_pending(&catalogue, &mut failed, || false), 1);
    let found = listed().await;
    assert_eq!(found["camelot"], "11B", "{found}");
    assert_eq!(found["key"], "A", "{found}");
    assert!(found["loudness"].is_number(), "{found}");
}

#[tokio::test]
async fn the_whole_library_comes_in_one_answer_with_its_covers_by_reference() {
    let library = jackbird_store::Library::open(&scratch()).unwrap();
    let (service, app, _, [owner, _, _, listener]) = family_with(Some(library)).await;
    import_music(&app, &owner, &two_songs()).await;
    // Analysed (the service's worker): each song's classification goes with it (2e).
    let catalogue = service.library.clone().unwrap();
    let mut failed = std::collections::HashSet::new();
    assert_eq!(crate::analyse::analyse_pending(&catalogue, &mut failed, || false), 2);

    let (status, headers, body) = call(Method::GET, "/api/library/tracks")
        .header("cookie", &owner)
        .on(&app)
        .await;
    assert_eq!(status, StatusCode::OK);
    let songs: Value = serde_json::from_slice(&body).unwrap();
    let songs = songs.as_array().unwrap();
    let mut paths: Vec<&str> = songs.iter().map(|song| song["path"].as_str().unwrap()).collect();
    paths.sort_unstable();
    assert_eq!(paths, ["Music/flac-full.flac", "Music/mp3-v24-padded.mp3"]);
    // Each as inspect gives it, its cover by reference instead of the picture.
    let mut pictures = 0;
    for song in songs {
        let path = song["path"].as_str().unwrap();
        let (_, found) = call(Method::POST, "/api/library/inspect")
            .header("cookie", &owner)
            .json(json!({ "path": path }))
            .value(&app)
            .await;
        for key in ["size", "lastModified", "fullChecksum", "audioChecksum", "audio"] {
            assert_eq!(song[key], found[key], "{path}: {key}");
        }
        assert_eq!(song["metadata"]["title"], found["metadata"]["title"], "{path}");
        assert!(song["classification"]["loudness"].is_number(), "{path}: {song}");
        let shown = found["metadata"]["coverDataUrl"].as_str();
        let named = song["metadata"]["coverDataUrl"].as_str();
        assert_eq!(shown.is_some(), named.is_some(), "{path}");
        if let Some(named) = named {
            assert!(named.starts_with("jackbird-cover:"), "{named}");
            // The picture, from its own address.
            let (status, headers, picture) = call(Method::GET, format!("/api/library/cover?path={}", enc(path)))
                .header("cookie", &owner)
                .on(&app)
                .await;
            assert_eq!(status, StatusCode::OK, "{path}");
            assert!(headers[header::CONTENT_TYPE].to_str().unwrap().starts_with("image/"));
            assert!(headers[header::CACHE_CONTROL].to_str().unwrap().contains("immutable"));
            assert!(!picture.is_empty());
            pictures += 1;
        }
    }
    assert!(pictures > 0, "no song with a picture");
    // Asked again with what it said: nothing changed.
    let tag = headers[header::ETAG].to_str().unwrap().to_owned();
    let (status, _, body) = call(Method::GET, "/api/library/tracks")
        .header("cookie", &owner)
        .header("if-none-match", &tag)
        .on(&app)
        .await;
    assert_eq!((status, body.len()), (StatusCode::NOT_MODIFIED, 0));
    // A retitle changes it.
    let (status, saved) = call(Method::POST, "/api/library/save")
        .header("cookie", &owner)
        .json(json!({
            "path": "Music/flac-full.flac",
            "previous": songs.iter().find(|song| song["path"] == "Music/flac-full.flac").unwrap()["metadata"],
            "metadata": { "title": "Retitled", "artist": "", "album": "", "year": "", "genre": "", "trackNumber": "", "coverDataUrl": null },
            "scope": "family"
        }))
        .value(&app)
        .await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    let (status, headers, _) = call(Method::GET, "/api/library/tracks")
        .header("cookie", &owner)
        .header("if-none-match", &tag)
        .on(&app)
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_ne!(headers[header::ETAG].to_str().unwrap(), tag);
    // Gzipped for who takes it.
    let (status, headers, _) = call(Method::GET, "/api/library/tracks")
        .header("cookie", &owner)
        .header("accept-encoding", "gzip")
        .on(&app)
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        headers
            .get(header::CONTENT_ENCODING)
            .map(|value| value.to_str().unwrap()),
        Some("gzip")
    );
    // Someone's music not shared with one: refused, as the walk is.
    let shelf = own_shelf(&app, &owner).await;
    let (status, body) = call(Method::GET, format!("/api/library/tracks?shelf={shelf}"))
        .header("cookie", &listener)
        .value(&app)
        .await;
    assert_eq!(
        (status, body["code"].as_str()),
        (StatusCode::NOT_FOUND, Some("not-shared"))
    );
}

/// Songs of someone's music shared with one added to one's own (2026-12-17): editors and up, the
/// same stored files; one's own music, or a listener, refused.
#[tokio::test]
async fn songs_shared_with_one_join_ones_own_music() {
    let library = jackbird_store::Library::open(&scratch()).unwrap();
    let (_, app, _, [owner, _, editor, listener]) = family_with(Some(library)).await;
    call(Method::POST, "/api/library/import")
        .header("cookie", &owner)
        .json(json!({ "path": two_songs().display().to_string(), "name": "Music" }))
        .on(&app)
        .await;
    for _ in 0..100 {
        let state = call(Method::GET, "/api/library/import")
            .header("cookie", &owner)
            .value(&app)
            .await
            .1;
        if state["running"] == false {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let shelf = own_shelf(&app, &owner).await;
    share_with_everyone(&app, &owner).await;
    let adopt = |cookie: &str, shelf: i64| {
        call(Method::POST, "/api/library/adopt")
            .header("cookie", cookie)
            .json(json!({ "shelf": shelf, "paths": [CONVENTION_FLAC] }))
    };
    let (status, report) = adopt(&editor, shelf).value(&app).await;
    assert_eq!(
        (status, report["added"].as_u64()),
        (StatusCode::OK, Some(1)),
        "{report}"
    );
    assert!(walked(&app, &editor, "").await.contains(&CONVENTION_FLAC.to_owned()));
    let (_, again) = adopt(&editor, shelf).value(&app).await;
    assert_eq!(again["existing"].as_u64(), Some(1));
    assert_eq!(adopt(&owner, shelf).on(&app).await.0, StatusCode::BAD_REQUEST);
    assert_eq!(adopt(&listener, shelf).on(&app).await.0, StatusCode::FORBIDDEN);
}

/// A song of a folder the service has open, copied into one's own music on the server (2026-12-20):
/// with the tags asked written on the copy, the folder's file untouched; again, already there; a
/// listener may not.
#[tokio::test]
async fn a_song_of_an_open_folder_is_copied_in_on_the_server() {
    let library = jackbird_store::Library::open(&scratch()).unwrap();
    let (_, app, _, [owner, _admin, editor, listener]) = family_with(Some(library)).await;
    let folder = two_songs();
    let root = folder.display().to_string();
    let (status, opened) = call(Method::POST, "/api/roots")
        .header("cookie", &owner)
        .json(json!({ "path": root }))
        .value(&app)
        .await;
    assert_eq!(status, StatusCode::OK, "{opened}");
    let before = std::fs::read(folder.join("mp3-v24-padded.mp3")).unwrap();
    let tags = json!({
        "title": "Copied here", "artist": "Someone", "album": "An album", "year": "2001",
        "genre": "", "trackNumber": "4"
    });
    let copy = |cookie: &str| {
        call(Method::POST, "/api/library/copy-in")
            .header("cookie", cookie)
            .json(json!({ "root": root, "path": "mp3-v24-padded.mp3", "to": "Copied/song.mp3", "tags": tags }))
    };
    assert_eq!(copy(&listener).on(&app).await.0, StatusCode::FORBIDDEN);
    let (status, copied) = copy(&editor).value(&app).await;
    assert_eq!(
        (status, copied["result"].as_str(), copied["path"].as_str()),
        (StatusCode::OK, Some("added"), Some("Copied/song.mp3")),
        "{copied}"
    );
    let (status, _, bytes) = call(Method::GET, "/api/library/download?path=Copied%2Fsong.mp3")
        .header("cookie", &editor)
        .on(&app)
        .await;
    assert_eq!(status, StatusCode::OK);
    let fields = tags_of(&bytes).fields;
    assert_eq!(fields.title, "Copied here");
    assert_eq!(fields.artist, "Someone");
    assert_eq!(std::fs::read(folder.join("mp3-v24-padded.mp3")).unwrap(), before);
    assert_eq!(copy(&editor).value(&app).await.1["result"], "existing");
}
