//! The session kept in a file (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, P6 step 1): what
//! the engine says to keep ([`Effect::Keep`](jackbird_ui_engine::library::Effect::Keep)), each
//! folder's path beside it, for a host with no page to keep it (Flutter). The page keeps its own
//! (`src/lib/session.ts`). The host reads it back at start, reopens each folder that is still
//! there, adds each root behind the others, and says the session is restored.

use jackbird_ui_engine::library::{Kept, KeptRoot};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::PathBuf;

/// A root kept, and where its folder is.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct KeptFolder {
    /// What the engine keeps of it.
    pub root: KeptRoot,
    /// The folder's path.
    pub path: String,
}

/// The session as the file holds it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct KeptFolders {
    /// The open folders, in tab order.
    pub roots: Vec<KeptFolder>,
    /// The one in front.
    pub active_root_id: Option<String>,
}

/// The session's file.
pub struct Keeping {
    file: PathBuf,
}

impl Keeping {
    /// The session kept in `file` (its folder is made when first written).
    pub fn new(file: impl Into<PathBuf>) -> Keeping {
        Keeping { file: file.into() }
    }

    /// The session last kept; an empty one if there is none, or it cannot be read.
    pub fn read(&self) -> KeptFolders {
        fs::read_to_string(&self.file)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    /// Keeps the session: each root whose path is known (`path_of`); the others cannot be reopened.
    /// Written beside and renamed, so a crash leaves the last one whole.
    pub fn keep(&self, kept: &Kept, path_of: impl Fn(&str) -> Option<String>) -> io::Result<()> {
        let roots: Vec<KeptFolder> = kept
            .roots
            .iter()
            .filter_map(|root| {
                path_of(&root.id).map(|path| KeptFolder {
                    root: root.clone(),
                    path,
                })
            })
            .collect();
        let active_root_id = kept
            .active_root_id
            .clone()
            .filter(|id| roots.iter().any(|kept| &kept.root.id == id));
        let text = serde_json::to_string(&KeptFolders { roots, active_root_id }).map_err(io::Error::other)?;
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
    use jackbird_ui_engine::domain::types::LibraryView;

    fn root(id: &str) -> KeptRoot {
        KeptRoot {
            id: id.into(),
            label: id.to_uppercase(),
            view: LibraryView::Files,
            expanded_albums: vec!["x".into()],
            active_row_key: Some("x/1.mp3".into()),
        }
    }

    #[test]
    fn a_session_is_kept_with_its_paths_and_read_back() {
        let folder = std::env::temp_dir().join(format!("jackbird-keeping-{}", std::process::id()));
        let keeping = Keeping::new(folder.join("deep/session.json"));
        assert_eq!(keeping.read(), KeptFolders::default(), "none kept yet");
        let kept = Kept {
            roots: vec![root("a"), root("b")],
            active_root_id: Some("b".into()),
        };
        // `b` has no path (it cannot be reopened): it is not kept, nor in front.
        keeping
            .keep(&kept, |id| (id == "a").then(|| "/music/a".to_string()))
            .unwrap();
        let read = keeping.read();
        assert_eq!(
            read.roots,
            vec![KeptFolder {
                root: root("a"),
                path: "/music/a".into()
            }]
        );
        assert_eq!(read.active_root_id, None);
        keeping.keep(&kept, |id| Some(format!("/music/{id}"))).unwrap();
        assert_eq!(keeping.read().active_root_id.as_deref(), Some("b"));
        fs::write(folder.join("deep/session.json"), "{not json").unwrap();
        assert_eq!(keeping.read(), KeptFolders::default(), "a broken file reads as none");
        fs::remove_dir_all(folder).unwrap();
    }
}
