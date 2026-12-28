//! The instance's events (`GET /api/events`, Q0 of `ROADMAP/2026-12-24/shared-queue.md`) through the
//! router: for people signed in, `hello` first, each event as it is told and only to whom it is for,
//! and what a page that comes back missed.

use std::time::Duration;

use futures_util::StreamExt;

use super::people::family;
use super::*;
use crate::events::Audience;

/// The stream of events, read a frame at a time.
struct Stream(axum::body::BodyDataStream);

impl Stream {
    async fn open(app: &Router, cookie: &str, last: Option<&str>) -> (StatusCode, HeaderMap, Stream) {
        let mut request = Request::builder()
            .uri("/api/events")
            .header("host", HOST)
            .header("origin", ORIGIN)
            .header("cookie", cookie);
        if let Some(last) = last {
            request = request.header("last-event-id", last);
        }
        let response = app.clone().oneshot(request.body(Body::empty()).unwrap()).await.unwrap();
        let (status, headers) = (response.status(), response.headers().clone());
        (status, headers, Stream(response.into_body().into_data_stream()))
    }

    /// The next event, as (id, name, data); none in half a second.
    async fn next(&mut self) -> Option<(String, String, Value)> {
        let frame = tokio::time::timeout(Duration::from_millis(500), self.0.next())
            .await
            .ok()??
            .ok()?;
        let text = String::from_utf8(frame.to_vec()).unwrap();
        let field = |name: &str| {
            text.lines()
                .find_map(|line| line.strip_prefix(&format!("{name}:")))
                .map(|value| value.trim_start().to_string())
                .unwrap_or_default()
        };
        Some((
            field("id"),
            field("event"),
            serde_json::from_str(&field("data")).unwrap(),
        ))
    }
}

async fn id_of(app: &Router, cookie: &str) -> i64 {
    call(Method::GET, "/api/me").header("cookie", cookie).value(app).await.1["me"]["id"]
        .as_i64()
        .unwrap()
}

#[tokio::test]
async fn people_signed_in_are_told_each_event_meant_for_them() {
    let (service, app, _, [owner, _, _, listener]) = family().await;
    // Signed out: refused.
    assert_ne!(Stream::open(&app, "", None).await.0, StatusCode::OK);

    let (status, headers, mut stream) = Stream::open(&app, &listener, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers["content-type"], "text/event-stream");
    let (id, name, hello) = stream.next().await.unwrap();
    assert_eq!((id.as_str(), name.as_str()), ("", "hello"));
    let at = hello["at"].as_u64().unwrap();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64;
    assert!(now.abs_diff(at) < 5_000, "{at} {now}");

    let (_, _, mut owners) = Stream::open(&app, &owner, None).await;
    owners.next().await.unwrap();
    let (listener_id, owner_id) = (id_of(&app, &listener).await, id_of(&app, &owner).await);
    service.events.send("queue", json!({ "song": 1 }), Audience::Everyone);
    service
        .events
        .send("note", json!({ "to": "owner" }), Audience::Person(owner_id));
    service
        .events
        .send("note", json!({ "to": "listener" }), Audience::Person(listener_id));

    let (first, name, data) = stream.next().await.unwrap();
    assert_eq!((name.as_str(), data), ("queue", json!({ "song": 1 })));
    let (third, _, data) = stream.next().await.unwrap();
    assert_eq!(data, json!({ "to": "listener" }));
    assert!(first.ends_with("-1") && third.ends_with("-3"), "{first} {third}");
    assert!(stream.next().await.is_none());
    owners.next().await.unwrap();
    assert_eq!(owners.next().await.unwrap().2, json!({ "to": "owner" }));

    // Back with the first one's id: the rest of what it missed, for it alone, after `hello`.
    let (_, _, mut again) = Stream::open(&app, &listener, Some(&first)).await;
    assert_eq!(again.next().await.unwrap().1, "hello");
    assert_eq!(again.next().await.unwrap().0, third);
    assert!(again.next().await.is_none());
    // Back from another run of the service: it reads everything again.
    let (_, _, mut stale) = Stream::open(&app, &listener, Some("elsewhere-3")).await;
    assert_eq!(stale.next().await.unwrap().1, "hello");
    assert_eq!(stale.next().await.unwrap().1, "reset");
}
