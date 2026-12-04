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
//! See RECORD/2026-11-03.deck-design-system.WIP.md (2026-11-13 19:35 UTC).

use std::collections::HashSet;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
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

/// Runs `work` on each of `paths` on `threads` threads, handing each result to `take` on this
/// thread as it comes, into `batch`, and `flush` every [`EVERY`] or [`BATCH`] results, and at the
/// end (`true`).
fn in_parallel<R: Send, B>(
    paths: Vec<String>,
    threads: usize,
    work: impl Fn(&str) -> R + Sync,
    batch: &mut B,
    mut take: impl FnMut(&mut B, String, R),
    mut flush: impl FnMut(&mut B, bool),
) {
    let next = AtomicUsize::new(0);
    let (send, receive) = mpsc::channel::<(usize, R)>();
    thread::scope(|scope| {
        for _ in 0..threads.max(1).min(paths.len().max(1)) {
            let send = send.clone();
            let (next, paths, work) = (&next, &paths, &work);
            scope.spawn(move || {
                loop {
                    let at = next.fetch_add(1, Ordering::Relaxed);
                    let Some(path) = paths.get(at) else { break };
                    if send.send((at, work(path))).is_err() {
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
/// written or sent once. The last batch (`done`) is the second pass's.
pub fn scan_tags_with(
    root: &Root,
    paths: Vec<String>,
    known_covers: Vec<String>,
    mut send: impl FnMut(TagsBatch),
    covers_dir: &str,
) {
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
    let mut sent: HashSet<String> = known_covers.into_iter().collect();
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
                let at = format!("{covers_dir}/{name}");
                let kept = matches!(root.stat(&at), Ok(Some(_))) || root.write(&at, &cover.data).is_ok();
                if !kept {
                    batch.covers.push(CoverJson {
                        name: name.clone(),
                        data: jackbird_core::base64_encode(&cover.data),
                    });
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
}

/// The checksums of `paths` under `root`, in batches handed to `send`.
pub fn scan_sums(root: &Root, paths: Vec<String>, mut send: impl FnMut(SumsBatch)) {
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
}
