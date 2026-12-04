//! The shared fixtures (`fixtures/helpers/*.json`, RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md,
//! D7): every case run against the Rust function its TypeScript name maps to. `npm test` runs the
//! same files against `src/helpers/`, so the two cannot drift. See `fixtures/helpers/README.md`.

use jackbird_ui_engine::domain::*;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::path::Path;

/// One function: its arguments in, its result out as JSON, or the error it gave.
type Call = fn(&[Value]) -> Result<Value, String>;

/// The argument at `at`, as the function takes it (a missing one is `null`).
fn arg<T: DeserializeOwned>(args: &[Value], at: usize) -> T {
    let value = args.get(at).cloned().unwrap_or(Value::Null);
    serde_json::from_value(value.clone()).unwrap_or_else(|error| panic!("argument {at} ({value}): {error}"))
}

/// A `{ "$date": "YYYY-MM-DDTHH:MM:SS(.sss)Z" }` argument, as milliseconds since 1970.
fn date(args: &[Value], at: usize) -> i64 {
    let iso = args[at]["$date"].as_str().expect("a $date");
    let (day, time) = iso.trim_end_matches('Z').split_once('T').unwrap_or((iso, "00:00:00"));
    let start = js::parse_day(day).expect("a day");
    let (clock, millis) = time.split_once('.').unwrap_or((time, "0"));
    let seconds: i64 = clock
        .split(':')
        .map(|part| part.parse::<i64>().expect("a time"))
        .fold(0, |total, part| total * 60 + part);
    start + seconds * 1000 + format!("{millis:0<3}")[..3].parse::<i64>().expect("milliseconds")
}

/// A `{ "$bytes": "<base64>" }` argument.
fn bytes(args: &[Value], at: usize) -> Vec<u8> {
    let text = args[at]["$bytes"].as_str().expect("$bytes");
    let digit = |c: u8| match c {
        b'A'..=b'Z' => c - b'A',
        b'a'..=b'z' => c - b'a' + 26,
        b'0'..=b'9' => c - b'0' + 52,
        b'+' => 62,
        _ => 63,
    };
    let digits: Vec<u8> = text.bytes().filter(|&c| c != b'=').map(digit).collect();
    digits
        .chunks(4)
        .flat_map(|chunk| {
            let n = chunk
                .iter()
                .enumerate()
                .fold(0u32, |n, (at, &d)| n | u32::from(d) << (18 - 6 * at));
            let [_, a, b, c] = n.to_be_bytes();
            [a, b, c].into_iter().take(chunk.len() - 1)
        })
        .collect()
}

fn out(value: impl serde::Serialize) -> Result<Value, String> {
    Ok(serde_json::to_value(value).expect("a result as JSON"))
}

/// The Rust function of each TypeScript one, by `module.function`.
fn functions() -> BTreeMap<&'static str, Call> {
    let mut map: BTreeMap<&'static str, Call> = BTreeMap::new();
    map.insert("version.isNewerVersion", |a| {
        out(version::is_newer_version(
            arg::<Option<String>>(a, 0).as_deref(),
            arg::<Option<String>>(a, 1).as_deref(),
        ))
    });
    map.insert("track-id.uuidOf", |a| out(track_id::uuid_of(&arg::<Vec<u8>>(a, 0))?));
    map.insert("track-id.withTrackId", |a| {
        let mut metadata: Map<String, Value> = arg(a, 0);
        let current: Map<String, Value> = arg(a, 1);
        let id = |fields: &Map<String, Value>| fields.get("jackbirdTrackId").and_then(Value::as_str).map(String::from);
        let chosen = track_id::with_track_id(id(&metadata).as_deref(), id(&current).as_deref(), || "new".into());
        metadata.insert("jackbirdTrackId".into(), chosen.into());
        out(metadata)
    });
    map.insert("plays.countsAsPlayed", |a| {
        out(plays::counts_as_played(arg(a, 0), arg(a, 1)))
    });
    map.insert("plays.ownPlaylistPaths", |a| {
        out(plays::own_playlist_paths(&arg::<String>(a, 0)))
    });
    map.insert("roles.atLeast", |a| out(roles::at_least(arg(a, 0), arg(a, 1))));
    map.insert("roles.canManage", |a| out(roles::can_manage(arg(a, 0), arg(a, 1))));
    map.insert("roles.assignable", |a| out(roles::assignable(arg(a, 0))));
    map.insert("samples.parseSampleList", |a| {
        out(samples::parse_sample_list(&arg::<Value>(a, 0)))
    });
    map.insert("split.clampSplit", |a| out(split::clamp_split(arg(a, 0), arg(a, 1))));
    map.insert("split.parseSplit", |a| {
        out(split::parse_split(arg::<Option<String>>(a, 0).as_deref()))
    });
    map.insert("split.splitByKey", |a| {
        out(split::split_by_key(&arg::<String>(a, 0), arg(a, 1), arg(a, 2)))
    });
    map.insert("folders.withoutSongs", |a| {
        let tracks: Vec<Map<String, Value>> = arg(a, 2);
        let paths = tracks.iter().filter_map(|track| track["relativePath"].as_str());
        out(folders::without_songs(
            &arg::<Vec<types::TreeRow>>(a, 0),
            arg(a, 1),
            paths,
        ))
    });
    map.insert("follow.followFolder", |a| {
        out(follow::follow_folder(
            &arg(a, 0),
            arg::<Option<String>>(a, 1).as_deref(),
            &arg::<Vec<String>>(a, 2),
        ))
    });
    map.insert("follow.byCaret", |a| {
        out(follow::by_caret(&arg::<Vec<String>>(a, 0), &arg::<String>(a, 1)))
    });
    map.insert("follow.oneTopOpen", |a| {
        out(follow::one_top_open(
            &arg::<Vec<String>>(a, 0),
            &arg::<Vec<String>>(a, 1),
            arg::<Option<String>>(a, 2).as_deref(),
        ))
    });
    map.insert("shown-views.shownViewsOf", |a| {
        out(shown_views::shown_views_of(arg::<Option<String>>(a, 0).as_deref()))
    });
    map.insert("shown-views.toggledView", |a| {
        out(shown_views::toggled_view(
            &arg::<Vec<types::LibraryView>>(a, 0),
            arg(a, 1),
            arg(a, 2),
        ))
    });
    map.insert("shown-views.viewShown", |a| {
        out(shown_views::view_shown(
            arg(a, 0),
            &arg::<Vec<types::LibraryView>>(a, 1),
        ))
    });
    map.insert("namediff.nameDiff", |a| {
        out(namediff::name_diff(&arg::<String>(a, 0), &arg::<String>(a, 1)))
    });
    map.insert("quarantine.quarantinePath", |a| {
        out(quarantine::quarantine_path(&arg::<String>(a, 0), date(a, 1)))
    });
    map.insert("quarantine.inQuarantine", |a| {
        out(quarantine::in_quarantine(&arg::<String>(a, 0)))
    });
    map.insert("quarantine.folderOf", |a| {
        out(quarantine::folder_of(&arg::<String>(a, 0)))
    });
    map.insert("quarantine.expiredInQuarantine", |a| {
        let days = arg::<Option<i64>>(a, 2).unwrap_or(quarantine::QUARANTINE_DAYS);
        out(quarantine::expired_in_quarantine(
            &arg::<Vec<String>>(a, 0),
            date(a, 1),
            days,
        ))
    });
    map.insert("formats.audioFormatOf", |a| {
        out(formats::audio_format_of(&arg::<String>(a, 0)))
    });
    map.insert("formats.isAudioFile", |a| {
        out(formats::is_audio_file(&arg::<String>(a, 0)))
    });
    map.insert("formats.audioMimeType", |a| {
        out(formats::audio_mime_type(&arg::<String>(a, 0)))
    });
    map.insert("formats.formatLabel", |a| {
        out(formats::format_label(&arg::<String>(a, 0)))
    });
    map.insert("formats.codecOfKind", |a| {
        out(formats::codec_of_kind(&arg::<String>(a, 0)))
    });
    map.insert("formats.codecLabel", |a| {
        out(formats::codec_label(
            &arg::<String>(a, 0),
            arg::<Option<types::AudioProps>>(a, 1).as_ref(),
        ))
    });
    map.insert("formats.codecFamily", |a| {
        out(formats::codec_family(&arg::<String>(a, 0)))
    });
    map.insert("metadata.emptyMetadata", |_| out(metadata::empty_metadata()));
    map.insert("metadata.readsEveryField", |a| {
        out(metadata::reads_every_field(&arg(a, 0)))
    });
    map.insert("metadata.withEveryField", |a| {
        out(metadata::with_every_field(&arg(a, 0)))
    });
    map.insert("metadata.isCompilation", |a| out(metadata::is_compilation(&arg(a, 0))));
    map.insert("metadata.computeCommonMetadata", |a| {
        out(metadata::compute_common_metadata(&arg::<Vec<types::Track>>(a, 0)))
    });
    map.insert("metadata.getVariedFields", |a| {
        out(metadata::get_varied_fields(&arg::<Vec<types::Track>>(a, 0)))
    });
    map.insert("metadata.mergeDraft", |a| {
        let varied = metadata::VariedFields(arg(a, 2));
        let confirmed = arg::<Option<Vec<String>>>(a, 3).unwrap_or_default();
        out(metadata::merge_draft(&arg(a, 0), &arg(a, 1), &varied, &confirmed))
    });
    map.insert("stream-info.audioStart", |a| {
        out(stream_info::audio_start(&bytes(a, 0)))
    });
    map.insert("stream-info.streamInfoNeeds", |a| {
        out(stream_info::stream_info_needs(&bytes(a, 0)))
    });
    map.insert("stream-info.streamInfo", |a| {
        out(stream_info::stream_info(&bytes(a, 0)))
    });
    map.insert("stream-info.kilohertz", |a| out(stream_info::kilohertz(arg(a, 0))));
    map.insert("stream-info.streamQuality", |a| {
        let info: Value = arg(a, 0);
        let rate = info["rate"].as_u64().unwrap_or(0) as u32;
        let number = |key: &str| info[key].as_u64().unwrap_or(0) as u32;
        let channels = number("channels");
        out(stream_info::stream_quality(&match info["codec"].as_str() {
            Some("FLAC") => stream_info::StreamInfo::Flac {
                rate,
                bits: number("bits"),
                channels,
            },
            _ => stream_info::StreamInfo::Mp3 {
                rate,
                kbps: number("kbps"),
                vbr: info["vbr"] == true,
                channels,
            },
        }))
    });
    map.insert("levels.levelsOf", |a| {
        out(levels::levels_of(&arg::<Vec<types::TreeRow>>(a, 0)))
    });
    map.insert("levels.openOnEntering", |a| {
        out(levels::open_on_entering(
            &arg::<Vec<types::TreeRow>>(a, 0),
            &arg::<Vec<String>>(a, 1),
            &arg::<String>(a, 2),
        ))
    });
    map.insert("levels.openOnLeaving", |a| {
        out(levels::open_on_leaving(
            &arg::<Vec<types::TreeRow>>(a, 0),
            &arg::<Vec<String>>(a, 1),
            &arg::<String>(a, 2),
        ))
    });
    map.insert("levels.levelAbove", |a| {
        out(levels::level_above(&arg::<Vec<types::TreeRow>>(a, 0)))
    });
    map.insert("order.isOrderOf", |a| {
        out(order::is_order_of(&arg::<Vec<f64>>(a, 0), arg(a, 1)))
    });
    map.insert("order.shuffledOrder", |a| {
        out(order::shuffled_order(arg(a, 0), arg(a, 1), || 0.0))
    });
    map.insert("order.upcoming", |a| {
        let queued = arg::<Option<i64>>(a, 3).unwrap_or(0);
        out(order::upcoming(arg(a, 0), arg(a, 1), &arg(a, 2), queued))
    });
    map.insert("order.nextIndex", |a| {
        let queued = arg::<Option<i64>>(a, 3).unwrap_or(0);
        out(order::next_index(arg(a, 0), arg(a, 1), &arg(a, 2), queued))
    });
    map.insert("order.previousIndex", |a| {
        out(order::previous_index(arg(a, 0), arg(a, 1), &arg(a, 2)))
    });
    map.insert("order.nextRepeat", |a| out(order::next_repeat(arg(a, 0))));
    map.insert("transition.transitionOf", |a| {
        out(transition::transition_of(&arg(a, 0)))
    });
    map.insert("transition.crossfadeSecondsOf", |a| {
        out(transition::crossfade_seconds_of(&arg(a, 0)))
    });
    map.insert("transition.overlapOf", |a| {
        out(transition::overlap_of(arg(a, 0), arg(a, 1), arg(a, 2)))
    });
    map.insert("transition.fadeLevels", |a| out(transition::fade_levels(arg(a, 0))));
    map.insert("transition.transitionStep", |a| {
        out(transition::transition_step(
            arg(a, 0),
            arg(a, 1),
            arg(a, 2),
            arg(a, 3),
            arg(a, 4),
        ))
    });
    map.insert("selection.nextSelection", |a| {
        out(selection::next_selection(
            &arg(a, 0),
            &arg::<String>(a, 1),
            arg(a, 2),
            &arg::<Vec<String>>(a, 3),
        ))
    });
    map.insert("selection.selectMany", |a| {
        out(selection::select_many(&arg(a, 0), &arg::<Vec<String>>(a, 1), arg(a, 2)))
    });
    map.insert("selection.chosenState", |a| {
        out(selection::chosen_state(
            &arg::<Vec<String>>(a, 0),
            &arg::<Vec<String>>(a, 1),
        ))
    });
    map.insert("selection.menuDialogTargets", |a| {
        out(selection::menu_dialog_targets(
            &arg::<Vec<String>>(a, 0),
            &arg::<String>(a, 1),
        ))
    });
    map.insert("selection.dialogTrackIds", |a| {
        let targets = arg::<Option<Vec<String>>>(a, 1);
        out(selection::dialog_track_ids(
            &arg::<Vec<String>>(a, 0),
            targets.as_deref(),
        ))
    });
    map.insert("scope.detailScope", |a| {
        out(scope::detail_scope(
            arg::<Option<scope::ScopedRoot>>(a, 0).as_ref(),
            &arg::<Vec<types::TreeRow>>(a, 1),
        ))
    });
    map.insert("scope.scopeCrumbs", |a| {
        out(scope::scope_crumbs(
            arg::<Option<scope::ScopedRoot>>(a, 0).as_ref(),
            &arg::<Vec<types::TreeRow>>(a, 1),
        ))
    });
    map.insert("meta-in.metaPath", |a| {
        out(meta_in::meta_path(&arg::<String>(a, 0), &arg::<String>(a, 1)))
    });
    map
}

/// `null` fields dropped, deeply (an object's `null` or missing field is the same), and numbers
/// as JSON has them.
fn normal(value: Value) -> Value {
    match value {
        Value::Array(items) => Value::Array(items.into_iter().map(normal).collect()),
        Value::Object(fields) => Value::Object(
            fields
                .into_iter()
                .filter(|(_, field)| !field.is_null())
                .map(|(key, field)| (key, normal(field)))
                .collect::<Map<_, _>>(),
        ),
        // JSON has one kind of number: a whole one is the same written 30 or 30.0.
        Value::Number(number) => match number.as_f64() {
            Some(float) if float.fract() == 0.0 && float.abs() < 9e15 => Value::from(float as i64),
            _ => Value::Number(number),
        },
        other => other,
    }
}

/// Equal, a number within a rounding's error of another (a cosine computed twice may differ in its
/// last bit between JavaScript's and Rust's maths).
fn same(left: &Value, right: &Value) -> bool {
    match (left, right) {
        (Value::Number(left), Value::Number(right)) => match (left.as_f64(), right.as_f64()) {
            (Some(left), Some(right)) => (left - right).abs() <= 1e-12 * left.abs().max(right.abs()).max(1.0),
            _ => left == right,
        },
        (Value::Array(left), Value::Array(right)) => {
            left.len() == right.len() && left.iter().zip(right).all(|(left, right)| same(left, right))
        }
        (Value::Object(left), Value::Object(right)) => {
            left.len() == right.len()
                && left
                    .iter()
                    .all(|(key, value)| right.get(key).is_some_and(|other| same(value, other)))
        }
        _ => left == right,
    }
}

#[test]
fn every_fixture_holds() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/helpers");
    let functions = functions();
    let mut files: Vec<_> = std::fs::read_dir(&folder)
        .expect("fixtures/helpers")
        .map(|entry| entry.expect("an entry").path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "json"))
        .collect();
    files.sort();
    assert!(!files.is_empty());
    let mut failures = Vec::new();
    let mut calls = 0;
    for file in files {
        let fixture: Value = serde_json::from_str(&std::fs::read_to_string(&file).expect("a fixture")).expect("JSON");
        let module = fixture["module"].as_str().expect("its module");
        assert_eq!(
            file.file_stem().and_then(|stem| stem.to_str()),
            Some(module),
            "{}",
            file.display()
        );
        for case in fixture["cases"].as_array().expect("its cases") {
            let name = format!("{module}.{}", case["fn"].as_str().expect("its fn"));
            let Some(function) = functions.get(name.as_str()) else {
                failures.push(format!("{name}: no Rust function for it"));
                continue;
            };
            let throws = case["throws"].as_bool().unwrap_or(false);
            for call in case["calls"].as_array().expect("its calls") {
                let args = call[0].as_array().expect("the arguments");
                calls += 1;
                match (function(args), throws) {
                    (Err(_), true) => {}
                    (Ok(got), true) => failures.push(format!("{name}({}): {got}, expected an error", call[0])),
                    (Err(error), false) => failures.push(format!("{name}({}): the error {error}", call[0])),
                    (Ok(got), false) => {
                        let (got, expected) = (normal(got), normal(call[1].clone()));
                        if !same(&got, &expected) {
                            failures.push(format!(
                                "{name}({}): {got}, expected {expected} ({})",
                                call[0], case["name"]
                            ));
                        }
                    }
                }
            }
        }
    }
    assert!(
        failures.is_empty(),
        "{} of {calls} calls:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn normal_drops_null_fields_deeply() {
    let value = serde_json::json!({ "a": null, "b": [null, { "c": null, "d": 1 }] });
    assert_eq!(normal(value), serde_json::json!({ "b": [null, { "d": 1 }] }));
}
