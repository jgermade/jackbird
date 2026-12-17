//! The engine's texts in a language, for Flutter (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md,
//! D6): the catalogues the web app reads (`locales/*.json`), built in, filled as
//! `src/helpers/i18n.ts` fills them. English is the fallback for a text a translation lacks, and a
//! key in neither is shown as it is. Also a search's words lit in a text (`lit`), as the page lights
//! them in what it finds. And how a song sounds, labelled (`sound_facts`), as the page's track
//! information says it.

use flutter_rust_bridge::frb;
use jackbird_ui_engine::Text;
use serde_json::{Map, Value};
use std::sync::OnceLock;

fn catalogue(language: &str) -> &'static Map<String, Value> {
    static EN: OnceLock<Map<String, Value>> = OnceLock::new();
    static ES: OnceLock<Map<String, Value>> = OnceLock::new();
    let (cell, json) = match language {
        "es" => (&ES, include_str!("../../../../../locales/es.json")),
        _ => (&EN, include_str!("../../../../../locales/en.json")),
    };
    // The catalogues are checked by `crates/ui-engine`'s tests: an object of texts.
    cell.get_or_init(|| serde_json::from_str(json).unwrap_or_default())
}

fn lookup(language: &str, key: &str) -> Option<&'static str> {
    catalogue(language)
        .get(key)
        .or_else(|| catalogue("en").get(key))
        .and_then(Value::as_str)
}

/// `{name}` filled from `params`; one with no value stays as written.
fn fill(message: &str, params: &[(&str, String)]) -> String {
    let mut out = String::with_capacity(message.len());
    let mut rest = message;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let value = after.find('}').and_then(|close| {
            let name = &after[..close];
            let (_, value) = params.iter().find(|(key, _)| *key == name)?;
            Some((value, close))
        });
        if let Some((value, close)) = value {
            out.push_str(value);
            rest = &after[close + 1..];
        } else {
            out.push('{');
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

/// A text the engine sent, in `language` ("en", "es"; another is English).
#[frb(sync)]
pub fn say(text: Text, language: String) -> String {
    let mut params: Vec<(&str, String)> = text
        .params
        .iter()
        .map(|(name, value)| (name.as_str(), value.clone()))
        .collect();
    for (name, inner) in &text.texts {
        params.push((name.as_str(), say(inner.clone(), language.clone())));
    }
    let message = match text.n {
        None => lookup(&language, &text.key),
        Some(n) => {
            params.push(("count", n.to_string()));
            // English's and Spanish's plural rules: one for 1, other for the rest.
            let form = if n == 1 { "one" } else { "other" };
            lookup(&language, &format!("{}.{form}", text.key))
                .or_else(|| lookup(&language, &format!("{}.other", text.key)))
        }
    };
    fill(message.unwrap_or(&text.key), &params)
}

/// A piece of a text, and whether a word of a search is found in it.
pub struct Lit {
    pub text: String,
    pub hit: bool,
}

/// `text` in pieces, those where a word of `query` is found lit, as the engine's search finds it
/// (without capitals, accents or marks): `src/helpers/search.ts`'s `highlightParts`.
#[frb(sync)]
pub fn lit(text: String, query: String) -> Vec<Lit> {
    jackbird_ui_engine::domain::search::highlight_parts(&text, &query)
        .into_iter()
        .map(|part| Lit {
            text: part.text,
            hit: part.hit,
        })
        .collect()
}

/// One fact of how a song sounds: its label and its text.
pub struct SoundFact {
    pub label: String,
    pub text: String,
}

/// How a song sounds, as its classification says, in `language`: its tempo, key, style, loudness,
/// ReplayGain, peak, energy, brightness and onsets, those known (`track_facts::sound_facts`).
#[frb(sync)]
pub fn sound_facts(
    classification: jackbird_ui_engine::domain::types::Classification,
    language: String,
) -> Vec<SoundFact> {
    let track = jackbird_ui_engine::domain::types::Track {
        classification: Some(classification),
        ..Default::default()
    };
    let t = |key: &str| lookup(&language, key).unwrap_or(key).to_string();
    jackbird_ui_engine::domain::track_facts::sound_facts(&track, &t, &language)
        .into_iter()
        .map(|fact| SoundFact {
            label: fact.label,
            text: fact.text,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_counted_text_in_spanish() {
        let text = Text::counted("message.readFailed", 2).with("name", "Música");
        assert_eq!(
            say(text.clone(), "es".into()),
            "No se pudieron leer 2 archivos de Música."
        );
        assert_eq!(
            say(Text { n: Some(1), ..text }, "en".into()),
            "1 file in Música could not be read."
        );
    }

    #[test]
    fn placeholders_and_fallbacks() {
        assert_eq!(fill("{a} and {b} {", &[("a", "x".into())]), "x and {b} {");
        assert_eq!(say(Text::new("no.such.key"), "es".into()), "no.such.key");
        assert_eq!(
            say(Text::new("message.scanFailed"), "fr".into()),
            "Could not scan the selected folder."
        );
    }
}
