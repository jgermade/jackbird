//! The app's times on a large folder (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, M2 step 1), taken as the
//! Flutter app's `lib/measure.dart` takes them and driven by `scripts/measure-apps.mjs`: with `JACKBIRD_MEASURE=1`
//! the app opens `JACKBIRD_LIBRARY_FOLDER` itself once its first frame is drawn, times what a person waits for,
//! writes the report to `JACKBIRD_CHECK_REPORT` (and prints it) and quits. "Drawn" is two frames after what was
//! waited for is in the model, as Flutter's two `endOfFrame`.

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
