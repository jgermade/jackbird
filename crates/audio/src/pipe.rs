//! What lies between the decoder and the device: the samples decoded ahead, where each song in
//! them starts, how many frames the device has taken, and the last of them for the spectrum.
//!
//! The device's thread takes samples with [`Pipe::pull`]; the player's thread puts them with
//! [`Pipe::push`]. Both hold the lock only to copy.

use std::collections::VecDeque;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use crate::{DeviceSample, PcmFormat};

/// Frames of the mono mix kept for the spectrum.
pub const RECENT: usize = 8192;

/// How long the sound takes to go down to silence, or to come up from it, where it would be cut in the
/// middle of a wave (which clicks): paused, played again, moved to another place.
const FADE: Duration = Duration::from_millis(10);

/// A song's start in the pipe.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mark {
    /// The frame of the stream (counted from the output's opening) where it starts.
    pub at: u64,
    /// The song's number in the player.
    pub song: u64,
    /// The frame of the song it starts from (after a seek, not 0).
    pub from: u64,
}

struct State {
    format: PcmFormat,
    samples: VecDeque<i32>,
    /// Frames put in since the output opened.
    pushed: u64,
    /// Frames the device has taken since the output opened.
    pulled: u64,
    /// Songs that start further on, in order.
    marks: VecDeque<Mark>,
    /// The song the device is playing, and where.
    sounding: Mark,
    paused: bool,
    /// How far up the sound is, in frames of its fade: 0, silence; `fade`, whole, as it is.
    level: usize,
    /// The frames a fade takes, at this rate.
    fade: usize,
    /// Nothing has sounded since the start, the last [`Pipe::restart`] or the last fade to silence:
    /// paused, it stays silent, with nothing to fade.
    still: bool,
    /// The last time the device asked, it was given nothing but silence.
    quiet: bool,
    /// What sounded before a [`Pipe::restart`], going down: given before the rest.
    leaving: VecDeque<i32>,
    /// Songs that started sounding since the player last asked, in order.
    started: Vec<u64>,
    recent: Vec<f32>,
    recent_at: usize,
    /// When the device last took samples (or silence): a device that stops asking, as macOS's do
    /// when the machine sleeps, says nothing else.
    pulled_at: Instant,
}

/// The samples on their way to the device.
pub struct Pipe {
    state: Mutex<State>,
}

impl Pipe {
    /// An empty pipe for songs of `format`, starting with `first`.
    pub fn new(format: PcmFormat, first: Mark) -> Pipe {
        let fade = (f64::from(format.rate) * FADE.as_secs_f64()).round().max(1.0) as usize;
        Pipe {
            state: Mutex::new(State {
                format,
                samples: VecDeque::new(),
                pushed: first.at,
                pulled: first.at,
                marks: VecDeque::new(),
                sounding: first,
                paused: false,
                level: if first.from == 0 { fade } else { 0 },
                fade,
                still: true,
                quiet: true,
                leaving: VecDeque::new(),
                started: vec![first.song],
                recent: vec![0.0; RECENT],
                recent_at: 0,
                pulled_at: Instant::now(),
            }),
        }
    }

    /// How long since the device last asked for samples (paused, it still asks, for silence).
    pub fn since_pulled(&self) -> Duration {
        self.lock().pulled_at.elapsed()
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The format of what is in it.
    pub fn format(&self) -> PcmFormat {
        self.lock().format
    }

    /// Puts decoded samples at its end.
    pub fn push(&self, samples: &[i32]) {
        let mut state = self.lock();
        let channels = usize::from(state.format.channels);
        state.samples.extend(samples);
        state.pushed += (samples.len() / channels) as u64;
    }

    /// Says that the next samples put in are `song`'s, from its frame `from`.
    pub fn mark(&self, song: u64, from: u64) {
        let mut state = self.lock();
        let at = state.pushed;
        if at == state.pulled && state.samples.is_empty() {
            state.sounding = Mark { at, song, from };
            state.started.push(song);
        } else {
            state.marks.push_back(Mark { at, song, from });
        }
    }

    /// Takes away whatever was put in for songs after the one sounding (the next song changed).
    pub fn drop_ahead(&self) {
        let mut state = self.lock();
        if let Some(first) = state.marks.front().copied() {
            let channels = usize::from(state.format.channels);
            let keep = (first.at - state.pulled) as usize * channels;
            state.samples.truncate(keep);
            state.pushed = first.at;
            state.marks.clear();
        }
    }

    /// Empties it and starts again with `song` from its frame `from` (a seek). What was sounding goes
    /// down to silence first; from the middle of a song, the new sound comes up from it.
    pub fn restart(&self, song: u64, from: u64) {
        let mut state = self.lock();
        if !state.still {
            let channels = usize::from(state.format.channels);
            let count = state.level.min(state.samples.len() / channels) * channels;
            let (fade, mut level) = (state.fade, state.level);
            let mut leaving: Vec<i32> = state.samples.drain(..count).collect();
            for frame in leaving.chunks_exact_mut(channels) {
                level -= 1;
                scale(frame, level, fade);
            }
            state.leaving = leaving.into();
        }
        state.level = if from == 0 { state.fade } else { 0 };
        // Started where nothing sounded (paused, or stopped and the pipe kept): the spectrum's
        // samples are the last song's tail, not this one's start.
        if state.paused {
            state.recent.fill(0.0);
        }
        state.still = true;
        state.samples.clear();
        state.marks.clear();
        state.pushed = state.pulled;
        state.sounding = Mark {
            at: state.pulled,
            song,
            from,
        };
        state.started.push(song);
    }

    /// The songs that started sounding since the last call, in order.
    pub fn take_started(&self) -> Vec<u64> {
        std::mem::take(&mut self.lock().started)
    }

    /// Frames waiting to be taken.
    pub fn queued(&self) -> u64 {
        let state = self.lock();
        (state.samples.len() / usize::from(state.format.channels)) as u64
    }

    /// The song sounding and the frame of it the device has reached.
    pub fn position(&self) -> (u64, u64) {
        let state = self.lock();
        (
            state.sounding.song,
            state.sounding.from + (state.pulled - state.sounding.at),
        )
    }

    /// Whether the device is being given silence: what sounded is all gone to it, or nothing has.
    pub fn quiet(&self) -> bool {
        self.lock().quiet
    }

    /// Pauses (the sound goes down, then the device is given silence, and nothing is taken) or
    /// resumes (the sound comes up from where it was).
    pub fn set_paused(&self, paused: bool) {
        self.lock().paused = paused;
    }

    /// Whether it is paused.
    pub fn paused(&self) -> bool {
        self.lock().paused
    }

    /// Fills `out` (interleaved, whole frames) with the next samples, silence where there are none;
    /// returns the frames of music it took.
    pub fn pull(&self, out: &mut [i32]) -> usize {
        let mut state = self.lock();
        state.pulled_at = Instant::now();
        let channels = usize::from(state.format.channels);
        let wanted = out.len() / channels;
        // What sounded before a restart, going down.
        let mut taken = wanted.min(state.leaving.len() / channels);
        for (slot, sample) in out.iter_mut().zip(state.leaving.drain(..taken * channels)) {
            *slot = sample;
        }
        while taken < wanted {
            if state.paused && (state.still || state.level == 0) {
                state.still = true;
                break;
            }
            // Stop at the next song's start, to move the mark on there.
            let until_mark = state
                .marks
                .front()
                .map_or(u64::MAX, |mark| mark.at.saturating_sub(state.pulled));
            if until_mark == 0 {
                let mark = state.marks.pop_front().unwrap_or(state.sounding);
                state.sounding = mark;
                state.started.push(mark.song);
                continue;
            }
            let available = state.samples.len() / channels;
            let mut frames = (wanted - taken)
                .min(available)
                .min(until_mark.min(usize::MAX as u64) as usize);
            if state.paused {
                frames = frames.min(state.level);
            }
            if frames == 0 {
                // Run dry: there is nothing to fade.
                state.still = true;
                break;
            }
            let start = taken * channels;
            for (slot, sample) in out[start..start + frames * channels]
                .iter_mut()
                .zip(state.samples.drain(..frames * channels))
            {
                *slot = sample;
            }
            state.still = false;
            if state.paused || state.level < state.fade {
                for frame in out[start..start + frames * channels].chunks_exact_mut(channels) {
                    if state.paused {
                        state.level -= 1;
                    } else if state.level < state.fade {
                        state.level += 1;
                    } else {
                        break;
                    }
                    scale(frame, state.level, state.fade);
                }
            }
            state.pulled += frames as u64;
            taken += frames;
        }
        out[taken * channels..].fill(0);
        state.quiet = taken == 0;
        // The mono mix of what was taken, for the spectrum.
        let scale = 1.0 / (1u64 << (state.format.bits - 1)) as f32;
        for frame in out[..taken * channels].chunks_exact(channels) {
            let sum: f32 = frame.iter().map(|sample| *sample as f32).sum();
            let at = state.recent_at;
            state.recent[at] = sum * scale / channels as f32;
            state.recent_at = (at + 1) % RECENT;
        }
        // A song that starts exactly where the samples end becomes the one sounding.
        if let Some(mark) = state.marks.front().copied()
            && mark.at == state.pulled
        {
            state.marks.pop_front();
            state.sounding = mark;
            state.started.push(mark.song);
        }
        taken
    }

    /// The last `into.len()` frames of the mono mix the device took, oldest first.
    pub fn recent(&self, into: &mut [f32]) {
        let state = self.lock();
        let count = into.len().min(RECENT);
        let start = (state.recent_at + RECENT - count) % RECENT;
        for (index, slot) in into.iter_mut().take(count).enumerate() {
            *slot = state.recent[(start + index) % RECENT];
        }
    }
}

/// A frame at `level` of `fade`.
fn scale(frame: &mut [i32], level: usize, fade: usize) {
    for sample in frame {
        *sample = (i64::from(*sample) * level as i64 / fade as i64) as i32;
    }
}

/// Writes `samples` (right-aligned at `bits`) as the device's `sample` format into `bytes`
/// (native byte order), exactly when the format carries the depth, reduced when it does not.
pub fn to_device(samples: &[i32], bits: u32, sample: DeviceSample, bytes: &mut [u8]) {
    let width = sample.bytes();
    for (value, out) in samples.iter().zip(bytes.chunks_exact_mut(width)) {
        let value = *value;
        match sample {
            DeviceSample::I16 => {
                let narrow = if bits > 16 {
                    value >> (bits - 16)
                } else {
                    value << (16 - bits)
                };
                out.copy_from_slice(&(narrow as i16).to_ne_bytes());
            }
            DeviceSample::I24 => {
                let narrow = if bits > 24 {
                    value >> (bits - 24)
                } else {
                    value << (24 - bits)
                };
                out.copy_from_slice(&narrow.to_ne_bytes());
            }
            DeviceSample::I24High => {
                let narrow = if bits > 24 {
                    value >> (bits - 24)
                } else {
                    value << (24 - bits)
                };
                out.copy_from_slice(&(narrow << 8).to_ne_bytes());
            }
            DeviceSample::I24Packed => {
                let narrow = if bits > 24 {
                    value >> (bits - 24)
                } else {
                    value << (24 - bits)
                };
                out.copy_from_slice(&narrow.to_le_bytes()[..3]);
            }
            DeviceSample::I32 => {
                out.copy_from_slice(&(value << (32 - bits)).to_ne_bytes());
            }
            DeviceSample::F32 => {
                // Exact for up to 24 bits: a float's mantissa holds them.
                let float = value as f32 / (1u64 << (bits - 1)) as f32;
                out.copy_from_slice(&float.to_ne_bytes());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The loudest a frame is here, and the most one may differ from the next while it fades: the
    /// 480 frames of 10 ms at 48 kHz, with some room for the rounding.
    const LOUD: i32 = 4800;
    const STEP: i32 = LOUD / 480 + 1;

    /// A pipe of 48 kHz and one channel, with `frames` of one level: any cut is a step.
    fn loud(from: u64, frames: usize) -> Pipe {
        let format = PcmFormat {
            rate: 48_000,
            channels: 1,
            bits: 16,
        };
        let pipe = Pipe::new(format, Mark { at: 0, song: 1, from });
        pipe.push(&vec![LOUD; frames]);
        pipe
    }

    fn pulled(pipe: &Pipe, frames: usize) -> Vec<i32> {
        let mut out = vec![-1; frames];
        pipe.pull(&mut out);
        out
    }

    fn steps(samples: &[i32]) -> i32 {
        samples.windows(2).map(|two| (two[1] - two[0]).abs()).max().unwrap_or(0)
    }

    #[test]
    fn a_song_started_on_a_paused_pipe_leaves_the_spectrum_nothing_of_the_last() {
        let pipe = loud(0, 4000);
        pulled(&pipe, 2000);
        let mut recent = vec![0.0; 100];
        pipe.recent(&mut recent);
        assert!(recent.iter().all(|&sample| sample > 0.0), "what was heard is kept");
        pipe.set_paused(true);
        pulled(&pipe, 1000);
        pipe.restart(2, 0);
        pipe.recent(&mut recent);
        assert!(recent.iter().all(|&sample| sample == 0.0), "{recent:?}");
    }

    #[test]
    fn a_song_started_while_one_plays_keeps_what_was_just_heard() {
        let pipe = loud(0, 4000);
        pulled(&pipe, 2000);
        pipe.restart(2, 0);
        let mut recent = vec![0.0; 100];
        pipe.recent(&mut recent);
        assert!(recent.iter().all(|&sample| sample > 0.0));
    }

    #[test]
    fn paused_it_goes_down_to_silence_and_played_again_it_comes_up() {
        let pipe = loud(0, 4000);
        let mut heard = pulled(&pipe, 100);
        assert_eq!(heard, vec![LOUD; 100], "its start is as it is");
        pipe.set_paused(true);
        for _ in 0..7 {
            heard.extend(pulled(&pipe, 100));
        }
        assert_eq!(heard.last(), Some(&0));
        assert!(pipe.quiet());
        assert_eq!(pipe.position(), (1, 580), "what went down was played");
        pipe.set_paused(false);
        for _ in 0..7 {
            heard.extend(pulled(&pipe, 100));
        }
        assert_eq!(heard.last(), Some(&LOUD));
        assert!(steps(&heard) <= STEP, "{}", steps(&heard));
    }

    #[test]
    fn played_again_before_it_is_silent_it_comes_up_from_where_it_was() {
        let pipe = loud(0, 4000);
        let mut heard = pulled(&pipe, 100);
        for paused in [true, false, true, false] {
            pipe.set_paused(paused);
            heard.extend(pulled(&pipe, 150));
        }
        assert!(heard.iter().all(|sample| *sample > 0), "never silent");
        assert!(steps(&heard) <= STEP, "{}", steps(&heard));
    }

    #[test]
    fn paused_before_it_sounds_its_start_is_as_it_is() {
        let pipe = loud(0, 1000);
        pipe.set_paused(true);
        assert_eq!(pulled(&pipe, 100), vec![0; 100]);
        assert_eq!(pipe.position(), (1, 0));
        pipe.set_paused(false);
        assert_eq!(pulled(&pipe, 100), vec![LOUD; 100]);
    }

    #[test]
    fn moved_the_old_sound_goes_down_and_the_new_one_comes_up() {
        let pipe = loud(0, 4000);
        let mut heard = pulled(&pipe, 100);
        pipe.restart(1, 2000);
        pipe.push(&vec![LOUD; 2000]);
        heard.extend(pulled(&pipe, 300));
        assert_eq!(pipe.position(), (1, 2000), "the old sound is not the new one's time");
        heard.extend(pulled(&pipe, 700));
        assert_eq!(heard.last(), Some(&LOUD));
        assert!(steps(&heard) <= STEP, "{}", steps(&heard));
        assert_eq!(pipe.position(), (1, 2520));
    }

    #[test]
    fn another_song_from_its_start_is_as_it_is_once_the_old_one_is_silent() {
        let pipe = loud(0, 4000);
        pulled(&pipe, 100);
        pipe.restart(2, 0);
        pipe.push(&vec![LOUD; 1000]);
        let down = pulled(&pipe, 480);
        assert_eq!(down.last(), Some(&0));
        assert!(steps(&down) <= STEP);
        assert_eq!(pulled(&pipe, 100), vec![LOUD; 100]);
    }

    #[test]
    fn paused_and_moved_it_is_silent_until_it_plays() {
        let pipe = loud(0, 4000);
        pulled(&pipe, 100);
        pipe.set_paused(true);
        pulled(&pipe, 600);
        pipe.restart(1, 2000);
        pipe.set_paused(true);
        pipe.push(&vec![LOUD; 1000]);
        assert_eq!(pulled(&pipe, 100), vec![0; 100]);
        assert_eq!(pipe.position(), (1, 2000));
    }
}
