//! The interface's texts: the catalogues every interface reads (`locales/`), filled as `src/helpers/i18n.ts` and
//! the Flutter app's `api/texts.rs` fill them. A key not in them is shown as it is.

use jackbird_ui_engine::Text;
use serde_json::{Map, Value};
use std::sync::OnceLock;

fn catalogue() -> &'static Map<String, Value> {
    static EN: OnceLock<Map<String, Value>> = OnceLock::new();
    // Checked by crates/ui-engine's tests: an object of texts. English alone, until M2's step 3.
    EN.get_or_init(|| serde_json::from_str(include_str!("../../../locales/en.json")).unwrap_or_default())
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
            // English's plural rule: one for 1, other for the rest.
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
}
