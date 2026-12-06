//! The core on a temporary folder: paths kept inside their root; the small
//! files; and, on every shared fixture (`fixtures/tags/`, `.m4a` included), inspections that
//! give `cases.json`'s checksums and tags, and saves that give the same bytes
//! as the engine's whole-file `write`, in place or beside.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use jackbird_tags::{Cover, CoverEdit, Edit, Fields};
use serde_json::Value;
use sha1::{Digest, Sha1};

use crate::*;

/// A new, empty folder for one test.
fn scratch() -> PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let path = std::env::temp_dir().join(format!(
        "jackbird-core-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/tags")
}

fn sha1_hex(bytes: &[u8]) -> String {
    Sha1::digest(bytes).iter().map(|byte| format!("{byte:02x}")).collect()
}

struct Case {
    name: String,
    file: String,
    write: String,
    region_sha1: String,
}

/// Every fixture: MP3 and FLAC (`cases.json`), then MPEG-4 audio (`cases-m4a.json`, RECORD/2026-11-28.aac-m4a.WIP.md).
fn cases() -> Vec<Case> {
    ["cases.json", "cases-m4a.json"]
        .iter()
        .flat_map(|list| {
            let json: Value = serde_json::from_str(&fs::read_to_string(fixtures().join(list)).unwrap()).unwrap();
            json["cases"]
                .as_array()
                .unwrap()
                .iter()
                .map(|case| Case {
                    name: case["name"].as_str().unwrap().into(),
                    file: case["file"].as_str().unwrap().into(),
                    write: case["write"].as_str().unwrap().into(),
                    region_sha1: case["region"]["sha1"].as_str().unwrap().into(),
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

/// A root holding every fixture.
fn fixture_root() -> (PathBuf, Root) {
    let folder = scratch();
    for case in cases() {
        fs::copy(fixtures().join(&case.file), folder.join(&case.file)).unwrap();
    }
    let root = Root::open(&folder).unwrap();
    (folder, root)
}

// ---------------------------------------------------------------- paths

#[test]
fn paths_stay_inside_their_root() {
    let folder = scratch();
    fs::create_dir_all(folder.join("inside/deeper")).unwrap();
    let root = Root::open(&folder).unwrap();
    assert!(root.resolve("inside/deeper/x.mp3").unwrap().starts_with(root.path()));
    assert!(root.resolve("./inside//x.mp3").is_ok());
    assert_eq!(root.resolve("").unwrap(), root.path());
    for bad in ["..", "../x", "inside/../../x", "/etc/passwd", "inside/..", "a/../b"] {
        assert_eq!(root.resolve(bad).unwrap_err().code(), "outside", "{bad}");
    }
    assert_eq!(Root::open(folder.join("missing")).unwrap_err().code(), "not-found");
    fs::write(folder.join("file"), b"x").unwrap();
    assert_eq!(Root::open(folder.join("file")).unwrap_err().code(), "not-a-folder");
}

#[test]
fn a_song_is_opened_for_reading_inside_its_root_only() {
    use std::io::{Read, Write};
    let folder = scratch();
    fs::create_dir_all(folder.join("album")).unwrap();
    fs::write(folder.join("album/song.flac"), b"the song").unwrap();
    let root = Root::open(&folder).unwrap();
    let mut file = root.open_read("album/song.flac").unwrap();
    let mut read = String::new();
    file.read_to_string(&mut read).unwrap();
    assert_eq!(read, "the song");
    // For reading only.
    assert!(file.write_all(b"x").is_err());
    assert_eq!(root.open_read("../song.flac").unwrap_err().code(), "outside");
    assert_eq!(root.open_read("album/missing.flac").unwrap_err().code(), "not-found");
}

#[cfg(unix)]
#[test]
fn a_link_that_leads_out_is_refused_and_not_walked() {
    let outside = scratch();
    fs::write(outside.join("secret.mp3"), b"x").unwrap();
    let folder = scratch();
    std::os::unix::fs::symlink(&outside, folder.join("away")).unwrap();
    std::os::unix::fs::symlink(outside.join("secret.mp3"), folder.join("link.mp3")).unwrap();
    let root = Root::open(&folder).unwrap();
    assert_eq!(root.resolve("away/secret.mp3").unwrap_err().code(), "outside");
    assert_eq!(root.resolve("link.mp3").unwrap_err().code(), "outside");
    assert_eq!(root.read("away/secret.mp3").unwrap_err().code(), "outside");
    assert!(root.walk().unwrap().is_empty());
}

// ---------------------------------------------------------------- small files

#[test]
fn small_files_are_written_read_listed_moved_and_deleted() {
    let folder = scratch();
    let root = Root::open(&folder).unwrap();
    root.write(".meta/mp3-manager.json", b"{}").unwrap();
    assert_eq!(root.read(".meta/mp3-manager.json").unwrap(), b"{}");
    root.write(".meta/mp3-manager.json", b"{\"version\":1}").unwrap();
    assert_eq!(root.read(".meta/mp3-manager.json").unwrap(), b"{\"version\":1}");
    let stat = root.stat(".meta/mp3-manager.json").unwrap().unwrap();
    assert_eq!((stat.folder, stat.size), (false, 13));
    assert!(stat.mtime > 0);
    assert_eq!(root.stat("nothing").unwrap(), None);
    assert!(root.stat(".meta").unwrap().unwrap().folder);

    root.mkdir("Jazz/Miles").unwrap();
    root.write("Jazz/list.m3u8", b"#EXTM3U\n").unwrap();
    root.rename("Jazz/list.m3u8", "Jazz/Miles/Kind of Blue.m3u8").unwrap();
    assert_eq!(root.stat("Jazz/list.m3u8").unwrap(), None);
    let walked: Vec<String> = root.walk().unwrap().into_iter().map(|entry| entry.path).collect();
    assert_eq!(walked, [".meta/mp3-manager.json", "Jazz/Miles/Kind of Blue.m3u8"]);
    let listed: Vec<(String, bool)> = root
        .list("Jazz")
        .unwrap()
        .into_iter()
        .map(|entry| (entry.path, entry.stat.folder))
        .collect();
    assert_eq!(listed, [("Jazz/Miles".to_owned(), true)]);
    root.delete("Jazz/Miles/Kind of Blue.m3u8").unwrap();
    root.delete("Jazz/Miles").unwrap();
    assert_eq!(root.stat("Jazz/Miles").unwrap(), None);
    assert_eq!(root.delete("").unwrap_err().code(), "outside");
    assert_eq!(root.read("gone").unwrap_err().code(), "not-found");
    // No temporary file is left behind.
    assert!(
        fs::read_dir(folder.join(".meta")).unwrap().all(|entry| !entry
            .unwrap()
            .file_name()
            .to_string_lossy()
            .ends_with(".tmp"))
    );
    assert_eq!(root.name(), folder.file_name().unwrap().to_string_lossy());
}

#[test]
fn base64_both_ways() {
    for bytes in [&b""[..], b"f", b"fo", b"foo", b"foob", &[0, 1, 2, 250, 255]] {
        assert_eq!(base64_decode(&base64_encode(bytes)).unwrap(), bytes);
    }
    assert_eq!(base64_encode(&[0, 1, 2, 250, 255]), "AAEC+v8=");
    assert_eq!(base64_decode("***"), None);
    assert_eq!(base64_decode("A"), None);
}

// ---------------------------------------------------------------- inspect and save

#[test]
fn inspect_gives_each_fixtures_checksums_and_tags() {
    let (folder, root) = fixture_root();
    for case in cases() {
        let bytes = fs::read(folder.join(&case.file)).unwrap();
        let found = inspect(&root, &case.file, None).unwrap();
        assert_eq!(found.full_checksum, sha1_hex(&bytes), "{}", case.name);
        assert_eq!(found.audio_checksum, case.region_sha1, "{}", case.name);
        assert_eq!(found.stat.size, bytes.len() as u64, "{}", case.name);
        let tags = jackbird_tags::read(&bytes).unwrap();
        assert_eq!(found.tags, Some((tags.fields, tags.cover)), "{}", case.name);
        // Its full checksum known: the tags are not read again.
        let again = inspect(&root, &case.file, Some(&found.full_checksum)).unwrap();
        assert_eq!(again.tags, None, "{}", case.name);
    }
}

/// A file already open, as a phone's folders hand theirs over (E6b-D9): the same inspection as by its root.
#[test]
fn inspect_open_reads_a_file_already_open() {
    let (folder, root) = fixture_root();
    for case in cases() {
        let file = fs::File::open(folder.join(&case.file)).unwrap();
        let found = inspect_open(file, &case.file, None).unwrap();
        let expected = inspect(&root, &case.file, None).unwrap();
        assert_eq!(found.full_checksum, expected.full_checksum, "{}", case.name);
        assert_eq!(found.audio_checksum, expected.audio_checksum, "{}", case.name);
        assert_eq!(found.tags, expected.tags, "{}", case.name);
        assert_eq!(found.stat.size, expected.stat.size, "{}", case.name);
    }
}

/// The scan's two halves (the desktop app's tags first, checksums after): together, `inspect`.
#[test]
fn read_tags_and_checksums_are_inspect_in_two() {
    let (_, root) = fixture_root();
    for case in cases() {
        let whole = inspect(&root, &case.file, None).unwrap();
        let tagged = read_tags(&root, &case.file).unwrap();
        let sums = checksums(&root, &case.file).unwrap();
        assert_eq!(Some(tagged.tags), whole.tags, "{}", case.name);
        assert_eq!(tagged.stat.size, whole.stat.size, "{}", case.name);
        assert_eq!(sums.full_checksum, whole.full_checksum, "{}", case.name);
        assert_eq!(sums.audio_checksum, whole.audio_checksum, "{}", case.name);
        assert_eq!(sums.stat.mtime, whole.stat.mtime, "{}", case.name);
    }
}

/// Neither reaches out of its root.
#[test]
fn read_tags_and_checksums_stay_in_their_root() {
    let (_, root) = fixture_root();
    assert!(read_tags(&root, "../outside.mp3").is_err());
    assert!(checksums(&root, "../outside.mp3").is_err());
}

fn cover() -> Cover {
    Cover {
        data: fs::read(fixtures().join("covers/cover9.jpg")).unwrap(),
        mime: "image/jpeg".into(),
    }
}

#[test]
fn save_gives_the_engines_bytes_in_place_or_beside() {
    let edits = [
        Edit {
            title: Some("New title".into()),
            ..Edit::default()
        },
        Edit {
            cover: CoverEdit::Set(cover()),
            ..Edit::all(&Fields {
                title: "Título".into(),
                artist: "Artist B".into(),
                album: "Album B".into(),
                year: "2002".into(),
                genre: "Rock".into(),
                track: "2/3".into(),
                disc: "1/2".into(),
                album_artist: "Various Artists".into(),
                compilation: "1".into(),
                composer: "Composer B".into(),
                comment: "A comment".into(),
                lyrics: "Some words".into(),
                bpm: String::new(),
                ..Fields::default()
            })
        },
        Edit {
            cover: CoverEdit::Remove,
            ..Edit::default()
        },
    ];
    let (mut in_place, mut beside) = (0, 0);
    for edit in &edits {
        let (folder, root) = fixture_root();
        for case in cases() {
            let path = folder.join(&case.file);
            let source = fs::read(&path).unwrap();
            let expected = jackbird_tags::write(&source, edit);
            match save(&root, &case.file, edit) {
                Ok(after) => {
                    let saved = fs::read(&path).unwrap();
                    assert_eq!(Ok(saved.clone()), expected, "{}: {edit:?}", case.name);
                    assert_eq!(after.full_checksum, sha1_hex(&saved), "{}", case.name);
                    assert_eq!(after.audio_checksum, case.region_sha1, "{}", case.name);
                    if saved.len() == source.len() && saved != source {
                        in_place += 1;
                    } else if saved != source {
                        beside += 1;
                    }
                }
                Err(error) => {
                    assert_eq!(
                        Err(error.code()),
                        expected.map_err(|error| error.code()).map(|_| ""),
                        "{}",
                        case.name
                    );
                    assert_eq!(
                        fs::read(&path).unwrap(),
                        source,
                        "{}: a refused save changes nothing",
                        case.name
                    );
                }
            }
        }
        assert!(
            fs::read_dir(&folder)
                .unwrap()
                .all(|entry| !entry.unwrap().file_name().to_string_lossy().ends_with(".tmp")),
            "no temporary file is left"
        );
    }
    assert!(
        in_place > 0 && beside > 0,
        "both routes taken: {in_place} in place, {beside} beside"
    );
}

/// An `.m4a` whose tags follow its audio (`ffmpeg`'s own layout, RECORD/2026-11-28.aac-m4a.WIP.md,
/// N): its layout and tags read from its first head and the tail after its audio, never the rest
/// of the audio; a save that grows its `moov` written beside, and the next one, in the room it
/// left, in place.
#[test]
fn tags_after_the_audio_are_read_from_the_files_end_and_saved_there() {
    let name = "m4a-made-by-ffmpeg-long.m4a";
    let bytes = fs::read(fixtures().join(name)).unwrap();
    let len = bytes.len() as u64;
    let mut reads = Vec::new();
    let (layout, head) = layout_by(len, |start, end| {
        reads.push(start..end);
        Ok(bytes[start as usize..end as usize].to_vec())
    })
    .unwrap();
    let after_audio = layout.audio.end;
    assert_eq!(layout.tags, after_audio..len);
    assert_eq!(head, bytes[after_audio as usize..]);
    // The last bytes, the first head, then the rest of what follows the audio.
    let first_head = jackbird_tags::FIRST_HEAD as u64;
    let tail = len - jackbird_tags::TAIL_LEN as u64;
    assert_eq!(reads, [tail..len, 0..first_head, after_audio..tail]);
    assert_eq!(jackbird_tags::read_head(&head, &layout).unwrap().fields.title, "Long");

    let folder = scratch();
    fs::copy(fixtures().join(name), folder.join(name)).unwrap();
    let root = Root::open(&folder).unwrap();
    let before = inspect(&root, name, None).unwrap();
    let grown = save(
        &root,
        name,
        &Edit {
            title: Some("A longer title than ffmpeg's, so moov grows".into()),
            ..Edit::default()
        },
    )
    .unwrap();
    let saved = fs::read(folder.join(name)).unwrap();
    assert!(saved.len() > bytes.len(), "moov grew, with room for the next save");
    assert_eq!(saved[..after_audio as usize], bytes[..after_audio as usize]);
    assert_eq!(grown.audio_checksum, before.audio_checksum);
    let again = save(
        &root,
        name,
        &Edit {
            title: Some("Shorter".into()),
            ..Edit::default()
        },
    )
    .unwrap();
    let resaved = fs::read(folder.join(name)).unwrap();
    assert_eq!(resaved.len(), saved.len(), "the next save fits the room left: in place");
    assert_eq!(resaved[..after_audio as usize], bytes[..after_audio as usize]);
    assert_eq!(again.audio_checksum, before.audio_checksum);
    assert_eq!(again.tags.unwrap().0.title, "Shorter");
}

/// `save_open`, as a phone's folders save (E6b-D9): the same bytes as `save` gives, in place in
/// the file handed over or in the one beside it, and a refusal that changes nothing.
#[test]
fn save_open_gives_what_save_gives() {
    let edits = [
        Edit {
            title: Some("New title".into()),
            ..Edit::default()
        },
        Edit {
            cover: CoverEdit::Set(cover()),
            ..Edit::default()
        },
        Edit {
            cover: CoverEdit::Remove,
            ..Edit::default()
        },
    ];
    let (mut in_place, mut beside_count) = (0, 0);
    for edit in &edits {
        let (folder, _) = fixture_root();
        for case in cases() {
            let path = folder.join(&case.file);
            let source = fs::read(&path).unwrap();
            let expected = jackbird_tags::write(&source, edit);
            let next = folder.join(format!("{}.new", case.file));
            let file = fs::OpenOptions::new().read(true).write(true).open(&path).unwrap();
            let made = || {
                fs::OpenOptions::new()
                    .read(true)
                    .write(true)
                    .create_new(true)
                    .open(&next)
                    .map_err(crate::root::io(&case.file))
            };
            match save_open(file, &case.file, edit, made) {
                Ok(Saved::Done(after)) => {
                    let saved = fs::read(&path).unwrap();
                    assert_eq!(Ok(saved.clone()), expected, "{}: {edit:?}", case.name);
                    assert_eq!(after.full_checksum, sha1_hex(&saved), "{}", case.name);
                    assert_eq!(after.audio_checksum, case.region_sha1, "{}", case.name);
                    assert!(!next.exists(), "{}: nothing beside", case.name);
                    if saved != source {
                        in_place += 1;
                    }
                }
                Ok(Saved::Beside(after)) => {
                    assert_eq!(
                        fs::read(&path).unwrap(),
                        source,
                        "{}: the old file is left whole",
                        case.name
                    );
                    let saved = fs::read(&next).unwrap();
                    assert_eq!(Ok(saved.clone()), expected, "{}: {edit:?}", case.name);
                    assert_eq!(after.full_checksum, sha1_hex(&saved), "{}", case.name);
                    assert_eq!(after.audio_checksum, case.region_sha1, "{}", case.name);
                    assert_eq!(after.stat.size, saved.len() as u64, "{}", case.name);
                    beside_count += 1;
                }
                Err(error) => {
                    assert_eq!(
                        Err(error.code()),
                        expected.map_err(|error| error.code()).map(|_| ""),
                        "{}",
                        case.name
                    );
                    assert_eq!(
                        fs::read(&path).unwrap(),
                        source,
                        "{}: a refused save changes nothing",
                        case.name
                    );
                }
            }
        }
    }
    assert!(
        in_place > 0 && beside_count > 0,
        "both routes taken: {in_place} in place, {beside_count} beside"
    );
}

#[test]
fn a_refused_save_says_why_by_code() {
    let (folder, root) = fixture_root();
    let title = Edit {
        title: Some("New".into()),
        ..Edit::default()
    };
    for case in cases().into_iter().filter(|case| case.write != "ok") {
        assert_eq!(
            save(&root, &case.file, &title).unwrap_err().code(),
            case.write,
            "{}",
            case.name
        );
    }
    fs::write(folder.join("not-audio.mp3"), b"nothing").unwrap();
    assert_eq!(
        save(&root, "not-audio.mp3", &title).unwrap_err().code(),
        "not-supported"
    );
    assert_eq!(save(&root, "../x.mp3", &title).unwrap_err().code(), "outside");
    assert_eq!(inspect(&root, "missing.mp3", None).unwrap_err().code(), "not-found");
    let year = Edit {
        year: Some("c. 1959".into()),
        ..Edit::default()
    };
    assert_eq!(
        save(&root, "mp3-v23-padded.mp3", &year).unwrap_err().code(),
        "invalid-year"
    );
}

#[test]
fn a_large_file_is_hashed_by_chunks() {
    let folder = scratch();
    let mut bytes = fs::read(fixtures().join("mp3-v23-padded.mp3")).unwrap();
    let audio_start = jackbird_tags::audio_region(&bytes).start;
    bytes.extend((0..3_000_000u32).map(|n| (n % 251) as u8));
    fs::write(folder.join("long.mp3"), &bytes).unwrap();
    let root = Root::open(&folder).unwrap();
    let found = inspect(&root, "long.mp3", None).unwrap();
    assert_eq!(found.full_checksum, sha1_hex(&bytes));
    assert_eq!(found.audio_checksum, sha1_hex(&bytes[audio_start..]));
    let path: &Path = &folder.join("long.mp3");
    let after = save(
        &root,
        "long.mp3",
        &Edit {
            title: Some("Long".into()),
            ..Edit::default()
        },
    )
    .unwrap();
    assert_eq!(after.audio_checksum, found.audio_checksum);
    assert_eq!(fs::read(path).unwrap().len(), bytes.len());
}

/// A folder inside the root that cannot be read is left out of the walk, and
/// the rest is still walked (a drive's `.Trashes`, which macOS refuses).
#[cfg(unix)]
#[test]
fn a_folder_that_cannot_be_read_is_left_out_of_the_walk() {
    use std::os::unix::fs::PermissionsExt;
    let folder = scratch();
    let root = Root::open(&folder).unwrap();
    root.write("Music/a.mp3", b"a").unwrap();
    root.write(".Trashes/501/b.mp3", b"b").unwrap();
    let locked = folder.join(".Trashes");
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
    let readable = fs::read_dir(&locked).is_ok(); // as root, nothing is refused
    let walked = root.walk();
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
    let walked: Vec<String> = walked.unwrap().into_iter().map(|entry| entry.path).collect();
    if !readable {
        assert_eq!(walked, ["Music/a.mp3"]);
    }
}

// ---------------------------------------------------------------- a folder with no paths

/// A folder with no paths, as a phone's answers (`Tree`): here, a temporary folder reached only
/// through what it is asked, every call counted.
struct Phone {
    folder: Root,
    asked: std::sync::Mutex<Vec<String>>,
}

impl Phone {
    fn heard(&self, what: String) {
        self.asked.lock().unwrap().push(what);
    }
}

impl Tree for Phone {
    fn address(&self) -> String {
        "content://phone/tree/Music".into()
    }
    fn name(&self) -> String {
        "Music".into()
    }
    fn walk(&self) -> Result<Vec<Entry>, Error> {
        self.heard("walk".into());
        self.folder.walk()
    }
    fn list(&self, relative: &str) -> Result<Vec<Entry>, Error> {
        self.folder.list(relative)
    }
    fn stat(&self, relative: &str) -> Result<Option<Stat>, Error> {
        self.folder.stat(relative)
    }
    fn read(&self, relative: &str) -> Result<Vec<u8>, Error> {
        self.folder.read(relative)
    }
    fn write(&self, relative: &str, bytes: &[u8]) -> Result<(), Error> {
        self.heard(format!("write {relative}"));
        self.folder.write(relative, bytes)
    }
    fn delete(&self, relative: &str) -> Result<(), Error> {
        self.heard(format!("delete {relative}"));
        self.folder.delete(relative)
    }
    fn rename(&self, from: &str, to: &str) -> Result<(), Error> {
        self.folder.rename(from, to)
    }
    fn mkdir(&self, relative: &str) -> Result<(), Error> {
        self.folder.mkdir(relative)
    }
    fn open(&self, relative: &str, write: bool) -> Result<fs::File, Error> {
        self.heard(format!("open {relative} {write}"));
        self.folder.open_file(relative, write)
    }
    fn beside(&self, relative: &str) -> Result<(String, fs::File), Error> {
        let beside = format!("{relative}.beside");
        self.heard(format!("beside {relative}"));
        let file = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .open(self.folder.resolve(&beside)?)
            .map_err(|error| Error::Io(error.to_string()))?;
        Ok((beside, file))
    }
    fn replace(&self, from: &str, to: &str) -> Result<(), Error> {
        self.heard(format!("replace {from} {to}"));
        self.folder.rename(from, to)
    }
    fn media(&self, relative: &str) -> Result<String, Error> {
        Ok(format!("content://phone/document/{relative}"))
    }
}

/// Every fixture in a folder with no paths, and the folder behind it.
fn phone_root() -> (PathBuf, Root, Arc<Phone>) {
    let (folder, root) = fixture_root();
    let phone = Arc::new(Phone {
        folder: root,
        asked: Default::default(),
    });
    (folder, Root::tree(phone.clone()), phone)
}

use std::sync::Arc;

#[test]
fn a_folder_with_no_paths_is_asked_and_its_paths_kept_inside() {
    let (_, root, phone) = phone_root();
    assert!(root.is_tree());
    assert_eq!(root.name(), "Music");
    assert_eq!(root.path(), Path::new("content://phone/tree/Music"));
    assert!(root.resolve("a.mp3").is_err(), "no paths");
    assert_eq!(root.walk().unwrap().len(), cases().len());
    for outside in ["../x.mp3", "/x.mp3", "a/../../x.mp3"] {
        assert_eq!(root.read(outside).unwrap_err().code(), "outside", "{outside}");
    }
    assert_eq!(root.delete("").unwrap_err().code(), "outside", "not the folder itself");
    root.write("./.meta/x.json", b"{}").unwrap();
    assert_eq!(root.read(".meta/x.json").unwrap(), b"{}");
    assert_eq!(root.media("A/b.flac").unwrap(), "content://phone/document/A/b.flac");
    let asked = phone.asked.lock().unwrap().clone();
    assert_eq!(asked, ["walk", "write .meta/x.json"]);
}

#[test]
fn a_folder_with_no_paths_is_inspected_and_saved_through_the_files_it_opens() {
    let (folder, root, phone) = phone_root();
    let edit = Edit {
        cover: CoverEdit::Set(cover()),
        title: Some("A title long enough to grow the tags".repeat(40)),
        ..Edit::default()
    };
    for case in cases() {
        let path = folder.join(&case.file);
        let before = inspect(&root, &case.file, None).unwrap();
        assert_eq!(before.audio_checksum, case.region_sha1, "{}", case.name);
        assert_eq!(
            checksums(&root, &case.file).unwrap().full_checksum,
            before.full_checksum
        );
        assert!(read_tags(&root, &case.file).is_ok(), "{}", case.name);
        let source = fs::read(&path).unwrap();
        let expected = jackbird_tags::write(&source, &edit);
        match save(&root, &case.file, &edit) {
            Ok(after) => {
                let saved = fs::read(&path).unwrap();
                assert_eq!(Ok(saved.clone()), expected, "{}", case.name);
                assert_eq!(after.audio_checksum, case.region_sha1, "{}", case.name);
            }
            Err(error) => {
                assert_eq!(Err(error.code()), expected.map_err(|error| error.code()).map(|_| ""));
                assert_eq!(fs::read(&path).unwrap(), source, "{}: unchanged", case.name);
            }
        }
    }
    let asked = phone.asked.lock().unwrap().clone();
    assert!(
        asked
            .iter()
            .any(|one| one.starts_with("open ") && one.ends_with(" true"))
    );
    assert!(
        asked.iter().any(|one| one.starts_with("replace ")),
        "a save beside, put in place"
    );
    assert!(
        fs::read_dir(&folder)
            .unwrap()
            .all(|entry| !entry.unwrap().file_name().to_string_lossy().ends_with(".beside")),
        "nothing left beside"
    );
}
