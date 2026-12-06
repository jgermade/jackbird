//! The desktop app's `scan` and `checksums` commands: a folder's tags and checksums in bulk, in
//! batches over a channel (an iPod's library, the editor). The reading is
//! `jackbird-ui-engine-host`'s (`scan.rs`), which the library's engine also runs natively on a
//! desktop folder (P2, step 7).

use jackbird_core::Root;
pub use jackbird_ui_engine_host::scan::{COVERS_DIR, SumsBatch, TagsBatch};
use tauri::State;
use tauri::ipc::Channel;

use crate::{Answer, Roots, root_of};

/// [`scan_tags_with`] into `.meta/covers/`: the tests' way in.
#[cfg(test)]
pub fn scan_tags(root: &Root, paths: Vec<String>, known_covers: Vec<String>, channel: &Channel<TagsBatch>) {
    scan_tags_with(root, paths, known_covers, channel, COVERS_DIR);
}

/// The tags of `paths`, in batches over `channel` (`jackbird-ui-engine-host`'s `scan_tags_with`).
pub fn scan_tags_with(
    root: &Root,
    paths: Vec<String>,
    known_covers: Vec<String>,
    channel: &Channel<TagsBatch>,
    covers_dir: &str,
) {
    jackbird_ui_engine_host::scan::scan_tags_with(
        root,
        paths,
        known_covers,
        |batch| {
            let _ = channel.send(batch);
        },
        covers_dir,
    );
}

/// The checksums of `paths`, in batches over `channel`.
pub fn scan_sums(root: &Root, paths: Vec<String>, channel: &Channel<SumsBatch>) {
    jackbird_ui_engine_host::scan::scan_sums(root, paths, |batch| {
        let _ = channel.send(batch);
    });
}

/// The tags of a folder's files, in batches (the module's doc). Resolves once every batch is sent.
#[tauri::command]
pub async fn scan(
    roots: State<'_, Roots>,
    root: String,
    paths: Vec<String>,
    known_covers: Vec<String>,
    covers_dir: Option<String>,
    channel: Channel<TagsBatch>,
) -> Answer<()> {
    let root = root_of(&roots, &root)?;
    let covers_dir = covers_dir.unwrap_or_else(|| COVERS_DIR.to_owned());
    tauri::async_runtime::spawn_blocking(move || scan_tags_with(&root, paths, known_covers, &channel, &covers_dir))
        .await
        .map_err(|error| jackbird_api::failure("io", error.to_string()))
}

/// The checksums of a folder's files, in batches (the module's doc). Resolves once every batch is sent.
#[tauri::command]
pub async fn checksums(
    roots: State<'_, Roots>,
    root: String,
    paths: Vec<String>,
    channel: Channel<SumsBatch>,
) -> Answer<()> {
    let root = root_of(&roots, &root)?;
    tauri::async_runtime::spawn_blocking(move || scan_sums(&root, paths, &channel))
        .await
        .map_err(|error| jackbird_api::failure("io", error.to_string()))
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::sync::atomic::AtomicUsize as Counter;
    use std::sync::{Arc, Mutex};

    use serde_json::Value;
    use tauri::ipc::InvokeResponseBody;

    use std::collections::HashSet;
    use std::sync::atomic::Ordering;

    use super::*;

    /// A channel that keeps what it is sent, as JSON.
    fn kept<T: tauri::ipc::IpcResponse>() -> (Channel<T>, Arc<Mutex<Vec<Value>>>) {
        let sent = Arc::new(Mutex::new(Vec::new()));
        let into = sent.clone();
        let channel = Channel::new(move |body| {
            if let InvokeResponseBody::Json(json) = body {
                into.lock().unwrap().push(serde_json::from_str(&json).unwrap());
            }
            Ok(())
        });
        (channel, sent)
    }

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
            "jackbird-scan-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&at);
        std::fs::create_dir_all(&at).unwrap();
        let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("../fixtures/tags");
        for path in PATHS.iter().filter(|path| **path != "gone.mp3") {
            std::fs::copy(from.join(path), at.join(path)).unwrap();
        }
        Root::open(at.to_str().unwrap()).unwrap()
    }

    fn all(sent: &[Value], key: &str) -> Vec<Value> {
        sent.iter()
            .flat_map(|batch| batch[key].as_array().unwrap().clone())
            .collect()
    }

    /// The covers' names the second pass refers to.
    fn names(covered: &[Value]) -> HashSet<String> {
        covered
            .iter()
            .map(|one| {
                one["cover"]
                    .as_str()
                    .unwrap()
                    .strip_prefix("jackbird-cover:")
                    .unwrap()
                    .to_string()
            })
            .collect()
    }

    #[test]
    fn scan_sends_each_files_tags_and_writes_each_cover_once() {
        let root = fixtures();
        let (channel, sent) = kept::<TagsBatch>();
        scan_tags(&root, PATHS.map(String::from).to_vec(), Vec::new(), &channel);
        let sent = sent.lock().unwrap();
        assert_eq!(sent.last().unwrap()["done"], true);
        assert_eq!(sent.iter().filter(|batch| batch["done"] == true).count(), 1);
        let tracks = all(&sent, "tracks");
        assert_eq!(tracks.len(), 4);
        // The tags first, with no cover; every batch of tags before any of covers.
        assert!(
            tracks
                .iter()
                .all(|track| track["metadata"]["coverDataUrl"] == Value::Null)
        );
        let first_covered = sent
            .iter()
            .position(|batch| !batch["covered"].as_array().unwrap().is_empty())
            .unwrap();
        assert!(
            sent[first_covered..]
                .iter()
                .all(|batch| batch["tracks"].as_array().unwrap().is_empty())
        );
        // Then the covers: three files with one, two sharing a picture; two pictures, written, none sent.
        let covered = all(&sent, "covered");
        let paths: HashSet<&str> = covered.iter().map(|one| one["path"].as_str().unwrap()).collect();
        assert_eq!(
            paths,
            HashSet::from(["mp3-v23-padded.mp3", "mp3-v24-padded.mp3", "mp3-v22.mp3"])
        );
        let names = names(&covered);
        assert_eq!(names.len(), 2);
        assert!(all(&sent, "covers").is_empty());
        for name in &names {
            let written = root.read(&format!("{COVERS_DIR}/{name}")).unwrap();
            assert!(name.ends_with(&format!("-{:x}.jpg", written.len())), "{name}");
        }
        let unread = all(&sent, "unread");
        assert_eq!(unread.len(), 1);
        assert_eq!(unread[0]["path"], "gone.mp3");
    }

    #[test]
    fn scan_neither_writes_nor_sends_a_cover_the_interface_has() {
        let (channel, sent) = kept::<TagsBatch>();
        scan_tags(&fixtures(), PATHS.map(String::from).to_vec(), Vec::new(), &channel);
        let known: Vec<String> = names(&all(&sent.lock().unwrap(), "covered")).into_iter().collect();
        let fresh = fixtures();
        let (channel, sent) = kept::<TagsBatch>();
        scan_tags(&fresh, PATHS.map(String::from).to_vec(), known.clone(), &channel);
        let sent = sent.lock().unwrap();
        assert!(all(&sent, "covers").is_empty());
        // Still named for the tracks: the interface has the pictures, not the references.
        assert_eq!(all(&sent, "covered").len(), 3);
        for name in &known {
            assert_eq!(fresh.stat(&format!("{COVERS_DIR}/{name}")).unwrap(), None);
        }
    }

    /// Where the folder cannot be written, a cover goes in the batch, once.
    #[cfg(unix)]
    #[test]
    fn scan_sends_a_cover_it_cannot_write() {
        use std::os::unix::fs::PermissionsExt;
        let root = fixtures();
        std::fs::set_permissions(root.path(), std::fs::Permissions::from_mode(0o555)).unwrap();
        let (channel, sent) = kept::<TagsBatch>();
        scan_tags(&root, PATHS.map(String::from).to_vec(), Vec::new(), &channel);
        std::fs::set_permissions(root.path(), std::fs::Permissions::from_mode(0o755)).unwrap();
        let sent = sent.lock().unwrap();
        // As root, a folder is written whatever its mode: nothing to check then.
        if root.stat(COVERS_DIR).unwrap().is_none() {
            let covers: HashSet<String> = all(&sent, "covers")
                .iter()
                .map(|one| one["name"].as_str().unwrap().to_string())
                .collect();
            assert_eq!(covers.len(), 2);
            assert_eq!(names(&all(&sent, "covered")), covers);
        }
    }

    #[test]
    fn checksums_are_inspects() {
        let root = fixtures();
        let (channel, sent) = kept::<SumsBatch>();
        scan_sums(&root, PATHS.map(String::from).to_vec(), &channel);
        let sent = sent.lock().unwrap();
        assert_eq!(sent.last().unwrap()["done"], true);
        let sums = all(&sent, "sums");
        assert_eq!(sums.len(), 4);
        for sum in sums {
            let whole = jackbird_core::inspect(&root, sum["path"].as_str().unwrap(), None).unwrap();
            assert_eq!(sum["fullChecksum"], whole.full_checksum.as_str());
            assert_eq!(sum["audioChecksum"], whole.audio_checksum.as_str());
            assert_eq!(sum["size"], whole.stat.size);
        }
        assert_eq!(all(&sent, "unread").len(), 1);
    }

    /// `.m4a` songs in a folder as Rockbox's library has them (RECORD/2026-11-28.aac-m4a.WIP.md,
    /// A7): AAC with a JPEG cover, Apple Lossless with a PNG one, and AAC with no tags. Each one's
    /// tags and audio, then the two covers, written once.
    #[test]
    fn scan_reads_m4a_songs_and_their_covers() {
        let root = fixtures();
        let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("../fixtures/tags");
        let songs = [
            ("m4a-faststart-padded.m4a", "Music/Artist/Album/03 Before.m4a"),
            ("m4a-alac-png.m4a", "Music/Artist/Lossless.m4a"),
            ("m4a-no-udta.m4a", "Music/untagged.m4a"),
        ];
        for (fixture, path) in songs {
            root.write(path, &std::fs::read(from.join(fixture)).unwrap()).unwrap();
        }
        let (channel, sent) = kept::<TagsBatch>();
        scan_tags(
            &root,
            songs.map(|(_, path)| path.to_string()).to_vec(),
            Vec::new(),
            &channel,
        );
        let sent = sent.lock().unwrap();
        assert!(all(&sent, "unread").is_empty());
        let tracks = all(&sent, "tracks");
        let by_path = |path: &str| tracks.iter().find(|track| track["path"] == path).unwrap().clone();
        let aac = by_path("Music/Artist/Album/03 Before.m4a");
        assert_eq!(
            (
                &aac["metadata"]["title"],
                &aac["metadata"]["trackNumber"],
                &aac["metadata"]["bpm"]
            ),
            (&Value::from("Before"), &Value::from("3/12"), &Value::from("120"))
        );
        assert_eq!(
            (&aac["audio"]["sampleRate"], &aac["audio"]["bits"]),
            (&Value::from(22_050), &Value::from(0))
        );
        let alac = by_path("Music/Artist/Lossless.m4a");
        assert_eq!(
            (&alac["metadata"]["title"], &alac["audio"]["bits"]),
            (&Value::from("Lossless"), &Value::from(16))
        );
        assert_eq!(by_path("Music/untagged.m4a")["metadata"]["title"], "");
        let covered = all(&sent, "covered");
        let paths: HashSet<&str> = covered.iter().map(|one| one["path"].as_str().unwrap()).collect();
        assert_eq!(
            paths,
            HashSet::from(["Music/Artist/Album/03 Before.m4a", "Music/Artist/Lossless.m4a"])
        );
        let names = names(&covered);
        assert!(
            names.iter().any(|name| name.ends_with(".jpg")) && names.iter().any(|name| name.ends_with(".png")),
            "{names:?}"
        );
        for name in &names {
            assert!(root.read(&format!("{COVERS_DIR}/{name}")).is_ok(), "{name}");
        }
    }

    #[test]
    fn nothing_to_read_still_sends_the_last_batch() {
        let (channel, sent) = kept::<TagsBatch>();
        scan_tags(&fixtures(), Vec::new(), Vec::new(), &channel);
        let sent = sent.lock().unwrap();
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0]["done"], true);
    }
}
