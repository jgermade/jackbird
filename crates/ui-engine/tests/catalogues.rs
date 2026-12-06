//! The texts' catalogues (`locales/*.json`, RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, D6),
//! which the web app, the engine and the Flutter app read: every translation has English's keys
//! and no other, with the same `{placeholders}`; every counted text has both forms; and every key
//! the engine sends is in English's.

use serde_json::{Map, Value};
use std::collections::BTreeSet;

const ENGLISH: &str = include_str!("../../../locales/en.json");
const TRANSLATIONS: [(&str, &str); 1] = [("es", include_str!("../../../locales/es.json"))];
/// The engine's sources, where its texts' keys are written.
/// The engine's sources that say things (the library's; not its tests).
const ENGINE: [&str; 18] = [
    include_str!("../src/library/account.rs"),
    include_str!("../src/library/delete.rs"),
    include_str!("../src/library/dialog.rs"),
    include_str!("../src/library/drops.rs"),
    include_str!("../src/library/find.rs"),
    include_str!("../src/library/lookup.rs"),
    include_str!("../src/library/menus.rs"),
    include_str!("../src/library/mine.rs"),
    include_str!("../src/library/mod.rs"),
    include_str!("../src/library/people.rs"),
    include_str!("../src/library/player.rs"),
    include_str!("../src/library/playlist.rs"),
    include_str!("../src/library/rename.rs"),
    include_str!("../src/library/save.rs"),
    include_str!("../src/library/server.rs"),
    include_str!("../src/library/session.rs"),
    include_str!("../src/library/shelf.rs"),
    include_str!("../src/library/verify.rs"),
];

fn catalogue(json: &str) -> Map<String, Value> {
    match serde_json::from_str(json) {
        Ok(Value::Object(messages)) => messages,
        other => panic!("a catalogue is an object of texts: {other:?}"),
    }
}

fn text<'a>(messages: &'a Map<String, Value>, key: &str) -> &'a str {
    messages[key].as_str().unwrap_or_else(|| panic!("{key} is not a text"))
}

fn placeholders(text: &str) -> BTreeSet<&str> {
    text.split('{')
        .skip(1)
        .filter_map(|rest| rest.split_once('}').map(|(name, _)| name))
        .filter(|name| !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_'))
        .collect()
}

#[test]
fn every_translation_has_englishs_keys_and_placeholders() {
    let english = catalogue(ENGLISH);
    for (language, json) in TRANSLATIONS {
        let messages = catalogue(json);
        let keys: BTreeSet<_> = messages.keys().collect();
        let expected: BTreeSet<_> = english.keys().collect();
        assert_eq!(keys, expected, "{language}'s keys");
        for key in english.keys() {
            assert_eq!(
                placeholders(text(&messages, key)),
                placeholders(text(&english, key)),
                "{language}: {key}"
            );
        }
        assert_ne!(
            text(&messages, "language.self"),
            text(&english, "language.self"),
            "{language} names itself"
        );
    }
}

#[test]
fn every_counted_text_has_both_forms() {
    let english = catalogue(ENGLISH);
    for key in english.keys() {
        if let Some(base) = key.strip_suffix(".one") {
            assert!(english.contains_key(&format!("{base}.other")), "{key}");
        }
    }
}

/// The keys in `Text::new("…")` and `Text::counted("…", …)` in the engine's sources.
fn engine_keys() -> Vec<(String, bool)> {
    let mut keys = Vec::new();
    for source in ENGINE {
        for (call, counted) in [("Text::new(\"", false), ("Text::counted(\"", true)] {
            for (at, _) in source.match_indices(call) {
                let rest = &source[at + call.len()..];
                let key = rest.split('"').next().unwrap_or_default();
                keys.push((key.to_string(), counted));
            }
        }
    }
    keys
}

#[test]
fn every_key_the_engine_sends_is_in_english() {
    let english = catalogue(ENGLISH);
    let keys = engine_keys();
    assert!(!keys.is_empty());
    for (key, counted) in keys {
        let present = if counted {
            english.contains_key(&format!("{key}.one")) && english.contains_key(&format!("{key}.other"))
        } else {
            english.contains_key(&key)
        };
        assert!(present, "{key} (counted: {counted}) is not in locales/en.json");
    }
}

#[test]
fn placeholders_are_read_as_the_interfaces_fill_them() {
    assert_eq!(
        placeholders("{count} files in {name}, {not one} {}"),
        BTreeSet::from(["count", "name"])
    );
}
