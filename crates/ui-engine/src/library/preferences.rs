//! The person's preferences (P7, step 1): one model for every interface, the web page's, the
//! desktop app's and the Flutter app's. From `src/lib/preferences.ts` and the stores that kept
//! their own (the rename pattern, the drop's patterns, the lookup's sources, the output).
//!
//! Where they are kept is the interface's (`localStorage`, the Flutter app's `preferences.json`):
//! it reads what it kept and hands it over once at start (`restorePreferences`, read leniently,
//! field by field, a value not understood taking its default), and keeps what the engine sends
//! (`preferences`), which comes only once they are restored, so the defaults never overwrite what
//! was kept. A change is `prefer` (only the fields given); the old ways of changing a part
//! (`renamePattern`, `dropPatterns`, `toggleLookupSource`…) change the preferences too.
//!
//! The engine applies its own parts: the songs shown in the library's tree, how one song follows
//! another, the rename tab's pattern and way, the drop's patterns and where the lookup looks. The
//! rest (the look, the tone, the language, the rows' height, the spectrum, the mini player, the output) is
//! the interface's to apply.

use super::lookup::SOURCES;
use super::rename::Direction;
use super::{Library, Request, player::Sound};
use crate::domain::drop::{
    DEFAULT_COMPILATION_PATTERN, DEFAULT_DROP_PATTERN, DEFAULT_READ_PATTERN, current_drop_pattern,
};
use crate::domain::lists::SmartList;
use crate::domain::lookup::LookupSource;
use crate::domain::output::OutputKind;
use crate::domain::rename::RENAME_PRESETS;
use crate::domain::shown_views::{VIEW_ORDER, default_shown, toggled_view};
pub use crate::domain::spectrum::{PeakFall, SpectrumLook};
use crate::domain::transition::{CROSSFADE_DEFAULT, DEFAULT_TRANSITION, Transition, crossfade_seconds_of};
use crate::domain::types::LibraryView;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The interface's tone: one of the two, or the system's.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Tone {
    /// The system's.
    #[default]
    Auto,
    /// Light.
    Light,
    /// Dark.
    Dark,
}

/// The interface's look: Deck, its hardware, or Colibrí, flat and grey
/// (RECORD/2026-12-15.colibri-theme.WIP.md). Deck until Colibrí is whole.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Look {
    /// Deck: keys, LEDs and a display.
    #[default]
    Deck,
    /// Colibrí.
    Colibri,
}

/// How tall the lists' rows are.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Density {
    /// As they were first drawn.
    Compact,
    /// The default.
    #[default]
    Comfortable,
    /// Taller.
    Spacious,
}

/// The person's preferences, as every interface shows and keeps them.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Preferences {
    /// The look.
    pub look: Look,
    /// The tone.
    pub tone: Tone,
    /// The language ("en", "es"), or "" for the system's.
    pub language: String,
    /// How tall the lists' rows are.
    pub density: Density,
    /// The library's views whose keys are shown, in their order (one at least).
    pub shown_views: Vec<LibraryView>,
    /// Files' tree shows the songs (off until turned on).
    pub songs_in_folders: bool,
    /// The other views' tree shows the songs (off until turned on).
    pub songs_in_views: bool,
    /// Artists' groups named with "The" last, "Beatles, The" (on until turned off); no tag changes.
    pub articles_last: bool,
    /// The display spectrum's look.
    pub spectrum_look: SpectrumLook,
    /// How its peaks fall.
    pub peak_fall: PeakFall,
    /// The mini player opens by itself when the window is left while playing.
    pub auto_mini: bool,
    /// How one song follows another.
    pub transition: Transition,
    /// The crossfade's length, in whole seconds from 1 to 12.
    pub crossfade_seconds: f64,
    /// The desktop app's output.
    pub output: OutputKind,
    /// The native player's device, or "" for the system's.
    pub output_device: String,
    /// An Android phone's "Bit-perfect to a USB DAC".
    pub bit_perfect: bool,
    /// An Android phone's player: jackbird's own (`crates/audio` through AAudio) in place of
    /// Media3's, a test of a USB DAC's bit-perfect output (M0,
    /// RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, 2026-12-07 22:40). Off until turned on.
    pub own_player: bool,
    /// A phone classifies its folders' songs only while it charges (on until turned off;
    /// RECORD/2026-12-15.song-classification.WIP.md, 1d): the analysis keeps its cores busy.
    pub classify_only_charging: bool,
    /// A radio from a server's music chooses from the other music of that server open in tabs too
    /// (someone's shared with one, one's own): on until turned off (the owner, 2026-12-20).
    pub suggest_shared: bool,
    /// The rename tab's pattern.
    pub rename_pattern: String,
    /// The rename tab's way.
    pub rename_direction: Direction,
    /// Where a dropped song goes.
    pub drop_pattern: String,
    /// How a dropped song's name is read.
    pub drop_read_pattern: String,
    /// Where a dropped compilation's song goes.
    pub drop_compilation_pattern: String,
    /// Where the album lookup looks (one at least).
    pub lookup_sources: Vec<LookupSource>,
    /// The smart lists (2d): searches kept by name, shown in every root's Lists.
    pub smart_lists: Vec<SmartList>,
}

impl Default for Preferences {
    fn default() -> Self {
        Preferences {
            look: Look::default(),
            tone: Tone::default(),
            language: String::new(),
            density: Density::default(),
            shown_views: default_shown(),
            songs_in_folders: false,
            songs_in_views: false,
            articles_last: true,
            spectrum_look: SpectrumLook::default(),
            peak_fall: PeakFall::default(),
            auto_mini: true,
            transition: DEFAULT_TRANSITION,
            crossfade_seconds: CROSSFADE_DEFAULT,
            output: OutputKind::default(),
            output_device: String::new(),
            bit_perfect: false,
            own_player: false,
            classify_only_charging: true,
            suggest_shared: true,
            rename_pattern: RENAME_PRESETS[0].into(),
            rename_direction: Direction::default(),
            drop_pattern: DEFAULT_DROP_PATTERN.into(),
            drop_read_pattern: DEFAULT_READ_PATTERN.into(),
            drop_compilation_pattern: DEFAULT_COMPILATION_PATTERN.into(),
            lookup_sources: SOURCES.to_vec(),
            smart_lists: Vec::new(),
        }
    }
}

/// A view shown or hidden in the library's head.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ShowView {
    /// The view.
    pub view: LibraryView,
    /// Shown.
    pub on: bool,
}

/// What `prefer` changes: the fields given (`showView` turns one view's key on or off; the last one
/// shown stays).
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct PreferencesChange {
    /// The look.
    pub look: Option<Look>,
    /// The tone.
    pub tone: Option<Tone>,
    /// The language, or "" for the system's.
    pub language: Option<String>,
    /// How tall the rows are.
    pub density: Option<Density>,
    /// The views shown, all of them.
    pub shown_views: Option<Vec<LibraryView>>,
    /// One view shown or hidden.
    pub show_view: Option<ShowView>,
    /// Files' tree shows the songs.
    pub songs_in_folders: Option<bool>,
    /// The other views' tree shows the songs.
    pub songs_in_views: Option<bool>,
    /// Artists' groups named with "The" last.
    pub articles_last: Option<bool>,
    /// The spectrum's look.
    pub spectrum_look: Option<SpectrumLook>,
    /// How its peaks fall.
    pub peak_fall: Option<PeakFall>,
    /// The mini player opens by itself.
    pub auto_mini: Option<bool>,
    /// How one song follows another.
    pub transition: Option<Transition>,
    /// The crossfade's length.
    pub crossfade_seconds: Option<f64>,
    /// The output.
    pub output: Option<OutputKind>,
    /// The native player's device, or "".
    pub output_device: Option<String>,
    /// Bit-perfect to a USB DAC.
    pub bit_perfect: Option<bool>,
    /// jackbird's own player on an Android phone.
    pub own_player: Option<bool>,
    /// A phone classifies only while it charges.
    pub classify_only_charging: Option<bool>,
    /// A radio chooses from the server's other music open too.
    pub suggest_shared: Option<bool>,
    /// The rename tab's pattern.
    pub rename_pattern: Option<String>,
    /// The rename tab's way.
    pub rename_direction: Option<Direction>,
    /// Where a dropped song goes.
    pub drop_pattern: Option<String>,
    /// How a dropped song's name is read.
    pub drop_read_pattern: Option<String>,
    /// Where a dropped compilation's song goes.
    pub drop_compilation_pattern: Option<String>,
    /// Where the lookup looks.
    pub lookup_sources: Option<Vec<LookupSource>>,
}

/// The engine's preferences, and whether they were restored (only then are they sent).
#[derive(Default)]
pub(super) struct Prefs {
    pub(super) now: Preferences,
    pub(super) restored: bool,
}

/// A field as kept, when it reads as `T`.
fn field<T: DeserializeOwned>(saved: &Value, key: &str) -> Option<T> {
    saved.get(key).and_then(|value| T::deserialize(value).ok())
}

/// The known ones of a list kept, each once, in `order`'s order (a list of names, or a
/// comma-separated text); none when nothing known is in it.
fn known_list<T: DeserializeOwned + PartialEq + Copy>(value: Option<&Value>, order: &[T]) -> Option<Vec<T>> {
    let names: Vec<Value> = match value? {
        Value::Array(items) => items.clone(),
        Value::String(text) => text.split(',').map(|one| Value::String(one.trim().into())).collect(),
        _ => return None,
    };
    let kept: Vec<T> = names.iter().filter_map(|name| T::deserialize(name).ok()).collect();
    let known: Vec<T> = order.iter().copied().filter(|one| kept.contains(one)).collect();
    (!known.is_empty()).then_some(known)
}

/// A text kept, when it is one and not empty.
fn text(saved: &Value, key: &str) -> Option<String> {
    saved
        .get(key)
        .and_then(Value::as_str)
        .filter(|text| !text.trim().is_empty())
        .map(Into::into)
}

/// The smart lists kept: each one understood with a name and a query, once by name.
fn smart_lists_of(value: Option<&Value>) -> Vec<SmartList> {
    let mut lists: Vec<SmartList> = Vec::new();
    for one in value.and_then(Value::as_array).into_iter().flatten() {
        let Ok(list) = serde_json::from_value::<SmartList>(one.clone()) else {
            continue;
        };
        let (name, query) = (list.name.trim(), list.query.trim());
        if !name.is_empty() && !query.is_empty() && !lists.iter().any(|kept| kept.name == name) {
            lists.push(SmartList {
                name: name.into(),
                query: query.into(),
            });
        }
    }
    lists
}

/// The preferences an interface kept (an object of the fields, as `preferences` sends them), read
/// leniently: each field not there, or not understood, takes its default.
pub fn preferences_of(saved: &Value) -> Preferences {
    let default = Preferences::default();
    Preferences {
        look: field(saved, "look").unwrap_or(default.look),
        tone: field(saved, "tone").unwrap_or(default.tone),
        language: field::<String>(saved, "language")
            .map(|language| language.trim().to_lowercase())
            .unwrap_or(default.language),
        density: field(saved, "density").unwrap_or(default.density),
        shown_views: known_list(saved.get("shownViews"), &VIEW_ORDER).unwrap_or(default.shown_views),
        songs_in_folders: field(saved, "songsInFolders").unwrap_or(default.songs_in_folders),
        songs_in_views: field(saved, "songsInViews").unwrap_or(default.songs_in_views),
        articles_last: field(saved, "articlesLast").unwrap_or(default.articles_last),
        spectrum_look: field(saved, "spectrumLook").unwrap_or(default.spectrum_look),
        peak_fall: field(saved, "peakFall").unwrap_or(default.peak_fall),
        auto_mini: field(saved, "autoMini").unwrap_or(default.auto_mini),
        transition: field(saved, "transition").unwrap_or(default.transition),
        crossfade_seconds: crossfade_seconds_of(saved.get("crossfadeSeconds").unwrap_or(&Value::Null)),
        output: field(saved, "output").unwrap_or(default.output),
        output_device: field::<String>(saved, "outputDevice").unwrap_or(default.output_device),
        bit_perfect: field(saved, "bitPerfect").unwrap_or(default.bit_perfect),
        own_player: field(saved, "ownPlayer").unwrap_or(default.own_player),
        classify_only_charging: field(saved, "classifyOnlyCharging").unwrap_or(default.classify_only_charging),
        suggest_shared: field(saved, "suggestShared").unwrap_or(default.suggest_shared),
        rename_pattern: text(saved, "renamePattern").unwrap_or(default.rename_pattern),
        rename_direction: field(saved, "renameDirection").unwrap_or(default.rename_direction),
        drop_pattern: text(saved, "dropPattern")
            .map(current_drop_pattern)
            .unwrap_or(default.drop_pattern),
        drop_read_pattern: text(saved, "dropReadPattern").unwrap_or(default.drop_read_pattern),
        drop_compilation_pattern: text(saved, "dropCompilationPattern").unwrap_or(default.drop_compilation_pattern),
        lookup_sources: known_list(saved.get("lookupSources"), &SOURCES).unwrap_or(default.lookup_sources),
        smart_lists: smart_lists_of(saved.get("smartLists")),
    }
}

impl Preferences {
    /// These, with `change`'s fields; a value that cannot be (no view shown, no source, a fade out
    /// of range) leaves the one there was.
    fn changed(mut self, change: PreferencesChange) -> Preferences {
        let PreferencesChange {
            look,
            tone,
            language,
            density,
            shown_views,
            show_view,
            songs_in_folders,
            songs_in_views,
            articles_last,
            spectrum_look,
            peak_fall,
            auto_mini,
            transition,
            crossfade_seconds,
            output,
            output_device,
            bit_perfect,
            own_player,
            classify_only_charging,
            suggest_shared,
            rename_pattern,
            rename_direction,
            drop_pattern,
            drop_read_pattern,
            drop_compilation_pattern,
            lookup_sources,
        } = change;
        let pattern = |given: Option<String>, now: &mut String| {
            if let Some(given) = given {
                *now = given;
            }
        };
        if let Some(look) = look {
            self.look = look;
        }
        if let Some(tone) = tone {
            self.tone = tone;
        }
        if let Some(language) = language {
            self.language = language.trim().to_lowercase();
        }
        if let Some(density) = density {
            self.density = density;
        }
        if let Some(views) = shown_views {
            let known: Vec<LibraryView> = VIEW_ORDER.into_iter().filter(|view| views.contains(view)).collect();
            if !known.is_empty() {
                self.shown_views = known;
            }
        }
        if let Some(ShowView { view, on }) = show_view {
            self.shown_views = toggled_view(&self.shown_views, view, on);
        }
        if let Some(on) = songs_in_folders {
            self.songs_in_folders = on;
        }
        if let Some(on) = songs_in_views {
            self.songs_in_views = on;
        }
        if let Some(on) = articles_last {
            self.articles_last = on;
        }
        if let Some(look) = spectrum_look {
            self.spectrum_look = look;
        }
        if let Some(fall) = peak_fall {
            self.peak_fall = fall;
        }
        if let Some(on) = auto_mini {
            self.auto_mini = on;
        }
        if let Some(transition) = transition {
            self.transition = transition;
        }
        if let Some(seconds) = crossfade_seconds {
            self.crossfade_seconds = crossfade_seconds_of(&Value::from(seconds));
        }
        if let Some(output) = output {
            self.output = output;
        }
        if let Some(device) = output_device {
            self.output_device = device;
        }
        if let Some(on) = bit_perfect {
            self.bit_perfect = on;
        }
        if let Some(on) = own_player {
            self.own_player = on;
        }
        if let Some(on) = classify_only_charging {
            self.classify_only_charging = on;
        }
        if let Some(on) = suggest_shared {
            self.suggest_shared = on;
        }
        pattern(rename_pattern, &mut self.rename_pattern);
        if let Some(direction) = rename_direction {
            self.rename_direction = direction;
        }
        pattern(drop_pattern, &mut self.drop_pattern);
        pattern(drop_read_pattern, &mut self.drop_read_pattern);
        pattern(drop_compilation_pattern, &mut self.drop_compilation_pattern);
        if let Some(sources) = lookup_sources {
            let known: Vec<LookupSource> = SOURCES.into_iter().filter(|one| sources.contains(one)).collect();
            if !known.is_empty() {
                self.lookup_sources = known;
            }
        }
        self
    }
}

impl Library {
    /// The preferences an interface kept, handed over at start: from now on they are sent.
    pub(super) fn restore_preferences(&mut self, saved: &Value) {
        self.prefs.now = preferences_of(saved);
        // One's smart lists heard from the service already: theirs, not the device's.
        if let Some(lists) = self.kept_smart_lists() {
            self.prefs.now.smart_lists = lists;
        }
        self.prefs.restored = true;
        self.apply_preferences();
    }

    /// Some preferences changed.
    pub(super) fn prefer(&mut self, change: PreferencesChange) {
        self.prefs.now = std::mem::take(&mut self.prefs.now).changed(change);
        self.apply_preferences();
    }

    /// The lookup looks in a source or not; one at least stays.
    pub(super) fn toggle_lookup_source(&mut self, source: LookupSource, on: bool) {
        let sources = &self.prefs.now.lookup_sources;
        let next: Vec<LookupSource> = SOURCES
            .into_iter()
            .filter(|one| if *one == source { on } else { sources.contains(one) })
            .collect();
        self.prefer(PreferencesChange {
            lookup_sources: Some(next),
            ..PreferencesChange::default()
        });
    }

    /// The engine's parts of the preferences, where its parts read them.
    pub(super) fn apply_preferences(&mut self) {
        let now = &self.prefs.now;
        self.player.sound = Sound {
            transition: now.transition,
            crossfade_seconds: now.crossfade_seconds,
        };
        self.renamer.pattern = now.rename_pattern.clone();
        self.renamer.direction = now.rename_direction;
        self.drops.pattern = now.drop_pattern.clone();
        self.drops.read_pattern = now.drop_read_pattern.clone();
        self.drops.compilation_pattern = now.drop_compilation_pattern.clone();
        self.lookup.sources = now.lookup_sources.clone();
        self.shelf_dirty = true;
    }

    /// The search kept as a smart list (2d), named as it is written, when it has a filter and is
    /// not kept already; said in a toast.
    pub(super) fn save_smart_list(&mut self, requests: &mut Vec<Request>) {
        let query = self.query.trim().to_owned();
        if !self.can_save_smart(&query) {
            return;
        }
        self.prefs.now.smart_lists.push(SmartList {
            name: query.clone(),
            query: query.clone(),
        });
        self.shelf_dirty = true;
        self.keep_smart_lists(requests);
        self.events.push(super::Patch::Toast(
            crate::wire::Text::new("smart.saved").with("name", &query),
        ));
    }

    /// Whether a search can be kept as a smart list: it has a filter, and no list keeps it.
    pub(super) fn can_save_smart(&self, query: &str) -> bool {
        let query = query.trim();
        !crate::domain::filters::parse_query(query).filters.is_empty()
            && !self
                .prefs
                .now
                .smart_lists
                .iter()
                .any(|list| list.query == query || list.name == query)
    }

    /// A smart list forgotten.
    pub(super) fn delete_smart_list(&mut self, name: &str, requests: &mut Vec<Request>) {
        self.prefs.now.smart_lists.retain(|list| list.name != name);
        self.shelf_dirty = true;
        self.keep_smart_lists(requests);
    }

    /// The preferences to send: once restored.
    pub(super) fn preferences_view(&self) -> Option<&Preferences> {
        self.prefs.restored.then_some(&self.prefs.now)
    }
}
