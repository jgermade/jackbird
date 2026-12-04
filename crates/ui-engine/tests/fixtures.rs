//! The shared fixtures (`fixtures/helpers/*.json`, RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md,
//! D7): every case run against the Rust function its TypeScript name maps to. `npm test` runs the
//! same files against `src/helpers/`, so the two cannot drift. See `fixtures/helpers/README.md`.

use jackbird_ui_engine::domain::*;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::path::Path;

/// One function: its arguments in, its result out, as JSON.
type Call = fn(&[Value]) -> Value;

/// The argument at `at`, as the function takes it (a missing one is `null`).
fn arg<T: DeserializeOwned>(args: &[Value], at: usize) -> T {
    let value = args.get(at).cloned().unwrap_or(Value::Null);
    serde_json::from_value(value.clone()).unwrap_or_else(|error| panic!("argument {at} ({value}): {error}"))
}

fn out(value: impl serde::Serialize) -> Value {
    serde_json::to_value(value).expect("a result as JSON")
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
    map
}

/// `null` fields dropped, deeply: an object's `null` or missing field is the same.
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
        other => other,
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
            for call in case["calls"].as_array().expect("its calls") {
                let args = call[0].as_array().expect("the arguments");
                let got = normal(function(args));
                let expected = normal(call[1].clone());
                calls += 1;
                if got != expected {
                    failures.push(format!(
                        "{name}({}): {got}, expected {expected} ({})",
                        call[0], case["name"]
                    ));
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
