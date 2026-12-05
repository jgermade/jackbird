//! The library's tree in Files (`src/helpers/tree.ts`'s `buildWizardRows`): each folder, sorted
//! by name, then the files directly in it, sorted by path; a folder's content only when it is
//! open. The tree's order is kept apart from its rows' content, so tags read while a folder loads
//! do not sort it again: only the rows on screen are made (`Engine`'s window).

use crate::text::Collator;
use crate::wire::Audio;
use std::collections::{BTreeMap, BTreeSet};

/// One place in the tree's order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Entry {
    /// A folder.
    Folder {
        /// Its path in the root.
        path: String,
        /// How deep it is.
        depth: u32,
        /// Open.
        expanded: bool,
    },
    /// A track.
    Track {
        /// Its path in the root.
        path: String,
        /// How deep it is.
        depth: u32,
    },
}

#[derive(Default)]
struct Node<'a> {
    folders: BTreeMap<&'a str, Node<'a>>,
    tracks: Vec<&'a str>,
}

/// The tree's order over these paths, with these folders open, in Spanish's order whatever the
/// person's language (as `tree.ts` sorts it).
pub fn order<'a>(
    paths: impl IntoIterator<Item = &'a str>,
    expanded: &BTreeSet<String>,
    collator: &dyn Collator,
) -> Vec<Entry> {
    let mut root = Node::default();
    for path in paths {
        let mut node = &mut root;
        let mut parts: Vec<&str> = path.split('/').collect();
        parts.pop();
        for folder in parts {
            node = node.folders.entry(folder).or_default();
        }
        node.tracks.push(path);
    }
    let mut entries = Vec::new();
    append(&root, "", 0, expanded, collator, &mut entries);
    entries
}

fn append(
    node: &Node<'_>,
    parent: &str,
    depth: u32,
    expanded: &BTreeSet<String>,
    collator: &dyn Collator,
    entries: &mut Vec<Entry>,
) {
    let mut folders: Vec<_> = node.folders.iter().collect();
    folders.sort_by(|(left, _), (right, _)| collator.compare(left, right, "es"));
    for (name, child) in folders {
        let path = if parent.is_empty() {
            (*name).to_string()
        } else {
            format!("{parent}/{name}")
        };
        let open = expanded.contains(&path);
        entries.push(Entry::Folder {
            path: path.clone(),
            depth,
            expanded: open,
        });
        if open {
            append(child, &path, depth + 1, expanded, collator, entries);
        }
    }
    let mut tracks = node.tracks.clone();
    tracks.sort_by(|left, right| collator.compare(left, right, "es"));
    entries.extend(tracks.into_iter().map(|path| Entry::Track {
        path: path.to_string(),
        depth,
    }));
}

/// A path's last part.
pub fn name_of(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// The codec a track's mark shows (`src/helpers/formats.ts`'s `codecLabel`, for the files a
/// folder holds): MP3 and FLAC by their extension; an `.m4a` as its audio was read, Apple Lossless
/// with bits per sample, AAC with a sample rate and none, else by its bitrate; any other its
/// extension in capitals.
pub fn codec(path: &str, audio: Option<&Audio>) -> String {
    let name = name_of(path);
    let extension = match name.rfind('.') {
        Some(dot) if dot > 0 && dot < name.len() - 1 => name[dot + 1..].to_uppercase(),
        _ => return String::new(),
    };
    match extension.as_str() {
        "M4A" => {
            let audio = audio.copied().unwrap_or_default();
            if audio.bits > 0 || (audio.sample_rate == 0 && audio.bitrate > 400) {
                "ALAC".into()
            } else {
                "AAC".into()
            }
        }
        "M4P" | "M4B" | "AAC" => "AAC".into(),
        "AIF" | "AIFF" => "AIFF".into(),
        "OGG" | "OGA" => "OGG".into(),
        _ => extension,
    }
}

/// Whether a path is a file jackbird opens (`src/helpers/formats.ts`).
pub fn is_audio(path: &str) -> bool {
    let lower = path.to_lowercase();
    [".mp3", ".flac", ".m4a"]
        .iter()
        .any(|extension| lower.ends_with(extension))
}

#[cfg(all(test, feature = "icu"))]
mod tests {
    use super::*;
    use crate::text::Icu;

    fn open(paths: &[&str]) -> BTreeSet<String> {
        paths.iter().map(|path| path.to_string()).collect()
    }

    #[test]
    fn folders_first_sorted_then_files() {
        let paths = ["b.mp3", "Zeta/1.mp3", "alpha/2.mp3", "alpha/1.mp3", "a.mp3"];
        assert_eq!(
            order(paths, &open(&[]), &Icu::new()),
            vec![
                Entry::Folder {
                    path: "alpha".into(),
                    depth: 0,
                    expanded: false
                },
                Entry::Folder {
                    path: "Zeta".into(),
                    depth: 0,
                    expanded: false
                },
                Entry::Track {
                    path: "a.mp3".into(),
                    depth: 0
                },
                Entry::Track {
                    path: "b.mp3".into(),
                    depth: 0
                },
            ]
        );
    }

    #[test]
    fn an_open_folder_shows_its_content_nested() {
        let paths = ["A/CD1/2.flac", "A/CD1/1.flac", "A/x.mp3"];
        assert_eq!(
            order(paths, &open(&["A", "A/CD1"]), &Icu::new()),
            vec![
                Entry::Folder {
                    path: "A".into(),
                    depth: 0,
                    expanded: true
                },
                Entry::Folder {
                    path: "A/CD1".into(),
                    depth: 1,
                    expanded: true
                },
                Entry::Track {
                    path: "A/CD1/1.flac".into(),
                    depth: 2
                },
                Entry::Track {
                    path: "A/CD1/2.flac".into(),
                    depth: 2
                },
                Entry::Track {
                    path: "A/x.mp3".into(),
                    depth: 1
                },
            ]
        );
        // A folder open inside a closed one stays hidden.
        assert_eq!(order(paths, &open(&["A/CD1"]), &Icu::new()).len(), 1);
    }

    #[test]
    fn codecs() {
        let aac = Audio {
            sample_rate: 44100,
            bitrate: 256,
            ..Audio::default()
        };
        let alac = Audio {
            sample_rate: 44100,
            bits: 16,
            ..Audio::default()
        };
        let ipod = Audio {
            bitrate: 900,
            ..Audio::default()
        };
        assert_eq!(codec("a/b.mp3", None), "MP3");
        assert_eq!(codec("b.Flac", None), "FLAC");
        assert_eq!(codec("b.m4a", Some(&aac)), "AAC");
        assert_eq!(codec("b.m4a", Some(&alac)), "ALAC");
        assert_eq!(codec("b.m4a", Some(&ipod)), "ALAC");
        assert_eq!(codec("b.m4a", None), "AAC");
        assert_eq!(codec("b.aif", None), "AIFF");
        assert_eq!(codec("b.wav", None), "WAV");
        assert_eq!(codec("noextension", None), "");
        assert_eq!(codec(".hidden", None), "");
    }

    #[test]
    fn audio_files() {
        assert!(is_audio("a/B.MP3"));
        assert!(is_audio("x.m4a"));
        assert!(!is_audio("cover.jpg"));
    }
}
