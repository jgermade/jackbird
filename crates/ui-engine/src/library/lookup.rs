//! The album lookup (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, P3, step 7), from
//! `src/lib/lookup.ts`: the rename tab's third way, the tags from a database.
//!
//! - **What to look for.** The album and artist the dialog's tracks share (`lookup_terms`), typed
//!   over; afresh when the dialog's tracks are others.
//! - **Where.** MusicBrainz, Discogs, or both, as the interface keeps them; Discogs' token,
//!   optional, the interface's to keep and the engine's to send.
//! - **The requests** are effects ([`Effect::Fetch`]), the engine's pace: each source one at a
//!   time, no sooner than it allows (MusicBrainz one a second; Discogs 25 a minute, 60 with a
//!   token), asked again twice at most when busy (503) or asked too much (429).
//! - **The releases found**, both sources' in one list, the best fit first; a source that fails
//!   says so beside the other's.
//! - **The one chosen**, read whole: which file is which of its tracks, per file what would change,
//!   the fields to write (every one that changes, at first), and its cover (MusicBrainz's, from the
//!   Cover Art Archive, fetched and scaled by the interface: [`Effect::FetchCover`]), ticked at
//!   first only where no file has one.
//! - **Applying** is step 1's save of the fields ticked (and the cover) to the files they change.

use super::{Effect, Kind, Library, Outcome, Patch, Request, SaveItem};
use crate::domain::lookup::{
    LookupChange, LookupField, LookupPlan, LookupSource, Release, ReleaseTrack, changed_fields, cover_art_url,
    cover_wanted, discogs_headers, discogs_release, discogs_release_url, discogs_search, discogs_search_url,
    is_lookup_id, lookup_plan, lookup_terms, merge_candidates, music_brainz_release, music_brainz_release_url,
    music_brainz_search, music_brainz_search_url, pace_of, pair_tracks, score_release, with_changes,
};
use crate::domain::types::Track;
use crate::wire::Text;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

/// Every source, in the order they are offered.
pub const SOURCES: [LookupSource; 2] = [LookupSource::Musicbrainz, LookupSource::Discogs];
/// How many releases a search asks for.
const LIMIT: f64 = 10.0;
/// Asked again at most this many times when busy or asked too much.
const RETRIES: u32 = 2;
/// The largest side a cover is kept at, as the edit dialog's picture.
pub const COVER_MAX: u32 = 1000;

/// A source's name, as the texts say it.
pub fn source_name(source: LookupSource) -> &'static str {
    match source {
        LookupSource::Musicbrainz => "MusicBrainz",
        LookupSource::Discogs => "Discogs",
    }
}

/// A release found, and how well it fits the files, 0 to 100.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Candidate {
    /// Its summary.
    pub release: Release,
    /// Its fit.
    pub fit: u32,
}

/// What is being asked.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum LookupBusy {
    /// The releases.
    Search,
    /// The one chosen, whole.
    Release,
}

/// Where the chosen release's cover is.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum CoverState {
    /// Being fetched.
    Loading,
    /// Here.
    Ready,
    /// It has none.
    #[serde(rename = "none")]
    Missing,
    /// Discogs' pictures cannot be read by a page (their server does not allow it).
    Discogs,
}

/// The chosen release's cover.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LookupCover {
    /// Where it is; none before a release is chosen.
    pub state: Option<CoverState>,
    /// The picture, scaled, as a data URL.
    pub data_url: String,
    /// Written with the fields.
    pub on: bool,
}

/// One file of the chosen release's plan, as the table shows it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PlanView {
    /// The file.
    pub track_id: String,
    /// Its file's name.
    pub name: String,
    /// The release's track it is.
    pub track: Option<ReleaseTrack>,
    /// What would change.
    pub changes: Vec<LookupChange>,
}

/// The release chosen.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ChosenView {
    /// It, whole.
    pub release: Release,
    /// Its fit.
    pub fit: u32,
    /// Per file, what would change.
    pub plans: Vec<PlanView>,
    /// The fields some file would change, as the table's columns (the ids apart).
    pub columns: Vec<LookupField>,
    /// The ids some file would change, under one box.
    pub ids: Vec<LookupField>,
    /// The files paired with none of its tracks.
    pub unpaired: u32,
}

/// The lookup, as its panel shows it.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LookupView {
    /// The album looked for.
    pub album: String,
    /// Its artist.
    pub artist: String,
    /// Where to look.
    pub sources: Vec<LookupSource>,
    /// Whether Discogs' token is known.
    pub token: bool,
    /// What is being asked.
    pub busy: Option<LookupBusy>,
    /// What failed, each source's.
    pub errors: Vec<Text>,
    /// Searched at least once (an empty list then says nothing was found).
    pub searched: bool,
    /// The releases found, the best fit first.
    pub candidates: Vec<Candidate>,
    /// The one chosen.
    pub chosen: Option<ChosenView>,
    /// The fields ticked.
    pub fields: Vec<LookupField>,
    /// Its cover.
    pub cover: LookupCover,
    /// The files the fields ticked (and the cover) would change.
    pub count: u32,
}

/// What a request was for.
#[derive(Clone, Debug)]
pub(super) enum Step {
    Search {
        search: u64,
        source: LookupSource,
        url: String,
    },
    Release {
        search: u64,
        source: LookupSource,
        url: String,
    },
    Cover {
        release: String,
    },
}

impl Step {
    fn source(&self) -> Option<LookupSource> {
        match self {
            Self::Search { source, .. } | Self::Release { source, .. } => Some(*source),
            Self::Cover { .. } => None,
        }
    }
}

/// A request waiting for its line.
struct Ask {
    step: Step,
    attempt: u32,
}

/// A source's releases found, or why not.
type Answer = Result<Vec<Candidate>, Text>;

/// A source's line: one request at a time, at its pace.
#[derive(Default)]
struct Line {
    last: f64,
    busy: bool,
    waiting: VecDeque<Ask>,
}

struct Chosen {
    release: Release,
    fit: u32,
    plans: Vec<LookupPlan>,
}

/// The lookup's state.
pub(super) struct Lookup {
    album: String,
    artist: String,
    sources: Vec<LookupSource>,
    token: String,
    busy: Option<LookupBusy>,
    errors: Vec<Text>,
    searched: bool,
    candidates: Vec<Candidate>,
    chosen: Option<Chosen>,
    fields: Vec<LookupField>,
    cover: LookupCover,
    /// The cover offered ticked (no file has one).
    cover_wanted: bool,
    /// The tracks looked up for (their ids).
    looked_for: Option<String>,
    /// Bumped at each search, choice or start afresh: older answers are dropped.
    search: u64,
    /// A search's answers, by source, as they come.
    answers: Vec<(LookupSource, Option<Answer>)>,
    lines: [Line; 2],
}

impl Default for Lookup {
    fn default() -> Self {
        Self {
            album: String::new(),
            artist: String::new(),
            sources: SOURCES.to_vec(),
            token: String::new(),
            busy: None,
            errors: Vec::new(),
            searched: false,
            candidates: Vec::new(),
            chosen: None,
            fields: Vec::new(),
            cover: LookupCover::default(),
            cover_wanted: false,
            looked_for: None,
            search: 0,
            answers: Vec::new(),
            lines: [Line::default(), Line::default()],
        }
    }
}

const fn line_of(source: LookupSource) -> usize {
    match source {
        LookupSource::Musicbrainz => 0,
        LookupSource::Discogs => 1,
    }
}

impl Library {
    /// Where to look and Discogs' token, as the interface keeps them.
    pub(super) fn lookup_settings(&mut self, sources: Vec<LookupSource>, token: String) {
        let sources: Vec<LookupSource> = SOURCES.into_iter().filter(|one| sources.contains(one)).collect();
        self.lookup.sources = if sources.is_empty() { SOURCES.to_vec() } else { sources };
        self.lookup.token = token.trim().into();
    }

    /// Looks in a source or not; one at least stays.
    pub(super) fn toggle_lookup_source(&mut self, source: LookupSource, on: bool) {
        let lookup = &mut self.lookup;
        let next: Vec<LookupSource> = SOURCES
            .into_iter()
            .filter(|one| {
                if *one == source {
                    on
                } else {
                    lookup.sources.contains(one)
                }
            })
            .collect();
        if !next.is_empty() {
            lookup.sources = next;
        }
    }

    /// The album or the artist typed.
    pub(super) fn lookup_terms(&mut self, album: Option<String>, artist: Option<String>) {
        if let Some(album) = album {
            self.lookup.album = album;
        }
        if let Some(artist) = artist {
            self.lookup.artist = artist;
        }
    }

    /// Afresh when the dialog's tracks are others than the last ones looked up for (while its
    /// Rename tab shows).
    pub(super) fn lookup_follow(&mut self) {
        if !self.dialog_open_on_rename() {
            return;
        }
        let tracks = self.dialog_tracks_owned();
        let key = tracks
            .iter()
            .map(|track| track.id.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        if self.lookup.looked_for.as_deref() != Some(key.as_str()) {
            self.lookup_reset(key, &tracks);
        }
    }

    fn lookup_reset(&mut self, key: String, tracks: &[Track]) {
        let terms = lookup_terms(tracks);
        let lookup = &mut self.lookup;
        lookup.looked_for = Some(key);
        lookup.album = terms.album;
        lookup.artist = terms.artist;
        lookup.busy = None;
        lookup.errors.clear();
        lookup.searched = false;
        lookup.candidates.clear();
        lookup.chosen = None;
        lookup.fields.clear();
        lookup.cover = LookupCover::default();
        lookup.search += 1;
        lookup.answers.clear();
    }

    /// Looks the album up in the sources chosen, side by side.
    pub(super) fn search_releases(&mut self, requests: &mut Vec<Request>) {
        let lookup = &mut self.lookup;
        if lookup.busy.is_some() || (lookup.album.trim().is_empty() && lookup.artist.trim().is_empty()) {
            return;
        }
        lookup.busy = Some(LookupBusy::Search);
        lookup.errors.clear();
        lookup.chosen = None;
        lookup.search += 1;
        let search = lookup.search;
        lookup.answers = lookup.sources.iter().map(|source| (*source, None)).collect();
        let asks: Vec<Ask> = lookup
            .sources
            .iter()
            .map(|&source| Ask {
                step: Step::Search {
                    search,
                    source,
                    url: match source {
                        LookupSource::Musicbrainz => music_brainz_search_url(&lookup.album, &lookup.artist, LIMIT),
                        LookupSource::Discogs => discogs_search_url(&lookup.album, &lookup.artist, LIMIT),
                    },
                },
                attempt: 0,
            })
            .collect();
        for ask in asks {
            self.lookup_ask(ask, requests);
        }
    }

    /// Reads a candidate whole and plans it for the dialog's tracks.
    pub(super) fn choose_release(&mut self, source: LookupSource, id: &str, requests: &mut Vec<Request>) {
        let lookup = &mut self.lookup;
        if lookup.busy.is_some() {
            return;
        }
        lookup.busy = Some(LookupBusy::Release);
        lookup.errors.clear();
        lookup.search += 1;
        let url = match source {
            LookupSource::Musicbrainz => music_brainz_release_url(id),
            LookupSource::Discogs => discogs_release_url(id),
        };
        let step = Step::Release {
            search: lookup.search,
            source,
            url,
        };
        self.lookup_ask(Ask { step, attempt: 0 }, requests);
    }

    /// Back to the candidates.
    pub(super) fn leave_release(&mut self) {
        let lookup = &mut self.lookup;
        lookup.chosen = None;
        lookup.fields.clear();
        lookup.cover = LookupCover::default();
    }

    /// Ticks or unticks a field to write.
    pub(super) fn toggle_lookup_field(&mut self, field: LookupField, on: bool) {
        let fields = &mut self.lookup.fields;
        fields.retain(|one| *one != field);
        if on {
            fields.push(field);
        }
    }

    /// Ticks or unticks the ids, all together.
    pub(super) fn toggle_lookup_ids(&mut self, on: bool) {
        let ids: Vec<LookupField> = self
            .chosen_fields()
            .into_iter()
            .filter(|field| is_lookup_id(*field))
            .collect();
        for id in ids {
            self.toggle_lookup_field(id, on);
        }
    }

    /// Ticks or unticks the cover.
    pub(super) fn toggle_lookup_cover(&mut self, on: bool) {
        let cover = &mut self.lookup.cover;
        if cover.state == Some(CoverState::Ready) {
            cover.on = on;
        }
    }

    fn chosen_fields(&self) -> Vec<LookupField> {
        self.lookup
            .chosen
            .as_ref()
            .map_or_else(Vec::new, |chosen| changed_fields(&chosen.plans))
    }

    /// The cover's data URL, when ticked and here.
    fn cover_on(&self) -> Option<&str> {
        let cover = &self.lookup.cover;
        (cover.on && cover.state == Some(CoverState::Ready)).then_some(cover.data_url.as_str())
    }

    /// Whether a plan writes something with the fields ticked (and the cover).
    fn writes(&self, plan: &LookupPlan) -> bool {
        (self.cover_on().is_some() && plan.track.is_some())
            || plan
                .changes
                .iter()
                .any(|change| self.lookup.fields.contains(&change.field))
    }

    /// Writes the fields ticked to the files they change: step 1's save, a job.
    pub(super) fn apply_lookup(&mut self, job: u64, requests: &mut Vec<Request>) {
        let tracks = self.dialog_tracks_owned();
        let cover = self.cover_on().map(str::to_string);
        let items: Vec<SaveItem> = self.lookup.chosen.as_ref().map_or_else(Vec::new, |chosen| {
            chosen
                .plans
                .iter()
                .filter(|plan| self.writes(plan))
                .filter_map(|plan| {
                    let track = tracks.iter().find(|track| track.id == plan.track_id)?;
                    let mut metadata = with_changes(&track.metadata, &plan.changes, &self.lookup.fields);
                    // The cover to every file paired with a track of the release.
                    if let Some(cover) = cover.as_ref().filter(|_| plan.track.is_some()) {
                        metadata.cover_data_url = Some(cover.clone());
                    }
                    Some(SaveItem {
                        track: track.id.clone(),
                        metadata,
                    })
                })
                .collect()
        });
        let Some(root) = self.active.clone().filter(|_| !items.is_empty()) else {
            self.events.push(Patch::JobDone {
                job,
                ok: false,
                stale: false,
            });
            return;
        };
        let scope = self.dialog.scope;
        self.dialog.job = Some(job);
        self.save_tags(job, &root, items, scope, requests);
    }

    /// A request in its source's line: sent when the line is free, no sooner than its pace.
    fn lookup_ask(&mut self, ask: Ask, requests: &mut Vec<Request>) {
        let Some(source) = ask.step.source() else { return };
        let line = &mut self.lookup.lines[line_of(source)];
        if line.busy {
            line.waiting.push_back(ask);
            return;
        }
        self.lookup_send(source, ask, 0.0, requests);
    }

    /// Sends a request after its line's pace (and `extra`, a retry's wait), at least.
    fn lookup_send(&mut self, source: LookupSource, ask: Ask, extra: f64, requests: &mut Vec<Request>) {
        let now = self.now();
        let token = self.lookup.token.clone();
        let line = &mut self.lookup.lines[line_of(source)];
        let pace = f64::from(pace_of(source, &token));
        let delay_ms = (line.last + pace - now).max(extra).max(0.0);
        line.busy = true;
        line.last = now + delay_ms;
        let headers = match source {
            LookupSource::Discogs => discogs_headers(&token),
            LookupSource::Musicbrainz => Default::default(),
        };
        let (Step::Search { url, .. } | Step::Release { url, .. }) = &ask.step else {
            return;
        };
        let url = url.clone();
        self.lookup_effect(
            Effect::Fetch { url, headers, delay_ms },
            Kind::Lookup(ask.step, ask.attempt),
            requests,
        );
    }

    /// An effect of the lookup's: no root's.
    fn lookup_effect(&mut self, effect: Effect, kind: Kind, requests: &mut Vec<Request>) {
        let wait = super::Wait {
            root: String::new(),
            generation: 0,
            kind,
        };
        self.request(effect, Some(wait), requests);
    }

    /// A request answered.
    pub(super) fn lookup_done(&mut self, step: Step, attempt: u32, outcome: Outcome, requests: &mut Vec<Request>) {
        let source = match step {
            Step::Cover { release } => {
                self.cover_done(release, outcome);
                return;
            }
            Step::Search { source, .. } | Step::Release { source, .. } => source,
        };
        // Busy (503, MusicBrainz's way of saying "slower") or too many (429): asked again, twice at
        // most, a little later each time.
        if let Outcome::Fetched { status: 503 | 429, .. } = outcome
            && attempt < RETRIES
        {
            let pace = f64::from(pace_of(source, &self.lookup.token));
            let ask = Ask {
                step,
                attempt: attempt + 1,
            };
            self.lookup.lines[line_of(source)].last = self.now();
            self.lookup_send(source, ask, pace * f64::from(attempt + 2), requests);
            return;
        }
        let now = self.now();
        let line = &mut self.lookup.lines[line_of(source)];
        line.last = now;
        line.busy = false;
        if let Some(next) = line.waiting.pop_front() {
            self.lookup_send(source, next, 0.0, requests);
        }
        let answer: Result<serde_json::Value, Text> = match outcome {
            Outcome::Fetched { status, text } if (200..300).contains(&status) => {
                serde_json::from_str(&text).map_err(|_| Text::new("lookup.failed"))
            }
            Outcome::Fetched { status, .. } => Err(Text::new("lookup.failedStatus")
                .with("source", source_name(source))
                .with("status", status)),
            Outcome::Failed { message, .. } if !message.is_empty() => Err(Text::plain(&message)),
            _ => Err(Text::new("lookup.failed")),
        };
        match step {
            Step::Search { search, source, .. } => self.searched(search, source, answer),
            Step::Release { search, source, .. } => self.release_read(search, source, answer, requests),
            Step::Cover { .. } => {}
        }
    }

    fn searched(&mut self, search: u64, source: LookupSource, answer: Result<serde_json::Value, Text>) {
        if search != self.lookup.search {
            return;
        }
        let files = self.dialog_tracks_owned();
        let found = answer.map(|json| {
            let releases = match source {
                LookupSource::Musicbrainz => music_brainz_search(&json),
                LookupSource::Discogs => discogs_search(&json),
            };
            releases
                .into_iter()
                .map(|release| Candidate {
                    fit: fit_of(score_release(&files, &release, self.collator.as_ref())),
                    release,
                })
                .collect::<Vec<_>>()
        });
        let lookup = &mut self.lookup;
        if let Some(slot) = lookup.answers.iter_mut().find(|(one, _)| *one == source) {
            slot.1 = Some(found);
        }
        if lookup.answers.iter().any(|(_, answer)| answer.is_none()) {
            return;
        }
        let answers = std::mem::take(&mut lookup.answers);
        let mut lists = Vec::new();
        for (_, answer) in answers {
            match answer {
                Some(Ok(list)) => lists.push(list),
                Some(Err(why)) => lookup.errors.push(why),
                None => {}
            }
        }
        lookup.searched = !lists.is_empty();
        lookup.candidates = merge_candidates(&lists, |candidate| f64::from(candidate.fit));
        lookup.busy = None;
    }

    fn release_read(
        &mut self,
        search: u64,
        source: LookupSource,
        answer: Result<serde_json::Value, Text>,
        requests: &mut Vec<Request>,
    ) {
        if search != self.lookup.search {
            return;
        }
        self.lookup.busy = None;
        let json = match answer {
            Ok(json) => json,
            Err(why) => {
                self.lookup.errors.push(why);
                return;
            }
        };
        let release = match source {
            LookupSource::Musicbrainz => music_brainz_release(&json),
            LookupSource::Discogs => discogs_release(&json),
        };
        let files = self.dialog_tracks_owned();
        let pairs = pair_tracks(&files, &release.tracks, self.collator.as_ref());
        let plans = lookup_plan(&pairs, &release);
        let fit = fit_of(score_release(&files, &release, self.collator.as_ref()));
        let lookup = &mut self.lookup;
        lookup.fields = changed_fields(&plans);
        lookup.cover_wanted = cover_wanted(&files);
        lookup.cover = LookupCover {
            state: Some(match source {
                LookupSource::Musicbrainz => CoverState::Loading,
                LookupSource::Discogs => CoverState::Discogs,
            }),
            ..LookupCover::default()
        };
        let id = release.id.clone();
        lookup.chosen = Some(Chosen { release, fit, plans });
        if source == LookupSource::Musicbrainz {
            let url = cover_art_url(&id, 1200);
            self.lookup_effect(
                Effect::FetchCover { url, max: COVER_MAX },
                Kind::Lookup(Step::Cover { release: id }, 0),
                requests,
            );
        }
    }

    /// The chosen release's cover, if it is still the one chosen.
    fn cover_done(&mut self, release: String, outcome: Outcome) {
        let lookup = &mut self.lookup;
        if lookup.chosen.as_ref().is_none_or(|chosen| chosen.release.id != release) {
            return;
        }
        lookup.cover = match outcome {
            Outcome::Picture { data_url } => LookupCover {
                state: Some(CoverState::Ready),
                data_url,
                on: lookup.cover_wanted,
            },
            _ => LookupCover {
                state: Some(CoverState::Missing),
                ..LookupCover::default()
            },
        };
    }

    /// What the lookup's panel shows.
    pub(super) fn lookup_view(&self) -> LookupView {
        let lookup = &self.lookup;
        let chosen = lookup.chosen.as_ref().map(|chosen| {
            let names = self.dialog_tracks();
            let fields = changed_fields(&chosen.plans);
            ChosenView {
                release: chosen.release.clone(),
                fit: chosen.fit,
                plans: chosen
                    .plans
                    .iter()
                    .map(|plan| PlanView {
                        track_id: plan.track_id.clone(),
                        name: names
                            .iter()
                            .find(|track| track.id == plan.track_id)
                            .map_or_else(|| plan.track_id.clone(), |track| track.name.clone()),
                        track: plan.track.clone(),
                        changes: plan.changes.clone(),
                    })
                    .collect(),
                columns: fields.iter().copied().filter(|field| !is_lookup_id(*field)).collect(),
                ids: fields.iter().copied().filter(|field| is_lookup_id(*field)).collect(),
                unpaired: chosen.plans.iter().filter(|plan| plan.track.is_none()).count() as u32,
            }
        });
        let count = lookup.chosen.as_ref().map_or(0, |chosen| {
            chosen.plans.iter().filter(|plan| self.writes(plan)).count() as u32
        });
        LookupView {
            album: lookup.album.clone(),
            artist: lookup.artist.clone(),
            sources: lookup.sources.clone(),
            token: !lookup.token.is_empty(),
            busy: lookup.busy,
            errors: lookup.errors.clone(),
            searched: lookup.searched,
            candidates: lookup.candidates.clone(),
            chosen,
            fields: lookup.fields.clone(),
            cover: lookup.cover.clone(),
            count,
        }
    }
}

/// A fit, 0 to 1, as 0 to 100.
fn fit_of(score: f64) -> u32 {
    (score * 100.0).round().max(0.0) as u32
}
