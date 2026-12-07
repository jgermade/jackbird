//! "Add music" (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, P7 steps 5 and 6d), as the page
//! adds the songs picked to the tab in front (`src/lib/importing.ts`): each where it was in what
//! was picked (a folder's name over its songs' paths); songs only. Into a folder of this device
//! (through its `Root`, a phone's tree too) or of a server's machine, a file of that name already
//! there left as it is; to one's own music on a server, uploaded, the service saying what became of
//! it. Its progress told as it goes, within the song going, and what became of each song at the
//! end.

use crate::landing::files_of;
use jackbird_core::Root;
use jackbird_ui_engine::domain::formats::is_audio_file;
use jackbird_ui_engine_host::library::LibraryHost;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// A song left out, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotCopied {
    /// Its name.
    pub name: String,
    /// What went wrong.
    pub why: String,
    /// The service refused it: over the person's quota (said in their language).
    pub over_quota: bool,
}

/// What became of the songs.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct CopyReport {
    /// Copied in.
    pub added: u32,
    /// A file of that name was there: left as it was.
    pub existing: u32,
    /// On a server: there already with other tags, kept as a suggestion beside it.
    pub suggested: u32,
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
    /// Their bytes done, of `bytes_total` (0 when not known), the song going's as they go.
    pub bytes_done: u64,
    pub bytes_total: u64,
    /// The song going.
    pub current: String,
    /// At the end, what became of them.
    pub report: Option<CopyReport>,
    /// A folder of the server's machine imported: why it stopped, if it failed.
    pub error: Option<String>,
}

/// What became of one song.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Became {
    Added,
    /// A file of that name was there (on a server: the same song).
    Existing,
    /// On a server: the same song with other tags, kept as a suggestion.
    Suggested,
}

/// Why one song was left out.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct LeftOut {
    pub why: String,
    /// Over the person's quota on the server.
    pub over_quota: bool,
}

impl LeftOut {
    fn because(why: impl Into<String>) -> LeftOut {
        LeftOut {
            why: why.into(),
            over_quota: false,
        }
    }
}

/// Where "Add music" puts the songs.
pub trait Destination {
    /// The song at `from` added as `relative` there; `sent` hears how many of its bytes have gone,
    /// where that is told.
    fn add(&mut self, from: &Path, relative: &str, sent: &mut dyn FnMut(u64)) -> Result<Became, LeftOut>;
}

/// A folder of this device (a phone's too): copied in, one there left as it is.
impl Destination for Root {
    fn add(&mut self, from: &Path, relative: &str, _sent: &mut dyn FnMut(u64)) -> Result<Became, LeftOut> {
        let copied = copy_in(self, from, relative).map_err(LeftOut::because)?;
        Ok(if copied { Became::Added } else { Became::Existing })
    }
}

/// One's own music on a server: each song uploaded where it was in what was picked (`uploadPath`:
/// at the music's root, no leading slash).
pub struct ToLibrary {
    pub host: LibraryHost,
    pub server: String,
}

impl Destination for ToLibrary {
    fn add(&mut self, from: &Path, relative: &str, sent: &mut dyn FnMut(u64)) -> Result<Became, LeftOut> {
        let path = relative.trim_start_matches('/');
        match self.host.upload_song(&self.server, path, from, sent) {
            Ok(answer) => uploaded(&answer),
            Err(refused) => Err(LeftOut {
                over_quota: refused.code == "quota",
                why: refused.message,
            }),
        }
    }
}

/// The service's answer to an upload (`{result, path?, why?}`), as what became of the song.
pub fn uploaded(answer: &Value) -> Result<Became, LeftOut> {
    match answer["result"].as_str() {
        Some("added") => Ok(Became::Added),
        Some("existing") => Ok(Became::Existing),
        Some("suggested") => Ok(Became::Suggested),
        _ => Err(LeftOut::because(answer["why"].as_str().unwrap_or_default())),
    }
}

/// A folder of a server's machine, open as the tab `root`: written in through the service, one
/// there left as it is (as the page's `copyIntoFolder`).
pub struct ToServerFolder {
    pub host: LibraryHost,
    pub root: String,
}

impl Destination for ToServerFolder {
    fn add(&mut self, from: &Path, relative: &str, sent: &mut dyn FnMut(u64)) -> Result<Became, LeftOut> {
        let bytes = std::fs::read(from).map_err(|error| LeftOut::because(error.to_string()))?;
        let size = bytes.len() as u64;
        let path = relative.trim_start_matches('/');
        match self.host.put_on_server(&self.root, path, bytes, true) {
            Some(Ok(written)) => {
                sent(size);
                Ok(if written { Became::Added } else { Became::Existing })
            }
            Some(Err(refused)) => Err(LeftOut::because(refused.message)),
            None => Err(LeftOut::because("its folder is not open")),
        }
    }
}

/// The service's import of a folder of its machine (`{running, done, total, report, error}`), as
/// how far "Add music" is: by the files (their sizes are not told); once it ends, its report and why
/// it stopped.
pub fn importing(state: &Value) -> Copying {
    let count = |of: &Value, name: &str| of[name].as_u64().unwrap_or(0) as u32;
    let report = state["report"].is_object().then(|| {
        let report = &state["report"];
        CopyReport {
            added: count(report, "added"),
            existing: count(report, "existing"),
            suggested: count(report, "suggested"),
            left_out: report["unreadable"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|left| NotCopied {
                    name: left[0].as_str().unwrap_or_default().to_string(),
                    why: left[1].as_str().unwrap_or_default().to_string(),
                    over_quota: false,
                })
                .collect(),
        }
    });
    Copying {
        done: count(state, "done"),
        total: count(state, "total"),
        report,
        error: state["error"].as_str().filter(|why| !why.is_empty()).map(String::from),
        ..Copying::default()
    }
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

/// How often the bytes of the song going are told, at most.
const TOLD_EVERY: Duration = Duration::from_millis(100);

/// Adds `songs` to `into`, telling `told` how far it is as it goes, and at the end with the report.
pub fn add_songs(into: &mut dyn Destination, songs: &[(PathBuf, String)], told: &mut dyn FnMut(Copying)) {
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
    let mut before = 0;
    for ((path, relative), size) in songs.iter().zip(sizes) {
        let name = relative.rsplit('/').next().unwrap_or(relative).to_string();
        progress.current = name.clone();
        progress.bytes_done = before;
        told(progress.clone());
        let mut last = Instant::now();
        let added = into.add(path, relative, &mut |sent| {
            if last.elapsed() >= TOLD_EVERY {
                last = Instant::now();
                progress.bytes_done = before + sent.min(size);
                told(progress.clone());
            }
        });
        match added {
            Ok(Became::Added) => report.added += 1,
            Ok(Became::Existing) => report.existing += 1,
            Ok(Became::Suggested) => report.suggested += 1,
            Err(left) => report.left_out.push(NotCopied {
                name,
                why: left.why,
                over_quota: left.over_quota,
            }),
        }
        progress.done += 1;
        before += size;
    }
    progress.bytes_done = before;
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

    /// A server's music as the checks have it: each song's answer by its name, its bytes told in
    /// two halves.
    struct Answering;

    impl Destination for Answering {
        fn add(&mut self, from: &Path, relative: &str, sent: &mut dyn FnMut(u64)) -> Result<Became, LeftOut> {
            let size = fs::metadata(from).map(|metadata| metadata.len()).unwrap_or(0);
            sent(size / 2);
            std::thread::sleep(TOLD_EVERY);
            sent(size / 2 + 1);
            sent(size);
            match relative {
                "new.mp3" => Ok(Became::Added),
                "same.mp3" => Ok(Became::Existing),
                "retagged.mp3" => Ok(Became::Suggested),
                _ => Err(LeftOut {
                    why: "Over the quota".into(),
                    over_quota: true,
                }),
            }
        }
    }

    #[test]
    fn songs_uploaded_say_what_became_of_each_and_their_bytes_as_they_go() {
        let base = std::env::temp_dir().join(format!("jackbird-uploading-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();
        let mut songs = Vec::new();
        for name in ["new.mp3", "same.mp3", "retagged.mp3", "big.mp3"] {
            fs::write(base.join(name), vec![1u8; 100]).unwrap();
            songs.push((base.join(name), name.to_string()));
        }
        let mut told = Vec::new();
        add_songs(&mut Answering, &songs, &mut |progress| told.push(progress));
        let report = told.last().unwrap().report.clone().unwrap();
        assert_eq!((report.added, report.existing, report.suggested), (1, 1, 1));
        assert_eq!(
            report.left_out,
            [NotCopied {
                name: "big.mp3".into(),
                why: "Over the quota".into(),
                over_quota: true
            }]
        );
        // Within the first song: its half, told once a moment has gone (not every chunk).
        let within: Vec<u64> = told
            .iter()
            .take_while(|now| now.done == 0)
            .map(|now| now.bytes_done)
            .collect();
        assert_eq!(within, [0, 51], "{told:?}");
        assert_eq!(told.last().unwrap().bytes_done, 400);
        fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn the_services_answer_to_an_upload_is_what_became_of_the_song() {
        let answer = |json: &str| uploaded(&serde_json::from_str(json).unwrap());
        assert_eq!(answer(r#"{"result":"added","path":"A/b.mp3"}"#), Ok(Became::Added));
        assert_eq!(answer(r#"{"result":"existing"}"#), Ok(Became::Existing));
        assert_eq!(answer(r#"{"result":"suggested"}"#), Ok(Became::Suggested));
        assert_eq!(
            answer(r#"{"result":"unreadable","why":"not an MP3"}"#),
            Err(LeftOut::because("not an MP3"))
        );
    }

    #[test]
    fn a_folder_imported_on_the_server_is_followed_by_its_files_then_its_report() {
        let state = |json: &str| importing(&serde_json::from_str(json).unwrap());
        let going = state(r#"{"running":true,"name":"Vinyl","done":3,"total":10,"report":null,"error":null}"#);
        assert_eq!((going.done, going.total, going.bytes_total), (3, 10, 0));
        assert!(going.report.is_none() && going.error.is_none());
        let ended = state(
            r#"{"running":false,"name":"Vinyl","done":10,"total":10,"error":null,
                "report":{"added":7,"existing":1,"suggested":1,"unreadable":[["x.mp3","not an MP3"]]}}"#,
        );
        let report = ended.report.unwrap();
        assert_eq!((report.added, report.existing, report.suggested), (7, 1, 1));
        assert_eq!(report.left_out[0].name, "x.mp3");
        assert_eq!(report.left_out[0].why, "not an MP3");
        let failed = state(r#"{"running":false,"done":2,"total":10,"report":null,"error":"The disk is full"}"#);
        assert_eq!(failed.error.as_deref(), Some("The disk is full"));
        assert!(failed.report.is_none());
    }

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
        let mut root = Root::open(&into).unwrap();
        let mut told = Vec::new();
        add_songs(&mut root, &songs, &mut |progress| told.push(progress));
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
