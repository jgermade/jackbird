//! A phone's folder answered as the plugin answers it, by a thread over a temporary folder: what is
//! asked, the answers waited for, a refusal kept.

use super::*;
use jackbird_core::Root;
use std::path::PathBuf;

/// The temporary folder the fake phone answers for.
fn folder() -> &'static PathBuf {
    static FOLDER: OnceLock<PathBuf> = OnceLock::new();
    FOLDER.get_or_init(|| {
        let folder = std::env::temp_dir().join(format!("jackbird-phone-tree-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(folder.join("A")).unwrap();
        std::fs::write(folder.join("A/One.flac"), b"not really").unwrap();
        folder
    })
}

/// The plugin, as `Folders.kt` answers: on a thread of its own, later.
fn phone(call: PhoneCall) {
    let PhoneCall::Folder { id, ask } = call else { return };
    std::thread::spawn(move || {
        let root = Root::open(folder()).unwrap();
        let entries = |found: Vec<jackbird_core::Entry>| {
            found
                .into_iter()
                .map(|entry| FolderEntry {
                    path: entry.path,
                    name: entry.name,
                    folder: entry.stat.folder,
                    size: entry.stat.size,
                    mtime: entry.stat.mtime,
                })
                .collect()
        };
        let answer = match ask.method.as_str() {
            "check" if ask.tree == "content://gone" => FolderAnswer {
                error: Some("no permission for content://gone".into()),
                missing: true,
                ..FolderAnswer::default()
            },
            "check" => FolderAnswer {
                text: Some("Music".into()),
                ..FolderAnswer::default()
            },
            "walk" => FolderAnswer {
                entries: entries(root.walk().unwrap()),
                ..FolderAnswer::default()
            },
            "read" => match root.read(&ask.path) {
                Ok(data) => FolderAnswer {
                    data: Some(data),
                    ..FolderAnswer::default()
                },
                Err(error) => FolderAnswer {
                    error: Some(error.to_string()),
                    missing: error.code() == "not-found",
                    ..FolderAnswer::default()
                },
            },
            "write" => {
                root.write(&ask.path, &ask.data.unwrap()).unwrap();
                FolderAnswer::default()
            }
            "address" => FolderAnswer {
                text: Some(format!("{}/document/{}", ask.tree, ask.path)),
                ..FolderAnswer::default()
            },
            "open" => FolderAnswer {
                fd: 7,
                ..FolderAnswer::default()
            },
            _ => FolderAnswer {
                error: Some(format!("{} is not answered here", ask.method)),
                ..FolderAnswer::default()
            },
        };
        answered(id, answer);
    });
}

#[test]
fn a_phones_folder_is_asked_and_its_answers_waited_for() {
    let tree = PhoneTree::open_with("content://tree/Music", phone).unwrap();
    assert_eq!(tree.name(), "Music");
    let root = Root::tree(std::sync::Arc::new(tree));
    let walked = root.walk().unwrap();
    assert_eq!(walked.len(), 1);
    assert_eq!((walked[0].path.as_str(), walked[0].stat.size), ("A/One.flac", 10));
    root.write(".meta/mp3-manager.json", b"{}").unwrap();
    assert_eq!(root.read(".meta/mp3-manager.json").unwrap(), b"{}");
    assert_eq!(root.read("A/Two.flac").unwrap_err().code(), "not-found");
    assert_eq!(
        root.media("A/One.flac").unwrap(),
        "content://tree/Music/document/A/One.flac"
    );
    assert!(root.mkdir("B").unwrap_err().to_string().contains("not answered here"));
    // Off Android no descriptor is taken, whatever the plugin says.
    assert!(jackbird_core::inspect(&root, "A/One.flac", None).is_err());
}

#[test]
fn a_folder_given_up_is_refused() {
    assert!(PhoneTree::open_with("content://gone", phone).is_err());
}
