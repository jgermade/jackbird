//! The play queue as a list: tracks of any open roots, and which one is current. Every change
//! gives a new position and leaves the one given untouched; an empty queue is none. After the
//! current track, the ones queued on purpose, then the suggested ones (see `settle`). From
//! `src/helpers/queue.ts` (deleted in P4).

use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// One track of the queue: which open root it is in, and its id there.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct QueueItem {
    /// Its root.
    pub root_id: String,
    /// Its id in the root.
    pub track_id: String,
    /// Put in the queue on purpose.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub queued: Option<bool>,
    /// Queued by Shuffle, not by the person.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mixed: Option<bool>,
    /// Came in with a disc played whole (an album, an artist, a folder, a list; not a song of it
    /// played): queued, next, but not by hand, so another disc played replaces it unasked (the
    /// owner, 2026-12-20: "si se reproduce desde el álbum o el artista, las siguientes a la
    /// primera no deberían ir como sugeridas, sino como siguientes").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disc: Option<bool>,
}

impl QueueItem {
    fn is_queued(&self) -> bool {
        self.queued == Some(true)
    }

    fn is_mixed(&self) -> bool {
        self.mixed == Some(true)
    }

    fn is_disc(&self) -> bool {
        self.disc == Some(true)
    }
}

/// A disc's tracks played whole from the `at`-th: those after it queued, as the disc's.
pub fn played_whole(items: &[QueueItem], at: usize) -> Vec<QueueItem> {
    items
        .iter()
        .enumerate()
        .map(|(n, item)| QueueItem {
            queued: (n > at).then_some(true),
            disc: (n > at).then_some(true),
            ..plain(item)
        })
        .collect()
}

/// What is playing, and where it came from.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct PlaybackQueue {
    /// Its tracks.
    pub items: Vec<QueueItem>,
    /// Where they came from.
    pub source_label: String,
}

/// A queue and its current track's index in it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
pub struct QueuePosition {
    /// None when empty.
    pub queue: Option<PlaybackQueue>,
    /// The current track's.
    pub index: i64,
}

const EMPTY: QueuePosition = QueuePosition { queue: None, index: 0 };

/// A queue of one root's tracks, in order, as a folder plays.
pub fn queue_of(root_id: &str, track_ids: &[String], source_label: &str) -> PlaybackQueue {
    PlaybackQueue {
        items: track_ids
            .iter()
            .map(|track_id| QueueItem {
                root_id: root_id.into(),
                track_id: track_id.clone(),
                ..QueueItem::default()
            })
            .collect(),
        source_label: source_label.into(),
    }
}

/// Whether two items are the same track of the same root.
pub fn same_item(a: &QueueItem, b: &QueueItem) -> bool {
    a.root_id == b.root_id && a.track_id == b.track_id
}

fn with_items(position: &QueuePosition, items: Vec<QueueItem>, index: i64) -> QueuePosition {
    let Some(queue) = &position.queue else { return EMPTY };
    if items.is_empty() {
        return EMPTY;
    }
    let last = items.len() as i64 - 1;
    QueuePosition {
        queue: Some(PlaybackQueue { items, ..queue.clone() }),
        index: index.min(last).max(0),
    }
}

fn marked(item: &QueueItem) -> QueueItem {
    QueueItem {
        root_id: item.root_id.clone(),
        track_id: item.track_id.clone(),
        queued: Some(true),
        mixed: None,
        disc: None,
    }
}

fn plain(item: &QueueItem) -> QueueItem {
    QueueItem {
        root_id: item.root_id.clone(),
        track_id: item.track_id.clone(),
        queued: None,
        mixed: None,
        disc: None,
    }
}

/// A disc's track coming into the queue: suggested, or (played whole) queued as the disc's.
fn incoming(item: &QueueItem) -> QueueItem {
    if item.is_disc() { item.clone() } else { plain(item) }
}

/// The items from `from` on (none past the end, all from below 0 as `slice` reads a negative
/// start from the end).
fn from(items: &[QueueItem], start: i64) -> &[QueueItem] {
    &items[slice_at(items.len(), start)..]
}

/// Where `slice` starts or ends for `at` in a list of `length`.
fn slice_at(length: usize, at: i64) -> usize {
    if at < 0 {
        (length as i64 + at).max(0) as usize
    } else {
        (at as usize).min(length)
    }
}

/// How many tracks right after the current one were queued on purpose.
pub fn queued_count(position: &QueuePosition) -> usize {
    let Some(queue) = &position.queue else { return 0 };
    let mut count = 0;
    while usize::try_from(position.index + 1 + count as i64)
        .ok()
        .and_then(|at| queue.items.get(at))
        .is_some_and(QueueItem::is_queued)
    {
        count += 1;
    }
    count
}

/// Whether any of the queue's tracks, played ones included, was put there on purpose (by hand:
/// not as a disc's played whole).
pub fn has_queued(position: &QueuePosition) -> bool {
    position
        .queue
        .as_ref()
        .is_some_and(|queue| queue.items.iter().any(|item| item.is_queued() && !item.is_disc()))
}

/// The rule restored: after the current track, the queued ones first, then the suggested ones,
/// each in their order.
pub fn settle(position: &QueuePosition) -> QueuePosition {
    let Some(queue) = &position.queue else {
        return position.clone();
    };
    let after = from(&queue.items, position.index + 1);
    let sorted: Vec<QueueItem> = after
        .iter()
        .filter(|item| item.is_queued())
        .chain(after.iter().filter(|item| !item.is_queued()))
        .cloned()
        .collect();
    if sorted == after {
        return position.clone();
    }
    let head = &queue.items[..slice_at(queue.items.len(), position.index + 1)];
    QueuePosition {
        queue: Some(PlaybackQueue {
            items: head.iter().cloned().chain(sorted).collect(),
            ..queue.clone()
        }),
        index: position.index,
    }
}

/// The `at`-th track current; the tracks after it put in order.
pub fn jump_to(position: &QueuePosition, at: i64) -> QueuePosition {
    match &position.queue {
        Some(queue) if at >= 0 && (at as usize) < queue.items.len() => settle(&QueuePosition {
            queue: Some(queue.clone()),
            index: at,
        }),
        _ => position.clone(),
    }
}

fn insert_at(position: &QueuePosition, queue: &PlaybackQueue, at: i64, items: &[QueueItem]) -> QueuePosition {
    let mut list = queue.items.clone();
    let at = slice_at(list.len(), at);
    list.splice(at..at, items.iter().map(marked));
    with_items(position, list, position.index)
}

/// `items`, queued on purpose, right after the current track; with no queue, they become one.
pub fn play_next_in(position: &QueuePosition, items: &[QueueItem], source_label: &str) -> QueuePosition {
    if items.is_empty() {
        return position.clone();
    }
    match &position.queue {
        None => QueuePosition {
            queue: Some(PlaybackQueue {
                items: items.iter().map(marked).collect(),
                source_label: source_label.into(),
            }),
            index: 0,
        },
        Some(queue) => insert_at(position, queue, position.index + 1, items),
    }
}

/// `items`, queued on purpose, after the ones queued before them; with no queue, as `play_next_in`.
pub fn add_to(position: &QueuePosition, items: &[QueueItem], source_label: &str) -> QueuePosition {
    if items.is_empty() {
        return position.clone();
    }
    match &position.queue {
        None => play_next_in(position, items, source_label),
        Some(queue) => insert_at(
            position,
            queue,
            position.index + 1 + queued_count(position) as i64,
            items,
        ),
    }
}

/// `items`, queued on purpose, at `at` (a place among the queue's items: the songs dropped on the
/// queue where they were let go, the owner, 2026-12-19), kept among the ones queued on purpose:
/// never before the one after the current, nor past the last queued (the suggested come after them
/// all); with no queue, as `play_next_in`.
pub fn add_at(position: &QueuePosition, items: &[QueueItem], at: i64, source_label: &str) -> QueuePosition {
    if items.is_empty() {
        return position.clone();
    }
    match &position.queue {
        None => play_next_in(position, items, source_label),
        Some(queue) => {
            let first = position.index + 1;
            let last = first + queued_count(position) as i64;
            insert_at(position, queue, at.clamp(first, last), items)
        }
    }
}

/// A disc played from its `at`-th track, in place of the queue.
pub fn replace_with(items: &[QueueItem], at: i64, source_label: &str) -> QueuePosition {
    if at < 0 || at as usize >= items.len() {
        return EMPTY;
    }
    QueuePosition {
        queue: Some(PlaybackQueue {
            items: items[at as usize..].iter().map(incoming).collect(),
            source_label: source_label.into(),
        }),
        index: 0,
    }
}

/// A disc played from its `at`-th track, keeping what was played and what was queued on purpose.
pub fn play_from(position: &QueuePosition, items: &[QueueItem], at: i64, source_label: &str) -> QueuePosition {
    let Some(queue) = &position.queue else {
        return replace_with(items, at, source_label);
    };
    if at < 0 || at as usize >= items.len() {
        return position.clone();
    }
    let index = position.index;
    let head = slice_at(queue.items.len(), index + 1);
    let queued = &queue.items[head..slice_at(queue.items.len(), index + 1 + queued_count(position) as i64)];
    let at = at as usize;
    let list = queue.items[..head]
        .iter()
        .cloned()
        .chain([plain(&items[at])])
        .chain(queued.iter().cloned())
        .chain(items[at + 1..].iter().map(incoming))
        .collect();
    QueuePosition {
        queue: Some(PlaybackQueue {
            items: list,
            source_label: source_label.into(),
        }),
        index: index + 1,
    }
}

/// The `at`-th track queued on purpose or suggested, where it is, the order kept.
pub fn mark_queued(position: &QueuePosition, at: i64, queued: bool) -> QueuePosition {
    let Some(queue) = &position.queue else {
        return position.clone();
    };
    if at <= position.index || at as usize >= queue.items.len() || queue.items[at as usize].is_queued() == queued {
        return position.clone();
    }
    let mut list = queue.items.clone();
    let at = at as usize;
    list[at] = if queued { marked(&list[at]) } else { plain(&list[at]) };
    settle(&with_items(position, list, position.index))
}

/// The queue without its `at`-th track; the current track cannot be removed this way.
pub fn remove_at(position: &QueuePosition, at: i64) -> QueuePosition {
    let Some(queue) = &position.queue else {
        return position.clone();
    };
    if at == position.index || at < 0 || at as usize >= queue.items.len() {
        return position.clone();
    }
    let list = queue
        .items
        .iter()
        .enumerate()
        .filter(|(item, _)| *item as i64 != at)
        .map(|(_, item)| item.clone())
        .collect();
    with_items(
        position,
        list,
        if at < position.index {
            position.index - 1
        } else {
            position.index
        },
    )
}

/// The `from`-th track moved to `to`; the current track stays current. `queued`, when given: the
/// track is queued on purpose there, or suggested.
pub fn move_to(position: &QueuePosition, from: i64, to: i64, queued: Option<bool>) -> QueuePosition {
    let Some(queue) = &position.queue else {
        return position.clone();
    };
    let length = queue.items.len() as i64;
    if from < 0 || to < 0 || from >= length || to >= length {
        return position.clone();
    }
    if from == to {
        return queued.map_or_else(|| position.clone(), |queued| mark_queued(position, from, queued));
    }
    let mut list = queue.items.clone();
    let taken = list.remove(from as usize);
    let moved = match queued {
        None => taken,
        Some(true) => marked(&taken),
        Some(false) => plain(&taken),
    };
    list.insert(to as usize, moved);
    let index = position.index;
    let current = if from == index {
        to
    } else if from < index && to >= index {
        index - 1
    } else if from > index && to <= index {
        index + 1
    } else {
        index
    };
    let next = with_items(position, list, current);
    if queued.is_none() { next } else { settle(&next) }
}

/// The queue up to the current track, without what comes after it.
pub fn clear_upcoming(position: &QueuePosition) -> QueuePosition {
    let Some(queue) = &position.queue else {
        return position.clone();
    };
    with_items(
        position,
        queue.items[..slice_at(queue.items.len(), position.index + 1)].to_vec(),
        position.index,
    )
}

/// The queue from the current track on: the ones played before it removed.
pub fn clear_played(position: &QueuePosition) -> QueuePosition {
    let Some(queue) = &position.queue else {
        return position.clone();
    };
    with_items(position, from(&queue.items, position.index).to_vec(), 0)
}

/// A queue after some of its items went, and whether the current one did.
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Dropped {
    /// The queue left.
    #[serde(flatten)]
    pub position: QueuePosition,
    /// The current track went.
    pub current_gone: bool,
}

/// The queue without the items `gone` matches; if the current one goes, the next one that stays
/// becomes current (or the last one).
pub fn drop_items(position: &QueuePosition, gone: impl Fn(&QueueItem) -> bool) -> Dropped {
    let Some(queue) = &position.queue else {
        return Dropped {
            position: position.clone(),
            current_gone: false,
        };
    };
    let index = position.index;
    let current_gone = usize::try_from(index)
        .ok()
        .and_then(|at| queue.items.get(at))
        .is_some_and(&gone);
    let mut kept = Vec::new();
    let mut current: Option<usize> = None;
    for (at, item) in queue.items.iter().enumerate() {
        if gone(item) {
            continue;
        }
        if current.is_none() && at as i64 >= index {
            current = Some(kept.len());
        }
        kept.push(item.clone());
    }
    if kept.len() == queue.items.len() {
        return Dropped {
            position: position.clone(),
            current_gone: false,
        };
    }
    let current = current.map_or(kept.len() as i64 - 1, |at| at as i64);
    Dropped {
        position: with_items(position, kept, current),
        current_gone,
    }
}

/// The queue saved before a reload, as far as the roots reopened; none when the current track's
/// root did not reopen.
pub fn restore_queue(saved: &QueuePosition, open_roots: &HashSet<String>) -> Option<QueuePosition> {
    let queue = saved.queue.as_ref()?;
    let current = usize::try_from(saved.index).ok().and_then(|at| queue.items.get(at))?;
    if !open_roots.contains(&current.root_id) {
        return None;
    }
    Some(drop_items(saved, |item| !open_roots.contains(&item.root_id)).position)
}

/// Shuffle: the tracks after the current one in an order of chance, all queued now, the ones put
/// there on purpose kept first; the queue no longer named after its list. `random` gives 0 to 1.
pub fn shuffle_upcoming(position: &QueuePosition, mut random: impl FnMut() -> f64) -> QueuePosition {
    let Some(queue) = &position.queue else {
        return position.clone();
    };
    let after = from(&queue.items, position.index + 1);
    let on_purpose = |item: &&QueueItem| item.is_queued() && !item.is_mixed();
    let kept: Vec<QueueItem> = after.iter().filter(on_purpose).cloned().collect();
    let mut rest: Vec<QueueItem> = after
        .iter()
        .filter(|item| !on_purpose(item))
        .map(|item| QueueItem {
            mixed: Some(true),
            ..marked(item)
        })
        .collect();
    for at in (1..rest.len()).rev() {
        let other = ((random() * (at + 1) as f64).floor() as usize).min(at);
        rest.swap(at, other);
    }
    let head = &queue.items[..slice_at(queue.items.len(), position.index + 1)];
    QueuePosition {
        queue: Some(PlaybackQueue {
            items: head.iter().cloned().chain(kept).chain(rest).collect(),
            source_label: String::new(),
        }),
        index: position.index,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(root: &str, track: &str) -> QueueItem {
        QueueItem {
            root_id: root.into(),
            track_id: track.into(),
            ..QueueItem::default()
        }
    }

    fn queued(root: &str, track: &str) -> QueueItem {
        QueueItem {
            queued: Some(true),
            ..item(root, track)
        }
    }

    fn ids(position: &QueuePosition) -> Vec<String> {
        position
            .queue
            .iter()
            .flat_map(|queue| &queue.items)
            .map(|one| format!("{}:{}", one.root_id, one.track_id))
            .collect()
    }

    fn current(position: &QueuePosition) -> String {
        let one = &position.queue.as_ref().expect("a queue").items[position.index as usize];
        format!("{}:{}", one.root_id, one.track_id)
    }

    fn marks(position: &QueuePosition) -> String {
        let queue = position.queue.as_ref().expect("a queue");
        queue.items[position.index as usize + 1..]
            .iter()
            .map(|one| if one.is_queued() { 'q' } else { 's' })
            .collect()
    }

    fn mixed() -> QueuePosition {
        let items = vec![
            item("music", "a"),
            item("talk", "x"),
            item("music", "b"),
            item("talk", "y"),
            item("music", "c"),
        ];
        QueuePosition {
            queue: Some(PlaybackQueue {
                items,
                source_label: "Mix".into(),
            }),
            index: 2,
        }
    }

    /// As `queue.test.ts` has them: what JSON cannot carry (a test, a set, a random source).
    #[test]
    fn dropping_items() {
        let talk = |one: &QueueItem| one.root_id == "talk";
        let next = drop_items(&mixed(), talk);
        assert_eq!(ids(&next.position), ["music:a", "music:b", "music:c"]);
        assert_eq!(current(&next.position), "music:b");
        assert!(!next.current_gone);
        let next = drop_items(&QueuePosition { index: 1, ..mixed() }, talk);
        assert_eq!(current(&next.position), "music:b");
        assert!(next.current_gone);
        let next = drop_items(&QueuePosition { index: 3, ..mixed() }, |one| {
            one.root_id == "talk" || one.track_id == "c"
        });
        assert_eq!(ids(&next.position), ["music:a", "music:b"]);
        assert_eq!(current(&next.position), "music:b");
        assert!(next.current_gone);
        let none = drop_items(&mixed(), |_| true);
        assert_eq!(none.position.queue, None);
        assert!(none.current_gone);
        let all = drop_items(&mixed(), |_| false);
        assert_eq!(all.position, mixed());
        assert!(!all.current_gone);
        assert_eq!(
            drop_items(&EMPTY, |_| true),
            Dropped {
                position: EMPTY,
                current_gone: false
            }
        );
    }

    #[test]
    fn adding_at_a_place() {
        // a, x, [b], q1, q2, s1: two queued on purpose after the one playing, then a suggested one.
        let position = QueuePosition {
            queue: Some(PlaybackQueue {
                items: vec![
                    item("music", "a"),
                    item("music", "x"),
                    item("music", "b"),
                    queued("music", "q1"),
                    queued("music", "q2"),
                    item("music", "s1"),
                ],
                source_label: "Mix".into(),
            }),
            index: 2,
        };
        let new = [item("music", "n")];
        // Between the two queued.
        assert_eq!(
            ids(&add_at(&position, &new, 4, "x"))[3..6],
            ["music:q1", "music:n", "music:q2"]
        );
        // Among the suggested, or past the end: after the last queued.
        let late = add_at(&position, &new, 9, "x");
        assert_eq!(ids(&late)[5..7], ["music:n", "music:s1"]);
        assert_eq!(marks(&late), "qqqs");
        // Before the one playing, or on it: right after it.
        assert_eq!(ids(&add_at(&position, &new, 0, "x"))[3], "music:n");
        assert_eq!(current(&add_at(&position, &new, 0, "x")), "music:b");
        // No queue: it becomes one; nothing to add: as it was.
        assert_eq!(ids(&add_at(&EMPTY, &new, 3, "x")), ["music:n"]);
        assert_eq!(add_at(&position, &[], 4, "x"), position);
    }

    #[test]
    fn restoring_a_queue() {
        let saved = QueuePosition {
            queue: Some(PlaybackQueue {
                items: vec![item("music", "a"), item("talk", "x"), item("music", "b")],
                source_label: "Mix".into(),
            }),
            index: 2,
        };
        let roots = |names: &[&str]| names.iter().map(|name| name.to_string()).collect::<HashSet<_>>();
        let back = restore_queue(&saved, &roots(&["music"])).expect("restored");
        assert_eq!(ids(&back), ["music:a", "music:b"]);
        assert_eq!(current(&back), "music:b");
        assert_eq!(restore_queue(&saved, &roots(&["music", "talk"])), Some(saved.clone()));
        assert_eq!(restore_queue(&saved, &roots(&["talk"])), None);
        assert_eq!(restore_queue(&EMPTY, &roots(&["music"])), None);
        assert_eq!(
            restore_queue(&QueuePosition { index: 9, ..saved }, &roots(&["music"])),
            None
        );
    }

    #[test]
    fn shuffling_whats_next() {
        let first = || 0.0;
        let position = QueuePosition {
            queue: Some(queue_of("music", &["a", "b", "c", "d", "e"].map(String::from), "Jazz")),
            index: 1,
        };
        let mixed = shuffle_upcoming(&position, first);
        assert_eq!(ids(&mixed), ["music:a", "music:b", "music:d", "music:e", "music:c"]);
        assert!(
            mixed.queue.as_ref().unwrap().items[2..]
                .iter()
                .all(|one| one.is_queued() && one.is_mixed())
        );
        assert_eq!(
            (mixed.index, current(&mixed), marks(&mixed)),
            (1, "music:b".into(), "qqq".into())
        );
        assert_eq!(mixed.queue.as_ref().unwrap().source_label, "");

        let items = vec![
            item("music", "a"),
            item("music", "b"),
            queued("music", "c"),
            queued("music", "d"),
            item("music", "e"),
            item("music", "f"),
            item("music", "g"),
        ];
        let position = QueuePosition {
            queue: Some(PlaybackQueue {
                items,
                source_label: "Jazz".into(),
            }),
            index: 1,
        };
        let mixed = shuffle_upcoming(&position, first);
        assert_eq!(
            ids(&mixed),
            [
                "music:a", "music:b", "music:c", "music:d", "music:f", "music:g", "music:e"
            ]
        );
        assert_eq!(marks(&mixed), "qqqqq");
        let again = shuffle_upcoming(&mixed, first);
        assert_eq!(
            ids(&again),
            [
                "music:a", "music:b", "music:c", "music:d", "music:g", "music:e", "music:f"
            ]
        );
        let mixes: Vec<bool> = again.queue.as_ref().unwrap().items[2..]
            .iter()
            .map(QueueItem::is_mixed)
            .collect();
        assert_eq!(mixes, [false, false, true, true, true]);
        let added = play_next_in(&again, &[item("music", "h")], "");
        assert_eq!(
            ids(&shuffle_upcoming(&added, first))[2..5],
            ["music:h", "music:c", "music:d"]
        );
        let none = QueuePosition { queue: None, index: -1 };
        assert_eq!(shuffle_upcoming(&none, first), none);
    }
}
