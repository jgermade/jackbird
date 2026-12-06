//! An iPod's Rockbox library as a root (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, P7 step
//! 7c), as the desktop app's `rockboxSource` (`src/lib/sources/ipod.ts`): its drive read as a folder
//! is, by the host's own runner, but only the music files Rockbox's database lists
//! (`domain/ipod.rs`'s `rockbox_library_paths`: not Apple's `iPod_Control`, nor hidden folders, nor
//! those a `database.ignore` leaves out). Its songs are only read: what it writes is its own
//! `.meta/` and its covers, kept in `iPod_Control/jackbird/` (the page's `metaIn`, `ROCKBOX_META`:
//! Apple's folder, which Rockbox's library leaves out), so the second opening lists it at once.
//! Nothing else on the drive is written.

use jackbird_core::{Entry, Error, Root, Stat, Tree};
use jackbird_ui_engine::domain::ipod::rockbox_library_paths;
use std::collections::HashSet;
use std::fs::File;
use std::path::Path;
use std::sync::Arc;

/// Where a Rockbox library keeps its `.meta/`, from the drive's root.
pub const ROCKBOX_META: &str = "iPod_Control/jackbird";

/// The drive of an iPod, seen as its Rockbox library.
pub struct RockboxTree {
    drive: Root,
    name: String,
}

impl RockboxTree {
    /// The Rockbox library of the iPod mounted at `drive`, its tab named `name`.
    pub fn open(drive: &Path, name: String) -> Result<RockboxTree, Error> {
        Ok(RockboxTree {
            drive: Root::open(drive)?,
            name,
        })
    }

    /// It, as a root the host runs.
    pub fn root(self) -> Root {
        Root::tree(Arc::new(self))
    }
}

/// Where a path of `.meta/` lives (in [`ROCKBOX_META`]); none for a path elsewhere.
pub fn meta_path(path: &str) -> Option<String> {
    let clean = path.trim_start_matches('/');
    if clean == ".meta" {
        return Some(ROCKBOX_META.into());
    }
    clean
        .strip_prefix(".meta/")
        .map(|rest| format!("{ROCKBOX_META}/{rest}"))
}

/// A path as the drive has it: one of `.meta/` where it is kept.
fn mapped(path: &str) -> String {
    meta_path(path).unwrap_or_else(|| path.to_owned())
}

/// A path that may be written: one of `.meta/`; any other refused.
fn writable(path: &str) -> Result<String, Error> {
    meta_path(path).ok_or_else(|| Error::Io(format!("{path}: an iPod's Rockbox library is only read")))
}

impl Tree for RockboxTree {
    fn address(&self) -> String {
        format!("{}#rockbox", self.drive.path().display())
    }

    fn name(&self) -> String {
        self.name.clone()
    }

    fn walk(&self) -> Result<Vec<Entry>, Error> {
        let all = self.drive.walk()?;
        let paths: Vec<String> = all.iter().map(|entry| entry.path.clone()).collect();
        let kept: HashSet<String> = rockbox_library_paths(&paths).into_iter().collect();
        Ok(all.into_iter().filter(|entry| kept.contains(&entry.path)).collect())
    }

    fn list(&self, relative: &str) -> Result<Vec<Entry>, Error> {
        let at = mapped(relative);
        // Listed as `.meta/` is, its entries' paths under `.meta/`.
        let entries = self.drive.list(&at)?;
        if at == relative {
            return Ok(entries);
        }
        Ok(entries
            .into_iter()
            .map(|entry| Entry {
                path: format!("{}{}", relative.trim_end_matches('/'), &entry.path[at.len()..]),
                ..entry
            })
            .collect())
    }

    fn stat(&self, relative: &str) -> Result<Option<Stat>, Error> {
        self.drive.stat(&mapped(relative))
    }

    fn read(&self, relative: &str) -> Result<Vec<u8>, Error> {
        self.drive.read(&mapped(relative))
    }

    fn write(&self, relative: &str, bytes: &[u8]) -> Result<(), Error> {
        self.drive.write(&writable(relative)?, bytes)
    }

    fn delete(&self, relative: &str) -> Result<(), Error> {
        self.drive.delete(&writable(relative)?)
    }

    fn rename(&self, from: &str, to: &str) -> Result<(), Error> {
        self.drive.rename(&writable(from)?, &writable(to)?)
    }

    fn mkdir(&self, relative: &str) -> Result<(), Error> {
        self.drive.mkdir(&writable(relative)?)
    }

    fn open(&self, relative: &str, write: bool) -> Result<File, Error> {
        if write {
            return Err(Error::Io(format!("{relative}: an iPod's Rockbox library is only read")));
        }
        self.drive.open_read(&mapped(relative))
    }

    fn beside(&self, relative: &str) -> Result<(String, File), Error> {
        Err(Error::Io(format!("{relative}: an iPod's Rockbox library is only read")))
    }

    fn replace(&self, _from: &str, to: &str) -> Result<(), Error> {
        Err(Error::Io(format!("{to}: an iPod's Rockbox library is only read")))
    }

    fn media(&self, relative: &str) -> Result<String, Error> {
        self.drive.media(relative)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A drive with Apple's library, Rockbox, a folder of music, one left out by
    /// `database.ignore`, and a hidden one.
    fn drive() -> std::path::PathBuf {
        let at = std::env::temp_dir().join(format!("jackbird-rockbox-tree-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&at);
        for (path, bytes) in [
            ("iPod_Control/Music/F00/ABCD.mp3", "apple"),
            ("iPod_Control/iTunes/iTunesCDB", "db"),
            (".rockbox/rockbox.ipod", "rockbox"),
            ("Music/Artist/Album/01 Song.mp3", "song"),
            ("Music/Artist/Album/cover.jpg", "jpeg"),
            ("Podcasts/database.ignore", ""),
            ("Podcasts/Show/1.mp3", "podcast"),
            (".hidden/x.mp3", "hidden"),
        ] {
            let file = at.join(path);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, bytes).unwrap();
        }
        at
    }

    fn files(at: &Path) -> Vec<String> {
        let mut out = Vec::new();
        let mut folders = vec![at.to_path_buf()];
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(folder).unwrap().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    folders.push(path);
                } else {
                    out.push(path.strip_prefix(at).unwrap().to_string_lossy().replace('\\', "/"));
                }
            }
        }
        out.sort();
        out
    }

    #[test]
    fn walked_as_rockbox_lists_it_its_meta_kept_in_apples_folder_nothing_else_written() {
        let at = drive();
        let before = files(at.as_path());
        let root = RockboxTree::open(at.as_path(), "NANO".into()).unwrap().root();
        assert_eq!(root.name(), "NANO");
        let walked: Vec<String> = root.walk().unwrap().into_iter().map(|entry| entry.path).collect();
        assert_eq!(
            walked,
            ["Music/Artist/Album/01 Song.mp3", "Music/Artist/Album/cover.jpg"]
        );
        assert_eq!(root.read("Music/Artist/Album/01 Song.mp3").unwrap(), b"song");
        assert!(root.open_read("Music/Artist/Album/01 Song.mp3").is_ok());
        assert!(
            root.media("Music/Artist/Album/01 Song.mp3")
                .unwrap()
                .ends_with("01 Song.mp3")
        );

        // Its `.meta/` and covers, in `iPod_Control/jackbird/`.
        assert_eq!(root.stat(".meta/mp3-manager.json").unwrap(), None);
        root.write(".meta/mp3-manager.json", b"{}").unwrap();
        root.write(".meta/covers/a.png", b"png").unwrap();
        assert_eq!(root.read(".meta/mp3-manager.json").unwrap(), b"{}");
        assert!(root.stat(".meta/covers/a.png").unwrap().is_some());
        let listed: Vec<String> = root
            .list(".meta/covers")
            .unwrap()
            .into_iter()
            .map(|entry| entry.path)
            .collect();
        assert_eq!(listed, [".meta/covers/a.png"]);
        assert_eq!(
            std::fs::read(at.as_path().join("iPod_Control/jackbird/mp3-manager.json")).unwrap(),
            b"{}"
        );

        // Nothing else written, renamed or deleted.
        assert!(root.write("Music/new.mp3", b"x").is_err());
        assert!(root.delete("Music/Artist/Album/01 Song.mp3").is_err());
        assert!(
            root.rename("Music/Artist/Album/01 Song.mp3", "Music/moved.mp3")
                .is_err()
        );
        assert!(root.mkdir("Music/New").is_err());
        let tree = RockboxTree::open(at.as_path(), "NANO".into()).unwrap();
        assert!(tree.open("Music/Artist/Album/01 Song.mp3", true).is_err());
        assert!(tree.beside("Music/Artist/Album/01 Song.mp3").is_err());
        assert!(root.write("../outside", b"x").is_err());
        let mut after = files(at.as_path());
        after.retain(|path| !path.starts_with("iPod_Control/jackbird/"));
        assert_eq!(after, before);
        std::fs::remove_dir_all(&at).unwrap();
    }
}
