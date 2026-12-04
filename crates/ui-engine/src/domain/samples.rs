//! The sample music a demo offers (`samples/index.json`): a label for the folder it becomes, and
//! its files. From `src/helpers/samples.ts`.

use serde::Serialize;
use serde_json::Value;

/// A sample list.
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
pub struct SampleList {
    /// The folder's name.
    pub label: String,
    /// Its tracks' names.
    pub files: Vec<String>,
}

fn has_slash(text: &str) -> bool {
    text.contains(['/', '\\'])
}

/// The sample list in `value` (the index's JSON), or none when it is not one: a label, and at least
/// one file, each a plain name (no folder, nothing to climb out of the folder with) of a track.
pub fn parse_sample_list(value: &Value) -> Option<SampleList> {
    let label = value.get("label")?.as_str()?;
    if label.trim().is_empty() || has_slash(label) {
        return None;
    }
    let files = value.get("files")?.as_array()?;
    if files.is_empty() {
        return None;
    }
    let plain = |name: &Value| {
        name.as_str().is_some_and(|name| {
            let lower = name.to_lowercase();
            !name.trim().is_empty()
                && !has_slash(name)
                && name != "."
                && name != ".."
                && (lower.ends_with(".mp3") || lower.ends_with(".flac"))
        })
    };
    if !files.iter().all(plain) {
        return None;
    }
    Some(SampleList {
        label: label.trim().to_string(),
        files: files
            .iter()
            .filter_map(|file| file.as_str().map(String::from))
            .collect(),
    })
}
