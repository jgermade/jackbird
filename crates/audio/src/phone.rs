//! An Android phone's output (M0, RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, 2026-12-07
//! 22:40): jackbird's own player to the phone through AAudio (`jackbird-aaudio`), bit-perfect to a
//! USB DAC when Android's mixer takes the song's format.
//!
//! - **Before each opening** the output asks its embedder (the app, which asks Android in Kotlin:
//!   `AudioManager.setPreferredMixerAttributes`) for the USB DAC's mixer in one of the formats that
//!   carry the song as it is, best first ([`bit_perfect_samples`]). Android answers with the one it
//!   took, or none ([`MixerAnswer`]).
//! - **Taken**: the stream opens in that format at the song's rate and channels, on the DAC:
//!   bit-perfect.
//! - **Not taken** (no DAC, Android before 14, the setting off, a format the DAC does not offer):
//!   it opens through Android's mixer, in a format that carries the song's depth
//!   ([`mixed_sample`]). Android converts the rate itself, so the song is never converted here.
//! - **The volume**: while bit-perfect, Android applies none, so the output applies the phone's as
//!   its embedder tells it ([`Gain`]), ramped across a buffer when it changes ([`Ramp`]). At the
//!   top step the gain is 1, and the samples go untouched.
//! - **Dropped as it starts**: Android drops a stream opened while it changes the DAC's mixer. It
//!   is opened again at once ([`until_held`]); if none holds, the song goes through Android's mixer.
//! - **A DAC that does not answer** (hung, as a HiBy FC3 at the change from 44.1 kHz to another
//!   rate) takes the samples, late, as if it played them. How long it takes to ask for more than its
//!   buffer tells ([`plays`], [`unanswered`]). It is woken by opening it at another rate for a moment
//!   ([`waking_rate`]); if that does not do, the route says it is silent.
//!
//! What is pure (the formats asked for, the sample through the mixer, the route said, the gain
//! applied) is built everywhere and tested; the stream is Android's alone, behind the `aaudio`
//! feature ([`PhoneOutput`]).

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::time::Duration;

use crate::{DeviceSample, Fidelity, Mode, PcmFormat, Route};

/// What Android's mixer is asked for, and answers (the app's side, in Kotlin).
pub trait Mixer: Send + Sync {
    /// Asks for a USB DAC's mixer in the first of `samples` it offers bit-perfect at `rate` and
    /// `channels`; with none (empty), Android's own mixer again.
    fn prepare(&self, rate: u32, channels: u16, samples: &[DeviceSample]) -> MixerAnswer;
}

/// Android's answer to [`Mixer::prepare`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MixerAnswer {
    /// The format the DAC's mixer took, bit-perfect; none: through Android's mixer.
    pub taken: Option<DeviceSample>,
    /// The device's name: the USB DAC's, or "Android" for the phone's own output.
    pub device: String,
    /// The DAC's id, to open the stream on (`AudioDeviceInfo.getId()`); none: where Android
    /// routes media.
    pub device_id: Option<i32>,
    /// Whether a USB DAC is connected.
    pub usb: bool,
}

/// The formats a song of `bits` reaches a DAC in unchanged, best first: 16-bit integers for a song
/// of up to 16 bits, then 32-bit integers, then 24-bit packed (for a DAC that offers no 32), then
/// float (exact for up to 24 bits). A song of more than 24 bits goes in 32-bit integers alone.
///
/// 32-bit before 24-bit packed, as Media3's way writes a 24-bit song (2026-12-08, the owner's
/// phone): the HiBy FC3 took 24-bit packed and was silent, or noisy and stopping, where the FiiO
/// KA11, the Shanling UA1 II and the SNOWSKY MAGE played it; all four offer 32 bits.
pub fn bit_perfect_samples(bits: u32) -> Vec<DeviceSample> {
    if bits <= 16 {
        vec![
            DeviceSample::I16,
            DeviceSample::I32,
            DeviceSample::I24Packed,
            DeviceSample::F32,
        ]
    } else if bits <= 24 {
        vec![DeviceSample::I32, DeviceSample::I24Packed, DeviceSample::F32]
    } else {
        vec![DeviceSample::I32]
    }
}

/// The format a song of `bits` goes to Android's mixer in: 16-bit integers for a song of up to 16,
/// float (which carries up to 24) for the others. Both are AAudio's on every Android it runs on.
pub fn mixed_sample(bits: u32) -> DeviceSample {
    if bits <= 16 {
        DeviceSample::I16
    } else {
        DeviceSample::F32
    }
}

/// How a song of `format` reaches the device, written in `sample`, after Android's `answer`.
pub fn route_of(format: PcmFormat, answer: &MixerAnswer, sample: DeviceSample) -> Route {
    let device = if answer.device.is_empty() {
        "Android".to_string()
    } else {
        answer.device.clone()
    };
    if answer.taken == Some(sample) {
        return Route {
            device,
            mode: Mode::Exclusive,
            rate: format.rate,
            sample,
            fidelity: Fidelity::BitPerfect,
            dac: answer.usb,
            silent: false,
        };
    }
    Route {
        device,
        mode: Mode::Shared,
        rate: format.rate,
        sample,
        fidelity: if sample.carries(format.bits) {
            Fidelity::Mixer
        } else {
            Fidelity::Converted
        },
        dac: answer.usb,
        silent: false,
    }
}

/// Whether a USB DAC that took `starting` to play what it is given seems not to answer. Android waits
/// for it a little over 2 s, then goes on as if it played: 2.3 s each time on a HiBy FC3 hung, and
/// 0.5 s at most on the DACs that answered (2026-12-13).
pub fn unanswered(starting: Duration) -> bool {
    starting >= Duration::from_millis(1500)
}

/// Whether a stream that asked for `asked` frames is being played: more than fill its buffer of
/// `capacity`, twice over. Android may say that a stream started while it still waits for the DAC: the
/// buffer is filled then, and nothing more is asked for until the DAC is opened.
pub fn plays(asked: u64, capacity: i32) -> bool {
    asked > 2 * u64::try_from(capacity).unwrap_or(0)
}

/// The phone's media volume as a gain from 0 to 1, shared between the app, which sets it as it
/// changes, and the output's stream, which applies it while bit-perfect.
#[derive(Clone, Debug)]
pub struct Gain(Arc<AtomicU32>);

impl Default for Gain {
    fn default() -> Self {
        Gain(Arc::new(AtomicU32::new(1f32.to_bits())))
    }
}

impl Gain {
    /// At its top: 1, the samples untouched.
    pub fn new() -> Gain {
        Gain::default()
    }

    /// Sets it, kept within 0 and 1 (a value that is not a number is silence).
    pub fn set(&self, gain: f32) {
        let gain = if gain.is_nan() { 0.0 } else { gain.clamp(0.0, 1.0) };
        self.0.store(gain.to_bits(), Ordering::Relaxed);
    }

    /// What it is now.
    pub fn get(&self) -> f32 {
        f32::from_bits(self.0.load(Ordering::Relaxed))
    }
}

/// The gain applied to a stream's samples, buffer after buffer: a change is ramped across the
/// next buffer from the last one's, so a step of the volume does not click.
#[derive(Clone, Copy, Debug, Default)]
pub struct Ramp {
    /// The gain the last buffer ended at; none before the first.
    applied: Option<f32>,
}

impl Ramp {
    /// `samples` (interleaved over `channels`) times `gain`, ramped from the last buffer's. At a
    /// gain of 1 held through the buffer, nothing is touched.
    pub fn apply(&mut self, samples: &mut [i32], channels: u16, gain: f32) {
        let from = self.applied.unwrap_or(gain);
        self.applied = Some(gain);
        if from == 1.0 && gain == 1.0 {
            return;
        }
        let channels = usize::from(channels.max(1));
        let frames = samples.len() / channels;
        let last = frames.saturating_sub(1).max(1) as f64;
        let (from, to) = (f64::from(from), f64::from(gain));
        for (frame, values) in samples.chunks_mut(channels).enumerate() {
            let at = if from == to {
                to
            } else {
                from + (to - from) * (frame as f64 / last).min(1.0)
            };
            for value in values {
                *value = (f64::from(*value) * at).round() as i32;
            }
        }
    }
}

/// The gaps in the music while a stream plays: the times the pipe ran dry in the middle of it (the
/// decoder or the download late), and the frames of silence given for them. Shared between the
/// stream's thread, which counts them ([`Dry`]), and the one that logs them.
#[derive(Debug, Default)]
pub struct Gaps {
    count: AtomicU64,
    frames: AtomicU64,
}

impl Gaps {
    /// How many there were.
    pub fn count(&self) -> u64 {
        self.count.load(Ordering::Relaxed)
    }

    /// The frames of silence given for them.
    pub fn frames(&self) -> u64 {
        self.frames.load(Ordering::Relaxed)
    }
}

/// Counts the gaps as a stream's buffers are filled. A song's end with nothing after it is not
/// one (no music comes back), nor is a pause.
#[derive(Clone, Copy, Debug, Default)]
pub struct Dry {
    /// Whether music was given since the stream opened.
    heard: bool,
    /// Frames of silence given since the music stopped.
    silent: u64,
}

impl Dry {
    /// A buffer of `frames` filled with `taken` frames of music; `paused`: none was asked for.
    pub fn filled(&mut self, frames: usize, taken: usize, paused: bool, gaps: &Gaps) {
        if paused {
            self.silent = 0;
            return;
        }
        if taken > 0 {
            if self.heard && self.silent > 0 {
                gaps.count.fetch_add(1, Ordering::Relaxed);
                gaps.frames.fetch_add(self.silent, Ordering::Relaxed);
            }
            self.heard = true;
            self.silent = 0;
        }
        if self.heard && taken < frames {
            self.silent += (frames - taken) as u64;
        }
    }
}

/// The rate to open a DAC at for a moment when it does not answer at `rate`: 44.1 kHz. A HiBy FC3 hung
/// about half the times it went from 44.1 kHz to 48, 96 or 192, and answered again at 44.1 kHz each
/// time, and at no other rate (2026-12-13). None for a rate of 44.1 kHz's own, which never hung.
pub fn waking_rate(rate: u32) -> Option<u32> {
    (!rate.is_multiple_of(44_100)).then_some(44_100)
}

/// Opens a stream with `open` until one holds, as `holds` says (`Err`: why it was dropped), at most
/// `tries` times: the stream, or why the last one was dropped. `dropped` is one dropped already.
///
/// Android drops a stream opened while it changes a USB DAC's mixer to the song's format, and
/// changes it back as soon as nothing is on it: closing the dropped stream first would have the
/// next one dropped too. So each is closed once the next is opened (2026-12-13), or when the next
/// does not open beside it; one that does not open by itself ends it.
pub fn until_held<S>(
    tries: u32,
    mut dropped: Option<S>,
    mut open: impl FnMut() -> Result<S, String>,
    mut holds: impl FnMut(&S) -> Result<(), String>,
) -> Result<S, String> {
    let mut why = "never opened".to_string();
    for _ in 0..tries {
        let stream = match open() {
            Err(_) if dropped.is_some() => {
                dropped = None;
                open()?
            }
            opened => opened?,
        };
        drop(dropped.take());
        match holds(&stream) {
            Ok(()) => return Ok(stream),
            Err(message) => {
                why = message;
                dropped = Some(stream);
            }
        }
    }
    Err(format!("dropped as it started, {tries} times: {why}"))
}

#[cfg(all(feature = "aaudio", target_os = "android"))]
pub use android::PhoneOutput;

#[cfg(all(feature = "aaudio", target_os = "android"))]
mod android {
    //! The stream: AAudio's, opened on a thread of its own, which keeps it until told to stop.

    use std::cell::Cell;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
    use std::thread::JoinHandle;
    use std::time::{Duration, Instant};

    use jackbird_aaudio::{Config, Sample, Stream};

    use super::{
        Dry, Gain, Gaps, Mixer, MixerAnswer, Ramp, bit_perfect_samples, mixed_sample, plays, route_of, unanswered,
        until_held, waking_rate,
    };
    use crate::{DeviceSample, Output, PcmFormat, Pipe, Route, to_device};

    /// AAudio's name for a sample the output writes (the phone's output writes no other).
    fn aaudio(sample: DeviceSample) -> Option<Sample> {
        match sample {
            DeviceSample::I16 => Some(Sample::I16),
            DeviceSample::I24Packed => Some(Sample::I24Packed),
            DeviceSample::I32 => Some(Sample::I32),
            DeviceSample::F32 => Some(Sample::F32),
            DeviceSample::I24 | DeviceSample::I24High => None,
        }
    }

    /// The phone's output: AAudio, bit-perfect to a USB DAC when asked and Android's mixer takes
    /// the song's format, else through that mixer.
    pub struct PhoneOutput {
        mixer: Arc<dyn Mixer>,
        gain: Gain,
        /// Whether bit-perfect is wanted (Preferences' "Bit-perfect to a USB DAC").
        bit_perfect: bool,
        stop: Option<Sender<()>>,
        thread: Option<JoinHandle<()>>,
        /// Set when the stream says it failed (the DAC went away).
        failed: Arc<AtomicBool>,
    }

    impl PhoneOutput {
        /// The output; nothing is opened until a song plays.
        pub fn new(mixer: Arc<dyn Mixer>, gain: Gain, bit_perfect: bool) -> PhoneOutput {
            PhoneOutput {
                mixer,
                gain,
                bit_perfect,
                stop: None,
                thread: None,
                failed: Arc::new(AtomicBool::new(false)),
            }
        }
    }

    impl Output for PhoneOutput {
        fn open(&mut self, format: PcmFormat, pipe: Arc<Pipe>) -> Result<Route, String> {
            self.close();
            for left in (0..=WAKES).rev() {
                let asked = if self.bit_perfect {
                    bit_perfect_samples(format.bits)
                } else {
                    Vec::new()
                };
                let answer = self.mixer.prepare(format.rate, format.channels, &asked);
                let taken = answer.taken.filter(|sample| asked.contains(sample));
                let waking = waking_rate(format.rate).filter(|_| left > 0);
                let purpose = if waking.is_some() {
                    Purpose::Trial
                } else {
                    Purpose::Song
                };
                let opened = self.start(
                    format,
                    &pipe,
                    &answer,
                    taken.unwrap_or_else(|| mixed_sample(format.bits)),
                    purpose,
                );
                match (opened, waking) {
                    (Ok(route), Some(rate)) if route.silent => self.wake(rate, format.channels, &pipe),
                    (Err(message), _) if taken.is_some() => {
                        // The DAC's format would not open: Android's mixer again, and through it.
                        log::warn!("jackbird-audio: bit-perfect stream refused ({message}); through Android's mixer");
                        let answer = self.mixer.prepare(format.rate, format.channels, &[]);
                        return self.start(format, &pipe, &answer, mixed_sample(format.bits), Purpose::Song);
                    }
                    (opened, _) => return opened,
                }
            }
            Err("the DAC does not answer".to_string())
        }

        fn close(&mut self) {
            if let Some(stop) = self.stop.take() {
                let _ = stop.send(());
            }
            if let Some(thread) = self.thread.take() {
                let _ = thread.join();
            }
        }

        fn healthy(&self) -> bool {
            !self.failed.load(Ordering::SeqCst)
        }
    }

    impl PhoneOutput {
        /// Opens the DAC at `rate` for a moment, in silence, so that one that does not answer does
        /// again: nothing of `pipe` is played.
        fn wake(&self, rate: u32, channels: u16, pipe: &Arc<Pipe>) {
            let format = PcmFormat {
                rate,
                channels,
                bits: 16,
            };
            let asked = bit_perfect_samples(format.bits);
            let answer = self.mixer.prepare(rate, channels, &asked);
            let Some((sample, written)) = answer.taken.and_then(|sample| Some((sample, aaudio(sample)?))) else {
                log::warn!("jackbird-audio: the DAC is not woken: it does not take {rate} Hz");
                return;
            };
            log::info!("jackbird-audio: waking the DAC at {rate} Hz");
            let making = Making {
                config: Config {
                    rate,
                    channels,
                    sample: written,
                    device: answer.device_id,
                },
                format,
                sample,
                exclusive: true,
                purpose: Purpose::Waking,
                pipe: Arc::clone(pipe),
                gain: self.gain.clone(),
                gaps: Arc::new(Gaps::default()),
            };
            match making.held(None) {
                Ok(_playing) => std::thread::sleep(WAKING),
                Err(message) => log::warn!("jackbird-audio: the DAC is not woken: {message}"),
            }
        }

        /// Opens the stream in `sample` on a thread of its own, and says how the song goes once it
        /// holds. A trial the DAC does not answer is closed: its route says silent.
        fn start(
            &mut self,
            format: PcmFormat,
            pipe: &Arc<Pipe>,
            answer: &MixerAnswer,
            sample: DeviceSample,
            purpose: Purpose,
        ) -> Result<Route, String> {
            let Some(written) = aaudio(sample) else {
                return Err(format!("the phone's output does not write {sample:?}"));
            };
            let route = route_of(format, answer, sample);
            let exclusive = answer.taken == Some(sample);
            let config = Config {
                rate: format.rate,
                channels: format.channels,
                sample: written,
                device: if exclusive { answer.device_id } else { None },
            };
            self.failed = Arc::new(AtomicBool::new(false));
            let failed = Arc::clone(&self.failed);
            let making = Making {
                config,
                format,
                sample,
                exclusive,
                purpose,
                pipe: Arc::clone(pipe),
                gain: self.gain.clone(),
                gaps: Arc::new(Gaps::default()),
            };
            let (ready, answered) = channel();
            let (stop, stopped) = channel::<()>();
            let thread = std::thread::Builder::new()
                .name("jackbird-audio-phone".into())
                .spawn(move || run(&making, &failed, &ready, &stopped))
                .map_err(|error| error.to_string())?;
            match answered.recv() {
                Ok(Ok(true)) if purpose == Purpose::Trial => {
                    let _ = thread.join();
                    Ok(Route { silent: true, ..route })
                }
                Ok(Ok(silent)) => {
                    self.stop = Some(stop);
                    self.thread = Some(thread);
                    Ok(Route { silent, ..route })
                }
                Ok(Err(message)) => {
                    let _ = thread.join();
                    Err(message)
                }
                Err(_) => {
                    let _ = thread.join();
                    Err("the phone's output thread ended".to_string())
                }
            }
        }
    }

    impl Drop for PhoneOutput {
        fn drop(&mut self) {
            self.close();
        }
    }

    /// How many times a stream dropped as it starts is opened, in all.
    const TRIES: u32 = 8;

    /// How long a bit-perfect stream must last to be taken as held: the drops came within 5 ms of its
    /// start. One through Android's mixer is not waited for, since no mixer changes under it: the
    /// player would only learn late that it plays (a song of 0.25 s was over by then). Were it
    /// dropped, [`run`] opens it again.
    const HOLDS: Duration = Duration::from_millis(150);

    /// How long a bit-perfect stream is waited for to play: more than Android waits for the DAC.
    const LONGEST: Duration = Duration::from_secs(4);

    /// A drop this soon after the opening is still Android changing its mixer; later, the device
    /// went away.
    const STARTING: Duration = Duration::from_secs(3);

    /// How many times a DAC that does not answer is woken for a song.
    const WAKES: u32 = 3;

    /// How long the DAC is kept open to wake it.
    const WAKING: Duration = Duration::from_millis(300);

    /// What a stream is opened for.
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Purpose {
        /// The song, whether the DAC answers or not.
        Song,
        /// The song, if the DAC answers: else it is woken, and the song tried again.
        Trial,
        /// To wake the DAC: silence.
        Waking,
    }

    /// What makes the streams of one opening, one after the other when they are dropped.
    struct Making {
        config: Config,
        format: PcmFormat,
        sample: DeviceSample,
        exclusive: bool,
        purpose: Purpose,
        pipe: Arc<Pipe>,
        gain: Gain,
        gaps: Arc<Gaps>,
    }

    /// A stream playing, with where it says why it was dropped.
    struct Playing {
        stream: Stream,
        dropped: Receiver<String>,
        opened: Instant,
        /// When it was told to start.
        starting: Instant,
        /// The frames it has asked for.
        asked: Arc<AtomicU64>,
        /// Whether it takes the song's samples from the pipe: silence until then.
        flows: Arc<AtomicBool>,
        /// Whether the DAC seems not to answer, by how long it took to play.
        silent: Cell<bool>,
    }

    impl Making {
        /// A stream opened and started: the pipe's samples written as `sample`, with the phone's
        /// volume applied while bit-perfect.
        fn stream(&self) -> Result<Playing, String> {
            let (format, sample, exclusive) = (self.format, self.sample, self.exclusive);
            let (pipe, gain, gaps) = (Arc::clone(&self.pipe), self.gain.clone(), Arc::clone(&self.gaps));
            let mut scratch: Vec<i32> = Vec::new();
            let mut ramp = Ramp::default();
            let mut dry = Dry::default();
            let channels = usize::from(format.channels.max(1));
            // To the DAC, the song is taken from the pipe only once it has answered.
            let flows = Arc::new(AtomicBool::new(!exclusive));
            let flowing = Arc::clone(&flows);
            let asked = Arc::new(AtomicU64::new(0));
            let asking = Arc::clone(&asked);
            let fill = move |bytes: &mut [u8]| {
                let frames = bytes.len() / sample.bytes() / channels;
                asking.fetch_add(frames as u64, Ordering::Relaxed);
                if !flowing.load(Ordering::Acquire) {
                    bytes.fill(0);
                    return;
                }
                let count = bytes.len() / sample.bytes();
                if scratch.len() != count {
                    scratch.resize(count, 0);
                }
                let taken = pipe.pull(&mut scratch);
                dry.filled(count / channels, taken, pipe.paused(), &gaps);
                if exclusive {
                    ramp.apply(&mut scratch, format.channels, gain.get());
                }
                to_device(&scratch, format.bits, sample, bytes);
            };
            let (drop, dropped) = channel();
            let broke = move |message: String| {
                let _ = drop.send(message);
            };
            let stream = Stream::open(self.config, fill, broke)?;
            let starting = Instant::now();
            stream.start()?;
            // A device asked for and gone since: not the song on another one (0 or less: not said).
            let on = stream.device();
            if let Some(device) = self.config.device
                && on > 0
                && on != device
            {
                return Err(format!("opened on device {on}, not {device}"));
            }
            Ok(Playing {
                stream,
                dropped,
                opened: Instant::now(),
                starting,
                asked,
                flows,
                silent: Cell::new(false),
            })
        }

        /// A stream that holds, opened again while Android drops it as it starts; `dropped`: the
        /// one dropped already, closed once the next is open.
        fn held(&self, dropped: Option<Playing>) -> Result<Playing, String> {
            let playing = until_held(
                TRIES,
                dropped,
                || self.stream(),
                |playing| {
                    self.holds(playing)
                        .inspect_err(|message| log::warn!("jackbird-audio: dropped as it started: {message}"))
                },
            )?;
            let (size, capacity) = playing.stream.buffer();
            log::info!(
                "jackbird-audio: opened rate={} channels={} bits={} sample={:?} way={} device={} burst={} buffer={size}/{capacity}",
                self.format.rate,
                self.format.channels,
                self.format.bits,
                self.sample,
                if self.exclusive { "bit-perfect" } else { "mixer" },
                playing.stream.device(),
                playing.stream.burst(),
            );
            if playing.silent.get() {
                log::warn!("jackbird-audio: the DAC does not answer: it took too long to start");
            }
            Ok(playing)
        }

        /// Waits until a bit-perfect stream plays, which says whether the DAC answers, and has the
        /// song flow into it, if it is for the song; `Err`: it was dropped meanwhile.
        fn holds(&self, playing: &Playing) -> Result<(), String> {
            if !self.exclusive {
                return playing.dropped.try_recv().map_or(Ok(()), Err);
            }
            let capacity = playing.stream.buffer().1;
            while !plays(playing.asked.load(Ordering::Relaxed), capacity) && playing.starting.elapsed() < LONGEST {
                if let Ok(message) = playing.dropped.recv_timeout(Duration::from_millis(5)) {
                    return Err(message);
                }
            }
            playing.silent.set(unanswered(playing.starting.elapsed()));
            if self.given_up(playing) {
                return Ok(());
            }
            playing.flows.store(self.purpose != Purpose::Waking, Ordering::Release);
            playing.dropped.recv_timeout(HOLDS).map_or(Ok(()), Err)
        }

        /// Whether the stream is a trial the DAC does not answer: closed, for the DAC to be woken.
        fn given_up(&self, playing: &Playing) -> bool {
            self.purpose == Purpose::Trial && playing.silent.get()
        }

        /// What is logged of a stream: `what`, how long it has played, its underruns and gaps.
        fn said(&self, what: &str, playing: &Playing) -> String {
            format!(
                "jackbird-audio: {what} seconds={:.1} underruns={} gaps={} gap_frames={}",
                playing.opened.elapsed().as_secs_f64(),
                playing.stream.xruns(),
                self.gaps.count(),
                self.gaps.frames(),
            )
        }
    }

    /// The stream, kept until told to stop. What it opened is logged, then each second its
    /// underruns and gaps grew, and their totals when it closes (`adb logcat | grep jackbird`).
    fn run(making: &Making, failed: &AtomicBool, ready: &Sender<Result<bool, String>>, stopped: &Receiver<()>) {
        let mut playing = match making.held(None) {
            Ok(playing) => playing,
            Err(message) => {
                log::warn!("jackbird-audio: the stream did not open: {message}");
                let _ = ready.send(Err(message));
                return;
            }
        };
        let _ = ready.send(Ok(playing.silent.get()));
        if making.given_up(&playing) {
            return;
        }
        let mut seen = (0, 0);
        let mut last = Instant::now();
        while let Err(RecvTimeoutError::Timeout) = stopped.recv_timeout(Duration::from_millis(50)) {
            if let Ok(message) = playing.dropped.try_recv() {
                log::warn!("jackbird-audio: {message}");
                let starting = playing.opened.elapsed() < STARTING;
                log::info!("{}", making.said("closed", &playing));
                // At once: the mixer set does not wait.
                let again = if starting {
                    making.held(Some(playing))
                } else {
                    drop(playing);
                    Err(message)
                };
                let again = again.and_then(|playing| match making.given_up(&playing) {
                    true => Err("the DAC does not answer".to_string()),
                    false => Ok(playing),
                });
                playing = match again {
                    Ok(playing) => playing,
                    Err(message) => {
                        log::warn!("jackbird-audio: the stream is gone: {message}");
                        // The engine opens the output again, asking for the mixer anew.
                        failed.store(true, Ordering::SeqCst);
                        return;
                    }
                };
                seen = (0, making.gaps.count());
            }
            if last.elapsed() < Duration::from_secs(1) {
                continue;
            }
            last = Instant::now();
            let now = (playing.stream.xruns(), making.gaps.count());
            if now != seen {
                seen = now;
                log::warn!("{}", making.said("playing", &playing));
            }
        }
        log::info!("{}", making.said("closed", &playing));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn format(rate: u32, bits: u32) -> PcmFormat {
        PcmFormat {
            rate,
            channels: 2,
            bits,
        }
    }

    #[test]
    fn a_song_is_asked_for_in_formats_that_carry_it_best_first() {
        assert_eq!(
            bit_perfect_samples(16),
            [
                DeviceSample::I16,
                DeviceSample::I32,
                DeviceSample::I24Packed,
                DeviceSample::F32
            ]
        );
        assert_eq!(
            bit_perfect_samples(24),
            [DeviceSample::I32, DeviceSample::I24Packed, DeviceSample::F32]
        );
        assert_eq!(bit_perfect_samples(32), [DeviceSample::I32]);
        for bits in [8, 16, 24, 32] {
            assert!(bit_perfect_samples(bits).iter().all(|sample| sample.carries(bits)));
        }
    }

    #[test]
    fn through_the_mixer_a_song_goes_in_16_bits_or_float() {
        assert_eq!(mixed_sample(16), DeviceSample::I16);
        assert_eq!(mixed_sample(24), DeviceSample::F32);
        assert_eq!(mixed_sample(32), DeviceSample::F32);
    }

    #[test]
    fn the_route_is_bit_perfect_only_in_the_format_the_mixer_took() {
        let dac = MixerAnswer {
            taken: Some(DeviceSample::I32),
            device: "FiiO KA11".into(),
            device_id: Some(7),
            usb: true,
        };
        let route = route_of(format(96_000, 24), &dac, DeviceSample::I32);
        assert_eq!(route.fidelity, Fidelity::BitPerfect);
        assert_eq!(route.mode, Mode::Exclusive);
        assert_eq!(route.device, "FiiO KA11");
        assert_eq!(route.rate, 96_000);
        assert!(route.dac);

        // The same DAC, the song through Android's mixer (its format would not open).
        let route = route_of(format(96_000, 24), &dac, DeviceSample::F32);
        assert_eq!(route.fidelity, Fidelity::Mixer);
        assert_eq!(route.mode, Mode::Shared);
        assert!(route.dac);

        // No DAC: the phone's own output, named "Android" when Android gave no name.
        let none = MixerAnswer::default();
        let route = route_of(format(44_100, 16), &none, DeviceSample::I16);
        assert_eq!(route.device, "Android");
        assert_eq!(route.fidelity, Fidelity::Mixer);
        assert!(!route.dac);

        // A 32-bit song in float through the mixer is reduced on the way.
        assert_eq!(
            route_of(format(44_100, 32), &none, DeviceSample::F32).fidelity,
            Fidelity::Converted
        );
    }

    #[test]
    fn a_dac_that_takes_over_2_seconds_to_start_does_not_answer() {
        assert!(!unanswered(Duration::from_millis(10)));
        assert!(!unanswered(Duration::from_millis(490)), "the slowest that answered");
        assert!(unanswered(Duration::from_millis(2290)), "the quickest that did not");
    }

    #[test]
    fn a_stream_plays_once_it_asks_for_more_than_its_buffer() {
        assert!(!plays(0, 3848));
        assert!(!plays(3848, 3848), "filled, and waiting for the DAC");
        assert!(plays(3 * 3848, 3848));
    }

    #[test]
    fn a_dac_is_woken_at_44100_but_for_the_rates_of_its_own() {
        for rate in [32_000, 48_000, 96_000, 192_000] {
            assert_eq!(waking_rate(rate), Some(44_100), "{rate}");
        }
        for rate in [44_100, 88_200, 176_400] {
            assert_eq!(waking_rate(rate), None, "{rate}");
        }
    }

    #[test]
    fn the_gain_is_kept_within_0_and_1() {
        let gain = Gain::new();
        assert_eq!(gain.get(), 1.0);
        let shared = gain.clone();
        shared.set(0.5);
        assert_eq!(gain.get(), 0.5);
        gain.set(2.0);
        assert_eq!(gain.get(), 1.0);
        gain.set(-1.0);
        assert_eq!(gain.get(), 0.0);
        gain.set(f32::NAN);
        assert_eq!(gain.get(), 0.0);
    }

    #[test]
    fn at_the_top_of_the_volume_the_samples_go_untouched() {
        let mut ramp = Ramp::default();
        let samples = vec![8_388_607, -8_388_608, 1, -1, 12_345, -54_321];
        let mut written = samples.clone();
        ramp.apply(&mut written, 2, 1.0);
        assert_eq!(written, samples);
        ramp.apply(&mut written, 2, 1.0);
        assert_eq!(written, samples);
    }

    #[test]
    fn a_gain_held_scales_every_sample() {
        let mut ramp = Ramp::default();
        let mut written = vec![1000, -1000, 3, -3];
        ramp.apply(&mut written, 2, 0.5);
        assert_eq!(written, [500, -500, 2, -2]);
        let mut silent = vec![1000, -1000];
        ramp.apply(&mut silent, 2, 0.0);
        // From 0.5 at the buffer's first frame (its only one) to 0: the frame is the ramp's start.
        assert_eq!(silent, [500, -500]);
        let mut silent = vec![1000, -1000];
        ramp.apply(&mut silent, 2, 0.0);
        assert_eq!(silent, [0, 0]);
    }

    #[test]
    fn a_change_of_the_volume_is_ramped_across_the_next_buffer() {
        let mut ramp = Ramp::default();
        let mut first = vec![1000; 4];
        ramp.apply(&mut first, 1, 1.0);
        assert_eq!(first, [1000; 4]);
        let mut next = vec![1000; 5];
        ramp.apply(&mut next, 1, 0.0);
        assert_eq!(next, [1000, 750, 500, 250, 0]);
        // Back to the top: ramped up, then untouched once held there.
        let mut up = vec![1000; 3];
        ramp.apply(&mut up, 1, 1.0);
        assert_eq!(up, [0, 500, 1000]);
        let mut held = vec![1234; 3];
        ramp.apply(&mut held, 1, 1.0);
        assert_eq!(held, [1234; 3]);
    }

    #[test]
    fn packed_24_bit_samples_are_three_bytes_the_lowest_first() {
        let mut bytes = vec![0u8; 9];
        crate::to_device(&[0x12_3456, -1, -8_388_608], 24, DeviceSample::I24Packed, &mut bytes);
        assert_eq!(bytes, [0x56, 0x34, 0x12, 0xff, 0xff, 0xff, 0x00, 0x00, 0x80]);
        // A 16-bit song's samples take the high bytes, unchanged.
        let mut bytes = vec![0u8; 3];
        crate::to_device(&[0x1234], 16, DeviceSample::I24Packed, &mut bytes);
        assert_eq!(bytes, [0x00, 0x34, 0x12]);
        assert_eq!(DeviceSample::I24Packed.bytes(), 3);
        assert!(DeviceSample::I24Packed.carries(24));
        assert!(!DeviceSample::I24Packed.carries(32));
    }

    #[test]
    fn packed_24_bit_samples_are_named_as_androids() {
        assert_eq!(serde_json::to_string(&DeviceSample::I24Packed).unwrap(), "\"24-bit\"");
    }

    #[test]
    fn the_music_running_dry_in_the_middle_is_a_gap() {
        let gaps = Gaps::default();
        let mut dry = Dry::default();
        dry.filled(256, 256, false, &gaps);
        dry.filled(256, 100, false, &gaps);
        dry.filled(256, 0, false, &gaps);
        assert_eq!(
            (gaps.count(), gaps.frames()),
            (0, 0),
            "not yet: the music may not come back"
        );
        dry.filled(256, 256, false, &gaps);
        assert_eq!((gaps.count(), gaps.frames()), (1, 156 + 256));
    }

    #[test]
    fn silence_before_the_music_a_pause_and_the_end_are_no_gaps() {
        let gaps = Gaps::default();
        let mut dry = Dry::default();
        dry.filled(256, 0, false, &gaps);
        dry.filled(256, 256, false, &gaps);
        dry.filled(256, 0, true, &gaps);
        dry.filled(256, 256, false, &gaps);
        dry.filled(256, 40, false, &gaps);
        dry.filled(256, 0, false, &gaps);
        assert_eq!((gaps.count(), gaps.frames()), (0, 0));
    }

    #[test]
    fn a_stream_dropped_as_it_starts_is_opened_again_until_one_holds() {
        let mut opened = 0;
        let held = until_held(
            5,
            None,
            || {
                opened += 1;
                Ok(opened)
            },
            |&stream| if stream < 3 { Err("Disconnected".into()) } else { Ok(()) },
        );
        assert_eq!(held, Ok(3));
        assert_eq!(opened, 3);
    }

    #[test]
    fn one_never_held_is_given_up_and_one_refused_is_not_tried_again() {
        let mut opened = 0;
        let never = until_held(
            5,
            None,
            || {
                opened += 1;
                Ok(())
            },
            |()| Err("Disconnected".into()),
        );
        assert_eq!(opened, 5);
        assert_eq!(never, Err("dropped as it started, 5 times: Disconnected".to_string()));

        let mut asked = 0;
        let refused: Result<(), String> = until_held(
            5,
            None,
            || {
                asked += 1;
                Err("no such format".into())
            },
            |()| Ok(()),
        );
        assert_eq!((asked, refused), (1, Err("no such format".to_string())));
    }

    #[test]
    fn a_dropped_stream_is_closed_once_the_next_is_open() {
        use std::cell::{Cell, RefCell};
        struct Open<'a>(u32, &'a RefCell<Vec<String>>);
        impl Drop for Open<'_> {
            fn drop(&mut self) {
                self.1.borrow_mut().push(format!("close {}", self.0));
            }
        }
        let said = RefCell::new(Vec::new());
        let count = Cell::new(1);
        let result = until_held(
            2,
            Some(Open(1, &said)),
            || {
                count.set(count.get() + 1);
                said.borrow_mut().push(format!("open {}", count.get()));
                Ok(Open(count.get(), &said))
            },
            |_| Err("Disconnected".into()),
        );
        assert!(result.is_err());
        assert_eq!(*said.borrow(), ["open 2", "close 1", "open 3", "close 2", "close 3"]);
    }

    #[test]
    fn a_stream_refused_beside_the_dropped_one_is_opened_once_that_is_closed() {
        use std::cell::Cell;
        struct Only<'a>(&'a Cell<bool>);
        impl Drop for Only<'_> {
            fn drop(&mut self) {
                self.0.set(false);
            }
        }
        let taken = Cell::new(false);
        let mut seen = 0;
        let held = until_held(
            3,
            None,
            || {
                if taken.replace(true) {
                    return Err("the device is taken".into());
                }
                Ok(Only(&taken))
            },
            |_| {
                seen += 1;
                if seen < 3 { Err("Disconnected".into()) } else { Ok(()) }
            },
        );
        assert!(held.is_ok());
        assert_eq!(seen, 3);
    }
}
