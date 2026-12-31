//! Adding MP3 and AAC songs to a mounted iPod nano 5G, 6G or 7G (N4c of
//! `RECORD/2026-11-14.ipod-sync.WIP.md`; AAC, S of `RECORD/2026-11-28.aac-m4a.WIP.md`), or to an
//! iPod video 5G, whose `iTunesDB` has no library and no checksum (C3 of the first record): the
//! drive's side of `jackbird-ipod-send`, which decides what to write with no I/O.
//!
//! - [`open`] reads the iPod's databases, its `SysInfoExtended` from the copy on its disk
//!   (`ipod-info --save-sysinfo` writes it), and its library with `rusqlite`.
//! - [`read_song`] makes a [`Song`] of a file ([`song::song_of`]).
//! - [`Device::add`] places each song under `iPod_Control/Music/Fnn/` and adds it
//!   to the databases in memory ([`jackbird_ipod::add`]), with its cover when it
//!   has one ([`jackbird_ipod::artwork`]).
//! - `Device::remove` takes a song out of them ([`jackbird_ipod_send::Device::remove`]).
//! - [`Device::commit`] writes it all: the new databases are made in a staging
//!   folder and checked, the songs copied, then each database is swapped in,
//!   its old file kept, the `iTunesCDB` last. A failure at
//!   any step puts the old files back and removes the copied songs. The old
//!   files are kept in `iPod_Control/iTunes/.jackbird-backups/<when>/`.

pub mod listing;
pub mod rockbox;
/// The MPEG audio scanner, shared with the tag engine's audio properties (`jackbird_tags::mpeg`).
pub use jackbird_tags::mpeg;

pub use jackbird_ipod_send::song::{aac_audio, song_audio};
pub use jackbird_ipod_send::{Cover, Error, Kind, SongAudio, cover, err, genres, song};

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use jackbird_ipod::appledouble;
use jackbird_ipod::device::Guid;
use jackbird_ipod::library::schema::FILES;
use jackbird_ipod::song::{Song, Stamp};
use jackbird_ipod_send::Drive;
use jackbird_ipod_sqlite as sqlite;

fn io(path: &Path) -> impl Fn(std::io::Error) -> Error + '_ {
    move |e| Error(format!("{}: {e}", path.display()))
}

/// This machine's offset from UTC at the moment `unix`, in seconds, from
/// `date` (`+0100`): BSD's and macOS's `-r`, else GNU's `-d @`; 0 when it
/// cannot say.
pub fn local_offset(unix: i64) -> i32 {
    let ask = |args: &[String]| {
        std::process::Command::new("date")
            .args(args)
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
    };
    let text = ask(&["-r".into(), unix.to_string(), "+%z".into()])
        .or_else(|| ask(&["-d".into(), format!("@{unix}"), "+%z".into()]))
        .unwrap_or_default();
    let (sign, digits) = match text.split_at_checked(1) {
        Some(("+", d)) => (1, d),
        Some(("-", d)) => (-1, d),
        _ => return 0,
    };
    match (
        digits.get(..2).and_then(|h| h.parse::<i32>().ok()),
        digits.get(2..4).and_then(|m| m.parse::<i32>().ok()),
    ) {
        (Some(h), Some(m)) => sign * (h * 3600 + m * 60),
        _ => 0,
    }
}

/// Eight random bytes, from the system.
pub fn random_u64() -> u64 {
    let mut bytes = [0u8; 8];
    getrandom::fill(&mut bytes).expect("the system's random source");
    u64::from_le_bytes(bytes)
}

/// The FireWire GUID an iPod's disk names: its copy of `SysInfoExtended`, else its `SysInfo`'s
/// `FirewireGuid`.
pub fn guid_on_disk(root: &Path) -> Option<Guid> {
    let device = root.join("iPod_Control").join("Device");
    jackbird_ipod_send::guid_of(
        text(&device.join("SysInfo")).as_deref(),
        text(&device.join("SysInfoExtended")).as_deref(),
    )
}

/// [`jackbird_ipod_send::plain_signing`], with the `SysInfo` and `SysInfoExtended` on the iPod's
/// disk at `root`.
pub fn plain_signing(root: &Path, raw: &[u8], scheme: u16) -> Result<Option<Guid>, Error> {
    let device = root.join("iPod_Control").join("Device");
    jackbird_ipod_send::plain_signing(
        text(&device.join("SysInfo")).as_deref(),
        text(&device.join("SysInfoExtended")).as_deref(),
        raw,
        scheme,
    )
}

/// A file's text, when it can be read.
fn text(path: &Path) -> Option<String> {
    std::fs::read(path)
        .ok()
        .map(|b| String::from_utf8_lossy(&b).into_owned())
}

/// A mounted iPod: where it is, and its databases in memory ([`jackbird_ipod_send::Device`],
/// which it derefs to).
pub struct Device {
    /// Its mount point.
    pub root: PathBuf,
    /// What is decided with no I/O; the songs to copy named by their paths.
    pub core: jackbird_ipod_send::Device<PathBuf>,
}

impl std::ops::Deref for Device {
    type Target = jackbird_ipod_send::Device<PathBuf>;
    fn deref(&self) -> &Self::Target {
        &self.core
    }
}

impl std::ops::DerefMut for Device {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.core
    }
}

/// The folder of the iPod's artwork.
pub fn artwork_dir(root: &Path) -> PathBuf {
    root.join("iPod_Control").join("Artwork")
}

/// The folder of the iPod's databases.
pub fn itunes(root: &Path) -> PathBuf {
    root.join("iPod_Control").join("iTunes")
}

/// Reads a mounted iPod ([`jackbird_ipod_send::open`]): a nano 5G, 6G or 7G, an iPod video 5G
/// (an `iTunesDB` with no checksum), or an iPod whose `iTunesDB` is signed with `hash58` (the
/// classic 6G/7G, the nano 3G/4G).
pub fn open(root: &Path) -> Result<Device, Error> {
    let control = root.join("iPod_Control");
    let device = control.join("Device");
    let read = |path: PathBuf| match std::fs::read(&path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(io(&path)(e)),
    };
    // The files' sizes, or names, in a folder of the drive; none when it is not there.
    let entries = |dir: &Path| -> Vec<(String, u64, bool)> {
        std::fs::read_dir(dir)
            .map(|entries| {
                entries
                    .filter_map(|e| e.ok())
                    .map(|e| {
                        let meta = e.metadata().ok();
                        (
                            e.file_name().to_string_lossy().into_owned(),
                            meta.as_ref().map_or(0, |m| m.len()),
                            meta.is_some_and(|m| m.is_dir()),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default()
    };
    let music = control.join("Music");
    let drive = Drive {
        sysinfo: text(&device.join("SysInfo")),
        extended: text(&device.join("SysInfoExtended")),
        cdb: read(itunes(root).join("iTunesCDB"))?,
        db: read(itunes(root).join("iTunesDB"))?,
        artwork: read(artwork_dir(root).join("ArtworkDB"))?,
        images: entries(&artwork_dir(root))
            .into_iter()
            .filter(|(_, _, dir)| !dir)
            .map(|(name, len, _)| (name, len))
            .collect(),
        music: entries(&music)
            .into_iter()
            .filter(|(_, _, dir)| *dir)
            .map(|(folder, _, _)| {
                let files = entries(&music.join(&folder))
                    .into_iter()
                    .map(|(name, _, _)| name)
                    .collect();
                (folder, files)
            })
            .collect::<BTreeMap<_, _>>(),
    };
    let itlp = itunes(root).join("iTunes Library.itlp");
    let core = jackbird_ipod_send::open(drive, &mut || sqlite::read(&itlp).map_err(|e| e.to_string()))?;
    Ok(Device {
        root: root.to_path_buf(),
        core,
    })
}

/// A new folder of its own in `dir` for one write's backups, named by the second it starts:
/// `stamp`, else `stamp-2`, `stamp-3`… for writes in the same second (a removal then a send, run
/// one after the other, took the same name; RECORD/2026-11-14.ipod-sync.WIP.md, 2026-11-30). Each
/// name is claimed by creating it, so two writes never share one.
fn claim_backups(dir: &Path, stamp: u64) -> Result<PathBuf, Error> {
    std::fs::create_dir_all(dir).map_err(io(dir))?;
    for n in 1..=100u32 {
        let name = if n == 1 {
            stamp.to_string()
        } else {
            format!("{stamp}-{n}")
        };
        let path = dir.join(name);
        match std::fs::create_dir(&path) {
            Ok(()) => return Ok(path),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(io(&path)(e)),
        }
    }
    Err(err(format!(
        "{}: no free name for this second's backups",
        dir.display()
    )))
}

/// The cover an audio file's tags show (`jackbird-tags`: the front cover, else
/// the first picture), decoded; `None` when it has none or it cannot be read.
pub fn read_cover(path: &Path) -> Option<Cover> {
    song::cover_of(&std::fs::read(path).ok()?)
}

/// A song of an MP3 or AAC file ([`song::song_of`]), with when it was last changed (and the local
/// offset `offset_at` gives for that moment).
pub fn read_song(path: &Path, offset_at: &dyn Fn(i64) -> i32) -> Result<Song, Error> {
    let bytes = std::fs::read(path).map_err(io(path))?;
    let modified = std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs() as i64);
    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned());
    let stamp = Stamp {
        unix: modified,
        offset: offset_at(modified),
    };
    song::song_of(&bytes, stem.as_deref(), stamp).map_err(|why| err(format!("{}: {why}", path.display())))
}

/// Where a write to an iPod is ([`Device::commit_telling`], [`rockbox::send_telling`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Writing {
    /// The song about to be copied, by its position among those sent.
    Song(usize),
    /// The songs are copied: the covers and the databases are being written.
    Library,
}

impl Device {
    /// Adds a song to the databases in memory ([`jackbird_ipod_send::Device::add`]); the file is
    /// copied on [`Device::commit`].
    pub fn add(
        &mut self,
        file: &Path,
        song: Song,
        playlist: Option<&str>,
        now: Stamp,
        cover: Option<&Cover>,
    ) -> Result<Song, Error> {
        self.core
            .add(file.to_path_buf(), song, playlist, now, cover, &mut random_u64)
    }

    /// Writes what [`Device::add`] added and [`Device::remove`] took out: see the module's documentation.
    /// Gives back the backups it kept.
    pub fn commit(&self) -> Result<Vec<PathBuf>, Error> {
        self.commit_telling(&|_| ())
    }

    /// [`Device::commit`], telling `tell` where it is.
    pub fn commit_telling(&self, tell: &dyn Fn(Writing)) -> Result<Vec<PathBuf>, Error> {
        let itunes = itunes(&self.root);
        let itlp = itunes.join("iTunes Library.itlp");
        let staging = itunes.join(".jackbird-staging");
        if staging.exists() {
            return Err(err(format!(
                "{} is there from an earlier run; look at it and remove it first",
                staging.display()
            )));
        }
        // What is swapped in, in this order: the library's files (the nano's), the ArtworkDB, then
        // the iTunesCDB (the nano's) or the iTunesDB (the 5G's).
        let mut targets: Vec<(PathBuf, PathBuf)> = Vec::new();
        if let Kind::Signed { .. } = self.kind {
            targets.extend(
                FILES
                    .iter()
                    .map(|f| (staging.join("iTunes Library.itlp").join(f.name), itlp.join(f.name))),
            );
            targets.push((
                staging.join("iTunes Library.itlp").join("Locations.itdb.cbk"),
                itlp.join("Locations.itdb.cbk"),
            ));
        }
        if self.artwork_changed {
            targets.push((staging.join("ArtworkDB"), artwork_dir(&self.root).join("ArtworkDB")));
        }
        let database = match self.kind {
            Kind::Signed { .. } => "iTunesCDB",
            Kind::Plain { .. } => "iTunesDB",
        };
        targets.push((staging.join(database), itunes.join(database)));
        // The old files go to a folder of this sync's own, outside the
        // library's folder (the firmware reads whatever is in it).
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let backups = claim_backups(&itunes.join(".jackbird-backups"), stamp)?;
        if let Kind::Signed { .. } = self.kind {
            std::fs::create_dir_all(backups.join("iTunes Library.itlp")).map_err(io(&backups))?;
        }
        let control = self.root.join("iPod_Control");
        let backup = |live: &Path| {
            let relative = live.strip_prefix(&itunes).or_else(|_| live.strip_prefix(&control));
            backups.join(relative.unwrap_or(live))
        };

        let result = self
            .stage(&staging)
            .and_then(|()| self.copy_and_swap(&targets, &backup, &backups.join("Music"), tell));
        let _ = std::fs::remove_dir_all(&staging);
        if result.is_err() {
            // Everything was put back: only empty folders are left.
            remove_empty_dirs(&backups);
        }
        result?;
        // The removed songs' files, kept until all was in place: now gone.
        let _ = std::fs::remove_dir_all(backups.join("Music"));
        // On a FAT32 drive, the AppleDouble files macOS left beside what this write made or changed.
        let music = control.join("Music");
        let art = artwork_dir(&self.root);
        let written = self.copies.iter().map(|(_, to)| music.join(to));
        let grown = self.appends.iter().map(|(name, _)| art.join(name));
        for path in written.chain(grown).chain(targets.iter().map(|(_, live)| live.clone())) {
            appledouble::remove_beside(&path);
        }
        appledouble::remove_beside(&art);
        appledouble::remove_under(&backups);
        if let Some(all) = backups.parent() {
            appledouble::remove_beside(all);
        }
        Ok(targets
            .iter()
            .map(|(_, live)| backup(live))
            .filter(|b| b.exists())
            .collect())
    }

    /// Makes the new databases in `staging` ([`jackbird_ipod_send::Device::stage`]): the library
    /// written with `rusqlite` and its `Locations.itdb.cbk` signed, the `ArtworkDB`, then the
    /// `iTunesCDB` or `iTunesDB`.
    fn stage(&self, staging: &Path) -> Result<(), Error> {
        let staged = self.core.stage(&mut random_u64)?;
        std::fs::create_dir_all(staging).map_err(io(staging))?;
        if let Some(library) = &staged.library {
            let itlp = staging.join("iTunes Library.itlp");
            std::fs::create_dir_all(&itlp).map_err(io(&itlp))?;
            let failed = sqlite::write(&itlp, library.rows, &library.commands).map_err(err)?;
            let failed: Vec<(String, String)> = failed.into_iter().map(|f| (f.name, f.error)).collect();
            jackbird_ipod_send::post_process_failure(&failed)?;
            let locations_path = itlp.join("Locations.itdb");
            let locations = std::fs::read(&locations_path).map_err(io(&locations_path))?;
            let book = self.core.checksum_book(&locations, &mut random_u64)?;
            write_synced(&itlp.join("Locations.itdb.cbk"), &book)?;
            for f in &FILES {
                sync(&itlp.join(f.name))?;
            }
        }
        if let Some(bytes) = &staged.artwork {
            write_synced(&staging.join("ArtworkDB"), bytes)?;
        }
        let (name, bytes) = &staged.database;
        write_synced(&staging.join(name), bytes)
    }

    /// Copies the MP3s, then swaps each staged database in; undoes all of it
    /// on any failure.
    fn copy_and_swap(
        &self,
        targets: &[(PathBuf, PathBuf)],
        backup: &dyn Fn(&Path) -> PathBuf,
        trash: &Path,
        tell: &dyn Fn(Writing),
    ) -> Result<(), Error> {
        let music = self.root.join("iPod_Control").join("Music");
        let mut copied: Vec<PathBuf> = Vec::new();
        let mut moved: Vec<(PathBuf, PathBuf)> = Vec::new();
        let mut grown: Vec<(PathBuf, Option<u64>)> = Vec::new();
        let mut swapped: Vec<&Path> = Vec::new();
        let undo =
            |copied: &[PathBuf], moved: &[(PathBuf, PathBuf)], grown: &[(PathBuf, Option<u64>)], swapped: &[&Path]| {
                for (file, was) in grown.iter().rev() {
                    match was {
                        Some(len) => {
                            let _ = std::fs::OpenOptions::new()
                                .write(true)
                                .open(file)
                                .and_then(|f| f.set_len(*len));
                        }
                        None => {
                            let _ = std::fs::remove_file(file);
                        }
                    }
                }
                for live in swapped.iter().rev() {
                    let _ = std::fs::remove_file(live);
                    let _ = std::fs::rename(backup(live), live);
                }
                for (from, to) in moved {
                    let _ = std::fs::rename(to, from);
                }
                for file in copied {
                    let _ = std::fs::remove_file(file);
                }
            };
        let run = (|| -> Result<(), Error> {
            for (index, (from, to)) in self.copies.iter().enumerate() {
                tell(Writing::Song(index));
                let to = music.join(to);
                if to.exists() {
                    return Err(err(format!("{} is already there", to.display())));
                }
                copied.push(to.clone());
                std::fs::copy(from, &to).map_err(io(&to))?;
                sync(&to)?;
            }
            tell(Writing::Library);
            // The covers' pixels, appended to their files (cut back on a failure).
            let art = artwork_dir(&self.root);
            for (name, bytes) in &self.appends {
                use std::io::Write;
                std::fs::create_dir_all(&art).map_err(io(&art))?;
                let file = art.join(name);
                if !grown.iter().any(|(f, _)| *f == file) {
                    grown.push((file.clone(), std::fs::metadata(&file).ok().map(|m| m.len())));
                }
                let mut f = std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(&file)
                    .map_err(io(&file))?;
                f.write_all(bytes).map_err(io(&file))?;
                f.sync_all().map_err(io(&file))?;
            }
            // The removed songs' files: aside, so that a failure can put them back.
            for path in &self.removals {
                let from = music.join(path);
                if !from.exists() {
                    continue;
                }
                let to = trash.join(path);
                if let Some(parent) = to.parent() {
                    std::fs::create_dir_all(parent).map_err(io(parent))?;
                }
                std::fs::rename(&from, &to).map_err(io(&from))?;
                moved.push((from, to));
            }
            for (staged, live) in targets {
                if live.exists() {
                    let kept = backup(live);
                    if let Some(parent) = kept.parent() {
                        std::fs::create_dir_all(parent).map_err(io(parent))?;
                    }
                    std::fs::rename(live, kept).map_err(io(live))?;
                } else if let Some(parent) = live.parent() {
                    std::fs::create_dir_all(parent).map_err(io(parent))?;
                }
                swapped.push(live);
                std::fs::rename(staged, live).map_err(io(live))?;
            }
            Ok(())
        })();
        if run.is_err() {
            undo(&copied, &moved, &grown, &swapped);
        }
        run
    }
}

/// Removes `dir` and the folders under it that are empty; a folder holding a
/// file is kept, with the file.
fn remove_empty_dirs(dir: &Path) {
    if let Ok(entries) = std::fs::read_dir(dir) {
        for e in entries.flatten() {
            if e.file_type().is_ok_and(|t| t.is_dir()) {
                remove_empty_dirs(&e.path());
            }
        }
    }
    let _ = std::fs::remove_dir(dir);
}

fn sync(path: &Path) -> Result<(), Error> {
    std::fs::File::open(path).and_then(|f| f.sync_all()).map_err(io(path))
}

fn write_synced(path: &Path, bytes: &[u8]) -> Result<(), Error> {
    std::fs::write(path, bytes).map_err(io(path))?;
    sync(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use jackbird_ipod::hash58;
    use jackbird_ipod::song::FileType;

    #[test]
    fn an_itunesdb_is_written_unsigned_or_with_a_hash58_that_verifies_for_the_guid_on_its_disk() {
        let root = std::env::temp_dir().join(format!("jackbird-hash58-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let device = root.join("iPod_Control").join("Device");
        std::fs::create_dir_all(&device).unwrap();
        let guid = [0x00, 0x0A, 0x27, 0x00, 0x13, 0x9B, 0x5E, 0x1F];
        let mut raw: Vec<u8> = (0..0x200u32).map(|i| (i * 13) as u8).collect();
        // No checksum: nothing to sign with, whatever the disk says.
        assert_eq!(plain_signing(&root, &raw, 0).unwrap(), None);
        // hash58 with no GUID on the disk: refused.
        assert!(hash58::sign_database(&mut raw, &guid));
        // Its reason is the one the desktop app offers to read SysInfoExtended over USB for.
        let reason = plain_signing(&root, &raw, 1).unwrap_err().0;
        assert!(reason.contains("no GUID") && reason.contains(listing::NO_SYSINFO));
        // With SysInfo's GUID, and the signature its own: that GUID.
        std::fs::write(
            device.join("SysInfo"),
            "ModelNumStr: xB150\nFirewireGuid: 0x000A2700139B5E1F\n",
        )
        .unwrap();
        assert_eq!(plain_signing(&root, &raw, 1).unwrap(), Some(Guid(guid)));
        // A signature that does not verify (another GUID's, or the database changed): refused.
        std::fs::write(device.join("SysInfo"), "FirewireGuid: 0x000A2700139B5E1E\n").unwrap();
        assert!(plain_signing(&root, &raw, 1).unwrap_err().0.contains("does not verify"));
        // hash72, and schemes not known: refused.
        assert!(plain_signing(&root, &raw, 2).unwrap_err().0.contains("hash72"));
        assert!(plain_signing(&root, &raw, 9).is_err());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn writes_in_the_same_second_keep_their_backups_apart() {
        let dir = std::env::temp_dir().join(format!("jackbird-backups-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let first = claim_backups(&dir, 1796037345).unwrap();
        let second = claim_backups(&dir, 1796037345).unwrap();
        let third = claim_backups(&dir, 1796037345).unwrap();
        assert_eq!(first, dir.join("1796037345"));
        assert_eq!(second, dir.join("1796037345-2"));
        assert_eq!(third, dir.join("1796037345-3"));
        assert!(first.is_dir() && second.is_dir() && third.is_dir());
        // The next second starts again from its own name.
        assert_eq!(claim_backups(&dir, 1796037346).unwrap(), dir.join("1796037346"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn covers_of_files() {
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/tags");
        for (name, side) in [
            ("cover1.jpg", 16),
            ("cover2.jpg", 24),
            ("cover9.jpg", 32),
            ("cover3.png", 16),
        ] {
            let bytes = std::fs::read(fixtures.join("covers").join(name)).unwrap();
            let c = cover::decode(&bytes).unwrap_or_else(|| panic!("{name}"));
            assert_eq!((c.width, c.height), (side, side), "{name}");
            assert_eq!(c.rgb.len(), (side * side * 3) as usize, "{name}");
            assert_eq!(c.bytes as usize, bytes.len(), "{name}");
        }
        assert_eq!(read_cover(&fixtures.join("mp3-no-tag.mp3")), None);
        assert_eq!(read_cover(Path::new("/nonexistent.mp3")), None);
    }

    #[test]
    fn aac_songs_have_their_frames_without_priming_and_padding_and_those_as_gapless_data() {
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/tags");
        // The valid frames macOS's `afinfo` gives a file made by a tool (2026-11-28): afconvert's
        // own iTunSMPB, ffmpeg's edit list; the length in ms from them. The built fixtures carry an
        // iTunSMPB of make-m4a.mjs' own (`0x2C40`, 11,328 frames), which iTunes' rule puts first, as
        // jackbird's player does; `afinfo` goes by their edit list (11,025) instead.
        for (name, frames, ms) in [
            ("m4a-faststart-padded", 11_328, 513),
            ("m4a-moov-last", 11_328, 513),
            ("m4a-made-by-afconvert", 11_025, 500),
            ("m4a-made-by-ffmpeg-long", 661_500, 30_000),
        ] {
            let song =
                read_song(&fixtures.join(format!("{name}.m4a")), &|_| 0).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!(song.file_type, FileType::Aac, "{name}");
            assert_eq!((song.samples, song.length_ms), (frames, ms), "{name}");
            assert_eq!(song.sample_rate, 22_050, "{name}");
            assert!((10..=40).contains(&song.bitrate), "{name}: {} kbit/s", song.bitrate);
        }
        // Their priming and padding, as `afinfo` gives them ("valid frames + priming + remainder");
        // the built fixtures' iTunSMPB says more frames than their track holds, so none.
        let gapless = |name: &str| {
            read_song(&fixtures.join(format!("{name}.m4a")), &|_| 0)
                .unwrap()
                .gapless
                .map(|g| (g.delay, g.drain, g.resync, g.heuristic))
        };
        assert_eq!(gapless("m4a-made-by-afconvert"), Some((2112, 175, 0, 1)));
        assert_eq!(gapless("m4a-made-by-ffmpeg-long"), Some((1024, 4, 0, 1)));
        assert_eq!(gapless("m4a-moov-last"), None);
        let long = read_song(&fixtures.join("m4a-made-by-ffmpeg-long.m4a"), &|_| 0).unwrap();
        assert_eq!(
            (
                long.title.as_deref(),
                long.artist.as_deref(),
                long.year,
                long.track_number,
                long.track_count
            ),
            (Some("Long"), Some("Artist"), 2001, 3, 12)
        );
        let padded = read_song(&fixtures.join("m4a-faststart-padded.m4a"), &|_| 0).unwrap();
        assert_eq!(padded.title.as_deref(), Some("Before"));
        assert!(read_cover(&fixtures.join("m4a-faststart-padded.m4a")).is_some());
        // Apple Lossless and FLAC are not sent; an MP3 still is.
        let refused = |name: &str| read_song(&fixtures.join(name), &|_| 0).unwrap_err().0;
        assert!(refused("m4a-alac-png.m4a").contains("Apple Lossless is not sent"));
        assert!(refused("flac-full.flac").contains("FLAC is not sent"));
        let mp3 = read_song(&fixtures.join("mp3-v23-padded.mp3"), &|_| 0).unwrap();
        assert_eq!(mp3.file_type, FileType::Mp3);
        // No Xing or Info frame with LAME's header in it: no gapless data, all its frames.
        assert_eq!(mp3.gapless, None);
    }
}
