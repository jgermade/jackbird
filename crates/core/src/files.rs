//! Tags and checksums on files, reading only what they need: the tags from a
//! file's head and tail (`jackbird_tags::layout`), the checksums streamed from
//! disk, a save written as a splice. The audio is never held in memory.
//!
//! "A file's head", here, is its bytes from where its tags start
//! (`FileLayout::tags`): its first bytes, but for an MPEG-4 file whose tags
//! follow its audio, where they are the bytes after the audio.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::ops::Range;
use std::path::Path;

use jackbird_tags::{AUDIO_PROBE, Audio, Cover, Edit, FIRST_HEAD, FileLayout, Layout, Refusal, TAIL_LEN, Tags};
use sha1::{Digest, Sha1};
use sha2::{Digest as _, Sha256};

use crate::root::{Error, Root, Stat, beside, io};

/// How much of a file is read at a time to hash it.
const CHUNK: usize = 1 << 20;

/// A file as `inspect` finds it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Inspection {
    /// Its size and date.
    pub stat: Stat,
    /// The SHA-1 of the whole file, in hex.
    pub full_checksum: String,
    /// The SHA-1 of its audio region, in hex.
    pub audio_checksum: String,
    /// Its tags, unless its full checksum was the one the caller knew; a
    /// file the engine cannot read reads as untagged, as in the browser.
    pub tags: Option<(jackbird_tags::Fields, Option<Cover>)>,
    /// Its audio's length and rates, when they can be told (`jackbird_tags::audio`).
    pub audio: Option<Audio>,
}

/// A file's layout, and its head (its bytes from where its tags start): at least up to the end of
/// its tags, and, from its start, [`AUDIO_PROBE`] past its audio's start (its first frame, for its
/// length and rates).
fn layout_of(file: &mut File, len: u64, shown: &str) -> Result<(FileLayout, Vec<u8>), Error> {
    layout_by(len, |start, end| {
        let mut out = vec![0; (end - start) as usize];
        file.seek(SeekFrom::Start(start)).map_err(io(shown))?;
        file.read_exact(&mut out).map_err(io(shown))?;
        Ok(out)
    })
}

/// [`layout_of`] over anything `len` bytes long that `read` gives the bytes `start..end` of (a
/// file; a song as the library sends it): its first bytes and its last ones, and then what
/// `jackbird_tags::layout` asks for, never the audio. Gives the layout and the head.
pub fn layout_by<R>(len: u64, mut read: R) -> Result<(FileLayout, Vec<u8>), Error>
where
    R: FnMut(u64, u64) -> Result<Vec<u8>, Error>,
{
    let more = |have: &mut Vec<u8>, want: u64, read: &mut R, at_end: bool| -> Result<(), Error> {
        let have_len = have.len() as u64;
        if have_len < want {
            if at_end {
                let mut grown = read(len - want, len - have_len)?;
                grown.append(have);
                *have = grown;
            } else {
                have.extend(read(have_len, want)?);
            }
        }
        Ok(())
    };
    let (mut head, mut tail) = (Vec::new(), Vec::new());
    more(&mut tail, len.min(TAIL_LEN as u64), &mut read, true)?;
    let mut want = len.min(FIRST_HEAD as u64);
    let layout = loop {
        more(&mut head, want, &mut read, false)?;
        match jackbird_tags::layout(&head, &tail, len)? {
            Layout::Known(layout) => break layout,
            // At least twice as much each time: a FLAC file with many large pictures takes few reads.
            Layout::NeedHead(n) if n > head.len() as u64 => want = len.min(n.max(2 * head.len() as u64)),
            // The bytes after an MPEG-4 file's audio, in one read.
            Layout::NeedTail(n) if n > tail.len() as u64 => more(&mut tail, len.min(n), &mut read, true)?,
            Layout::NeedHead(_) | Layout::NeedTail(_) => {
                return Err(Error::Tags(jackbird_tags::Error::Unreadable(
                    "the layout asks for no more".into(),
                )));
            }
        }
    };
    if layout.tags.start > 0 {
        // The tags follow the audio: the tail asked for holds them, to the file's end.
        let from = tail.len() - (len - layout.tags.start) as usize;
        return Ok((layout, tail.split_off(from)));
    }
    more(&mut head, len.min(layout.audio.start + AUDIO_PROBE), &mut read, false)?;
    Ok((layout, head))
}

/// The SHA-1s of a whole file and of its audio region, in one pass over it.
fn hashes(file: &mut File, audio: &Range<u64>, shown: &str) -> Result<(String, String), Error> {
    let (mut full, mut region) = (Sha1::new(), Sha1::new());
    let mut buffer = vec![0; CHUNK];
    let mut at = 0u64;
    file.seek(SeekFrom::Start(0)).map_err(io(shown))?;
    loop {
        let read = file.read(&mut buffer).map_err(io(shown))?;
        if read == 0 {
            break;
        }
        let chunk = &buffer[..read];
        full.update(chunk);
        let (start, end) = (audio.start.max(at), audio.end.min(at + read as u64));
        if start < end {
            region.update(&chunk[(start - at) as usize..(end - at) as usize]);
        }
        at += read as u64;
    }
    Ok((hex(&full.finalize()), hex(&region.finalize())))
}

/// A file as the library's import examines it (F1): its layout and head, its size and date, the
/// SHA-1s the interface knows, the SHA-256 of its audio region (the library's name for it), and
/// its tags; read in one pass, the audio never held whole.
#[derive(Clone, Debug)]
pub struct Examined {
    /// Where its tags end and its audio is.
    pub layout: FileLayout,
    /// Its head (its bytes from where its tags start), at least up to the end of its tags.
    pub head: Vec<u8>,
    /// Its size and date.
    pub stat: Stat,
    /// The SHA-1 of the whole file, in hex.
    pub full_sha1: String,
    /// The SHA-1 of its audio region, in hex.
    pub audio_sha1: String,
    /// The SHA-256 of its audio region, in hex.
    pub audio_sha256: String,
    /// Its tags; a file the engine cannot read reads as untagged.
    pub tags: (jackbird_tags::Fields, Option<Cover>),
    /// Its audio's length and rates.
    pub audio: Option<Audio>,
}

/// Examines a file anywhere (the library's import reads folders it does not open as roots).
pub fn examine(path: &Path) -> Result<Examined, Error> {
    let shown = path.display().to_string();
    let mut file = File::open(path).map_err(io(&shown))?;
    let metadata = file.metadata().map_err(io(&shown))?;
    let (layout, head) = layout_of(&mut file, metadata.len(), &shown)?;
    let (mut full, mut region, mut named) = (Sha1::new(), Sha1::new(), <Sha256 as sha2::Digest>::new());
    let mut buffer = vec![0; CHUNK];
    let mut at = 0u64;
    file.seek(SeekFrom::Start(0)).map_err(io(&shown))?;
    loop {
        let read = file.read(&mut buffer).map_err(io(&shown))?;
        if read == 0 {
            break;
        }
        let chunk = &buffer[..read];
        full.update(chunk);
        let (start, end) = (layout.audio.start.max(at), layout.audio.end.min(at + read as u64));
        if start < end {
            let audio = &chunk[(start - at) as usize..(end - at) as usize];
            region.update(audio);
            named.update(audio);
        }
        at += read as u64;
    }
    let tags = found(&head, &layout);
    let audio = jackbird_tags::audio(&head, &layout);
    Ok(Examined {
        audio,
        layout,
        head,
        stat: Stat::of(&metadata),
        full_sha1: hex(&full.finalize()),
        audio_sha1: hex(&region.finalize()),
        audio_sha256: hex(&named.finalize()),
        tags,
    })
}

/// A file's layout and its head (its bytes from where its tags start), up to the end of its tags
/// at least.
pub fn head_of(path: &Path) -> Result<(FileLayout, Vec<u8>), Error> {
    let shown = path.display().to_string();
    let mut file = File::open(path).map_err(io(&shown))?;
    let len = file.metadata().map_err(io(&shown))?.len();
    layout_of(&mut file, len, &shown)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn found(head: &[u8], layout: &FileLayout) -> (jackbird_tags::Fields, Option<Cover>) {
    match jackbird_tags::read_head(head, layout) {
        Ok(Tags { fields, cover, .. }) => (fields, cover),
        Err(_) => (jackbird_tags::Fields::default(), None),
    }
}

/// A file's size, date and checksums; its tags too, unless its full checksum
/// is `known`.
pub fn inspect(root: &Root, relative: &str, known: Option<&str>) -> Result<Inspection, Error> {
    if root.is_tree() {
        return inspect_handle(&mut root.open_file(relative, false)?, relative, known);
    }
    let path = root.resolve(relative)?;
    inspect_path(&path, relative, known)
}

/// A file already open (one of a phone's folders, opened by Android's document provider and handed
/// over, E6b-D9): its size, date and checksums; its tags too, unless its full checksum is still
/// `known`. Streamed, as `inspect`; `shown` names it in errors.
pub fn inspect_open(mut file: File, shown: &str, known: Option<&str>) -> Result<Inspection, Error> {
    inspect_handle(&mut file, shown, known)
}

fn inspect_path(path: &Path, shown: &str, known: Option<&str>) -> Result<Inspection, Error> {
    let mut file = File::open(path).map_err(io(shown))?;
    inspect_handle(&mut file, shown, known)
}

fn inspect_handle(file: &mut File, shown: &str, known: Option<&str>) -> Result<Inspection, Error> {
    let metadata = file.metadata().map_err(io(shown))?;
    let (layout, head) = layout_of(file, metadata.len(), shown)?;
    let (full_checksum, audio_checksum) = hashes(file, &layout.audio, shown)?;
    let tags = (known != Some(full_checksum.as_str())).then(|| found(&head, &layout));
    Ok(Inspection {
        audio: jackbird_tags::audio(&head, &layout),
        stat: Stat::of(&metadata),
        full_checksum,
        audio_checksum,
        tags,
    })
}

/// A file's size, date and tags, read from its head (and its last bytes) only: no checksum, so
/// the audio is not read. The desktop app's scan shows a folder with these, and works out the
/// checksums after ([`checksums`]).
#[derive(Clone, Debug)]
pub struct Tagged {
    /// Its size and date.
    pub stat: Stat,
    /// Its tags; a file the engine cannot read reads as untagged, as in [`inspect`].
    pub tags: (jackbird_tags::Fields, Option<Cover>),
    /// Its audio's length and rates.
    pub audio: Option<Audio>,
}

/// A file's tags, from its head: [`Tagged`].
pub fn read_tags(root: &Root, relative: &str) -> Result<Tagged, Error> {
    let mut file = root.open_file(relative, false)?;
    let metadata = file.metadata().map_err(io(relative))?;
    let (layout, head) = layout_of(&mut file, metadata.len(), relative)?;
    Ok(Tagged {
        stat: Stat::of(&metadata),
        audio: jackbird_tags::audio(&head, &layout),
        tags: found(&head, &layout),
    })
}

/// A file's checksums, the whole file read (streamed), and its size and date as they were when it
/// was read: [`Sums`].
#[derive(Clone, Debug)]
pub struct Sums {
    /// Its size and date.
    pub stat: Stat,
    /// The SHA-1 of the whole file, in hex.
    pub full_checksum: String,
    /// The SHA-1 of its audio region, in hex.
    pub audio_checksum: String,
}

/// A file's checksums: [`Sums`].
pub fn checksums(root: &Root, relative: &str) -> Result<Sums, Error> {
    let mut file = root.open_file(relative, false)?;
    let metadata = file.metadata().map_err(io(relative))?;
    let (layout, _) = layout_of(&mut file, metadata.len(), relative)?;
    let (full_checksum, audio_checksum) = hashes(&mut file, &layout.audio, relative)?;
    Ok(Sums {
        stat: Stat::of(&metadata),
        full_checksum,
        audio_checksum,
    })
}

/// Writes `edit` into a file's tags and gives the file as it is after.
///
/// The new tags come from `jackbird_tags::write_head`, checked by its
/// safeguards. When they are as long as the old ones (the engine reuses the
/// padding, so most edits), they are written in place and the audio is not
/// touched. When they are not, a new file is written beside the old one (the
/// old file's bytes with the new tags in place of its own, copied from disk),
/// its audio checked, and renamed over the old one: a crash or a full disk leaves
/// the old file whole. Either way, the file's audio region is hashed after
/// and must be the source's.
pub fn save(root: &Root, relative: &str, edit: &Edit) -> Result<Inspection, Error> {
    if let Some(tree) = root.as_tree() {
        return save_in_tree(tree.as_ref(), &crate::root::within(relative)?, edit);
    }
    let path = root.resolve(relative)?;
    let (layout, splice, before) = {
        let mut file = File::open(&path).map_err(io(relative))?;
        let len = file.metadata().map_err(io(relative))?.len();
        let (layout, head) = layout_of(&mut file, len, relative)?;
        let (_, before) = hashes(&mut file, &layout.audio, relative)?;
        let splice = jackbird_tags::write_head(&head, &layout, edit)?;
        if splice.with[..] == head[..tags_len(&layout)] {
            return inspect_path(&path, relative, None);
        }
        (layout, splice, before)
    };
    if splice.with.len() == tags_len(&layout) {
        let mut file = OpenOptions::new().write(true).open(&path).map_err(io(relative))?;
        file.seek(SeekFrom::Start(layout.tags.start)).map_err(io(relative))?;
        file.write_all(&splice.with).map_err(io(relative))?;
        file.sync_all().map_err(io(relative))?;
    } else {
        let temporary = beside(&path);
        let written = write_beside(&path, &temporary, &layout, &splice.with, &before, relative);
        if written.is_err() {
            let _ = fs::remove_file(&temporary);
        }
        written?;
    }
    let after = inspect_path(&path, relative, None)?;
    if after.audio_checksum != before {
        return Err(Error::Tags(jackbird_tags::Error::Refused(Refusal::Audio)));
    }
    Ok(after)
}

/// What `save_open` did to a file already open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Saved {
    /// The file itself holds the new tags (written in place, or nothing to change): it as it is after.
    Done(Inspection),
    /// The new tags did not fit: the new file was written beside the old one and checked, and is
    /// what is given; the caller puts it in the old one's place (a document provider renames by
    /// its own means), or removes it on an error after.
    Beside(Inspection),
}

/// `save` on a file already open for reading and writing (one of a phone's folders, opened by
/// Android's document provider and handed over, E6b-D9). The same splice, checked by the same
/// safeguards: written in place when the new tags are as long as the old ones; otherwise into the
/// file `beside()` gives (open for reading and writing, empty), the old file's bytes with the new
/// tags in place of its own, copied, and its audio checked. Either way the audio region hashed
/// after must be the source's. `shown` names the file in errors.
pub fn save_open<F>(mut file: File, shown: &str, edit: &Edit, beside: F) -> Result<Saved, Error>
where
    F: FnOnce() -> Result<File, Error>,
{
    let len = file.metadata().map_err(io(shown))?.len();
    let (layout, head) = layout_of(&mut file, len, shown)?;
    let (_, before) = hashes(&mut file, &layout.audio, shown)?;
    let splice = jackbird_tags::write_head(&head, &layout, edit)?;
    if splice.with[..] == head[..tags_len(&layout)] {
        return inspect_handle(&mut file, shown, None).map(Saved::Done);
    }
    let (mut after, saved): (File, fn(Inspection) -> Saved) = if splice.with.len() == tags_len(&layout) {
        file.seek(SeekFrom::Start(layout.tags.start)).map_err(io(shown))?;
        file.write_all(&splice.with).map_err(io(shown))?;
        file.sync_all().map_err(io(shown))?;
        (file, Saved::Done)
    } else {
        let mut target = beside()?;
        spliced(&mut file, &mut target, &layout, &splice.with, shown)?;
        target.sync_all().map_err(io(shown))?;
        (target, Saved::Beside)
    };
    let inspection = inspect_handle(&mut after, shown, None)?;
    if inspection.audio_checksum != before {
        return Err(Error::Tags(jackbird_tags::Error::Refused(Refusal::Audio)));
    }
    Ok(saved(inspection))
}

/// `save` in a folder with no paths (`crate::tree`): the file opened for reading and writing by
/// whoever holds the folder, saved as `save_open` saves; a new file beside it, when the tags no
/// longer fit, put in its place after it was checked, and removed on an error before.
fn save_in_tree(tree: &dyn crate::Tree, relative: &str, edit: &Edit) -> Result<Inspection, Error> {
    let file = tree.open(relative, true)?;
    let mut made: Option<String> = None;
    let saved = save_open(file, relative, edit, || {
        let (beside, file) = tree.beside(relative)?;
        made = Some(beside);
        Ok(file)
    });
    match (saved, made) {
        (Ok(Saved::Done(after)), _) => Ok(after),
        (Ok(Saved::Beside(after)), Some(beside)) => tree.replace(&beside, relative).map(|()| after),
        (Ok(Saved::Beside(_)), None) => Err(Error::Io(format!("{relative}: the file beside was not made"))),
        (Err(error), made) => {
            if let Some(beside) = made {
                let _ = tree.delete(&beside);
            }
            Err(error)
        }
    }
}

/// How long a layout's tags are.
fn tags_len(layout: &FileLayout) -> usize {
    (layout.tags.end - layout.tags.start) as usize
}

/// Writes into `target` the file `source` with its tags (`layout.tags`) replaced by `tags`: its
/// bytes before them, copied; the new tags; its bytes after them, copied.
fn spliced(source: &mut File, target: &mut File, layout: &FileLayout, tags: &[u8], shown: &str) -> Result<(), Error> {
    source.seek(SeekFrom::Start(0)).map_err(io(shown))?;
    io::copy(&mut Read::by_ref(source).take(layout.tags.start), target).map_err(io(shown))?;
    target.write_all(tags).map_err(io(shown))?;
    source.seek(SeekFrom::Start(layout.tags.end)).map_err(io(shown))?;
    io::copy(source, target).map_err(io(shown))?;
    Ok(())
}

/// The new file beside the old one, checked, then renamed over it.
fn write_beside(
    path: &Path,
    temporary: &Path,
    layout: &FileLayout,
    tags: &[u8],
    before: &str,
    shown: &str,
) -> Result<(), Error> {
    {
        let mut source = File::open(path).map_err(io(shown))?;
        let mut target = File::create(temporary).map_err(io(shown))?;
        spliced(&mut source, &mut target, layout, tags, shown)?;
        target.sync_all().map_err(io(shown))?;
        let permissions = source.metadata().map_err(io(shown))?.permissions();
        fs::set_permissions(temporary, permissions).map_err(io(shown))?;
    }
    if inspect_path(temporary, shown, Some(""))?.audio_checksum != before {
        return Err(Error::Tags(jackbird_tags::Error::Refused(Refusal::Audio)));
    }
    fs::rename(temporary, path).map_err(io(shown))
}
