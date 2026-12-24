//! What happens on the instance, told as it happens (Q0 of `ROADMAP/2026-12-24/shared-queue.md`):
//! `GET /api/events`, for listeners and up, a stream of server-sent events. The shared queue (Q1)
//! is its first user; suggestions and what each one is listening to can follow on it.
//!
//! - Each event has an id, `<run>-<n>`: `run` names this run of the service, `n` counts its events.
//! - A page that comes back (`Last-Event-ID`, which `EventSource` sends by itself, or the `last`
//!   query for one that reads the stream with `fetch`) is given what it missed, while the service
//!   still holds it (the last [`KEPT`]). Otherwise, or after a restart, its first event is `reset`:
//!   it reads again what it shows.
//! - The first event is always `hello`, with the service's clock (`at`, milliseconds since 1970):
//!   a page tells from it how far its own clock is off.
//! - An event goes to everyone, or to one person.
//! - A comment every [`KEEP_ALIVE`] keeps proxies and tunnels from closing a quiet stream.

use std::collections::VecDeque;
use std::convert::Infallible;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::extract::{Query, State};
use axum::http::HeaderMap;
use axum::response::sse::{Event as Sent, KeepAlive, Sse};
use axum::{Extension, Router};
use futures_util::Stream;
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::sync::broadcast;

use crate::Service;
use crate::people::Person;

/// How many events are kept for a page that comes back.
pub const KEPT: usize = 512;

/// How often a quiet stream carries a comment.
pub const KEEP_ALIVE: Duration = Duration::from_secs(15);

/// Who an event is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Audience {
    /// Everyone signed in.
    Everyone,
    /// One person, by their id.
    Person(i64),
}

/// An event told.
#[derive(Debug)]
pub struct Event {
    /// Its number in this run.
    pub n: u64,
    /// What happened (the event's name on the stream).
    pub kind: String,
    /// Its JSON.
    pub data: Value,
    /// Who it is for.
    pub to: Audience,
}

impl Event {
    fn for_(&self, person: i64) -> bool {
        match self.to {
            Audience::Everyone => true,
            Audience::Person(id) => id == person,
        }
    }
}

struct Kept {
    next: u64,
    recent: VecDeque<Arc<Event>>,
}

/// The instance's events: the last ones kept, and the streams told each new one.
pub struct Events {
    run: String,
    kept: Mutex<Kept>,
    sender: broadcast::Sender<Arc<Event>>,
}

impl Events {
    /// The events of a run named `run`.
    pub fn new(run: String) -> Self {
        let (sender, _) = broadcast::channel(KEPT);
        Self {
            run,
            kept: Mutex::new(Kept {
                next: 1,
                recent: VecDeque::new(),
            }),
            sender,
        }
    }

    /// Tells an event; gives its number.
    pub fn send(&self, kind: &str, data: Value, to: Audience) -> u64 {
        let mut kept = self.kept.lock().expect("events");
        let event = Arc::new(Event {
            n: kept.next,
            kind: kind.to_string(),
            data,
            to,
        });
        kept.next += 1;
        if kept.recent.len() == KEPT {
            kept.recent.pop_front();
        }
        kept.recent.push_back(Arc::clone(&event));
        // Sent while the lock is held, so a stream that starts now gets each event once.
        let _ = self.sender.send(Arc::clone(&event));
        event.n
    }

    /// The events told from now on (tests).
    #[cfg(test)]
    pub(crate) fn follow_for_tests(&self) -> broadcast::Receiver<Arc<Event>> {
        self.sender.subscribe()
    }

    /// The id of event `n`.
    fn id(&self, n: u64) -> String {
        format!("{}-{n}", self.run)
    }

    /// What a page that last saw `last` missed, and the stream of what comes next. `None` in
    /// place of the missed events when they cannot be told (another run, or too long ago).
    fn follow(&self, last: Option<&str>) -> (Option<Vec<Arc<Event>>>, broadcast::Receiver<Arc<Event>>) {
        let kept = self.kept.lock().expect("events");
        let receiver = self.sender.subscribe();
        let seen = last.map(|last| {
            last.strip_prefix(&self.run)
                .and_then(|rest| rest.strip_prefix('-'))
                .and_then(|n| n.parse::<u64>().ok())
        });
        let missed = match seen {
            None => Some(Vec::new()),
            Some(None) => None,
            Some(Some(n)) if n >= kept.next => None,
            Some(Some(n)) => {
                let oldest = kept.recent.front().map_or(kept.next, |event| event.n);
                (n + 1 >= oldest).then(|| kept.recent.iter().filter(|event| event.n > n).cloned().collect())
            }
        };
        (missed, receiver)
    }
}

/// Milliseconds since 1970, by the service's clock.
fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

/// The routes, for listeners: `GET /api/events`.
pub fn listeners() -> Router<Arc<Service>> {
    Router::new().route("/events", axum::routing::get(events))
}

#[derive(Deserialize)]
struct Since {
    last: Option<String>,
}

fn sent(events: &Events, event: &Event) -> Sent {
    Sent::default()
        .id(events.id(event.n))
        .event(&event.kind)
        .data(event.data.to_string())
}

async fn events(
    State(service): State<Arc<Service>>,
    Extension(person): Extension<Person>,
    headers: HeaderMap,
    Query(since): Query<Since>,
) -> Sse<impl Stream<Item = Result<Sent, Infallible>>> {
    let last = headers
        .get("last-event-id")
        .and_then(|value| value.to_str().ok())
        .map(str::to_string)
        .or(since.last);
    let (missed, receiver) = service.events.follow(last.as_deref());
    let mut first = vec![
        Sent::default()
            .event("hello")
            .data(json!({ "at": now_ms() }).to_string()),
    ];
    match missed {
        Some(missed) => first.extend(
            missed
                .iter()
                .filter(|event| event.for_(person.id))
                .map(|event| sent(&service.events, event)),
        ),
        None => first.push(Sent::default().event("reset").data("{}")),
    }
    let first = futures_util::stream::iter(first.into_iter().map(Ok));
    let next = futures_util::stream::unfold(
        (service, receiver, person.id),
        |(service, mut receiver, person)| async move {
            loop {
                match receiver.recv().await {
                    Ok(event) if event.for_(person) => {
                        let out = sent(&service.events, &event);
                        return Some((Ok(out), (service, receiver, person)));
                    }
                    Ok(_) => {}
                    // Too slow to keep up: it reads everything again.
                    Err(broadcast::error::RecvError::Lagged(_)) => {
                        let out = Sent::default().event("reset").data("{}");
                        return Some((Ok(out), (service, receiver, person)));
                    }
                    Err(broadcast::error::RecvError::Closed) => return None,
                }
            }
        },
    );
    use futures_util::StreamExt;
    Sse::new(first.chain(next)).keep_alive(KeepAlive::new().interval(KEEP_ALIVE))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn told(events: &Events, last: Option<&str>) -> Option<Vec<u64>> {
        events
            .follow(last)
            .0
            .map(|missed| missed.iter().map(|event| event.n).collect())
    }

    #[test]
    fn a_page_that_comes_back_is_told_what_it_missed_while_it_is_kept() {
        let events = Events::new("r".into());
        for _ in 0..3 {
            events.send("x", Value::Null, Audience::Everyone);
        }
        assert_eq!(told(&events, None), Some(vec![]));
        assert_eq!(told(&events, Some("r-1")), Some(vec![2, 3]));
        assert_eq!(told(&events, Some("r-3")), Some(vec![]));
        assert_eq!(told(&events, Some("r-0")), Some(vec![1, 2, 3]));
        // Another run, an id from the future, nonsense: read again.
        assert_eq!(told(&events, Some("s-1")), None);
        assert_eq!(told(&events, Some("r-9")), None);
        assert_eq!(told(&events, Some("r")), None);
        // Too long ago: the oldest kept is past what it saw.
        for _ in 0..KEPT {
            events.send("x", Value::Null, Audience::Everyone);
        }
        assert_eq!(told(&events, Some("r-1")), None);
        assert_eq!(told(&events, Some("r-3")).map(|missed| missed.len()), Some(KEPT));
    }

    #[test]
    fn an_event_for_one_person_is_for_them_alone() {
        let event = Event {
            n: 1,
            kind: "x".into(),
            data: Value::Null,
            to: Audience::Person(7),
        };
        assert!(event.for_(7) && !event.for_(8));
    }
}
