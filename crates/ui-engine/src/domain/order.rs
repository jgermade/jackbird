//! The order the queue plays in, with repeat and shuffle: which tracks come after the current one,
//! which one before it, and the shuffled order itself. Indices are the queue's. Once
//! `src/helpers/order.ts` (deleted in P4).

use serde::{Deserialize, Serialize};

/// Repeat: off, the whole queue, or this track.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum Repeat {
    /// Off.
    #[default]
    Off,
    /// The whole queue.
    All,
    /// This track.
    One,
}

/// How the queue plays.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct PlayMode {
    /// Repeat.
    pub repeat: Repeat,
    /// Shuffled.
    pub shuffle: bool,
    /// The shuffled order (indices; any number, checked by `is_order_of`).
    pub order: Vec<f64>,
}

/// Whether `order` is a shuffled order of a queue of `total`: each index once.
pub fn is_order_of(order: &[f64], total: i64) -> bool {
    if order.len() as i64 != total {
        return false;
    }
    let mut seen = std::collections::HashSet::new();
    order
        .iter()
        .all(|&index| index.fract() == 0.0 && index >= 0.0 && index < total as f64 && seen.insert(index as i64))
}

/// A shuffled order of a queue of `total`, `first` first (the track playing); `random` gives 0 to 1.
pub fn shuffled_order(total: i64, first: i64, mut random: impl FnMut() -> f64) -> Vec<i64> {
    let mut rest: Vec<i64> = (0..total.max(0)).filter(|&index| index != first).collect();
    for at in (1..rest.len()).rev() {
        let other = (random() * (at + 1) as f64).floor() as usize;
        rest.swap(at, other.min(at));
    }
    if first >= 0 && first < total {
        rest.insert(0, first);
    }
    rest
}

/// The order tracks are played in: the shuffled one, or the queue's own.
fn sequence(total: i64, mode: &PlayMode) -> Vec<i64> {
    if mode.shuffle && is_order_of(&mode.order, total) {
        mode.order.iter().map(|&index| index as i64).collect()
    } else {
        (0..total.max(0)).collect()
    }
}

/// The tracks after `index`, in the order they play: to the end, and round again from the start
/// with repeat on (each once, the current one last). Repeating one, none. The `queued` tracks
/// right after `index` play first, in their order; the rest after them.
pub fn upcoming(index: i64, total: i64, mode: &PlayMode, queued: i64) -> Vec<i64> {
    if total <= 0 || mode.repeat == Repeat::One {
        return Vec::new();
    }
    let first: Vec<i64> = (0..queued.min(total - index - 1).max(0))
        .map(|place| index + 1 + place)
        .collect();
    let order = sequence(total, mode);
    let at = order.iter().position(|&one| one == index);
    let after: Vec<i64> = order[at.map_or(0, |at| at + 1)..].to_vec();
    let rest = if mode.repeat == Repeat::All {
        let all: Vec<i64> = after
            .iter()
            .chain(&order[..at.map_or(0, |at| at + 1)])
            .copied()
            .collect();
        let last = all.len().saturating_sub(1);
        all.iter()
            .enumerate()
            .filter(|&(place, one)| {
                all.iter().position(|other| other == one) == Some(place) && (*one != index || place == last)
            })
            .map(|(_, &one)| one)
            .collect()
    } else {
        after
    };
    first
        .iter()
        .copied()
        .chain(rest.into_iter().filter(|one| !first.contains(one)))
        .collect()
}

/// The track after `index`: the same one past the end with repeat off.
pub fn next_index(index: i64, total: i64, mode: &PlayMode, queued: i64) -> i64 {
    if total <= 0 {
        return 0;
    }
    if mode.repeat == Repeat::One {
        return index;
    }
    upcoming(index, total, mode, queued).first().copied().unwrap_or(index)
}

/// The track before `index`: round to the last with repeat on; the same one at the start with it off.
pub fn previous_index(index: i64, total: i64, mode: &PlayMode) -> i64 {
    if total <= 0 {
        return 0;
    }
    let order = sequence(total, mode);
    match order.iter().position(|&one| one == index) {
        Some(at) if at > 0 => order[at - 1],
        _ if mode.repeat == Repeat::All => order.last().copied().unwrap_or(index),
        _ => index,
    }
}

/// The repeat key's turn: off, the whole queue, this track, off again.
pub fn next_repeat(repeat: Repeat) -> Repeat {
    match repeat {
        Repeat::Off => Repeat::All,
        Repeat::All => Repeat::One,
        Repeat::One => Repeat::Off,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As `order.test.ts` has it: a random source JSON cannot carry.
    #[test]
    fn a_shuffled_order_puts_the_first_first_and_every_index_once() {
        let mut seed = 0.37;
        let order = shuffled_order(6, 4, || {
            seed = (seed * 9301.0 + 0.49297) % 1.0;
            seed
        });
        assert_eq!(order[0], 4);
        assert!(is_order_of(&order.iter().map(|&one| one as f64).collect::<Vec<_>>(), 6));
        assert_eq!(shuffled_order(3, -1, || 0.0).len(), 3);
    }
}
