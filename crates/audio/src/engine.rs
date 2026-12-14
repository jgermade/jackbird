//! The player: a thread that decodes the song playing (and the next one, when it has the same
//! format: gapless) into the pipe, opens the output for each format, and says what happens.
//!
//! The interface keeps the queue; it tells the player the song to play ([`Player::load`]) and the
//! one after it ([`Player::set_next`]), and hears back when a song starts sounding (also the next
//! one, by itself: [`Event::Started`]), when the last one ends, and when one cannot be played (it
//! then plays that song in the embedded output instead).

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use serde::Serialize;

use crate::convert::Converter;
use crate::spectrum::{SIZE, Spectrum};
use crate::{Fidelity, Mode, Open, Output, Outputs, PcmFormat, Pipe, Route, Settings, Source, Transition};

/// What the player tells the interface.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "event", rename_all = "kebab-case")]
pub enum Event {
    /// A song started sounding: the one loaded, or the next one, by itself.
    Started {
        /// The interface's name for the song.
        key: String,
        /// "FLAC" or "MP3".
        codec: String,
        /// What it decodes to.
        format: PcmFormat,
        /// Where it plays, and how.
        route: Route,
        /// Its length in seconds, when the file says.
        duration: Option<f64>,
    },
    /// The song ended and there is no next one.
    Ended {
        /// The interface's name for the song.
        key: String,
    },
    /// A song could not be played (its file, or the device); nothing plays.
    Failed {
        /// The interface's name for the song.
        key: String,
        /// Why.
        message: String,
    },
}

/// Where the player is.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Status {
    /// The song sounding (the interface's name for it).
    pub key: Option<String>,
    /// Whether it plays (not paused, not ended).
    pub playing: bool,
    /// Seconds into it.
    pub position: f64,
    /// Its length in seconds, when the file says.
    pub duration: Option<f64>,
    /// "FLAC", "MP3", "AAC" or "ALAC".
    pub codec: Option<String>,
    /// What it decodes to.
    pub format: Option<PcmFormat>,
    /// Where it plays.
    pub route: Option<Route>,
}

enum Command {
    Load {
        path: PathBuf,
        key: String,
        at: f64,
        play: bool,
    },
    Next(Option<(PathBuf, String)>),
    Play,
    Pause,
    Seek(f64),
    Stop,
    Configure(Settings),
    Transition(Transition),
    Quit,
}

/// How far ahead the decoder keeps the pipe, in seconds.
const AHEAD: f64 = 0.5;

/// How often the output's health is looked at, besides on Play.
const CHECK: Duration = Duration::from_secs(1);

/// How long a device may go without asking for samples before its opening is taken as dead (it
/// asks every few milliseconds, paused or not; macOS stops asking, with no error, after a sleep).
const STALL: Duration = Duration::from_secs(2);

/// How long the output is waited for to take the last of the sound, going down, before it closes.
const HUSH: Duration = Duration::from_millis(150);

struct Song {
    serial: u64,
    path: PathBuf,
    key: String,
    source: Option<Source>,
    exhausted: bool,
    /// Its samples made into the pipe's format, when it follows a song of another one without the
    /// output opening again (gapless or crossfade, shared: crate::convert).
    convert: Option<Converter>,
}

#[derive(Clone)]
struct Info {
    serial: u64,
    key: String,
    codec: String,
    format: PcmFormat,
    duration: Option<f64>,
    /// Converted to the output's format (resampled or remixed): not the file's own samples.
    converted: bool,
}

struct Engine {
    outputs: Outputs,
    /// How a song's file is opened (its path, or what an embedder makes of it).
    open: Open,
    settings: Settings,
    output: Option<Box<dyn Output>>,
    pipe: Arc<Mutex<Option<Arc<Pipe>>>>,
    route: Option<Route>,
    /// The song whose samples are being put in the pipe.
    decoding: Option<Song>,
    /// The song decoded before it, while it may still be sounding (gapless).
    previous: Option<Song>,
    /// The song after it.
    next: Option<Song>,
    /// How one song follows another.
    transition: Transition,
    /// Crossfading: the last frames decoded of the song decoding (at most the crossfade's
    /// length), held back from the pipe to be mixed with the next song's first ones.
    tail: Vec<i32>,
    /// The tail the next song was mixed with, as it was, while that song may still be taken back.
    faded: Option<Vec<i32>>,
    infos: VecDeque<Info>,
    playing: bool,
    ended: bool,
    serials: u64,
    events: Box<dyn Fn(Event) + Send>,
    status: Arc<Mutex<Status>>,
    /// When the output's health is next looked at.
    check_at: Instant,
}

impl Engine {
    fn pipe(&self) -> Option<Arc<Pipe>> {
        self.pipe.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    fn set_pipe(&self, pipe: Option<Arc<Pipe>>) {
        *self.pipe.lock().unwrap_or_else(PoisonError::into_inner) = pipe;
    }

    fn song(&mut self, path: PathBuf, key: String) -> Song {
        self.serials += 1;
        Song {
            serial: self.serials,
            path,
            key,
            source: None,
            exhausted: false,
            convert: None,
        }
    }

    /// The frames the tail holds while crossfading into a pipe of `format` (0: no crossfade).
    fn fade_frames(&self, format: PcmFormat) -> usize {
        match self.transition {
            Transition::Crossfade { seconds } if seconds > 0.0 => (seconds * f64::from(format.rate)) as usize,
            _ => 0,
        }
    }

    /// Opens a song's file if it is not open; false (and says so) when it cannot be.
    fn ready(&mut self, song: &mut Song) -> bool {
        if song.source.is_some() {
            return true;
        }
        match (self.open)(&song.path) {
            Ok(source) => {
                self.infos.push_back(Info {
                    serial: song.serial,
                    key: song.key.clone(),
                    codec: source.codec().to_string(),
                    format: source.format(),
                    duration: source.duration(),
                    converted: false,
                });
                while self.infos.len() > 8 {
                    self.infos.pop_front();
                }
                song.source = Some(source);
                true
            }
            Err(message) => {
                (self.events)(Event::Failed {
                    key: song.key.clone(),
                    message,
                });
                false
            }
        }
    }

    /// Has the sound go down to silence before the output closes, if it still takes samples: waited
    /// for [`HUSH`] at most.
    fn hush(&self) {
        let (Some(pipe), Some(output)) = (self.pipe(), self.output.as_ref()) else {
            return;
        };
        pipe.set_paused(true);
        let asked = Instant::now();
        while output.healthy() && !pipe.quiet() && asked.elapsed() < HUSH {
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    fn close(&mut self) {
        self.hush();
        if let Some(mut output) = self.output.take() {
            output.close();
        }
        self.set_pipe(None);
        self.route = None;
    }

    /// Plays `song` from `at` seconds, reusing the output when its format is the same.
    fn start(&mut self, mut song: Song, at: f64, play: bool, reopen: bool) {
        if !self.ready(&mut song) {
            self.stop();
            return;
        }
        let Some(source) = song.source.as_mut() else { return };
        let format = source.format();
        let from = if at > 0.0 {
            match source.seek(at) {
                Ok(from) => from,
                Err(message) => {
                    (self.events)(Event::Failed { key: song.key, message });
                    self.stop();
                    return;
                }
            }
        } else {
            0
        };
        song.exhausted = false;
        song.convert = None;
        let key = song.key.clone();
        let reuse = !reopen && self.output.is_some() && self.pipe().is_some_and(|pipe| pipe.format() == format);
        let opening = if reuse && let Some(pipe) = self.pipe() {
            pipe.restart(song.serial, from);
            pipe.set_paused(!play);
            None
        } else {
            self.close();
            let output = (self.outputs)(&self.settings);
            // A shared device that does not take the song's rate: opened at its own, the song
            // converted to it (resampled), rather than handed to the embedded output.
            let opened = output
                .shared_format(format)
                .and_then(|opened| Converter::new(format, opened).map(|convert| (opened, convert)));
            let (pipe_format, from) = match opened {
                Some((opened, convert)) => {
                    if !convert.exact()
                        && let Some(info) = self.infos.iter_mut().find(|info| info.serial == song.serial)
                    {
                        info.converted = true;
                    }
                    song.convert = Some(convert);
                    (opened, from * u64::from(opened.rate) / u64::from(format.rate.max(1)))
                }
                None => (format, from),
            };
            let pipe = Arc::new(Pipe::new(
                pipe_format,
                crate::pipe::Mark {
                    at: 0,
                    song: song.serial,
                    from,
                },
            ));
            pipe.set_paused(!play);
            self.set_pipe(Some(Arc::clone(&pipe)));
            Some((pipe, output))
        };
        self.previous = None;
        self.tail.clear();
        self.faded = None;
        self.decoding = Some(song);
        self.playing = play;
        self.ended = false;
        // Decoded ahead before the device asks: it starts with the song, not with silence.
        self.feed();
        if let Some((pipe, mut output)) = opening {
            match output.open(pipe.format(), pipe) {
                Ok(route) => {
                    self.route = Some(route);
                    self.output = Some(output);
                }
                Err(message) => {
                    (self.events)(Event::Failed { key, message });
                    self.stop();
                }
            }
        }
    }

    fn stop(&mut self) {
        self.close();
        self.decoding = None;
        self.previous = None;
        self.next = None;
        self.tail.clear();
        self.faded = None;
        self.playing = false;
    }

    /// Takes back the next song's samples already in the pipe: the song decoding becomes the one
    /// sounding again, and the next one is to be opened again from its start.
    fn take_back(&mut self) {
        if let Some(previous) = self.previous.take() {
            if let Some(pipe) = self.pipe() {
                pipe.drop_ahead();
            }
            // The tail held is the song taken back's: the song before it holds its own again (the
            // one it was mixed with), or none when it went to the pipe whole.
            self.tail = self.faded.take().unwrap_or_default();
            if let Some(mut ahead) = self.decoding.replace(previous) {
                ahead.source = None;
                ahead.exhausted = false;
                ahead.convert = None;
                if self.next.is_none() {
                    self.next = Some(ahead);
                }
            }
        }
    }

    fn handle(&mut self, command: Command) -> bool {
        match command {
            Command::Load { path, key, at, play } => {
                self.take_back();
                self.next = None;
                let song = self.song(path, key);
                self.start(song, at, play, false);
            }
            Command::Next(next) => {
                let is = |song: Option<&Song>| {
                    matches!((song, &next), (Some(song), Some((path, key))) if song.key == *key && song.path == *path)
                        || (song.is_none() && next.is_none())
                };
                // When the next song is already in the pipe, the song decoding is it.
                let already = if self.previous.is_some() {
                    is(self.decoding.as_ref())
                } else {
                    is(self.next.as_ref())
                };
                if !already {
                    self.take_back();
                    self.next = next.map(|(path, key)| self.song(path, key));
                }
            }
            Command::Play => {
                if let Some(pipe) = self.pipe()
                    && !self.ended
                {
                    self.playing = true;
                    // After a long pause the opening may have died (the machine slept, the device
                    // went, the default changed): opened again, playing, where it was.
                    if self.output_broken() {
                        self.reopen();
                    } else {
                        pipe.set_paused(false);
                    }
                }
            }
            Command::Pause => {
                if let Some(pipe) = self.pipe() {
                    pipe.set_paused(true);
                }
                self.playing = false;
            }
            Command::Seek(at) => {
                self.take_back();
                if let Some(song) = self.decoding.take() {
                    let play = self.playing;
                    self.start(song, at, play, false);
                }
            }
            Command::Stop => self.stop(),
            Command::Transition(transition) => self.transition = transition,
            Command::Configure(settings) => {
                if settings != self.settings {
                    self.settings = settings;
                    self.reopen();
                }
            }
            Command::Quit => {
                self.stop();
                return false;
            }
        }
        true
    }

    /// Opens the output again for the song decoding, where it is and playing if it was (other
    /// settings, or an opening that died); with nothing decoding, the output is let go.
    fn reopen(&mut self) {
        self.take_back();
        let Some(mut song) = self.decoding.take() else {
            self.close();
            return;
        };
        let at = self.position().1;
        let play = self.playing;
        let next = self.next.take();
        song.source = None;
        self.start(song, at, play, true);
        self.next = next;
    }

    /// Whether the output open no longer plays where it should: its stream failed, it stopped
    /// asking for samples, or the system's default it was opened on is no longer the default.
    fn output_broken(&self) -> bool {
        let Some(output) = self.output.as_ref() else {
            return false;
        };
        !output.healthy() || self.pipe().is_some_and(|pipe| pipe.since_pulled() > STALL)
    }

    /// Now and then: an opening found broken is opened again, as on Play.
    fn check_output(&mut self) {
        let now = Instant::now();
        if now < self.check_at {
            return;
        }
        self.check_at = now + CHECK;
        if !self.ended && self.decoding.is_some() && self.output_broken() {
            self.reopen();
        }
    }

    /// Keeps the pipe [`AHEAD`] seconds full. Crossfading, the song decoding's last frames are held
    /// back (`tail`) and mixed with the next song's first ones when it comes.
    fn feed(&mut self) {
        let Some(pipe) = self.pipe() else { return };
        let format = pipe.format();
        let channels = usize::from(format.channels);
        let fade = self.fade_frames(format);
        let target = (AHEAD * f64::from(format.rate)) as u64;
        // No crossfade any more (or a shorter one): what the tail holds beyond it goes on.
        let over = self.tail.len() / channels;
        if over > fade {
            let excess = (over - fade) * channels;
            pipe.push(&self.tail[..excess]);
            self.tail.drain(..excess);
        }
        while pipe.queued() < target {
            let Some(song) = self.decoding.as_mut() else { return };
            if !song.exhausted {
                let Some(source) = song.source.as_mut() else { return };
                match source.next_block() {
                    Ok(Some(block)) if fade == 0 && song.convert.is_none() => pipe.push(block),
                    Ok(Some(block)) => {
                        let samples = match song.convert.as_mut() {
                            Some(convert) => convert.push(block),
                            None => block,
                        };
                        hold(&mut self.tail, &pipe, samples, fade * channels);
                    }
                    Ok(None) => {
                        // What the resampler still holds of the song's end.
                        if let Some(convert) = song.convert.as_mut() {
                            hold(&mut self.tail, &pipe, convert.finish(), fade * channels);
                        }
                        song.exhausted = true;
                    }
                    Err(message) => {
                        (self.events)(Event::Failed {
                            key: song.key.clone(),
                            message,
                        });
                        song.exhausted = true;
                    }
                }
                continue;
            }
            // The song is all decoded: the next one follows it in the pipe if it has its format
            // (crossfading, one of its rate and channels and no more bits), mixed with the tail.
            // With no next song (yet: the interface sends it just after the song is loaded), the
            // tail waits until the pipe runs low, and then goes as it is.
            let Some(mut next) = self.next.take() else {
                if pipe.queued() < target / 4 {
                    self.flush_tail(&pipe);
                }
                return;
            };
            if !self.ready(&mut next) {
                continue;
            }
            let Some(next_format) = next.source.as_ref().map(Source::format) else {
                return;
            };
            // Another format follows in the same opening when it is converted to this one: a song of
            // fewer bits and the same rate and channels being crossfaded (shifted, exactly); any
            // song, gapless or crossfaded, in the shared mode (resampled, remixed); or, whatever the
            // transition, a song the output would open again at this very format (a shared device
            // that takes neither song's rate: an album converted to the device's own, gapless).
            // Else the output opens again for it once this one has played.
            if next_format != format {
                let exact = next_format.rate == format.rate
                    && next_format.channels == format.channels
                    && next_format.bits <= format.bits;
                let joined = self.transition != Transition::Normal && self.settings.mode == Mode::Shared;
                let same_opening = self
                    .output
                    .as_ref()
                    .is_some_and(|output| output.shared_format(next_format) == Some(format));
                let convert = if (fade > 0 && exact) || joined || same_opening {
                    Converter::new(next_format, format)
                } else {
                    None
                };
                let Some(convert) = convert else {
                    self.flush_tail(&pipe);
                    self.next = Some(next);
                    return;
                };
                if !convert.exact()
                    && let Some(info) = self.infos.iter_mut().find(|info| info.serial == next.serial)
                {
                    info.converted = true;
                }
                next.convert = Some(convert);
            }
            if fade > 0 && !self.tail.is_empty() {
                self.crossfade(&pipe, &mut next, format);
            } else {
                self.flush_tail(&pipe);
                pipe.mark(next.serial, 0);
            }
            self.previous = self.decoding.replace(next);
        }
    }

    /// Puts what the tail holds in the pipe as it is.
    fn flush_tail(&mut self, pipe: &Pipe) {
        if !self.tail.is_empty() {
            pipe.push(&self.tail);
            self.tail.clear();
        }
    }

    /// Mixes the tail (the song ending) with `next`'s first frames, one fading out as the other
    /// fades in (equal power), and puts the mix in the pipe as `next`'s start; what `next` decoded
    /// beyond the mix is held as its own tail.
    fn crossfade(&mut self, pipe: &Pipe, next: &mut Song, format: PcmFormat) {
        let channels = usize::from(format.channels);
        let old = std::mem::take(&mut self.tail);
        let frames = old.len() / channels;
        let mut incoming: Vec<i32> = Vec::with_capacity(old.len());
        while incoming.len() < old.len() && !next.exhausted {
            let Some(source) = next.source.as_mut() else { break };
            match source.next_block() {
                Ok(Some(block)) => match next.convert.as_mut() {
                    Some(convert) => incoming.extend_from_slice(convert.push(block)),
                    None => incoming.extend_from_slice(block),
                },
                Ok(None) => {
                    if let Some(convert) = next.convert.as_mut() {
                        incoming.extend_from_slice(convert.finish());
                    }
                    next.exhausted = true;
                }
                Err(message) => {
                    (self.events)(Event::Failed {
                        key: next.key.clone(),
                        message,
                    });
                    next.exhausted = true;
                }
            }
        }
        let rest = if incoming.len() > old.len() {
            incoming.split_off(old.len())
        } else {
            Vec::new()
        };
        let top = f64::from((1u64 << (format.bits - 1)) as u32 - 1);
        let mut mixed = Vec::with_capacity(old.len());
        for frame in 0..frames {
            let at = (frame as f64 + 0.5) / frames as f64 * std::f64::consts::FRAC_PI_2;
            let (fading_in, fading_out) = at.sin_cos();
            for channel in 0..channels {
                let index = frame * channels + channel;
                let ending = f64::from(old[index]);
                let starting = incoming.get(index).copied().map_or(0.0, f64::from);
                let value = (ending * fading_out + starting * fading_in).round();
                mixed.push(value.clamp(-top - 1.0, top) as i32);
            }
        }
        pipe.mark(next.serial, 0);
        pipe.push(&mixed);
        self.faded = Some(old);
        self.tail = rest;
    }

    /// The song sounding and its position in seconds.
    fn position(&self) -> (Option<u64>, f64) {
        match self.pipe() {
            Some(pipe) => {
                let (song, frame) = pipe.position();
                (Some(song), frame as f64 / f64::from(pipe.format().rate))
            }
            None => (None, 0.0),
        }
    }

    /// Says when a song starts sounding, moves on to a next song of another format once the pipe
    /// has run dry, and says when the last one ended.
    fn watch(&mut self) {
        let Some(pipe) = self.pipe() else { return };
        for sounding in pipe.take_started() {
            if self.decoding.as_ref().is_some_and(|song| song.serial == sounding) {
                self.previous = None;
                self.faded = None;
            }
            if let (Some(info), Some(route)) = (
                self.infos.iter().find(|info| info.serial == sounding).cloned(),
                self.route.clone(),
            ) {
                (self.events)(Event::Started {
                    route: route_of(route, info.converted),
                    key: info.key,
                    codec: info.codec,
                    format: info.format,
                    duration: info.duration,
                });
            }
        }
        let drained =
            self.decoding.as_ref().is_some_and(|song| song.exhausted) && self.tail.is_empty() && pipe.queued() == 0;
        if !drained || self.ended {
            return;
        }
        if let Some(next) = self.next.take() {
            let play = self.playing;
            self.start(next, 0.0, play, false);
            return;
        }
        self.ended = true;
        self.playing = false;
        if let Some(song) = &self.decoding {
            (self.events)(Event::Ended { key: song.key.clone() });
        }
        // An exclusive device is given back once nothing more is to play.
        self.close();
    }

    fn publish(&self) {
        let (sounding, position) = self.position();
        let info = sounding.and_then(|serial| self.infos.iter().find(|info| info.serial == serial));
        let mut status = self.status.lock().unwrap_or_else(PoisonError::into_inner);
        *status = Status {
            key: info.map(|info| info.key.clone()),
            playing: self.playing && !self.ended,
            position,
            duration: info.and_then(|info| info.duration),
            codec: info.map(|info| info.codec.clone()),
            format: info.map(|info| info.format),
            route: self
                .route
                .clone()
                .map(|route| route_of(route, info.is_some_and(|info| info.converted))),
        };
    }

    fn run(mut self, commands: Receiver<Command>) {
        loop {
            let hungry = self
                .pipe()
                .is_some_and(|pipe| pipe.queued() < (AHEAD * f64::from(pipe.format().rate)) as u64 / 2);
            let wait = Duration::from_millis(if hungry { 2 } else { 15 });
            match commands.recv_timeout(wait) {
                Ok(command) => {
                    if !self.handle(command) {
                        return;
                    }
                    // Commands that came together are taken together.
                    while let Ok(command) = commands.try_recv() {
                        if !self.handle(command) {
                            return;
                        }
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => {
                    self.stop();
                    return;
                }
            }
            self.feed();
            self.watch();
            self.check_output();
            self.publish();
        }
    }
}

/// Puts `samples` after what the tail holds, and what goes beyond its `keep` samples in the pipe.
fn hold(tail: &mut Vec<i32>, pipe: &Pipe, samples: &[i32], keep: usize) {
    if keep == 0 && tail.is_empty() {
        pipe.push(samples);
        return;
    }
    tail.extend_from_slice(samples);
    if tail.len() > keep {
        let excess = tail.len() - keep;
        pipe.push(&tail[..excess]);
        tail.drain(..excess);
    }
}

/// The way a song goes to the device: the output's, said to convert when the song was converted
/// to the output's format.
fn route_of(route: Route, converted: bool) -> Route {
    if converted {
        Route {
            fidelity: Fidelity::Converted,
            ..route
        }
    } else {
        route
    }
}

/// The native player.
pub struct Player {
    commands: Sender<Command>,
    status: Arc<Mutex<Status>>,
    pipe: Arc<Mutex<Option<Arc<Pipe>>>>,
    spectrum: Mutex<Spectrum>,
    thread: Option<JoinHandle<()>>,
}

impl Player {
    /// A player that opens its outputs with `outputs` and tells `events` what happens.
    pub fn new(outputs: Outputs, settings: Settings, events: impl Fn(Event) + Send + 'static) -> Player {
        Player::opening(outputs, settings, events, Box::new(Source::open))
    }

    /// A player as [`Player::new`]'s, whose songs' files `open` opens: on Android, a phone's
    /// folder's song has only its `content://` address, and its file is opened by the system.
    pub fn opening(
        outputs: Outputs,
        settings: Settings,
        events: impl Fn(Event) + Send + 'static,
        open: Open,
    ) -> Player {
        let (commands, receiver) = channel();
        let status = Arc::new(Mutex::new(Status::default()));
        let pipe = Arc::new(Mutex::new(None));
        let engine = Engine {
            outputs,
            open,
            settings,
            output: None,
            pipe: Arc::clone(&pipe),
            route: None,
            decoding: None,
            previous: None,
            next: None,
            transition: Transition::default(),
            tail: Vec::new(),
            faded: None,
            infos: VecDeque::new(),
            playing: false,
            ended: false,
            serials: 0,
            events: Box::new(events),
            status: Arc::clone(&status),
            check_at: Instant::now() + CHECK,
        };
        let thread = std::thread::Builder::new()
            .name("jackbird-audio".into())
            .spawn(move || engine.run(receiver))
            .ok();
        Player {
            commands,
            status,
            pipe,
            spectrum: Mutex::new(Spectrum::new()),
            thread,
        }
    }

    fn send(&self, command: Command) {
        let _ = self.commands.send(command);
    }

    /// Plays the file at `path` (the interface's `key` for it) from `at` seconds, or loads it
    /// paused.
    pub fn load(&self, path: &Path, key: &str, at: f64, play: bool) {
        self.send(Command::Load {
            path: path.to_path_buf(),
            key: key.to_string(),
            at,
            play,
        });
    }

    /// The song after the one playing (none: the queue ends there).
    pub fn set_next(&self, next: Option<(&Path, &str)>) {
        self.send(Command::Next(
            next.map(|(path, key)| (path.to_path_buf(), key.to_string())),
        ));
    }

    /// Resumes.
    pub fn play(&self) {
        self.send(Command::Play);
    }

    /// Pauses.
    pub fn pause(&self) {
        self.send(Command::Pause);
    }

    /// Moves to `seconds` into the song sounding.
    pub fn seek(&self, seconds: f64) {
        self.send(Command::Seek(seconds));
    }

    /// Stops and lets the device go.
    pub fn stop(&self) {
        self.send(Command::Stop);
    }

    /// How one song follows another: as it does now, gapless, or crossfaded (from the next one).
    pub fn set_transition(&self, transition: Transition) {
        self.send(Command::Transition(transition));
    }

    /// Changes the output's settings (the song sounding goes on from where it was).
    pub fn configure(&self, settings: Settings) {
        self.send(Command::Configure(settings));
    }

    /// Where it is.
    pub fn status(&self) -> Status {
        self.status.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// The spectrum of what the device took last ([`crate::spectrum::BINS`] bins, 0–255) and the
    /// rate it plays at; `None` when nothing plays.
    pub fn spectrum(&self) -> Option<(Vec<u8>, u32)> {
        let pipe = self.pipe.lock().unwrap_or_else(PoisonError::into_inner).clone()?;
        let mut samples = vec![0.0f32; SIZE];
        pipe.recent(&mut samples);
        let bins = self
            .spectrum
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .bins(&samples);
        Some((bins, pipe.format().rate))
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        self.send(Command::Quit);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}
