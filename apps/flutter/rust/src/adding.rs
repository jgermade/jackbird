//! "Add music" into a folder (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, P7 step 5), as
//! the page copies the songs picked into the folder in front (`src/lib/importing.ts`): each where
//! it was in what was picked (a folder's name over its songs' paths), a file of that name already
//! there left as it is; songs only. Through the folder's `Root`, a phone's tree too; its progress
//! told as it goes, and what became of each song at the end.

use crate::landing::files_of;
use jackbird_core::Root;
use jackbird_ui_engine::domain::formats::is_audio_file;
use std::path::{Path, PathBuf};

/// A song left out, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotCopied {
    /// Its name.
    pub name: String,
    /// What went wrong.
    pub why: String,
}

/// What became of the songs.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct CopyReport {
    /// Copied in.
    pub added: u32,
    /// A file of that name was there: left as it was.
    pub existing: u32,
    /// Not copied.
    pub left_out: Vec<NotCopied>,
}

/// How far the copy is.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Copying {
    /// Songs done.
    pub done: u32,
    /// Songs in all.
    pub total: u32,
    /// Their bytes done, of `bytes_total` (0 when not known).
    pub bytes_done: u64,
    pub bytes_total: u64,
    /// The song going.
    pub current: String,
    /// At the end, what became of them.
    pub report: Option<CopyReport>,
}

/// The songs among the files and folders picked, each with its path in the folder (a folder's
/// name over its songs' paths), in the order picked.
pub fn songs_picked(paths: &[String]) -> Vec<(PathBuf, String)> {
    let mut found = Vec::new();
    for path in paths {
        let path = Path::new(path);
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        files_of(path, &name, &mut found);
    }
    found.retain(|(_, shown)| is_audio_file(shown));
    found
}

/// Copies `songs` into `root`, telling `told` how far it is after each, and at the end with the
/// report.
pub fn add_songs(root: &Root, songs: &[(PathBuf, String)], told: &mut dyn FnMut(Copying)) {
    let sizes: Vec<u64> = songs
        .iter()
        .map(|(path, _)| std::fs::metadata(path).map_or(0, |metadata| metadata.len()))
        .collect();
    let mut progress = Copying {
        total: songs.len() as u32,
        bytes_total: sizes.iter().sum(),
        ..Copying::default()
    };
    let mut report = CopyReport::default();
    for ((path, relative), size) in songs.iter().zip(sizes) {
        let name = relative.rsplit('/').next().unwrap_or(relative).to_string();
        progress.current = name.clone();
        told(progress.clone());
        match copy_in(root, path, relative) {
            Ok(true) => report.added += 1,
            Ok(false) => report.existing += 1,
            Err(why) => report.left_out.push(NotCopied { name, why }),
        }
        progress.done += 1;
        progress.bytes_done += size;
    }
    progress.current = String::new();
    progress.report = Some(report);
    told(progress);
}

/// One song copied in: true when written, false when a file of that name was there.
fn copy_in(root: &Root, from: &Path, relative: &str) -> Result<bool, String> {
    if root.stat(relative).map_err(|error| error.to_string())?.is_some() {
        return Ok(false);
    }
    let bytes = std::fs::read(from).map_err(|error| error.to_string())?;
    root.write(relative, &bytes).map_err(|error| error.to_string())?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn songs_and_a_folder_are_copied_in_where_they_were_one_there_left_as_it_is() {
        let base = std::env::temp_dir().join(format!("jackbird-adding-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let (from, into) = (base.join("from"), base.join("into"));
        fs::create_dir_all(from.join("Album/Disc 2")).unwrap();
        fs::create_dir_all(into.join("Album")).unwrap();
        fs::write(from.join("one.mp3"), b"one").unwrap();
        fs::write(from.join("notes.txt"), b"not a song").unwrap();
        fs::write(from.join("Album/01.flac"), b"first").unwrap();
        fs::write(from.join("Album/Disc 2/02.mp3"), b"second").unwrap();
        fs::write(from.join("Album/.hidden.mp3"), b"hidden").unwrap();
        fs::write(from.join("Album/cover.jpg"), b"jpg").unwrap();
        fs::write(into.join("Album/01.flac"), b"kept").unwrap();
        let picked = [
            from.join("one.mp3").to_string_lossy().into_owned(),
            from.join("notes.txt").to_string_lossy().into_owned(),
            from.join("Album").to_string_lossy().into_owned(),
            from.join("missing.mp3").to_string_lossy().into_owned(),
        ];
        let songs = songs_picked(&picked);
        let shown: Vec<&str> = songs.iter().map(|(_, shown)| shown.as_str()).collect();
        assert_eq!(
            shown,
            ["one.mp3", "Album/01.flac", "Album/Disc 2/02.mp3"],
            "songs only, hidden ones not"
        );

        // A file that cannot be read is left out, and said why.
        let mut songs = songs;
        songs.push((from.join("gone.mp3"), "gone.mp3".into()));
        let root = Root::open(&into).unwrap();
        let mut told = Vec::new();
        add_songs(&root, &songs, &mut |progress| told.push(progress));
        let last = told.last().unwrap();
        let report = last.report.clone().unwrap();
        assert_eq!((report.added, report.existing), (2, 1));
        assert_eq!(report.left_out.len(), 1);
        assert_eq!(report.left_out[0].name, "gone.mp3");
        assert_eq!((last.done, last.total), (4, 4));
        assert_eq!(last.bytes_total, 3 + 5 + 6, "the sizes known");
        assert_eq!(last.bytes_done, last.bytes_total);
        assert_eq!(told[1].current, "01.flac", "the one going");
        assert_eq!(told[1].done, 1);
        assert_eq!(fs::read(into.join("one.mp3")).unwrap(), b"one");
        assert_eq!(fs::read(into.join("Album/Disc 2/02.mp3")).unwrap(), b"second");
        assert_eq!(fs::read(into.join("Album/01.flac")).unwrap(), b"kept", "left as it was");
        fs::remove_dir_all(&base).unwrap();
    }
}
