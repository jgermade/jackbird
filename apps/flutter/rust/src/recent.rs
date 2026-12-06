//! The folders closed lately (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, P7 step 5), as
//! the page keeps them (`src/lib/recent.ts`): each tab closed, its name and where it was (a folder's
//! path, a phone's `content://` tree, a server's music by its mark, as the session keeps them),
//! newest first, eight at most, so "Open"'s Folder tab offers them again. Kept in `recent.json`
//! beside the session; a folder opened again, or anew, is no longer offered.

use serde_json::{Value, json};
use std::fs;
use std::io;
use std::path::PathBuf;

/// How many closed folders are remembered.
const KEPT: usize = 8;

/// A tab closed lately.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Closed {
    /// Its tab's name.
    pub label: String,
    /// Where it was, as the session keeps it.
    pub saved: String,
}

/// The list's file.
pub struct Recent {
    file: PathBuf,
}

impl Recent {
    /// The list kept in `file` (its folder is made when first written).
    pub fn new(file: impl Into<PathBuf>) -> Recent {
        Recent { file: file.into() }
    }

    /// The tabs closed lately, newest first; none if nothing is kept, or it cannot be read.
    pub fn read(&self) -> Vec<Closed> {
        let read: Option<Value> = fs::read_to_string(&self.file)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok());
        let field = |entry: &Value, name: &str| entry.get(name).and_then(Value::as_str).map(String::from);
        read.as_ref()
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|entry| {
                Some(Closed {
                    label: field(entry, "label")?,
                    saved: field(entry, "saved")?,
                })
            })
            .collect()
    }

    /// A tab closed: remembered first (once), the oldest past eight forgotten. The list now.
    pub fn remember(&self, closed: Closed) -> io::Result<Vec<Closed>> {
        let mut list = self.read();
        list.retain(|one| one.saved != closed.saved);
        list.insert(0, closed);
        list.truncate(KEPT);
        self.write(&list)?;
        Ok(list)
    }

    /// A folder opened (or one that could not be): no longer offered. The list now, if it changed.
    pub fn forget(&self, saved: &str) -> io::Result<Option<Vec<Closed>>> {
        let mut list = self.read();
        let before = list.len();
        list.retain(|one| one.saved != saved);
        if list.len() == before {
            return Ok(None);
        }
        self.write(&list)?;
        Ok(Some(list))
    }

    /// Written beside and renamed, so a crash leaves the last one whole.
    fn write(&self, list: &[Closed]) -> io::Result<()> {
        let entries: Vec<Value> = list
            .iter()
            .map(|closed| json!({ "label": closed.label, "saved": closed.saved }))
            .collect();
        let text = Value::Array(entries).to_string();
        if let Some(folder) = self.file.parent() {
            fs::create_dir_all(folder)?;
        }
        let beside = self.file.with_extension("writing");
        fs::write(&beside, text)?;
        fs::rename(&beside, &self.file)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn closed(name: &str) -> Closed {
        Closed {
            label: name.to_uppercase(),
            saved: format!("/music/{name}"),
        }
    }

    #[test]
    fn closed_folders_are_remembered_newest_first_and_forgotten_once_opened() {
        let folder = std::env::temp_dir().join(format!("jackbird-recent-{}", std::process::id()));
        let recent = Recent::new(folder.join("deep/recent.json"));
        assert!(recent.read().is_empty(), "none kept yet");
        recent.remember(closed("a")).unwrap();
        recent.remember(closed("b")).unwrap();
        assert_eq!(recent.read(), vec![closed("b"), closed("a")]);
        // Closed again: first, once.
        assert_eq!(recent.remember(closed("a")).unwrap(), vec![closed("a"), closed("b")]);
        for name in ["c", "d", "e", "f", "g", "h", "i"] {
            recent.remember(closed(name)).unwrap();
        }
        let list = recent.read();
        assert_eq!(list.len(), 8, "eight at most");
        assert_eq!(list.first(), Some(&closed("i")));
        assert!(!list.contains(&closed("b")), "the oldest forgotten");
        assert_eq!(recent.forget("/music/i").unwrap().map(|list| list.len()), Some(7));
        assert_eq!(recent.forget("/music/nowhere").unwrap(), None, "nothing changed");
        fs::write(folder.join("deep/recent.json"), "{not json").unwrap();
        assert!(recent.read().is_empty(), "a broken file reads as none");
        fs::remove_dir_all(folder).unwrap();
    }
}
