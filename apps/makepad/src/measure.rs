//! The app's times on a large folder (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, M2 step 1), taken as the
//! Flutter app's `lib/measure.dart` takes them and driven by `scripts/measure-apps.mjs`: with `JACKBIRD_MEASURE=1`
//! the app opens `JACKBIRD_LIBRARY_FOLDER` itself once its first frame is drawn, times what a person waits for,
//! writes the report to `JACKBIRD_CHECK_REPORT` (and prints it) and quits. "Drawn" is two frames after what was
//! waited for is in the model, as Flutter's two `endOfFrame`.
//!
//! On a phone (M2 step 4, [`PhoneMeasure`]) the app opens nothing and quits not: asked by its launch intent, it says
//! in the log when the folder its session opened again is drawn, and when it is read, for
//! `scripts/makepad-measure.mjs` to time by the log's own clock, as it times the Flutter app. The engine's scan says
//! there too how far it got ([`scan_for_measure`]), and reads the tags and the covers in one pass when asked.

use crate::library::Model;
use jackbird_ui_engine::domain::types::TreeRowKind;
use jackbird_ui_engine::library::Intent;
use serde_json::{Map, Value, json};
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// What the search looks for: in the measure's folder (200 artists × 10 albums), ten artists' songs.
const QUERY: &str = "Artist 01";

/// How far down the rows are scrolled, in points, as Flutter's measure jumps.
pub const SCROLL: f64 = 4000.0;

/// What the measure asks of the app.
pub enum Ask {
    /// The folder opened.
    Open(String),
    /// Something sent to the engine.
    Send(Intent),
    /// The rows scrolled by [`SCROLL`].
    Scroll,
    /// The report written: the app quits.
    Quit,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Step {
    /// The app's first frames.
    Start,
    FirstRows,
    Read,
    Pause,
    Opened,
    Scrolled,
    Searched,
    Done,
}

pub struct Measure {
    folder: String,
    report: Option<PathBuf>,
    step: Step,
    /// Frames since the app started, or since what a step waits for was in the model.
    frames: u32,
    /// Whether what this step waits for is in the model (then two frames are drawn).
    met: bool,
    clock: Instant,
    times: Map<String, Value>,
    /// The rows sent before a folder was opened.
    rows_before: u64,
}

impl Measure {
    /// The measure, when the environment asks for it.
    pub fn from_env() -> Option<Measure> {
        std::env::var_os("JACKBIRD_MEASURE")?;
        let folder = std::env::var("JACKBIRD_LIBRARY_FOLDER").ok()?;
        Some(Measure {
            folder,
            report: std::env::var_os("JACKBIRD_CHECK_REPORT").map(PathBuf::from),
            step: Step::Start,
            frames: 0,
            met: false,
            clock: Instant::now(),
            times: Map::new(),
            rows_before: 0,
        })
    }

    fn ms(&self) -> Value {
        json!(self.clock.elapsed().as_millis() as u64)
    }

    /// The step after this one, from now.
    fn go(&mut self, step: Step) {
        self.step = step;
        self.frames = 0;
        self.met = false;
        self.clock = Instant::now();
    }

    /// Whether what this step waits for is drawn: in the model (`ready`), then two frames.
    fn drawn(&mut self, ready: bool) -> bool {
        if !self.met {
            self.met = ready;
            return false;
        }
        self.frames += 1;
        self.frames >= 2
    }

    /// A frame was drawn: what to do now. The app asks for the next frame while the measure runs.
    pub fn frame(&mut self, model: &Model) -> Vec<Ask> {
        // Ten minutes for any step.
        if self.step != Step::Done && self.clock.elapsed() > Duration::from_secs(600) {
            self.times.insert(
                "error".into(),
                json!(format!("no end to {:?} in ten minutes", self.step)),
            );
            return self.end();
        }
        match self.step {
            Step::Start => {
                self.frames += 1;
                if self.frames < 2 {
                    return Vec::new();
                }
                // When the app's first frame was drawn, for the driver to tell from when it started the app.
                let now = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map_or(0, |since| since.as_millis() as u64);
                self.times.insert("drawnAt".into(), json!(now));
                self.rows_before = model.rows_sent;
                self.go(Step::FirstRows);
                vec![Ask::Open(self.folder.clone())]
            }
            Step::FirstRows => {
                if self.drawn(model.rows_sent > self.rows_before && !model.rows.is_empty()) {
                    let first = self.ms();
                    self.times.insert("firstRows".into(), first);
                    self.step = Step::Read;
                    self.frames = 0;
                    self.met = false;
                }
                Vec::new()
            }
            Step::Read => {
                if model.read_whole() {
                    let read = self.ms();
                    self.times.insert("read".into(), read);
                    self.times
                        .insert("tracks".into(), json!(model.active().map_or(0, |root| root.loaded)));
                    self.go(Step::Pause);
                }
                Vec::new()
            }
            Step::Pause => {
                if self.clock.elapsed() < Duration::from_secs(1) {
                    return Vec::new();
                }
                let closed = model
                    .rows
                    .iter()
                    .find(|row| row.kind != Some(TreeRowKind::Track) && row.expanded != Some(true));
                self.times.insert("opened".into(), json!(-1));
                self.rows_before = model.rows_sent;
                self.go(Step::Opened);
                match closed {
                    Some(row) => vec![Ask::Send(Intent::ToggleFolder {
                        folder: row.album.clone(),
                    })],
                    None => {
                        self.go(Step::Scrolled);
                        vec![Ask::Scroll]
                    }
                }
            }
            Step::Opened => {
                if self.drawn(model.rows_sent > self.rows_before) {
                    let opened = self.ms();
                    self.times.insert("opened".into(), opened);
                    self.go(Step::Scrolled);
                    return vec![Ask::Scroll];
                }
                Vec::new()
            }
            Step::Scrolled => {
                if self.drawn(true) {
                    let scrolled = self.ms();
                    self.times.insert("scrolled".into(), scrolled);
                    self.go(Step::Searched);
                    return vec![Ask::Send(Intent::Search { query: QUERY.into() })];
                }
                Vec::new()
            }
            Step::Searched => {
                let found = model.found.as_ref().filter(|found| found.query == QUERY);
                if self.drawn(found.is_some()) {
                    let searched = self.ms();
                    self.times.insert("searched".into(), searched);
                    self.times
                        .insert("found".into(), json!(found.map_or(0, |found| found.total)));
                    self.times.insert("rows".into(), json!(model.rows.len()));
                    return self.end();
                }
                Vec::new()
            }
            Step::Done => Vec::new(),
        }
    }

    /// The report written and printed, and the app quits.
    fn end(&mut self) -> Vec<Ask> {
        self.step = Step::Done;
        let text = json!({ "measure": self.times }).to_string();
        println!("JACKBIRD-CHECK {text}");
        if let Some(report) = &self.report {
            let _ = std::fs::write(report, &text);
        }
        vec![Ask::Quit]
    }
}

/// The measure on a phone (M2 step 4): the app started by `scripts/makepad-measure.mjs` with the measure in its launch
/// intent (`JACKBIRD_PHONE_MEASURE=1` on a computer). It says in the log, by lines the script reads, when its first
/// frame is drawn, when the rows of the folder it opened again are, and when every song of it is read and drawn: the
/// times are the log's. Then it stays, as a person's app does, for the memory and a scroll.
pub struct PhoneMeasure {
    step: PhoneStep,
    /// Frames since what the step waits for was in the model.
    frames: u32,
    met: bool,
    /// Since the first frame: a read has ten minutes.
    clock: Instant,
    /// The folders the session opened again.
    reopened: usize,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum PhoneStep {
    Drawn,
    FirstRows,
    Read,
    Done,
}

/// A point of the phone's measure, in the log (read by scripts/makepad-measure.mjs).
fn point(said: &str) {
    makepad_widgets::log!("JACKBIRD-MEASURE {said}");
}

impl PhoneMeasure {
    /// The measure, when the launch intent (or a computer's environment) asks for it.
    pub fn asked(reopened: usize) -> Option<PhoneMeasure> {
        let asked = std::env::var_os("JACKBIRD_PHONE_MEASURE").is_some() || intent_asks();
        asked.then(|| PhoneMeasure {
            step: PhoneStep::Drawn,
            frames: 0,
            met: false,
            clock: Instant::now(),
            reopened,
        })
    }

    /// Whether what this step waits for is drawn: in the model (`ready`), then two frames.
    fn drawn(&mut self, ready: bool) -> bool {
        if !self.met {
            self.met = ready;
            return false;
        }
        self.frames += 1;
        if self.frames < 2 {
            return false;
        }
        self.frames = 0;
        self.met = false;
        true
    }

    /// A frame was drawn: the points reached said. Whether the measure wants another frame.
    pub fn frame(&mut self, model: &Model) -> bool {
        match self.step {
            PhoneStep::Drawn => {
                self.frames += 1;
                if self.frames < 2 {
                    return true;
                }
                self.frames = 0;
                point("drawn");
                self.clock = Instant::now();
                if self.reopened == 0 {
                    point("error no folder opened again");
                    self.step = PhoneStep::Done;
                    return false;
                }
                self.step = PhoneStep::FirstRows;
            }
            PhoneStep::FirstRows => {
                if self.drawn(!model.rows.is_empty() || !model.levels.rows.is_empty()) {
                    point("firstRows");
                    self.step = PhoneStep::Read;
                }
            }
            PhoneStep::Read => {
                if self.drawn(model.read_whole()) {
                    // The folder by its name, last (it may have spaces), and how many are open: the script measures
                    // one alone.
                    let (tracks, label) = model
                        .active()
                        .map_or((0, ""), |root| (root.loaded, root.label.as_str()));
                    point(&format!(
                        "read tracks={tracks} roots={} label={label}",
                        model.roots.len()
                    ));
                    self.step = PhoneStep::Done;
                    return false;
                }
            }
            PhoneStep::Done => return false,
        }
        if self.clock.elapsed() > Duration::from_secs(600) {
            point(&format!("error no end to {:?} in ten minutes", self.step));
            self.step = PhoneStep::Done;
            return false;
        }
        true
    }
}

/// The engine's scan, for the phone's measure, before any folder is opened: its points said in the log (`tagging`,
/// `tagged`, `covered`, `summing`, `summed`: `jackbird_ui_engine_host::scan::note_with`), and the tags and the covers
/// read in one pass when the launch intent asks (`{"measure": true, "scan": "once"}`; on a computer,
/// `JACKBIRD_SCAN=once`), to time one pass against two (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, 2026-12-15).
pub fn scan_for_measure() {
    let env = std::env::var_os("JACKBIRD_PHONE_MEASURE").is_some();
    let asked = intent();
    let measured = env || asked.as_ref().and_then(|asked| asked.get("measure")?.as_bool()) == Some(true);
    if !measured {
        return;
    }
    jackbird_ui_engine_host::scan::note_with(point);
    let once = std::env::var("JACKBIRD_SCAN").is_ok_and(|scan| scan == "once")
        || asked.as_ref().and_then(|asked| asked.get("scan")?.as_str()) == Some("once");
    if once {
        jackbird_ui_engine_host::scan::read_once(true);
    }
    point(&format!("scan passes={}", if once { 1 } else { 2 }));
}

/// The folder of the phone's Music, and the part of it, whose document provider the launch intent asks to time
/// (`{"bench": {"folder": "<name>", "under": "<path in it>"}}`, with the key `adb` set: scripts/makepad-measure.mjs
/// `--bench`); Android's. The app then opens no folder of its session, so that nothing else reads the phone's
/// folders meanwhile, and `FolderBench.java` times them on a thread of its own.
pub fn bench_asked() -> Option<(String, String)> {
    #[cfg(target_os = "android")]
    if let Some(Ok(json)) = crate::android::check_asked() {
        let asked: Value = serde_json::from_str(&json).ok()?;
        let bench = asked.get("bench")?;
        let folder = bench.get("folder")?.as_str()?.to_owned();
        let under = bench
            .get("under")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        return Some((folder, under));
    }
    None
}

/// Whether the launch intent asks for the measure (`{"measure": true}`, with the key `adb` set); Android's.
fn intent_asks() -> bool {
    intent()
        .and_then(|asked| asked.get("measure")?.as_bool())
        .unwrap_or(false)
}

/// What the launch intent asks, with the key `adb` set; Android's.
fn intent() -> Option<Value> {
    #[cfg(target_os = "android")]
    match crate::android::check_asked() {
        None => None,
        Some(Err(why)) => {
            makepad_widgets::log!("jackbird: check: refused, {why}");
            None
        }
        Some(Ok(json)) => serde_json::from_str(&json).ok(),
    }
    #[cfg(not(target_os = "android"))]
    None
}
