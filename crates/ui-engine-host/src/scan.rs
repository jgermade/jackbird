//! Reading a folder's files in bulk: the library's `scanTags` and `sums` effects on a desktop
//! folder (P2, step 7), and the desktop app's `scan` and `checksums` commands (an iPod's library,
//! the editor), which send these batches over a channel. Moved from `src-tauri/src/scan.rs`. In
//! two halves, so the library shows whole at once and the long part comes after.
//!
//! - `scan`: each file's tags, from its head only (no checksum, the audio not read), several files
//!   at a time, sent to the interface in batches over a channel: one call for the whole folder,
//!   not one per file; then, in a second pass, each file's cover. The tracks hold their cover by
//!   reference (`cover_name`), sent in that second pass (`covered`); the picture itself
//!   is written into the folder's `.meta/covers/` the first time the scan meets it (unless it is
//!   there), where the interface reads it when it shows it: no picture crosses in the batches, but
//!   one that could not be written there, which goes once.
//! - `checksums`: each file's checksums (the whole file read), the same way, after.
//!
//! On Android the files are handed to the threads dealt across their folders, not in their sorted
//! order: Android scans a file opened through its document provider holding a lock on the file's
//! folder, so eight threads in one folder wait for each other ([`dealt`]). For a phone's measure,
//! the tags and the covers can be read in one pass ([`read_once`]), and the scan says how far it
//! got ([`note_with`]): RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, 2026-12-15.
//!
//! See RECORD/2026-11-03.deck-design-system.WIP.md (2026-11-13 19:35 UTC).

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use jackbird_api::{CoverJson, CoveredJson, ScannedJson, SumsJson, UnreadJson, cover_name, cover_ref, scanned_tags};
use jackbird_core::Root;
use serde::Serialize;

/// How often a batch goes to the interface while the work goes on, at most.
const EVERY: Duration = Duration::from_millis(150);
/// How many files a batch holds at most.
const BATCH: usize = 256;

/// Tags read: the files (the first pass), their covers by reference (the second), the covers that
/// could not be written into `.meta/covers/` (once each), the files that could not be read.
#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct TagsBatch {
    /// The last batch: the interface waits for it, not for the command's answer (which can come first).
    pub done: bool,
    /// The files read.
    pub tracks: Vec<ScannedJson>,
    /// The second pass's: each file's cover, by reference.
    pub covered: Vec<CoveredJson>,
    /// The covers that could not be written, whole (once each).
    pub covers: Vec<CoverJson>,
    /// The files that could not be read.
    pub unread: Vec<UnreadJson>,
}

/// Checksums worked out, and the files that could not be read.
#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SumsBatch {
    /// The last batch, as [`TagsBatch`]'s.
    pub done: bool,
    /// The checksums worked out.
    pub sums: Vec<SumsJson>,
    /// The files that could not be read.
    pub unread: Vec<UnreadJson>,
}

/// Whether the tags and the covers are read in one pass (each file opened once), not two.
static ONCE: AtomicBool = AtomicBool::new(false);

/// Where the scan says how far it got, when an app asks.
static NOTE: OnceLock<fn(&str)> = OnceLock::new();

/// Reads the tags and the covers in one pass from now on (`true`), or in two (`false`, the
/// default): for a phone's measure, which compares them (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md,
/// 2026-12-15). In one pass each file is opened once: its tags and its picture are read together,
/// each picture met for the first time written then, and the covers' references sent after every
/// file's tags, as in two passes. The tags come later by the pictures' writing; the covers sooner.
pub fn read_once(once: bool) {
    ONCE.store(once, Ordering::Relaxed);
}

/// Has the scan say how far it got through `note`, once for the process: `tagging files=…
/// passes=…` when the tags' scan starts, `tagged files=… ms=…` when every file's tags are read,
/// `covered files=… covers=… ms=…` when the covers are too (`covers`: the pictures written or
/// sent), `summing files=…` and `summed files=… ms=…` for the checksums. A phone's measure logs
/// them (scripts/makepad-measure.mjs).
pub fn note_with(note: fn(&str)) {
    let _ = NOTE.set(note);
}

fn note(said: impl FnOnce() -> String) {
    if let Some(note) = NOTE.get() {
        note(&said());
    }
}

/// The order the files are handed to the threads in: on Android, dealt across their folders (the
/// first file of each folder, then the second of each…), so that the threads are seldom in one
/// folder at once; elsewhere, as they are.
fn order(paths: &[String]) -> Vec<usize> {
    if cfg!(target_os = "android") {
        dealt(paths)
    } else {
        (0..paths.len()).collect()
    }
}

/// `paths`' indexes dealt across their folders: the first file of each folder, in the order the
/// folders first come, then the second of each, and so on.
fn dealt(paths: &[String]) -> Vec<usize> {
    let mut folders: Vec<Vec<usize>> = Vec::new();
    let mut at: HashMap<&str, usize> = HashMap::new();
    for (index, path) in paths.iter().enumerate() {
        let folder = path.rsplit_once('/').map_or("", |(folder, _)| folder);
        let slot = *at.entry(folder).or_insert_with(|| {
            folders.push(Vec::new());
            folders.len() - 1
        });
        folders[slot].push(index);
    }
    let deepest = folders.iter().map(Vec::len).max().unwrap_or(0);
    (0..deepest)
        .flat_map(|round| folders.iter().filter_map(move |files| files.get(round).copied()))
        .collect()
}

/// Runs `work` on each of `paths` on `threads` threads, handing each result to `take` on this
/// thread as it comes, into `batch`, and `flush` every [`EVERY`] or [`BATCH`] results, and at the
/// end (`true`). The paths are handed out in [`order`]'s order.
fn in_parallel<R: Send, B>(
    paths: Vec<String>,
    threads: usize,
    work: impl Fn(&str) -> R + Sync,
    batch: &mut B,
    mut take: impl FnMut(&mut B, String, R),
    mut flush: impl FnMut(&mut B, bool),
) {
    let next = AtomicUsize::new(0);
    let order = order(&paths);
    let (send, receive) = mpsc::channel::<(usize, R)>();
    thread::scope(|scope| {
        for _ in 0..threads.max(1).min(paths.len().max(1)) {
            let send = send.clone();
            let (next, order, paths, work) = (&next, &order, &paths, &work);
            scope.spawn(move || {
                while let Some(&at) = order.get(next.fetch_add(1, Ordering::Relaxed)) {
                    if send.send((at, work(&paths[at]))).is_err() {
                        break;
                    }
                }
            });
        }
        drop(send);
        let (mut held, mut since) = (0, Instant::now());
        for (at, result) in receive {
            take(batch, paths[at].clone(), result);
            held += 1;
            if held >= BATCH || (held > 0 && since.elapsed() >= EVERY) {
                flush(batch, false);
                held = 0;
                since = Instant::now();
            }
        }
    });
    flush(batch, true);
}

/// How many files are read at once: the machine's cores, between 2 and 8.
pub fn threads() -> usize {
    thread::available_parallelism().map_or(4, |count| count.get().clamp(2, 8))
}

/// Where a folder keeps its covers, by name (`src/lib/covers.ts`'s `COVERS_DIR`).
pub const COVERS_DIR: &str = ".meta/covers";

/// The tags of `paths` under `root`, in batches handed to `send`; each cover met for the first
/// time written into `covers_dir` (`.meta/covers/` for a folder; an iPod's
/// Rockbox library keeps its own under `iPod_Control/jackbird/covers/`). One that cannot be written
/// is sent whole.
///
/// In two passes (RECORD/2026-11-14.ipod-sync.WIP.md, 2026-11-17): the tags first, every file's,
/// with no cover; then the covers, each file's by reference (`covered`), each picture named,
/// written or sent once. The last batch (`done`) is the second pass's. In one pass instead, when
/// [`read_once`] asks.
pub fn scan_tags_with(
    root: &Root,
    paths: Vec<String>,
    known_covers: Vec<String>,
    send: impl FnMut(TagsBatch),
    covers_dir: &str,
) {
    let once = ONCE.load(Ordering::Relaxed);
    note(|| format!("tagging files={} passes={}", paths.len(), if once { 1 } else { 2 }));
    if once {
        tags_and_covers_at_once(root, paths, known_covers, send, covers_dir);
    } else {
        tags_then_covers(root, paths, known_covers, send, covers_dir);
    }
}

/// [`scan_tags_with`] in two passes: every file's tags, then every file's cover.
fn tags_then_covers(
    root: &Root,
    paths: Vec<String>,
    known_covers: Vec<String>,
    mut send: impl FnMut(TagsBatch),
    covers_dir: &str,
) {
    let (started, files) = (Instant::now(), paths.len());
    let mut batch = TagsBatch::default();
    in_parallel(
        paths.clone(),
        threads(),
        |path| jackbird_core::read_tags(root, path),
        &mut batch,
        |batch, path, result| match result {
            Ok(tagged) => batch.tracks.push(scanned_tags(path, tagged)),
            Err(error) => batch.unread.push(UnreadJson {
                path,
                message: error.to_string(),
            }),
        },
        // Not the last batch: the covers' pass comes after. An empty one at the end is not sent.
        |batch, done| {
            if !(done && batch.tracks.is_empty() && batch.unread.is_empty()) {
                send(std::mem::take(batch));
            }
        },
    );
    note(|| format!("tagged files={files} ms={}", started.elapsed().as_millis()));
    let mut sent: HashSet<String> = known_covers.into_iter().collect();
    let mut kept_or_sent = 0;
    in_parallel(
        paths,
        threads(),
        // The picture named where it is read, on the reading threads; a file not read has none.
        |path| {
            let (_, cover) = jackbird_core::read_tags(root, path).ok()?.tags;
            cover.map(|cover| (cover_name(&cover), cover))
        },
        &mut batch,
        |batch, path, named| {
            let Some((name, cover)) = named else { return };
            if sent.insert(name.clone()) {
                kept_or_sent += 1;
                if let Some(whole) = keep(root, covers_dir, &name, &cover.data) {
                    batch.covers.push(whole);
                }
            }
            batch.covered.push(CoveredJson {
                path,
                cover: cover_ref(&name),
            });
        },
        |batch, done| {
            batch.done = done;
            send(std::mem::take(batch));
        },
    );
    note(|| {
        format!(
            "covered files={files} covers={kept_or_sent} ms={}",
            started.elapsed().as_millis()
        )
    });
}

/// A picture met for the first time, written into `covers_dir` unless it is there; whole, to be
/// sent, when it can be neither found there nor written.
fn keep(root: &Root, covers_dir: &str, name: &str, data: &[u8]) -> Option<CoverJson> {
    let at = format!("{covers_dir}/{name}");
    let kept = matches!(root.stat(&at), Ok(Some(_))) || root.write(&at, data).is_ok();
    (!kept).then(|| CoverJson {
        name: name.to_string(),
        data: jackbird_core::base64_encode(data),
    })
}

/// [`scan_tags_with`] in one pass: each file opened once, its tags and its picture read together.
/// The tags go in batches as they come; each picture met for the first time is written then (on
/// this thread, as in two passes: one folder made at a time); the covers' references, and the
/// pictures that could not be written, are held and sent after every file's tags, so that the
/// interface gets them as from two passes. A reading thread keeps a picture's bytes only when it
/// is the first to meet its name, so that a slow write does not pile up every song's picture.
fn tags_and_covers_at_once(
    root: &Root,
    paths: Vec<String>,
    known_covers: Vec<String>,
    mut send: impl FnMut(TagsBatch),
    covers_dir: &str,
) {
    let (started, files) = (Instant::now(), paths.len());
    let met: Mutex<HashSet<String>> = Mutex::new(known_covers.into_iter().collect());
    let mut covered: Vec<CoveredJson> = Vec::new();
    let mut unwritten: Vec<CoverJson> = Vec::new();
    let mut kept_or_sent = 0;
    let mut batch = TagsBatch::default();
    in_parallel(
        paths,
        threads(),
        |path| {
            let mut tagged = jackbird_core::read_tags(root, path)?;
            let named = tagged.tags.1.take().map(|cover| {
                let name = cover_name(&cover);
                let first = met
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner())
                    .insert(name.clone());
                (name, first.then_some(cover.data))
            });
            Ok((tagged, named))
        },
        &mut batch,
        |batch, path, result: Result<_, jackbird_core::Error>| match result {
            Ok((tagged, named)) => {
                if let Some((name, data)) = named {
                    if let Some(data) = data {
                        kept_or_sent += 1;
                        unwritten.extend(keep(root, covers_dir, &name, &data));
                    }
                    covered.push(CoveredJson {
                        path: path.clone(),
                        cover: cover_ref(&name),
                    });
                }
                batch.tracks.push(scanned_tags(path, tagged));
            }
            Err(error) => batch.unread.push(UnreadJson {
                path,
                message: error.to_string(),
            }),
        },
        // Not the last batch: the covers' come after. An empty one at the end is not sent.
        |batch, done| {
            if !(done && batch.tracks.is_empty() && batch.unread.is_empty()) {
                send(std::mem::take(batch));
            }
        },
    );
    note(|| format!("tagged files={files} ms={}", started.elapsed().as_millis()));
    let mut covered = covered.into_iter().peekable();
    let mut unwritten = unwritten.into_iter();
    loop {
        let batch = TagsBatch {
            covered: covered.by_ref().take(BATCH).collect(),
            covers: unwritten.by_ref().take(BATCH).collect(),
            ..TagsBatch::default()
        };
        let done = covered.peek().is_none() && unwritten.len() == 0;
        send(TagsBatch { done, ..batch });
        if done {
            break;
        }
    }
    note(|| {
        format!(
            "covered files={files} covers={kept_or_sent} ms={}",
            started.elapsed().as_millis()
        )
    });
}

/// The checksums of `paths` under `root`, in batches handed to `send`.
pub fn scan_sums(root: &Root, paths: Vec<String>, mut send: impl FnMut(SumsBatch)) {
    let (started, files) = (Instant::now(), paths.len());
    note(|| format!("summing files={files}"));
    let mut batch = SumsBatch::default();
    // Fewer at once than the tags: this reads whole files, and a disk serves a few streams best.
    in_parallel(
        paths,
        threads().min(4),
        |path| jackbird_core::checksums(root, path),
        &mut batch,
        |batch, path, result| match result {
            Ok(sums) => batch.sums.push(SumsJson::of(path, sums)),
            Err(error) => batch.unread.push(UnreadJson {
                path,
                message: error.to_string(),
            }),
        },
        |batch, done| {
            batch.done = done;
            send(std::mem::take(batch));
        },
    );
    note(|| format!("summed files={files} ms={}", started.elapsed().as_millis()));
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::sync::atomic::AtomicUsize as Counter;

    use serde_json::Value;

    use super::*;

    const PATHS: [&str; 5] = [
        "mp3-v23-padded.mp3",
        "mp3-v24-padded.mp3",
        "mp3-v22.mp3",
        "mp3-no-tag.mp3",
        "gone.mp3",
    ];

    /// A copy of a few fixtures in a folder of its own (the scan writes into `.meta/covers/`).
    fn fixtures() -> Root {
        static NEXT: Counter = Counter::new(0);
        let at = std::env::temp_dir().join(format!(
            "jackbird-host-scan-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&at);
        std::fs::create_dir_all(&at).unwrap();
        let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/tags");
        // Every copy dated the same, so that two scans of two copies send the same dates.
        let dated = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000);
        for path in PATHS.iter().filter(|path| **path != "gone.mp3") {
            std::fs::copy(from.join(path), at.join(path)).unwrap();
            std::fs::File::options()
                .write(true)
                .open(at.join(path))
                .unwrap()
                .set_modified(dated)
                .unwrap();
        }
        Root::open(at.to_str().unwrap()).unwrap()
    }

    /// A scan in one pass or in two.
    type Scan = fn(&Root, Vec<String>, Vec<String>, &mut dyn FnMut(TagsBatch), &str);

    /// What a scan sent, each batch as JSON.
    fn scanned(scan: Scan, known: &[String]) -> (Root, Vec<Value>) {
        let root = fixtures();
        let mut sent = Vec::new();
        scan(
            &root,
            PATHS.map(String::from).to_vec(),
            known.to_vec(),
            &mut |batch| sent.push(serde_json::to_value(batch).unwrap()),
            COVERS_DIR,
        );
        (root, sent)
    }

    fn twice(root: &Root, paths: Vec<String>, known: Vec<String>, send: &mut dyn FnMut(TagsBatch), dir: &str) {
        tags_then_covers(root, paths, known, send, dir);
    }

    fn once(root: &Root, paths: Vec<String>, known: Vec<String>, send: &mut dyn FnMut(TagsBatch), dir: &str) {
        tags_and_covers_at_once(root, paths, known, send, dir);
    }

    /// Everything sent under `key`, sorted, so that the threads' order does not count.
    fn all(sent: &[Value], key: &str) -> Vec<Value> {
        let mut all: Vec<Value> = sent
            .iter()
            .flat_map(|batch| batch[key].as_array().unwrap().clone())
            .collect();
        all.sort_by_key(|one| one.to_string());
        all
    }

    #[test]
    fn files_are_dealt_across_their_folders() {
        let paths = ["A/1", "A/2", "A/3", "B/1", "C/1", "C/2", "top"].map(String::from);
        let order: Vec<&str> = dealt(&paths).into_iter().map(|at| paths[at].as_str()).collect();
        assert_eq!(order, ["A/1", "B/1", "C/1", "top", "A/2", "C/2", "A/3"]);
        assert!(dealt(&[]).is_empty());
    }

    /// One pass sends what two passes send, in the same order of kinds: every file's tags (with
    /// no cover), then the covers' references, the last batch `done`; each picture written once.
    #[test]
    fn one_pass_sends_what_two_passes_send() {
        let (_, two) = scanned(twice, &[]);
        let (root, one) = scanned(once, &[]);
        for key in ["tracks", "covered", "covers", "unread"] {
            assert_eq!(all(&one, key), all(&two, key), "{key}");
        }
        assert_eq!(all(&one, "tracks").len(), 4);
        assert_eq!(all(&one, "covered").len(), 3);
        assert_eq!(all(&one, "unread").len(), 1);
        assert_eq!(one.last().unwrap()["done"], true);
        assert_eq!(one.iter().filter(|batch| batch["done"] == true).count(), 1);
        let first_covered = one
            .iter()
            .position(|batch| !batch["covered"].as_array().unwrap().is_empty())
            .unwrap();
        assert!(
            one[first_covered..]
                .iter()
                .all(|batch| batch["tracks"].as_array().unwrap().is_empty())
        );
        let names: HashSet<String> = all(&one, "covered")
            .iter()
            .map(|one| {
                one["cover"]
                    .as_str()
                    .unwrap()
                    .strip_prefix("jackbird-cover:")
                    .unwrap()
                    .to_string()
            })
            .collect();
        assert_eq!(names.len(), 2);
        for name in &names {
            assert!(root.read(&format!("{COVERS_DIR}/{name}")).is_ok(), "{name}");
        }
    }

    /// The pictures the interface has are neither written nor sent, in one pass as in two; the
    /// files still name them.
    #[test]
    fn one_pass_leaves_the_covers_the_interface_has() {
        let (_, first) = scanned(once, &[]);
        let known: Vec<String> = all(&first, "covered")
            .iter()
            .map(|one| {
                one["cover"]
                    .as_str()
                    .unwrap()
                    .strip_prefix("jackbird-cover:")
                    .unwrap()
                    .to_string()
            })
            .collect::<HashSet<_>>()
            .into_iter()
            .collect();
        let (root, again) = scanned(once, &known);
        assert!(all(&again, "covers").is_empty());
        assert_eq!(all(&again, "covered").len(), 3);
        for name in &known {
            assert_eq!(root.stat(&format!("{COVERS_DIR}/{name}")).unwrap(), None);
        }
    }

    #[test]
    fn one_pass_with_nothing_to_read_still_sends_the_last_batch() {
        let mut sent = Vec::new();
        tags_and_covers_at_once(
            &fixtures(),
            Vec::new(),
            Vec::new(),
            |batch| sent.push(batch.done),
            COVERS_DIR,
        );
        assert_eq!(sent, [true]);
    }
}
