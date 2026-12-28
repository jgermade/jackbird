//! The shared queue's rules (Q1 of `ROADMAP/2026-12-24/shared-queue.md`), with no I/O: its songs,
//! who may do what (its creator's choice), where a song added goes (the limit of songs in a row by
//! one person), and its clock (which song plays, since when, paused or not). `queue_api.rs` keeps
//! it, serves it and tells each change.
//!
//! The first song of `songs` is the one playing (or paused); the rest are to come. A song that
//! ends is dropped, and the next starts when it ended, by the service's clock, not when the
//! service noticed: the queue keeps its time however late it is looked at.

use serde::{Deserialize, Serialize};

/// Who may do something that touches everyone, as the queue's creator chose.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Who {
    /// Anyone on the instance.
    Anyone,
    /// The queue's creator alone.
    Creator,
    /// No one, its creator included.
    Nobody,
}

/// What the creator lets others do.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Permissions {
    /// Adding songs.
    pub add: Who,
    /// Removing or moving one's own songs.
    pub own: Who,
    /// Removing or moving others' songs.
    pub others: Who,
    /// Skipping to the next song.
    pub skip: Who,
    /// Pausing and going on, for everyone.
    pub pause: Who,
}

impl Default for Permissions {
    /// The proposals marked when a queue is made.
    fn default() -> Self {
        Permissions {
            add: Who::Anyone,
            own: Who::Anyone,
            others: Who::Creator,
            skip: Who::Creator,
            pause: Who::Nobody,
        }
    }
}

/// The limit of songs in a row by one person marked when a queue is made.
pub const DEFAULT_IN_A_ROW: u32 = 3;

/// A song of the queue.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    /// Its id in the queue (a song can be in it twice).
    pub id: u64,
    /// The library's place of the song (`@shelf/…`).
    pub path: String,
    /// Its title, as it was when added.
    pub title: String,
    /// Its artist, as it was when added.
    pub artist: String,
    /// Its length, in milliseconds.
    pub length_ms: u64,
    /// Who added it.
    pub by: i64,
    /// When, in milliseconds since 1970.
    pub added: u64,
}

/// The queue.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Queue {
    /// Who made it.
    pub creator: i64,
    /// What it lets others do.
    pub permissions: Permissions,
    /// The most songs in a row by one person before another's go in between; none: no limit.
    pub in_a_row: Option<u32>,
    /// The song playing first, then those to come.
    pub songs: Vec<Item>,
    /// When the first song started, by the service's clock (ms since 1970); moved on by a pause.
    pub started: u64,
    /// When it was paused; none: it plays.
    pub paused: Option<u64>,
    /// One more on each change made by someone (not on a song ending).
    pub version: u64,
    /// The next item's id.
    pub next_id: u64,
}

/// Why something was refused.
#[derive(Debug, PartialEq, Eq)]
pub enum Refused {
    /// Its creator does not let this person do it.
    NotAllowed,
    /// The item is not in the queue.
    NotFound,
    /// It was asked of another version than the queue's.
    Stale,
}

impl Queue {
    /// A new queue, empty.
    pub fn new(creator: i64, permissions: Permissions, in_a_row: Option<u32>) -> Queue {
        Queue {
            creator,
            permissions,
            in_a_row: in_a_row.filter(|n| *n > 0),
            songs: Vec::new(),
            started: 0,
            paused: None,
            version: 1,
            next_id: 1,
        }
    }

    /// Whether `person` may do what `who` allows.
    pub fn may(&self, who: Who, person: i64) -> bool {
        match who {
            Who::Anyone => true,
            Who::Creator => person == self.creator,
            Who::Nobody => false,
        }
    }

    fn allowed(&self, who: Who, person: i64) -> Result<(), Refused> {
        if self.may(who, person) {
            Ok(())
        } else {
            Err(Refused::NotAllowed)
        }
    }

    fn checked(&self, version: u64) -> Result<(), Refused> {
        if version == self.version {
            Ok(())
        } else {
            Err(Refused::Stale)
        }
    }

    fn position(&self, id: u64) -> Result<usize, Refused> {
        self.songs
            .iter()
            .position(|item| item.id == id)
            .ok_or(Refused::NotFound)
    }

    /// Whether `person` may remove or move `item`: theirs, or another's.
    fn may_touch(&self, item: &Item, person: i64) -> bool {
        self.may(
            if item.by == person {
                self.permissions.own
            } else {
                self.permissions.others
            },
            person,
        )
    }

    /// Drops the songs that ended by `now`, each next one starting when the one before ended.
    /// Gives whether the song playing changed.
    pub fn advance(&mut self, now: u64) -> bool {
        if self.paused.is_some() {
            return false;
        }
        let mut changed = false;
        while let Some(first) = self.songs.first() {
            let ends = self.started + first.length_ms;
            if ends > now {
                break;
            }
            self.songs.remove(0);
            self.started = ends;
            changed = true;
        }
        changed
    }

    /// When the song playing ends, by the service's clock; none when nothing plays.
    pub fn ends(&self) -> Option<u64> {
        if self.paused.is_some() {
            return None;
        }
        self.songs.first().map(|first| self.started + first.length_ms)
    }

    /// Where a song `by` adds goes: at the end, unless another person's run of songs in a row is
    /// past the limit; then just after the last that fits of the first such run.
    pub fn place_for(&self, by: i64) -> usize {
        let Some(limit) = self.in_a_row else {
            return self.songs.len();
        };
        let mut at = 0;
        while at < self.songs.len() {
            let owner = self.songs[at].by;
            let run = self.songs[at..].iter().take_while(|item| item.by == owner).count();
            if owner != by && run > limit as usize {
                return at + limit as usize;
            }
            at += run;
        }
        self.songs.len()
    }

    /// Adds a song (`item`'s id is given here), where [`Queue::place_for`] says; a queue that was
    /// empty starts playing it at `now`. Gives its id.
    pub fn add(&mut self, mut item: Item, version: u64, now: u64) -> Result<u64, Refused> {
        self.checked(version)?;
        self.allowed(self.permissions.add, item.by)?;
        self.advance(now);
        item.id = self.next_id;
        self.next_id += 1;
        let at = self.place_for(item.by);
        if self.songs.is_empty() {
            self.started = now;
            if self.paused.is_some() {
                self.paused = Some(now);
            }
        }
        // Never before the song playing.
        let at = if self.songs.is_empty() { 0 } else { at.max(1) };
        self.songs.insert(at, item);
        self.version += 1;
        Ok(self.songs[at].id)
    }

    /// Removes a song; the one playing goes on to the next at `now`.
    pub fn remove(&mut self, id: u64, person: i64, version: u64, now: u64) -> Result<(), Refused> {
        self.checked(version)?;
        self.advance(now);
        let at = self.position(id)?;
        if !self.may_touch(&self.songs[at], person) {
            return Err(Refused::NotAllowed);
        }
        self.songs.remove(at);
        if at == 0 {
            self.restart(now);
        }
        self.version += 1;
        Ok(())
    }

    /// Moves a song to just after `after` (none: first of those to come). The song playing does
    /// not move, nor does anything go before it.
    pub fn move_after(
        &mut self,
        id: u64,
        after: Option<u64>,
        person: i64,
        version: u64,
        now: u64,
    ) -> Result<(), Refused> {
        self.checked(version)?;
        self.advance(now);
        let from = self.position(id)?;
        if from == 0 {
            return Err(Refused::NotAllowed);
        }
        if !self.may_touch(&self.songs[from], person) {
            return Err(Refused::NotAllowed);
        }
        if after == Some(id) {
            return Ok(());
        }
        let item = self.songs.remove(from);
        let to = match after {
            None => 1,
            Some(after) => match self.position(after) {
                Ok(at) => at + 1,
                Err(refused) => {
                    self.songs.insert(from, item);
                    return Err(refused);
                }
            },
        };
        self.songs.insert(to.max(1), item);
        self.version += 1;
        Ok(())
    }

    /// Skips the song playing: the next starts at `now`.
    pub fn skip(&mut self, person: i64, version: u64, now: u64) -> Result<(), Refused> {
        self.checked(version)?;
        self.allowed(self.permissions.skip, person)?;
        self.advance(now);
        if self.songs.is_empty() {
            return Err(Refused::NotFound);
        }
        self.songs.remove(0);
        self.restart(now);
        self.version += 1;
        Ok(())
    }

    /// Pauses (`true`) or goes on, for everyone.
    pub fn pause(&mut self, pause: bool, person: i64, version: u64, now: u64) -> Result<(), Refused> {
        self.checked(version)?;
        self.allowed(self.permissions.pause, person)?;
        self.advance(now);
        match (pause, self.paused) {
            (true, None) => self.paused = Some(now),
            (false, Some(at)) => {
                self.started += now.saturating_sub(at);
                self.paused = None;
            }
            _ => return Ok(()),
        }
        self.version += 1;
        Ok(())
    }

    /// Its creator changes what others may do, and the limit of songs in a row.
    pub fn settle(
        &mut self,
        permissions: Permissions,
        in_a_row: Option<u32>,
        person: i64,
        version: u64,
    ) -> Result<(), Refused> {
        self.checked(version)?;
        if person != self.creator {
            return Err(Refused::NotAllowed);
        }
        self.permissions = permissions;
        self.in_a_row = in_a_row.filter(|n| *n > 0);
        self.version += 1;
        Ok(())
    }

    /// Its creator empties it.
    pub fn clear(&mut self, person: i64, version: u64) -> Result<(), Refused> {
        self.checked(version)?;
        if person != self.creator {
            return Err(Refused::NotAllowed);
        }
        self.songs.clear();
        self.paused = None;
        self.version += 1;
        Ok(())
    }

    /// The song now first starts at `now` (kept paused, from its start, when paused).
    fn restart(&mut self, now: u64) {
        self.started = now;
        if self.paused.is_some() {
            self.paused = Some(now);
        }
    }

    /// Where the song playing is at `now`, in milliseconds.
    pub fn position_at(&self, now: u64) -> u64 {
        let Some(first) = self.songs.first() else {
            return 0;
        };
        self.paused
            .unwrap_or(now)
            .saturating_sub(self.started)
            .min(first.length_ms)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ANA: i64 = 1;
    const LUIS: i64 = 2;
    const EVA: i64 = 3;

    fn item(by: i64, length_ms: u64) -> Item {
        Item {
            id: 0,
            path: "@1/a.mp3".into(),
            title: String::new(),
            artist: String::new(),
            length_ms,
            by,
            added: 0,
        }
    }

    /// A queue by Ana with a limit of 3, and songs added in this order, of a minute each, at 0.
    fn made(adders: &[i64]) -> Queue {
        let mut queue = Queue::new(ANA, Permissions::default(), Some(3));
        for by in adders {
            queue.add(item(*by, 60_000), queue.version, 0).unwrap();
        }
        queue
    }

    fn who(queue: &Queue) -> String {
        queue
            .songs
            .iter()
            .map(|item| match item.by {
                ANA => 'A',
                LUIS => 'L',
                _ => 'E',
            })
            .collect()
    }

    #[test]
    fn another_persons_song_goes_after_the_last_that_fits_of_a_run_past_the_limit() {
        // The owner's example: Ana adds five, Luis one, then Eva one.
        let mut queue = made(&[ANA, ANA, ANA, ANA, ANA]);
        assert_eq!(who(&queue), "AAAAA");
        queue.add(item(LUIS, 1), queue.version, 0).unwrap();
        assert_eq!(who(&queue), "AAALAA");
        queue.add(item(EVA, 1), queue.version, 0).unwrap();
        assert_eq!(who(&queue), "AAALAAE");
        // One's own songs always go at the end, whatever the runs.
        let mut queue = queue_of_runs();
        queue.add(item(ANA, 1), queue.version, 0).unwrap();
        assert_eq!(who(&queue), "AAAAAA");
        // A run of exactly the limit is not past it.
        let mut queue = made(&[ANA, ANA, ANA]);
        queue.add(item(LUIS, 1), queue.version, 0).unwrap();
        assert_eq!(who(&queue), "AAAL");
        // Ana's song after Luis's four went in after his third already.
        let mut queue = made(&[LUIS, LUIS, LUIS, LUIS, ANA]);
        assert_eq!(who(&queue), "LLLAL");
        queue.add(item(EVA, 1), queue.version, 0).unwrap();
        assert_eq!(who(&queue), "LLLALE");
        // The first run past it, not a later one (runs left long by songs moved by hand); with
        // no limit, the end.
        let mut queue = made(&[]);
        for by in [LUIS, LUIS, LUIS, LUIS, ANA, ANA, ANA, ANA] {
            queue.songs.push(item(by, 1));
        }
        queue.add(item(EVA, 1), queue.version, 0).unwrap();
        assert_eq!(who(&queue), "LLLELAAAA");
        let mut queue = Queue::new(ANA, Permissions::default(), None);
        for by in [ANA, ANA, ANA, ANA, LUIS] {
            queue.add(item(by, 1), queue.version, 0).unwrap();
        }
        assert_eq!(who(&queue), "AAAAL");
    }

    fn queue_of_runs() -> Queue {
        made(&[ANA, ANA, ANA, ANA, ANA])
    }

    #[test]
    fn the_run_counts_the_song_playing_and_nothing_goes_before_it() {
        let mut queue = made(&[ANA, ANA, ANA, ANA]);
        // A minute and a half later: the first ended; the second plays; three of Ana's left.
        queue.add(item(LUIS, 1), queue.version, 90_000).unwrap();
        assert_eq!(who(&queue), "AAAL");
        let mut queue = Queue::new(ANA, Permissions::default(), Some(1));
        queue.add(item(ANA, 60_000), 1, 0).unwrap();
        queue.add(item(ANA, 60_000), 2, 0).unwrap();
        queue.add(item(LUIS, 60_000), 3, 0).unwrap();
        assert_eq!(who(&queue), "ALA");
    }

    #[test]
    fn the_clock_moves_on_by_the_songs_lengths_however_late_it_is_looked_at() {
        let mut queue = made(&[ANA, LUIS, EVA]);
        assert_eq!(queue.ends(), Some(60_000));
        assert!(!queue.advance(59_999));
        assert_eq!(queue.position_at(30_000), 30_000);
        // Looked at long after two songs ended: the third started at 120 s, not now.
        assert!(queue.advance(150_000));
        assert_eq!((who(&queue), queue.started), ("E".into(), 120_000));
        assert_eq!(queue.position_at(150_000), 30_000);
        assert!(queue.advance(500_000));
        assert!(queue.songs.is_empty() && queue.ends().is_none());
        // A song added to an empty queue starts when it is added.
        queue.add(item(ANA, 60_000), queue.version, 600_000).unwrap();
        assert_eq!((queue.started, queue.ends()), (600_000, Some(660_000)));
        // The clock is no one's change.
        let version = queue.version;
        queue.advance(700_000);
        assert_eq!(queue.version, version);
    }

    #[test]
    fn pausing_holds_the_clock_and_going_on_moves_it() {
        let mut queue = Queue::new(
            ANA,
            Permissions {
                pause: Who::Anyone,
                ..Permissions::default()
            },
            None,
        );
        queue.add(item(ANA, 60_000), 1, 0).unwrap();
        queue.pause(true, LUIS, 2, 10_000).unwrap();
        assert_eq!((queue.position_at(50_000), queue.ends()), (10_000, None));
        assert!(!queue.advance(1_000_000));
        queue.pause(false, LUIS, 3, 100_000).unwrap();
        assert_eq!((queue.position_at(100_000), queue.ends()), (10_000, Some(150_000)));
        // Pausing what plays already, or going on with what plays: nothing changes.
        let version = queue.version;
        queue.pause(false, LUIS, version, 100_000).unwrap();
        assert_eq!(queue.version, version);
    }

    #[test]
    fn each_action_asks_for_its_permission() {
        let mut queue = made(&[ANA, LUIS, LUIS]);
        let (first, luis) = (queue.songs[0].id, queue.songs[1].id);
        let v = queue.version;
        // The proposals: pausing nobody's, skipping and others' songs the creator's.
        assert_eq!(queue.pause(true, ANA, v, 0), Err(Refused::NotAllowed));
        assert_eq!(queue.skip(LUIS, v, 0), Err(Refused::NotAllowed));
        assert_eq!(queue.remove(first, LUIS, v, 0), Err(Refused::NotAllowed));
        assert_eq!(queue.move_after(luis, None, EVA, v, 0), Err(Refused::NotAllowed));
        // One's own, anyone's; the creator, others'.
        assert_eq!(queue.move_after(luis, Some(queue.songs[2].id), LUIS, v, 0), Ok(()));
        assert_eq!(queue.remove(luis, ANA, v + 1, 0), Ok(()));
        assert_eq!(queue.skip(ANA, v + 2, 1_000), Ok(()));
        assert_eq!((who(&queue), queue.started), ("L".into(), 1_000));
        // Adding, when the creator says nobody.
        let mut closed = Queue::new(
            ANA,
            Permissions {
                add: Who::Nobody,
                ..Permissions::default()
            },
            None,
        );
        assert_eq!(closed.add(item(ANA, 1), 1, 0), Err(Refused::NotAllowed));
        // The settings and emptying it: its creator alone.
        let v = queue.version;
        assert_eq!(
            queue.settle(Permissions::default(), None, LUIS, v),
            Err(Refused::NotAllowed)
        );
        assert_eq!(queue.clear(LUIS, v), Err(Refused::NotAllowed));
        assert_eq!(
            queue.settle(
                Permissions {
                    pause: Who::Anyone,
                    ..Permissions::default()
                },
                Some(0),
                ANA,
                v
            ),
            Ok(())
        );
        assert_eq!(queue.in_a_row, None);
        assert_eq!(queue.pause(true, EVA, v + 1, 2_000), Ok(()));
        assert_eq!(queue.clear(ANA, v + 2), Ok(()));
        assert!(queue.songs.is_empty() && queue.paused.is_none());
    }

    #[test]
    fn a_change_asked_of_another_version_is_refused() {
        let mut queue = made(&[ANA, ANA]);
        let old = queue.version - 1;
        assert_eq!(queue.add(item(LUIS, 1), old, 0), Err(Refused::Stale));
        assert_eq!(queue.remove(queue.songs[1].id, ANA, old, 0), Err(Refused::Stale));
        assert_eq!(queue.remove(99, ANA, queue.version, 0), Err(Refused::NotFound));
    }

    #[test]
    fn moving_keeps_the_song_playing_first() {
        let mut queue = made(&[ANA, ANA, ANA, ANA]);
        let ids: Vec<u64> = queue.songs.iter().map(|item| item.id).collect();
        let v = queue.version;
        assert_eq!(queue.move_after(ids[0], None, ANA, v, 0), Err(Refused::NotAllowed));
        queue.move_after(ids[3], None, ANA, v, 0).unwrap();
        assert_eq!(
            queue.songs.iter().map(|item| item.id).collect::<Vec<_>>(),
            [ids[0], ids[3], ids[1], ids[2]]
        );
        queue.move_after(ids[3], Some(ids[2]), ANA, v + 1, 0).unwrap();
        assert_eq!(queue.songs.iter().map(|item| item.id).collect::<Vec<_>>(), ids);
        assert_eq!(
            queue.move_after(ids[1], Some(99), ANA, v + 2, 0),
            Err(Refused::NotFound)
        );
        assert_eq!(queue.songs.iter().map(|item| item.id).collect::<Vec<_>>(), ids);
        // Removing the song playing: the next starts now.
        queue.remove(ids[0], ANA, v + 2, 5_000).unwrap();
        assert_eq!((queue.songs[0].id, queue.started), (ids[1], 5_000));
    }

    #[test]
    fn the_position_is_within_the_song_playing_and_none_without_one() {
        let mut queue = made(&[]);
        assert_eq!(queue.position_at(1_000_000), 0);
        queue.songs.push(item(ANA, 10_000));
        queue.started = 1_000;
        assert_eq!(queue.position_at(4_000), 3_000);
        assert_eq!(queue.position_at(99_000), 10_000);
    }
}
