//! The queue and what plays next (P4, RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md): the tracks
//! queued, which one is current, the order they play in (repeat), and the question asked when a
//! disc played would replace tracks queued on purpose. Its list rules are `domain/queue.rs`, its
//! order `domain/order.rs`. The sound is each interface's own (the browser's elements, the desktop
//! app's and the phone's players): it is told what to load (the current track, and whether it
//! starts paused) and which tracks follow, and it says when a track ended or the next began by
//! itself. Moved from `src/lib/player.ts`.

use super::shelf::{How, ToPlay};
use super::{Library, Patch, Request, Root};
use crate::domain::order::{PlayMode, Repeat, next_index, next_repeat, previous_index, shuffled_order, upcoming};
use crate::domain::plays::counts_as_played;
use crate::domain::queue::{
    PlaybackQueue, QueueItem, QueuePosition, add_at, add_to, clear_played, clear_upcoming, drop_items, has_queued,
    jump_to, mark_queued, move_to, play_from, play_next_in, played_whole, queued_count, remove_at, replace_with,
    restore_queue, shuffle_upcoming,
};
use crate::domain::radio::{RADIO_BATCH, RADIO_LOW, RadioFrom, radio_next};
use crate::domain::session::parse_playback_state;
use crate::domain::transition::{CROSSFADE_DEFAULT, DEFAULT_TRANSITION, Transition};
use crate::wire::Text;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};

/// How many of the tracks after the current one the view lists, in the order they play (a phone's
/// player is handed that many ahead).
pub const AHEAD: usize = 50;

/// What the label given to a domain function stands for: the queue's name is a [`Text`], which
/// the engine keeps beside the queue (`domain/queue.rs` names a queue with a string).
const NAMED: &str = "\u{1}named";

/// The queue as the interfaces draw and play it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct QueueView {
    /// The queue (its `sourceLabel` empty: its name is `label`); none when empty.
    pub queue: Option<PlaybackQueue>,
    /// Its name: the list it came from; none once mixed, or for a queue of no list.
    pub label: Option<Text>,
    /// The current track's place.
    pub index: u32,
    /// Repeat.
    pub repeat: Repeat,
    /// The places of the tracks after the current one, in the order they play (up to [`AHEAD`]).
    pub upcoming: Vec<u32>,
    /// The next key has a track to go to.
    pub has_next: bool,
    /// The previous key has a track to go to.
    pub has_previous: bool,
    /// The track (`root:track`) to load without playing it: the first one queued into an empty
    /// queue, or the one that became current while the music was paused.
    pub cue: Option<String>,
    /// Asking whether a disc played replaces the tracks queued on purpose.
    pub asking: bool,
    /// Asking whether a tab whose songs are in the queue is closed (they would leave it).
    #[serde(default)]
    pub closing: Option<Closing>,
    /// Where the current track comes back to after a reload, until it is loaded there.
    pub resume: Option<Resume>,
    /// How one song follows another, as every player is told.
    pub sound: Sound,
}

/// A tab asked about before it is closed: its songs in the queue would leave it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Closing {
    /// The root.
    pub root: String,
    /// How many of the queue's songs are its.
    pub songs: u32,
    /// The song playing is one of them.
    pub playing: bool,
}

/// How one song follows another (Preferences › Sound), as every player is told.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Sound {
    /// As it always did, without a pause, or crossfaded.
    pub transition: Transition,
    /// The crossfade's length, in whole seconds from 1 to 12.
    pub crossfade_seconds: f64,
}

impl Default for Sound {
    fn default() -> Self {
        Sound {
            transition: DEFAULT_TRANSITION,
            crossfade_seconds: CROSSFADE_DEFAULT,
        }
    }
}

/// The music as a tab keeps it across a reload (`sessionStorage`): the queue (its name in
/// `sourceLabel` when it is a list's own words, and as said in `label`), the current track, where
/// in it, and whether it played. Read back by [`parse_playback_state`].
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct KeptPlayback {
    /// The queue.
    pub queue: PlaybackQueue,
    /// Its current track.
    pub index: u32,
    /// Seconds into it.
    pub position: f64,
    /// Whether it played.
    pub playing: bool,
    /// The queue's name, as the interface says it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<Text>,
    /// The radio the queue is, if it is one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radio: Option<Radio>,
}

impl KeptPlayback {
    /// Whether keeping `self` again is worth it after `last`: anything but the position changed,
    /// or the position moved by a second or more.
    pub(super) fn moved_from(&self, last: Option<&KeptPlayback>) -> bool {
        let Some(last) = last else { return true };
        self.queue != last.queue
            || self.index != last.index
            || self.playing != last.playing
            || self.label != last.label
            || self.radio != last.radio
            || (self.position - last.position).abs() >= 1.0
    }
}

/// Where a track comes back to: the second, and whether it plays.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Resume {
    /// Seconds into it.
    pub at: f64,
    /// It plays again.
    pub play: bool,
}

/// What the interface's player is asked to do with the track it holds.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum PlayerAct {
    /// Play the current track: resumed if it is the one loaded, paused (else it plays once loaded).
    Play,
    /// Pause or resume the current track.
    Toggle,
    /// The current track again, from its start (repeating it).
    Restart,
}

/// The person's answer about a disc waiting to replace the queue.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Replace {
    /// Keep the queue: the disc comes in as the track playing, the queued ones still next.
    Keep,
    /// Save the queue as a playlist first, then replace it.
    Save,
    /// Replace it now.
    Replace,
}

/// A disc waiting for the person's answer.
struct Disc {
    items: Vec<QueueItem>,
    at: i64,
    label: Option<Text>,
    radio: Option<Radio>,
}

/// A radio (RECORD/2026-12-15.song-classification.WIP.md, 2c): the queue goes on by itself with
/// songs of its root near its last ones and its seed's (and, its root a server's music and
/// `suggest_shared` on, of that server's other music open in tabs: one's own, someone's shared).
/// It ends when something else plays; it is kept with the queue across a reload.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Radio {
    /// The root it started from (it chooses from it, and from the music beside it).
    pub root: String,
    /// Its seed's songs.
    pub seeds: Vec<String>,
    /// The songs the person skipped (Next before half of them), by queue key (`root:track`): not
    /// chosen again in this radio.
    #[serde(default)]
    pub skipped: Vec<String>,
}

/// The queue's state.
#[derive(Default)]
pub(super) struct Player {
    position: QueuePosition,
    label: Option<Text>,
    repeat: Repeat,
    /// Whether the music plays, as the interface says.
    playing: bool,
    cue: Option<String>,
    waiting: Option<Disc>,
    asking: bool,
    /// The tab asked about before it is closed (`Intent::CloseRoot`).
    pub(super) closing: Option<String>,
    replace_on_save: bool,
    /// Where the current track (by key) comes back to after a reload.
    resume: Option<(String, Resume)>,
    /// The radio the queue is, if it is one.
    radio: Option<Radio>,
    /// The track (by key) whose play was counted, while it stays current (F3).
    counted: Option<String>,
    /// Where the player is in the current track, and its length, as it says.
    at: f64,
    length: f64,
    pub(super) sound: Sound,
}

/// What a queue's item is keyed on: its root and its id.
pub fn key_of(item: &QueueItem) -> String {
    format!("{}:{}", item.root_id, item.track_id)
}

fn items_of(root: &str, tracks: &[String]) -> Vec<QueueItem> {
    tracks
        .iter()
        .map(|track| QueueItem {
            root_id: root.into(),
            track_id: track.clone(),
            ..QueueItem::default()
        })
        .collect()
}

fn named(label: &Option<Text>) -> &'static str {
    if label.is_some() { NAMED } else { "" }
}

impl Library {
    fn total(&self) -> i64 {
        self.player
            .position
            .queue
            .as_ref()
            .map_or(0, |queue| queue.items.len() as i64)
    }

    /// How many of the queue's songs are of `root`.
    pub(super) fn queued_of(&self, root: &str) -> usize {
        let queue = self.player.position.queue.as_ref();
        queue.map_or(0, |queue| {
            queue.items.iter().filter(|item| item.root_id == root).count()
        })
    }

    fn current(&self) -> Option<&QueueItem> {
        let position = &self.player.position;
        let at = usize::try_from(position.index).ok()?;
        position.queue.as_ref()?.items.get(at)
    }

    /// The order the queue plays in: repeat (no shuffle is left on: Shuffle mixes the queue).
    fn play_mode(&self) -> PlayMode {
        PlayMode {
            repeat: self.player.repeat,
            shuffle: false,
            order: Vec::new(),
        }
    }

    /// The keys' next and previous: a track always changes (repeating one, they go round as
    /// repeating all does).
    fn key_mode(&self) -> PlayMode {
        let mut mode = self.play_mode();
        if mode.repeat == Repeat::One {
            mode.repeat = Repeat::All;
        }
        mode
    }

    /// A new position in place, its name `label` when the domain named it (`NAMED`); `paused`:
    /// its current track loads without playing. A paused start pending for the same track stays
    /// (two quick additions to an empty queue must not start the music).
    fn put_position(&mut self, next: QueuePosition, label: Option<Text>, paused: bool) {
        let player = &mut self.player;
        match next.queue.as_ref().map(|queue| queue.source_label.as_str()) {
            Some(NAMED) => player.label = label,
            Some("") | None => player.label = None,
            Some(_) => {}
        }
        player.position = next;
        let key = self.current().map(key_of);
        let player = &mut self.player;
        if player.resume.as_ref().map(|(at, _)| at) != key.as_ref() {
            player.resume = None;
        }
        if player.counted != key {
            player.counted = None;
            player.at = 0.0;
            player.length = 0.0;
        }
        if paused && key.is_some() {
            player.cue = key;
        } else if player.cue != key {
            player.cue = None;
        }
    }

    /// Where the player is in the track `key` (stale reports of another track are ignored): the
    /// track it came back to after a reload is loaded there; past half of it (or four minutes),
    /// its play counts once (`played`).
    pub(super) fn track_progress(&mut self, key: &str, at: f64, length: f64, requests: &mut Vec<Request>) {
        let Some(item) = self.current() else { return };
        if key_of(item) != key {
            return;
        }
        let (root, path) = (item.root_id.clone(), item.track_id.clone());
        let player = &mut self.player;
        player.at = at;
        player.length = length;
        if player.resume.as_ref().is_some_and(|(of, _)| of == key) {
            player.resume = None;
        }
        if player.counted.as_deref() != Some(key) && counts_as_played(at, length) {
            player.counted = Some(key.to_string());
            // Counted on the root's own server, if it is on one (F3).
            self.note_played(&root, &path, requests);
            self.events.push(Patch::Played { root, path });
        }
    }

    /// A queue played from its current track: the one loaded, paused, resumes. It is the radio
    /// `radio`, or none.
    fn play_position(&mut self, next: QueuePosition, label: Option<Text>, radio: Option<Radio>) {
        if next.queue.is_none() {
            return;
        }
        self.put_position(next, label, false);
        self.player.radio = radio;
        self.radio_top_up();
        self.player.cue = None;
        self.events.push(Patch::Player { act: PlayerAct::Play });
    }

    /// The `at`-th track current, the queue put in order around it.
    fn go_to(&mut self, at: i64) {
        let label = self.player.label.clone();
        let next = jump_to(&self.player.position, at);
        self.put_position(next, label, false);
        self.radio_top_up();
    }

    /// A radio started from `seeds` of `root` (in their order; `mix`: shuffled), named after
    /// `name`: they play, then the songs it chooses.
    pub(super) fn start_radio(&mut self, root: &str, seeds: &[String], name: Text, mix: bool) {
        let mut seeds = seeds.to_vec();
        if mix && seeds.len() > 1 {
            let total = seeds.len() as i64;
            let first = ((self.chance() * total as f64).floor() as i64).min(total - 1);
            seeds = shuffled_order(total, first, || self.chance())
                .into_iter()
                .map(|at| seeds[at as usize].clone())
                .collect();
        }
        if seeds.is_empty() {
            return;
        }
        let radio = Radio {
            root: root.into(),
            seeds: seeds.clone(),
            skipped: Vec::new(),
        };
        let label = Some(Text::new("radio.label").with_text("name", name));
        self.play_disc_as(items_of(root, &seeds), 0, label, Some(radio));
    }

    /// A radio's queue with fewer than [`RADIO_LOW`] songs after the current one: a batch more at
    /// its end (the songs suggested, as a disc's, not queued on purpose).
    fn radio_top_up(&mut self) {
        let Some(radio) = self.player.radio.as_ref() else {
            return;
        };
        let Some(queue) = self.player.position.queue.as_ref() else {
            return;
        };
        let left = queue.items.len() as i64 - self.player.position.index - 1;
        if left >= RADIO_LOW as i64 {
            return;
        }
        let Some(root) = self.roots.iter().find(|one| one.id == radio.root) else {
            return;
        };
        // Its root's songs, then (asked for) those of the same server's other music open.
        let server = root.served.as_ref().map(|served| served.server.as_str());
        let beside = |other: &&Root| {
            other.id != root.id
                && server.is_some()
                && other.served.as_ref().map(|served| served.server.as_str()) == server
        };
        let shared = self.prefs.now.suggest_shared;
        let roots: Vec<&Root> = std::iter::once(root)
            .chain(self.roots.iter().filter(|other| shared && beside(other)))
            .collect();
        let mut tracks = Vec::new();
        let mut keys = Vec::new();
        let mut items = HashMap::new();
        for one in &roots {
            for track in &one.tracks {
                let key = format!("{}:{}", one.id, track.id);
                items.insert(key.clone(), (one.id.clone(), track.id.clone()));
                keys.push(key);
                tracks.push(track);
            }
        }
        let heard: Vec<String> = queue.items.iter().map(key_of).collect();
        let seeds: Vec<String> = radio.seeds.iter().map(|id| format!("{}:{id}", radio.root)).collect();
        let from = RadioFrom {
            seeds: &seeds,
            queue: &heard,
            skipped: &radio.skipped,
        };
        let more = radio_next(&tracks, &keys, &from, RADIO_BATCH, &mut || self.chance());
        let more: Vec<QueueItem> = more
            .iter()
            .filter_map(|key| items.get(key))
            .map(|(root, track)| QueueItem {
                root_id: root.clone(),
                track_id: track.clone(),
                ..QueueItem::default()
            })
            .collect();
        if let Some(queue) = self.player.position.queue.as_mut() {
            queue.items.extend(more);
        }
    }

    /// The current song skipped (Next before half of it): a radio leaves it out from now on.
    fn note_skip(&mut self) {
        let skipped = self.player.length > 0.0 && self.player.at < self.player.length / 2.0;
        let Some(item) = self.current() else { return };
        let key = key_of(item);
        if let Some(radio) = self.player.radio.as_mut().filter(|_| skipped)
            && !radio.skipped.contains(&key)
        {
            radio.skipped.push(key);
        }
    }

    /// Tracks a row or Details gave: played, queued, or cued (`play` intents and menus).
    pub(super) fn queue_found(&mut self, found: ToPlay, how: How) {
        let items = items_of(&found.root, &found.track_ids);
        let label = Some(found.label);
        let at = i64::from(found.index);
        match how {
            How::Play => {
                let toggle = found.toggle.map(|track| format!("{}:{track}", found.root));
                if toggle.is_some() && toggle == self.current().map(key_of) {
                    self.events.push(Patch::Player { act: PlayerAct::Toggle });
                } else {
                    // A group played (no song of it chosen): the songs after the first are next.
                    let items = if toggle.is_none() {
                        played_whole(&items, at.max(0) as usize)
                    } else {
                        items
                    };
                    self.play_disc_as(items, at, label, None);
                }
            }
            How::Next | How::End => {
                // Into an empty queue they become it, named after them; else its name stays.
                let was = self.player.position.queue.is_none();
                let label = if was { label } else { self.player.label.clone() };
                // Dropped on the queue at a place (`Intent::DropOnQueue`'s `at`): there.
                let at = self.drop_at.take();
                let next = if how == How::Next {
                    play_next_in(&self.player.position, &items, named(&label))
                } else if let Some(at) = at {
                    add_at(&self.player.position, &items, at, named(&label))
                } else {
                    add_to(&self.player.position, &items, named(&label))
                };
                self.put_position(next, label, was);
            }
            How::Cue => {
                if !items.is_empty() {
                    self.put_position(replace_with(&items, 0, named(&label)), label, true);
                }
            }
            How::List => {}
        }
    }

    /// Tracks of a root played from the `at`-th (an album or a list of Details, mixed or not);
    /// with `toggle`, the one playing pauses or resumes instead.
    /// Tracks of a root played in an order of chance (Details' Shuffle): the queue named after no
    /// list, as mixed it is no longer the list in its order (the owner, 2026-11-25).
    pub(super) fn shuffle_tracks(&mut self, root: &str, tracks: &[String]) {
        if tracks.is_empty() {
            return;
        }
        let total = tracks.len() as i64;
        let first = ((self.chance() * total as f64).floor() as i64).min(total - 1);
        let order: Vec<String> = shuffled_order(total, first, || self.chance())
            .into_iter()
            .map(|at| tracks[at as usize].clone())
            .collect();
        self.play_tracks_at(root, &order, 0, "", false);
    }

    pub(super) fn play_tracks_at(&mut self, root: &str, tracks: &[String], at: u32, label: &str, toggle: bool) {
        let Some(track) = tracks.get(at as usize) else { return };
        if toggle
            && self
                .current()
                .is_some_and(|item| item.root_id == root && &item.track_id == track)
        {
            self.events.push(Patch::Player { act: PlayerAct::Toggle });
            return;
        }
        let label = (!label.is_empty()).then(|| Text::plain(label));
        // Played whole (Details' Play, an album's, Shuffle), not from a song of it: the songs after
        // the first are next, not suggested.
        let items = items_of(root, tracks);
        let items = if toggle {
            items
        } else {
            played_whole(&items, at as usize)
        };
        self.play_disc_as(items, i64::from(at), label, None);
    }

    /// A disc played from its `at`-th track, in place of the queue (the radio `radio`, or none):
    /// the person is asked first when the queue holds tracks put there on purpose.
    fn play_disc_as(&mut self, items: Vec<QueueItem>, at: i64, label: Option<Text>, radio: Option<Radio>) {
        if at < 0 || at as usize >= items.len() {
            return;
        }
        if has_queued(&self.player.position) {
            self.player.waiting = Some(Disc {
                items,
                at,
                label,
                radio,
            });
            self.player.replace_on_save = false;
            self.player.asking = true;
            return;
        }
        let next = replace_with(&items, at, named(&label));
        self.play_position(next, label, radio);
    }

    /// The person's answer about the disc waiting; none changes nothing.
    pub(super) fn answer_replace(&mut self, choice: Option<Replace>) {
        self.player.asking = false;
        let Some(choice) = choice else {
            self.player.waiting = None;
            return;
        };
        if choice == Replace::Save {
            // Kept until the queue is saved as a playlist, or its dialog closed unsaved.
            self.player.replace_on_save = self.player.waiting.is_some();
            return;
        }
        let Some(disc) = self.player.waiting.take() else { return };
        let next = if choice == Replace::Keep {
            play_from(&self.player.position, &disc.items, disc.at, named(&disc.label))
        } else {
            replace_with(&disc.items, disc.at, named(&disc.label))
        };
        self.play_position(next, disc.label, disc.radio);
    }

    /// The queue saved as a playlist: a disc waiting for it now replaces it.
    pub(super) fn queue_saved(&mut self) {
        let replace = std::mem::take(&mut self.player.replace_on_save);
        let disc = self.player.waiting.take();
        if let (true, Some(disc)) = (replace, disc) {
            let next = replace_with(&disc.items, disc.at, named(&disc.label));
            self.play_position(next, disc.label, disc.radio);
        }
    }

    /// The playlist dialog closed without saving the queue: a disc waiting for it does not play.
    pub(super) fn queue_not_saved(&mut self) {
        if std::mem::take(&mut self.player.replace_on_save) {
            self.player.waiting = None;
        }
    }

    /// The queue's tracks of a root, in its order (saving the queue as a playlist).
    pub(super) fn queue_tracks_of(&self, root: &str) -> Vec<String> {
        self.player
            .position
            .queue
            .iter()
            .flat_map(|queue| &queue.items)
            .filter(|item| item.root_id == root)
            .map(|item| item.track_id.clone())
            .collect()
    }

    /// A track of the queue chosen: it plays (the current one pauses or resumes).
    pub(super) fn queue_at(&mut self, at: u32) {
        let at = i64::from(at);
        if at >= self.total() {
            return;
        }
        if at == self.player.position.index {
            self.events.push(Patch::Player { act: PlayerAct::Toggle });
            return;
        }
        self.player.cue = None;
        self.go_to(at);
    }

    /// The next track began by itself (a player handed it ahead): its place is current.
    pub(super) fn queue_advanced(&mut self, at: u32) {
        if i64::from(at) < self.total() {
            self.go_to(i64::from(at));
        }
    }

    pub(super) fn queue_next(&mut self) {
        self.note_skip();
        let position = &self.player.position;
        let at = next_index(
            position.index,
            self.total(),
            &self.key_mode(),
            queued_count(position) as i64,
        );
        self.go_to(at);
    }

    pub(super) fn queue_previous(&mut self) {
        let at = previous_index(self.player.position.index, self.total(), &self.key_mode());
        self.go_to(at);
    }

    /// The current track ended: the next one in the order plays, or this one again (repeating
    /// it, or a queue of one repeating), or the music stops at the end.
    pub(super) fn track_ended(&mut self) {
        let total = self.total();
        let position = &self.player.position;
        let after = next_index(position.index, total, &self.play_mode(), queued_count(position) as i64);
        let repeat = self.player.repeat;
        if after == position.index && (repeat == Repeat::One || (repeat == Repeat::All && total > 0)) {
            self.events.push(Patch::Player {
                act: PlayerAct::Restart,
            });
            return;
        }
        self.player.playing = false;
        if after != self.player.position.index {
            self.go_to(after);
        }
    }

    pub(super) fn turn_repeat(&mut self) {
        self.player.repeat = next_repeat(self.player.repeat);
    }

    /// What is left in the queue mixed, all of it queued now, the queue no longer named.
    /// A chance from 0 to 1, from the clock's randomness.
    fn chance(&self) -> f64 {
        let mut bytes = [0u8; 16];
        self.clock.random(&mut bytes);
        let mut word = [0u8; 8];
        word.copy_from_slice(&bytes[..8]);
        (u64::from_le_bytes(word) >> 11) as f64 / (1u64 << 53) as f64
    }

    pub(super) fn shuffle_queue(&mut self) {
        // Mixed, it is no longer the radio.
        self.player.radio = None;
        let next = shuffle_upcoming(&self.player.position, || self.chance());
        self.put_position(next, None, false);
    }

    pub(super) fn remove_from_queue(&mut self, at: u32) {
        let label = self.player.label.clone();
        let next = remove_at(&self.player.position, i64::from(at));
        self.put_position(next, label, false);
    }

    pub(super) fn move_in_queue(&mut self, from: u32, to: u32, queued: Option<bool>) {
        let label = self.player.label.clone();
        let next = move_to(&self.player.position, i64::from(from), i64::from(to), queued);
        self.put_position(next, label, false);
    }

    pub(super) fn mark_in_queue(&mut self, at: u32, queued: bool) {
        let label = self.player.label.clone();
        let next = mark_queued(&self.player.position, i64::from(at), queued);
        self.put_position(next, label, false);
    }

    pub(super) fn clear_upcoming(&mut self) {
        let label = self.player.label.clone();
        let next = clear_upcoming(&self.player.position);
        self.put_position(next, label, false);
    }

    pub(super) fn clear_played(&mut self) {
        let label = self.player.label.clone();
        let next = clear_played(&self.player.position);
        self.put_position(next, label, false);
    }

    /// The queue emptied, for a new one: the music stops.
    pub(super) fn clear_queue(&mut self) {
        self.player.radio = None;
        self.put_position(QueuePosition::default(), None, false);
    }

    /// Whether the music plays, as the interface's player says.
    pub(super) fn set_playing(&mut self, on: bool) {
        self.player.playing = on;
    }

    /// The loaded track plays (or the one loading, once it is in): no paused start is left.
    pub(super) fn resume_queue(&mut self) {
        self.player.cue = None;
        self.events.push(Patch::Player { act: PlayerAct::Play });
    }

    /// The current track loads paused (a frame that was to follow another plays by itself after all).
    pub(super) fn cue_current(&mut self) {
        self.player.cue = self.current().map(key_of);
    }

    /// The queue as another frame plays it (the landing page's phone follows its windows).
    pub(super) fn set_queue(&mut self, queue: Option<PlaybackQueue>, index: u32, repeat: Repeat) {
        let label = queue
            .as_ref()
            .filter(|queue| !queue.source_label.is_empty())
            .map(|queue| Text::plain(&queue.source_label));
        let queue = queue.map(|queue| PlaybackQueue {
            source_label: named(&label).into(),
            ..queue
        });
        self.player.repeat = repeat;
        self.player.radio = None;
        self.put_position(
            QueuePosition {
                queue,
                index: i64::from(index),
            },
            label,
            false,
        );
    }

    /// The queue kept before a reload, as far as its roots reopened: it plays from where it was.
    /// The music a tab kept before a reload (its text, as [`KeptPlayback`] wrote it, or as the page
    /// did before): the queue as far as its roots reopened, the current track where it was.
    pub(super) fn restore_playback(&mut self, saved: Option<&str>) {
        let Some(back) = parse_playback_state(saved) else {
            return;
        };
        let label = saved
            .and_then(|text| serde_json::from_str::<Value>(text).ok())
            .and_then(|value| serde_json::from_value::<Text>(value.get("label")?.clone()).ok())
            .or_else(|| (!back.queue.source_label.is_empty()).then(|| Text::plain(&back.queue.source_label)));
        let radio = saved
            .and_then(|text| serde_json::from_str::<Value>(text).ok())
            .and_then(|value| serde_json::from_value::<Radio>(value.get("radio")?.clone()).ok());
        let resume = Resume {
            at: back.position,
            play: back.playing,
        };
        self.restore_queue(back.queue, back.index as u32, label, resume);
        // Its radio goes on, its root open again.
        if self.player.position.queue.is_some() {
            self.player.radio = radio.filter(|radio| self.roots.iter().any(|root| root.id == radio.root));
        }
    }

    fn restore_queue(&mut self, queue: PlaybackQueue, index: u32, label: Option<Text>, resume: Resume) {
        let open: HashSet<String> = self.roots.iter().map(|root| root.id.clone()).collect();
        let saved = QueuePosition {
            queue: Some(PlaybackQueue {
                source_label: named(&label).into(),
                ..queue
            }),
            index: i64::from(index),
        };
        if let Some(back) = restore_queue(&saved, &open) {
            self.put_position(back, label, false);
            self.player.resume = self.current().map(|item| (key_of(item), resume));
        }
    }

    /// Tracks out of the queue (a closed root's, tracks deleted or taken off an iPod): if the
    /// current one goes, the next one left becomes current, playing if the music was.
    pub(super) fn drop_from_queue(&mut self, gone: impl Fn(&QueueItem) -> bool) {
        let dropped = drop_items(&self.player.position, gone);
        if dropped.position == self.player.position && !dropped.current_gone {
            return;
        }
        let label = self.player.label.clone();
        let paused = dropped.current_gone && !self.player.playing;
        self.put_position(dropped.position, label, paused);
    }

    /// Tracks of a root renamed: the queue keeps them under their new ids.
    pub(super) fn queue_renamed(&mut self, root: &str, renames: &[(String, String)]) {
        let Some(queue) = self.player.position.queue.as_mut() else {
            return;
        };
        for item in queue.items.iter_mut().filter(|item| item.root_id == root) {
            if let Some((_, to)) = renames.iter().find(|(from, _)| *from == item.track_id) {
                item.track_id = to.clone();
            }
        }
        let player = &mut self.player;
        let moved = |key: &str| {
            renames
                .iter()
                .find(|(from, _)| format!("{root}:{from}") == key)
                .map(|(_, to)| format!("{root}:{to}"))
        };
        if let Some(to) = player.cue.as_deref().and_then(moved) {
            player.cue = Some(to);
        }
        if let Some(to) = player.counted.as_deref().and_then(moved) {
            player.counted = Some(to);
        }
        if let Some((key, _)) = player.resume.as_mut()
            && let Some(to) = moved(key)
        {
            *key = to;
        }
    }

    /// The music as the tab keeps it now; none with no queue. A track still coming back after a
    /// reload is where, and as, it is coming back.
    pub(super) fn kept_playback(&self) -> Option<KeptPlayback> {
        let player = &self.player;
        let queue = player.position.queue.as_ref()?;
        let (position, playing) = match &player.resume {
            Some((_, resume)) => (resume.at, resume.play),
            None => (player.at, player.playing),
        };
        let plain = player
            .label
            .as_ref()
            .filter(|label| label.key == "{text}")
            .and_then(|label| label.params.get("text").cloned());
        Some(KeptPlayback {
            queue: PlaybackQueue {
                items: queue.items.clone(),
                source_label: plain.unwrap_or_default(),
            },
            index: player.position.index.max(0) as u32,
            position,
            playing,
            label: player.label.clone(),
            radio: player.radio.clone(),
        })
    }

    pub(super) fn queue_view(&self) -> QueueView {
        let player = &self.player;
        let total = self.total();
        let index = player.position.index;
        let queued = queued_count(&player.position) as i64;
        let next = next_index(index, total, &self.key_mode(), queued);
        let previous = previous_index(index, total, &self.key_mode());
        QueueView {
            queue: player.position.queue.as_ref().map(|queue| PlaybackQueue {
                items: queue.items.clone(),
                source_label: String::new(),
            }),
            label: player.label.clone(),
            index: index.max(0) as u32,
            repeat: player.repeat,
            upcoming: upcoming(index, total, &self.play_mode(), queued)
                .into_iter()
                .take(AHEAD)
                .map(|at| at as u32)
                .collect(),
            has_next: total > 0 && next != index,
            has_previous: total > 0 && previous != index,
            cue: player.cue.clone(),
            asking: player.asking,
            closing: player.closing.as_ref().map(|root| Closing {
                root: root.clone(),
                songs: self.queued_of(root) as u32,
                playing: self.current().is_some_and(|item| item.root_id == *root),
            }),
            resume: player.resume.as_ref().map(|(_, resume)| *resume),
            sound: player.sound,
        }
    }
}
