//! A folder's songs classified (RECORD/2026-12-15.song-classification.WIP.md, 1d): each song's tags
//! read into the mirror, the song analysed when the mirror has no analysis of it (or an older
//! analyser's), and its tags filled with what they lack.
//!
//! - The songs come with their `audio_checksum`, from the scan's second pass: the pass reads no
//!   checksum of its own. Two files of the same audio are analysed once; the mirror keeps the tags
//!   of the last one read, and each file is filled from its own.
//! - They are taken shard by shard ([`mirror::shard_of`]), so each of `.meta/analysis/` is read
//!   once and written once. A shard that cannot be read is left as it is, and its songs too.
//! - A tag the file has is never overwritten; a file that cannot be written (a read-only folder, a
//!   phone's folder without the right to) keeps its results in the mirror alone.
//! - The key is not written into tags unless asked ([`Options::key_in_tags`]): it is to be measured
//!   against songs a DJ program tagged first.
//! - It stops between two songs when `stop` is set, its shard written.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};

use jackbird_core::Root;

use crate::mirror::{self, Classified, Shard};

/// A song to classify: its path in the folder and its `audio_checksum`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Song {
    /// Its path, from the folder's root.
    pub path: String,
    /// The SHA-1 of its audio (or the service's SHA-256), in hex.
    pub checksum: String,
}

/// What the pass does besides the mirror.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Options {
    /// Whether the files' tags are filled (else the mirror alone).
    pub tags: bool,
    /// Whether the key is among what they are filled with.
    pub key_in_tags: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            tags: true,
            key_in_tags: false,
        }
    }
}

/// What became of a song.
#[derive(Clone, Debug, PartialEq)]
pub struct Report {
    /// Its path.
    pub path: String,
    /// What it is classified as now.
    pub classified: Classified,
    /// Its analysis, from the mirror or made now.
    pub analysis: Option<crate::Analysis>,
    /// Whether it was analysed now (not found in the mirror).
    pub analysed: bool,
    /// Whether its tags were written (its full checksum, size and date changed).
    pub tagged: bool,
    /// What went wrong, in English: a song not read, not analysed or not written, or its shard.
    pub error: Option<String>,
}

/// Classifies `songs` in `root`, telling `each` of every one as it is done.
pub fn run(root: &Root, songs: &[Song], options: Options, stop: &AtomicBool, mut each: impl FnMut(Report)) {
    let mut shards: BTreeMap<String, Vec<&Song>> = BTreeMap::new();
    for song in songs {
        match mirror::shard_of(&song.checksum) {
            Some(shard) => shards.entry(shard).or_default().push(song),
            None => each(failed(song, format!("no checksum to keep it by ({:?})", song.checksum))),
        }
    }
    for (name, songs) in shards {
        if stop.load(Ordering::Relaxed) {
            return;
        }
        let mut shard = match read_shard(root, &name) {
            Ok(shard) => shard,
            Err(error) => {
                for song in songs {
                    each(failed(song, format!("{name}: {error}")));
                }
                continue;
            }
        };
        let before = shard.clone();
        for song in songs {
            if stop.load(Ordering::Relaxed) {
                break;
            }
            each(classify(root, &mut shard, song, options));
        }
        if shard != before
            && let Err(error) = root.write(&name, shard.to_json().as_bytes())
        {
            // The songs were told of already; the next pass does them again.
            each(Report {
                path: name.clone(),
                classified: Classified::default(),
                analysis: None,
                analysed: false,
                tagged: false,
                error: Some(format!("{name} not written: {error}")),
            });
        }
    }
}

fn failed(song: &Song, error: String) -> Report {
    Report {
        path: song.path.clone(),
        classified: Classified::default(),
        analysis: None,
        analysed: false,
        tagged: false,
        error: Some(error),
    }
}

/// A shard as the folder has it; a new one when it has none.
fn read_shard(root: &Root, name: &str) -> Result<Shard, String> {
    match root.stat(name).map_err(|error| error.to_string())? {
        None => Ok(Shard::default()),
        Some(_) => {
            let bytes = root.read(name).map_err(|error| error.to_string())?;
            Shard::parse(&String::from_utf8_lossy(&bytes))
        }
    }
}

fn classify(root: &Root, shard: &mut Shard, song: &Song, options: Options) -> Report {
    let tagged = match jackbird_core::read_tags(root, &song.path) {
        Ok(tagged) => tagged,
        Err(error) => return failed(song, error.to_string()),
    };
    let entry = shard.entry(&song.checksum);
    // The tags as they are now: the mirror takes them.
    entry.tags = Classified::of_tags(&tagged.tags.0);
    let mut report = Report {
        path: song.path.clone(),
        classified: Classified::default(),
        analysis: None,
        analysed: false,
        tagged: false,
        error: None,
    };
    if entry.wants_analysis() {
        match analyse(root, &song.path) {
            Ok(analysis) => {
                entry.analysis = Some(analysis);
                report.analysed = true;
            }
            Err(error) => report.error = Some(format!("not analysed: {error}")),
        }
    }
    if options.tags {
        let mut missing = entry.to_write(&entry.tags);
        if !options.key_in_tags {
            missing.key.clear();
        }
        if !missing.is_empty() {
            match jackbird_core::save(root, &song.path, &missing.edit()) {
                Ok(after) => {
                    if let Some((fields, _)) = &after.tags {
                        entry.tags = Classified::of_tags(fields);
                    }
                    report.tagged = true;
                }
                // Kept in the mirror alone.
                Err(error) => report.error = Some(format!("tags not written: {error}")),
            }
        }
    }
    report.classified = entry.classified();
    report.analysis = entry.analysis.clone();
    report
}

/// A song of the folder decoded and analysed.
fn analyse(root: &Root, path: &str) -> Result<crate::Analysis, String> {
    let file = root.open_read(path).map_err(|error| error.to_string())?;
    let extension = path
        .rsplit_once('.')
        .map(|(_, extension)| extension.to_ascii_lowercase());
    let source = jackbird_audio::Source::from_file(file, extension.as_deref())?;
    crate::analyse_source(source)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::{Path, PathBuf};

    fn fixtures() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/tags")
    }

    /// A folder of its own, with these fixtures copied in.
    fn folder(name: &str, files: &[&str]) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("jackbird-pass-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        for file in files {
            fs::copy(fixtures().join(file), dir.join(file)).unwrap();
        }
        dir
    }

    fn songs(dir: &Path, files: &[&str]) -> Vec<Song> {
        let root = Root::open(dir).unwrap();
        files
            .iter()
            .map(|file| Song {
                path: (*file).to_owned(),
                checksum: jackbird_core::checksums(&root, file).unwrap().audio_checksum,
            })
            .collect()
    }

    fn reports(root: &Root, songs: &[Song], options: Options) -> Vec<Report> {
        let mut out = Vec::new();
        run(root, songs, options, &AtomicBool::new(false), |report| out.push(report));
        out
    }

    const FILES: [&str; 3] = ["flac-no-comments.flac", "mp3-v24-padded.mp3", "flac-full.flac"];

    #[test]
    fn songs_are_analysed_once_their_tags_filled_and_kept_in_the_mirror() {
        let dir = folder("once", &FILES);
        let root = Root::open(&dir).unwrap();
        let songs = songs(&dir, &FILES);
        let first = reports(&root, &songs, Options::default());
        assert_eq!(first.len(), 3);
        // Each audio analysed once: the fixtures that share theirs find it in the mirror.
        let mut audios: Vec<&str> = songs.iter().map(|song| song.checksum.as_str()).collect();
        audios.sort_unstable();
        audios.dedup();
        assert_eq!(first.iter().filter(|report| report.analysed).count(), audios.len());
        for report in &first {
            assert_eq!(report.error, None, "{}", report.path);
            assert!(!report.classified.replaygain_track_gain.is_empty(), "{}", report.path);
        }
        // A file with no gain is given one; one with a gain keeps it, and gets the peak.
        let bare = first
            .iter()
            .find(|report| report.path == "flac-no-comments.flac")
            .unwrap();
        assert!(bare.tagged);
        let after = jackbird_core::read_tags(&root, "flac-no-comments.flac").unwrap().tags.0;
        assert!(after.replaygain_track_gain.ends_with(" dB"), "{after:?}");
        assert!(!after.replaygain_track_peak.is_empty());
        assert_eq!(after.key, "", "the key is not written unless asked");
        let full = jackbird_core::read_tags(&root, "flac-full.flac").unwrap().tags.0;
        assert_eq!(full.replaygain_track_gain, "-6.50 dB");
        assert_eq!(full.title, "Before");
        // The audio is the same: the checksums still find them.
        assert_eq!(self::songs(&dir, &FILES), songs);
        // In the mirror: each audio by its checksum, with the tags of one of its files as they now
        // are (the last read, when two files hold the same audio).
        for song in &songs {
            let name = mirror::shard_of(&song.checksum).unwrap();
            let shard = Shard::parse(&fs::read_to_string(dir.join(&name)).unwrap()).unwrap();
            let entry = &shard.songs[&song.checksum];
            assert!(entry.analysis.is_some());
            let tags_of =
                |song: &Song| Classified::of_tags(&jackbird_core::read_tags(&root, &song.path).unwrap().tags.0);
            assert!(
                songs
                    .iter()
                    .filter(|other| other.checksum == song.checksum)
                    .any(|other| entry.tags == tags_of(other))
            );
        }
        // Again: nothing analysed, nothing written.
        let modified = fs::metadata(dir.join("flac-no-comments.flac"))
            .unwrap()
            .modified()
            .unwrap();
        for report in reports(&root, &songs, Options::default()) {
            assert!(
                !report.analysed && !report.tagged && report.error.is_none(),
                "{report:?}"
            );
        }
        assert_eq!(
            fs::metadata(dir.join("flac-no-comments.flac"))
                .unwrap()
                .modified()
                .unwrap(),
            modified
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_mirror_alone_when_tags_are_not_to_be_written_or_cannot_be() {
        let dir = folder("alone", &FILES[..1]);
        let root = Root::open(&dir).unwrap();
        let songs = songs(&dir, &FILES[..1]);
        let before = fs::read(dir.join(FILES[0])).unwrap();
        let options = Options {
            tags: false,
            ..Options::default()
        };
        let report = &reports(&root, &songs, options)[0];
        assert!(report.analysed && !report.tagged && report.error.is_none());
        assert!(!report.classified.replaygain_track_gain.is_empty());
        assert_eq!(fs::read(dir.join(FILES[0])).unwrap(), before);
        // A file that cannot be written (it and its folder read-only; the mirror's folder is not):
        // its results stay in the mirror, and the pass says why.
        let file = dir.join(FILES[0]);
        let read_only = |path: &Path, on: bool| {
            let mut permissions = fs::metadata(path).unwrap().permissions();
            #[allow(clippy::permissions_set_readonly_false)]
            permissions.set_readonly(on);
            fs::set_permissions(path, permissions).unwrap();
        };
        read_only(&file, true);
        read_only(&dir, true);
        let report = &reports(&root, &songs, Options::default())[0];
        read_only(&dir, false);
        read_only(&file, false);
        assert!(!report.tagged);
        assert!(
            report
                .error
                .as_deref()
                .unwrap_or_default()
                .starts_with("tags not written"),
            "{report:?}"
        );
        assert_eq!(fs::read(&file).unwrap(), before);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_shard_that_cannot_be_read_is_left_as_it_is() {
        let dir = folder("unread", &FILES[..1]);
        let root = Root::open(&dir).unwrap();
        let songs = songs(&dir, &FILES[..1]);
        let name = mirror::shard_of(&songs[0].checksum).unwrap();
        root.write(&name, b"{ not json").unwrap();
        let report = &reports(&root, &songs, Options::default())[0];
        assert!(!report.analysed && !report.tagged);
        assert!(report.error.as_deref().unwrap_or_default().starts_with(&name));
        assert_eq!(root.read(&name).unwrap(), b"{ not json");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_stop_leaves_the_rest_for_later() {
        let dir = folder("stop", &FILES);
        let root = Root::open(&dir).unwrap();
        let songs = songs(&dir, &FILES);
        let mut count = 0;
        run(&root, &songs, Options::default(), &AtomicBool::new(true), |_| {
            count += 1
        });
        assert_eq!(count, 0);
        assert!(!dir.join(mirror::FOLDER).exists());
        let _ = fs::remove_dir_all(&dir);
    }
}
