//! The interface's texts: the catalogues every interface reads (`locales/`).

use serde_json::{Map, Value};
use std::sync::OnceLock;

fn catalogue() -> &'static Map<String, Value> {
    static EN: OnceLock<Map<String, Value>> = OnceLock::new();
    // Checked by crates/ui-engine's tests: an object of texts. English alone, until M2.
    EN.get_or_init(|| serde_json::from_str(include_str!("../../../locales/en.json")).unwrap_or_default())
}

/// The text of `key`, or the key itself when there is none.
pub fn text(key: &str) -> &str {
    catalogue().get(key).and_then(Value::as_str).unwrap_or(key)
}

/// A counted text (`key.one`, `key.other`), with its `{count}` filled.
pub fn counted(key: &str, count: usize) -> String {
    let form = if count == 1 { "one" } else { "other" };
    text(&format!("{key}.{form}")).replace("{count}", &count.to_string())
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
    }
}
