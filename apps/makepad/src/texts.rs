//! The interface's texts: the catalogues every interface reads (`locales/`), filled as `src/helpers/i18n.ts` and
//! the Flutter app's `api/texts.rs` fill them. A key not in them is shown as it is. They are in the person's language
//! (M2's step 3), chosen by the Flutter app's rule: the one chosen in the preferences, else the system's if it is
//! Spanish, else English.

use jackbird_ui_engine::Text;
use serde_json::{Map, Value};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU8, Ordering};

/// The languages the catalogues are in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    English,
    Spanish,
}

impl Language {
    /// Its code, as the preferences and the log say it.
    pub fn code(self) -> &'static str {
        match self {
            Language::English => "en",
            Language::Spanish => "es",
        }
    }
}

/// The language the texts are in now: 0 English, 1 Spanish.
static LANGUAGE: AtomicU8 = AtomicU8::new(0);

/// The language the texts are in.
pub fn language() -> Language {
    if LANGUAGE.load(Ordering::Relaxed) == 1 {
        Language::Spanish
    } else {
        Language::English
    }
}

/// The texts put in `language` from now on; whether that changed them.
pub fn set_language(language: Language) -> bool {
    let to = u8::from(language == Language::Spanish);
    LANGUAGE.swap(to, Ordering::Relaxed) != to
}

/// The language by the Flutter app's rule (`frame.dart`'s `language()`): the one `chosen` in the preferences ("en",
/// "es"), else the `system`'s (a code or a locale: "es", "es-ES", "es_ES.UTF-8") if it is Spanish, else English.
pub fn choose(chosen: &str, system: &str) -> Language {
    match chosen.trim().to_lowercase().as_str() {
        "en" => Language::English,
        "es" => Language::Spanish,
        _ => {
            let code = system
                .split(['_', '-', '.', '@'])
                .next()
                .unwrap_or_default()
                .to_lowercase();
            if code == "es" {
                Language::Spanish
            } else {
                Language::English
            }
        }
    }
}

/// The system's language, as it gives it: Android's (the app's configuration, which follows a language chosen for the
/// app alone), or a computer's locale (`LC_ALL`, `LC_MESSAGES`, `LANG`); "" when it says none.
pub fn system_language() -> String {
    #[cfg(target_os = "android")]
    {
        crate::android::language().unwrap_or_default()
    }
    #[cfg(not(target_os = "android"))]
    {
        ["LC_ALL", "LC_MESSAGES", "LANG"]
            .into_iter()
            .filter_map(|name| std::env::var(name).ok())
            .find(|value| !value.is_empty())
            .unwrap_or_default()
    }
}

fn catalogue() -> &'static Map<String, Value> {
    catalogue_of(language())
}

fn catalogue_of(language: Language) -> &'static Map<String, Value> {
    static EN: OnceLock<Map<String, Value>> = OnceLock::new();
    static ES: OnceLock<Map<String, Value>> = OnceLock::new();
    // Checked by crates/ui-engine's tests: objects of texts, with the same keys.
    match language {
        Language::English => {
            EN.get_or_init(|| serde_json::from_str(include_str!("../../../locales/en.json")).unwrap_or_default())
        }
        Language::Spanish => {
            ES.get_or_init(|| serde_json::from_str(include_str!("../../../locales/es.json")).unwrap_or_default())
        }
    }
}

fn lookup(key: &str) -> Option<&'static str> {
    catalogue().get(key).and_then(Value::as_str)
}

/// The text of `key`, or the key itself when there is none.
pub fn text(key: &str) -> &str {
    lookup(key).unwrap_or(key)
}

/// A counted text (`key.one`, `key.other`), with its `{count}` filled.
pub fn counted(key: &str, count: usize) -> String {
    let form = if count == 1 { "one" } else { "other" };
    text(&format!("{key}.{form}")).replace("{count}", &count.to_string())
}

/// `{name}` filled from `params`; one with no value stays as written.
pub fn fill(message: &str, params: &[(&str, String)]) -> String {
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

/// A text the engine sent.
pub fn say(text: &Text) -> String {
    let mut params: Vec<(&str, String)> = text
        .params
        .iter()
        .map(|(name, value)| (name.as_str(), value.clone()))
        .collect();
    for (name, inner) in &text.texts {
        params.push((name.as_str(), say(inner)));
    }
    let message = match text.n {
        None => lookup(&text.key),
        Some(n) => {
            params.push(("count", n.to_string()));
            // English's and Spanish's plural rule: one for 1, other for the rest.
            let form = if n == 1 { "one" } else { "other" };
            lookup(&format!("{}.{form}", text.key)).or_else(|| lookup(&format!("{}.other", text.key)))
        }
    };
    fill(message.unwrap_or(&text.key), &params)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texts_are_the_catalogues() {
        assert_eq!(text("app.name"), "jackbird");
        assert_eq!(text("no.such.key"), "no.such.key");
        assert_eq!(counted("tracks.count", 1), "1 track");
        assert_eq!(counted("tracks.count", 12), "12 tracks");
        let read = Text::counted("message.readFailed", 2).with("name", "Música");
        assert_eq!(say(&read), "2 files in Música could not be read.");
        assert_eq!(fill("{a} and {b} {", &[("a", "x".into())]), "x and {b} {");
    }

    #[test]
    fn the_language_is_chosen_as_the_flutter_app_chooses_it() {
        assert_eq!(choose("es", "en_US.UTF-8"), Language::Spanish);
        assert_eq!(choose("en", "es-ES"), Language::English);
        assert_eq!(choose("", "es_ES.UTF-8"), Language::Spanish);
        assert_eq!(choose("", "es"), Language::Spanish);
        assert_eq!(choose(" ", "est_EE"), Language::English);
        assert_eq!(choose("fr", "C.UTF-8"), Language::English);
        assert_eq!(choose("", ""), Language::English);
    }

    #[test]
    fn spanish_is_its_catalogue() {
        // The language is the process's, and the tests run together: Spanish is looked at in its catalogue.
        let spanish = |key: &str| catalogue_of(Language::Spanish).get(key).and_then(Value::as_str);
        assert_eq!(spanish("field.title"), Some("Título"));
        assert_eq!(spanish("editor.save"), Some("Guardar cambios"));
        assert_eq!(text("field.title"), "Title");
    }
}
