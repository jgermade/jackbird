//! Adding MP3 and AAC songs to a mounted iPod nano 5G, 6G or 7G (N4c of
//! `RECORD/2026-11-14.ipod-sync.WIP.md`; AAC, S of `RECORD/2026-11-28.aac-m4a.WIP.md`), or to an
//! iPod video 5G, whose `iTunesDB` has no library and no checksum (C3 of the first record).
//!
//! - [`open`] reads the iPod's databases, and its `SysInfoExtended` from the
//!   copy on its disk (`ipod-info --save-sysinfo` writes it).
//! - [`read_song`] makes a [`Song`] of a file: its tags (`jackbird-tags`), its
//!   audio (an MP3's from [`mpeg`], an AAC file's from its sound track,
//!   `jackbird-mp4`), its size and date.
//! - [`Device::add`] places each song under `iPod_Control/Music/Fnn/` and adds it
//!   to the databases in memory ([`jackbird_ipod::add`]), with its cover when it
//!   has one ([`jackbird_ipod::artwork`]).
//! - [`Device::remove`] takes a song out of them ([`jackbird_ipod::remove`]).
//! - [`Device::commit`] writes it all: the new databases are made in a staging
//!   folder and checked, the songs copied, then each database is swapped in,
//!   its old file kept, the `iTunesCDB` last. A failure at
//!   any step puts the old files back and removes the copied songs. The old
//!   files are kept in `iPod_Control/iTunes/.jackbird-backups/<when>/`.

pub mod cover;
pub mod genres;
pub mod listing;
pub mod rockbox;
/// The MPEG audio scanner, shared with the tag engine's audio properties (`jackbird_tags::mpeg`).
pub use jackbird_tags::mpeg;

use std::path::{Path, PathBuf};

use jackbird_ipod::add::{self, Ipod};
use jackbird_ipod::artwork::{self, ArtworkDb, Format, Thumb};
use jackbird_ipod::device::{Guid, find_guid};
use jackbird_ipod::library::{self, schema::FILES};
use jackbird_ipod::song::{FileType, GAPLESS_FROM_THE_FILE, Gapless, Song, Stamp};
use jackbird_ipod::{appledouble, cdb, chunk, db, hash58, hash72, hashab, sysinfo};
use jackbird_ipod_sqlite as sqlite;

/// Why the iPod could not be read or written: what failed, in words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error(pub String);

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

fn err(what: impl std::fmt::Display) -> Error {
    Error(what.to_string())
}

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

fn random_bytes<const N: usize>() -> [u8; N] {
    let mut bytes = [0u8; N];
    getrandom::fill(&mut bytes).expect("the system's random source");
    bytes
}

/// How an iPod keeps its databases.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The nano 5G, 6G and 7G: an `iTunesCDB` beside its SQLite library, both signed: with
    /// `hashAB` for its GUID (the 6G's and 7G's), or with `hash72` (the 5G's).
    Signed {
        /// Its FireWire GUID, which `hashAB` is keyed on.
        guid: Guid,
        /// Its `SysInfoExtended`, for the library's post-process.
        extended: String,
        /// The 5G's: the secret of the `hash72` signature Music wrote on its `iTunesCDB`, which
        /// signs jackbird's; `None` for `hashAB`.
        hash72: Option<hash72::Secret>,
    },
    /// The iPod video 5G, the classic 6G/7G and the nano 3G/4G: an `iTunesDB` alone, with no
    /// checksum (the 5G's), or signed with `hash58` for its GUID (the others').
    Plain {
        /// The GUID its `hash58` is keyed on; `None` when it has no checksum.
        hash58: Option<Guid>,
    },
}

/// The FireWire GUID an iPod's disk names: its copy of `SysInfoExtended`, else its `SysInfo`'s
/// `FirewireGuid`.
pub fn guid_on_disk(root: &Path) -> Option<Guid> {
    let device = root.join("iPod_Control").join("Device");
    let read = |name: &str| {
        std::fs::read(device.join(name))
            .ok()
            .map(|b| String::from_utf8_lossy(&b).into_owned())
    };
    let extended = read("SysInfoExtended")
        .map(|x| sysinfo::extended_values(&x))
        .unwrap_or_default();
    let plain = read("SysInfo").map(|x| sysinfo::parse_sysinfo(&x)).unwrap_or_default();
    find_guid(&extended, &plain, None).map(|(guid, _)| guid)
}

/// Whether jackbird may write an `iTunesDB` that names checksum `scheme`, and with which `hash58`
/// GUID: none for no checksum; for `hash58`, the GUID on the disk, only when the database's present
/// signature verifies with it (so a wrong key refuses before anything changes). `hash72` and the
/// rest are refused.
pub fn plain_signing(root: &Path, raw: &[u8], scheme: u16) -> Result<Option<Guid>, Error> {
    match scheme {
        0 => Ok(None),
        hash58::SCHEME => {
            let guid = guid_on_disk(root).ok_or_else(|| {
                err(format!(
                    "the iTunesDB is signed with hash58, and the iPod names no GUID on its disk: {} (the app reads it over USB, as `ipod-info --save-sysinfo` does)",
                    listing::NO_SYSINFO
                ))
            })?;
            if !hash58::verify_database(raw, &guid.0) {
                return Err(err(
                    "the iTunesDB's hash58 signature does not verify for the iPod's GUID; jackbird leaves it alone",
                ));
            }
            Ok(Some(guid))
        }
        _ => Err(err(
            "the iTunesDB is signed with hash72 or a scheme jackbird does not know: it does not write it (a nano 5G's iTunesCDB it does)",
        )),
    }
}

/// A mounted iPod, its databases in memory.
pub struct Device {
    /// Its mount point.
    pub root: PathBuf,
    /// How it keeps its databases.
    pub kind: Kind,
    /// Its databases.
    pub ipod: Ipod,
    /// Files to copy onto it on [`Device::commit`]: from, and to (under
    /// `iPod_Control/Music/`).
    pub copies: Vec<(PathBuf, String)>,
    /// Files to delete from it on [`Device::commit`] (under `iPod_Control/Music/`).
    pub removals: Vec<String>,
    /// Its `ArtworkDB` (an empty one when it has none yet).
    pub artwork: ArtworkDb,
    /// The cover sizes it shows (its `SysInfoExtended`'s `AlbumArt2`; the 5G's, those its
    /// `ArtworkDB` already holds).
    pub formats: Vec<Format>,
    /// Pixels to append to its image files on [`Device::commit`]: the file
    /// (under `iPod_Control/Artwork/`) and the bytes, in order.
    pub appends: Vec<(String, Vec<u8>)>,
    /// Whether the `ArtworkDB` changed.
    pub artwork_changed: bool,
}

/// A cover's pixels: RGB, three bytes each, row by row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cover {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// The pixels.
    pub rgb: Vec<u8>,
    /// The embedded image's length in bytes, which the song's `mhit` names at `0x80` as Apple's
    /// do ([`jackbird_ipod::artwork::set_image`]).
    pub bytes: u32,
}

/// The folder of the iPod's artwork.
pub fn artwork_dir(root: &Path) -> PathBuf {
    root.join("iPod_Control").join("Artwork")
}

/// The folder of the iPod's databases.
pub fn itunes(root: &Path) -> PathBuf {
    root.join("iPod_Control").join("iTunes")
}

/// Reads a mounted iPod nano 5G, 6G or 7G, an iPod video 5G (an `iTunesDB` with no checksum), or an
/// iPod whose `iTunesDB` is signed with `hash58` (the classic 6G/7G, the nano 3G/4G).
pub fn open(root: &Path) -> Result<Device, Error> {
    if !itunes(root).join("iTunesCDB").exists() && itunes(root).join("iTunesDB").exists() {
        return open_plain(root);
    }
    let control = root.join("iPod_Control");
    let extended_path = control.join("Device").join("SysInfoExtended");
    let extended = String::from_utf8_lossy(&std::fs::read(&extended_path).map_err(|e| {
        Error(format!(
            "{}: {e} (run `ipod-info --save-sysinfo` with the iPod plugged in first)",
            extended_path.display()
        ))
    })?)
    .into_owned();
    let values = sysinfo::extended_values(&extended);
    let (guid, _) =
        find_guid(&values, &Default::default(), None).ok_or_else(|| err("SysInfoExtended names no GUID"))?;
    let cdb_path = itunes(root).join("iTunesCDB");
    let raw = std::fs::read(&cdb_path).map_err(io(&cdb_path))?;
    // hashAB for its GUID (the nano 6G, 7G), else a hash72 signature of its own bytes (the 5G).
    let hash72 = if hashab::verify_database(&raw, &guid.0) {
        None
    } else {
        Some(hash72::Secret::from_database(&raw).ok_or_else(|| {
            err("the iTunesCDB on the iPod is not signed for its GUID, nor with hash72; jackbird leaves it alone")
        })?)
    };
    let inflated = cdb::inflate(&raw).map_err(|e| err(format!("iTunesCDB: {e}")))?;
    let tree = chunk::parse(&inflated).map_err(|e| err(format!("iTunesCDB: {e}")))?;
    let mut rows = sqlite::read(&itunes(root).join("iTunes Library.itlp")).map_err(err)?;
    if rows.len() != FILES.len() {
        return Err(err("the iPod's iTunes Library.itlp lacks some of its files"));
    }
    for r in &mut rows {
        if r.file == "Library.itdb" {
            library::strip_post_processed(r);
        }
    }
    let artwork_path = artwork_dir(root).join("ArtworkDB");
    let artwork = match std::fs::read(&artwork_path) {
        Ok(bytes) => ArtworkDb::parse(&bytes).map_err(|e| err(format!("ArtworkDB: {e}")))?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => ArtworkDb::empty(),
        Err(e) => return Err(io(&artwork_path)(e)),
    };
    let formats = artwork::album_art_formats(&extended);
    Ok(Device {
        root: root.to_path_buf(),
        kind: Kind::Signed { guid, extended, hash72 },
        ipod: Ipod { tree, rows },
        copies: Vec::new(),
        removals: Vec::new(),
        artwork,
        formats,
        appends: Vec::new(),
        artwork_changed: false,
    })
}

/// Reads a mounted iPod with an `iTunesDB` alone: it must name no checksum, or `hash58` signed for
/// its GUID ([`plain_signing`]), and be laid out as the 5G's
/// ([`jackbird_ipod::itunesdb::is_plain_database`]); and its `ArtworkDB`, whose images give the
/// cover sizes.
fn open_plain(root: &Path) -> Result<Device, Error> {
    let path = itunes(root).join("iTunesDB");
    let raw = std::fs::read(&path).map_err(io(&path))?;
    let scheme = db::parse(&raw)
        .map_err(|e| err(format!("iTunesDB: {e}")))?
        .checksum_scheme;
    let hash58 = plain_signing(root, &raw, scheme)?;
    let tree = chunk::parse(&raw).map_err(|e| err(format!("iTunesDB: {e}")))?;
    if !jackbird_ipod::itunesdb::is_plain_database(&tree) {
        return Err(err(
            "the iTunesDB is not laid out as an iPod video 5G's: jackbird leaves it alone",
        ));
    }
    let artwork_path = artwork_dir(root).join("ArtworkDB");
    let artwork = match std::fs::read(&artwork_path) {
        Ok(bytes) => ArtworkDb::parse(&bytes).map_err(|e| err(format!("ArtworkDB: {e}")))?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => ArtworkDb::empty(),
        Err(e) => return Err(io(&artwork_path)(e)),
    };
    let formats = artwork::formats_in(&artwork);
    Ok(Device {
        root: root.to_path_buf(),
        kind: Kind::Plain { hash58 },
        ipod: Ipod { tree, rows: Vec::new() },
        copies: Vec::new(),
        removals: Vec::new(),
        artwork,
        formats,
        appends: Vec::new(),
        artwork_changed: false,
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

/// The leading number of `text`, such as `3` in `3/12` or `1999` in `1999-05-01`.
fn number(text: &str) -> u32 {
    let digits: String = text.trim().chars().take_while(char::is_ascii_digit).collect();
    digits.parse().unwrap_or(0)
}

/// The number after the `/` of `n/total`.
fn total(text: &str) -> u32 {
    text.split_once('/').map_or(0, |(_, t)| number(t))
}

fn some(text: &str) -> Option<String> {
    let t = text.trim();
    (!t.is_empty()).then(|| t.to_string())
}

/// The cover an audio file's tags show (`jackbird-tags`: the front cover, else
/// the first picture), decoded; `None` when it has none or it cannot be read.
pub fn read_cover(path: &Path) -> Option<Cover> {
    let bytes = std::fs::read(path).ok()?;
    let cover = jackbird_tags::read(&bytes).ok()?.cover?;
    cover::decode(&cover.data)
}

/// What the iPod's databases keep of a song's audio.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SongAudio {
    /// Its file type.
    pub file_type: FileType,
    /// Its length in samples: without the delay and the padding when its gapless data is known.
    pub samples: u64,
    /// Its gapless data, when its file gives it: an MP3's LAME header, an AAC file's `iTunSMPB`
    /// or edit list.
    pub gapless: Option<Gapless>,
    /// Its length in milliseconds.
    pub length_ms: u32,
    /// Its bit rate, kbit/s.
    pub bitrate: u32,
    /// Its sample rate, Hz.
    pub sample_rate: u32,
    /// Whether its bit rate varies.
    pub vbr: bool,
}

/// An MP3's audio, from its MPEG frames; with its LAME header's delay and padding, its gapless
/// data as Music writes it when it takes that header as it is ([`mpeg::gapless`]).
fn mp3_audio(bytes: &[u8]) -> Result<SongAudio, String> {
    let audio = mpeg::audio(bytes).ok_or("no MPEG audio in it")?;
    let gapless = mpeg::gapless(bytes);
    Ok(SongAudio {
        file_type: FileType::Mp3,
        samples: gapless.map_or(audio.samples, |g| g.samples),
        gapless: gapless.map(|g| Gapless {
            delay: g.delay,
            drain: g.padding,
            resync: g.resync,
            heuristic: GAPLESS_FROM_THE_FILE,
        }),
        length_ms: audio.length_ms,
        bitrate: audio.bitrate,
        sample_rate: audio.first.sample_rate,
        vbr: audio.first.vbr.is_some(),
    })
}

/// An AAC file's audio, from its sound track: its frames without the priming and padding
/// (iTunes' `iTunSMPB`, else the edit list, else the whole track), with the priming and the
/// padding as its gapless data when the file says both (the resync 0: it is an MP3's number), the
/// length in milliseconds from
/// them, the bit rate its description gives (else its audio's bytes over its length), and a
/// constant bit rate, as Apple marks them. Apple Lossless is refused: no song on the owner's devices shows what Apple writes for
/// it.
pub fn aac_audio(bytes: &[u8]) -> Result<SongAudio, String> {
    let (boxes, _) = jackbird_mp4::top_level(bytes, bytes.len() as u64).map_err(|e| e.to_string())?;
    let content = |kind: &[u8; 4]| {
        boxes
            .iter()
            .find(|placed| placed.header.kind == *kind)
            .map(|placed| placed.content())
    };
    let moov = content(b"moov").ok_or("no moov")?;
    let moov = bytes
        .get(moov.start as usize..moov.end as usize)
        .ok_or("moov is cut short")?;
    let track = jackbird_mp4::audio_track(moov)
        .map_err(|e| e.to_string())?
        .ok_or("no sound track")?;
    match track.codec {
        jackbird_mp4::Codec::Aac => {}
        jackbird_mp4::Codec::Alac => return Err("Apple Lossless is not sent to an iPod yet".into()),
        _ => return Err("its audio is not AAC".into()),
    }
    if track.sample_rate == 0 || track.timescale == 0 {
        return Err("its length cannot be read".into());
    }
    let whole = track.duration * u64::from(track.sample_rate) / u64::from(track.timescale);
    let (samples, gapless) = match jackbird_mp4::trim(moov).map_err(|e| e.to_string())? {
        Some(jackbird_mp4::Trim {
            delay,
            frames: Some(frames),
        }) => {
            // The padding: what of the track is neither the priming nor the song.
            let gapless = whole
                .checked_sub(delay + frames)
                .zip(u32::try_from(delay).ok())
                .and_then(|(drain, delay)| {
                    Some(Gapless {
                        delay,
                        drain: u32::try_from(drain).ok()?,
                        resync: 0,
                        heuristic: GAPLESS_FROM_THE_FILE,
                    })
                });
            (frames, gapless)
        }
        Some(jackbird_mp4::Trim { delay, frames: None }) => (whole.saturating_sub(delay), None),
        None => (whole, None),
    };
    let length_ms = samples * 1000 / u64::from(track.sample_rate);
    let audio_bytes = content(b"mdat").map_or(0, |mdat| mdat.end - mdat.start);
    let bitrate = if track.avg_bitrate > 0 {
        (u64::from(track.avg_bitrate) + 500) / 1000
    } else {
        (audio_bytes * 8).checked_div(length_ms).unwrap_or(0)
    };
    Ok(SongAudio {
        file_type: FileType::Aac,
        samples,
        gapless,
        length_ms: u32::try_from(length_ms).map_err(|_| "too long")?,
        bitrate: u32::try_from(bitrate).map_err(|_| "its bit rate cannot be read")?,
        sample_rate: track.sample_rate,
        // Apple marks its AAC songs as of a constant bit rate (1465 of the nano's 1468, whatever
        // their esds says; `ipod-check`, 2026-11-28).
        vbr: false,
    })
}

/// A song's audio, by its format as the tag engine reads it: an MP3's, or an AAC file's.
pub fn song_audio(bytes: &[u8], format: jackbird_tags::Format) -> Result<SongAudio, String> {
    match format {
        jackbird_tags::Format::Mp3 => mp3_audio(bytes),
        jackbird_tags::Format::Mp4 => aac_audio(bytes),
        jackbird_tags::Format::Flac => Err("FLAC is not sent to an iPod".into()),
    }
}

/// A song of an MP3 or AAC file: its tags, its audio, its size, and when it was last changed
/// (with the local offset `offset_at` gives for that moment). Its place on the iPod, IDs and the
/// rest are set when it is added.
pub fn read_song(path: &Path, offset_at: &dyn Fn(i64) -> i32) -> Result<Song, Error> {
    let bytes = std::fs::read(path).map_err(io(path))?;
    let size = u32::try_from(bytes.len()).map_err(|_| err(format!("{}: larger than 4 GB", path.display())))?;
    let tags = jackbird_tags::read(&bytes).map_err(|e| err(format!("{}: {e}", path.display())))?;
    let audio = song_audio(&bytes, tags.format).map_err(|why| err(format!("{}: {why}", path.display())))?;
    if audio.samples == 0 {
        return Err(err(format!("{}: its length cannot be read", path.display())));
    }
    let modified = std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs() as i64);
    let f = &tags.fields;
    Ok(Song {
        title: some(&f.title).or_else(|| path.file_stem().map(|s| s.to_string_lossy().into_owned())),
        artist: some(&f.artist),
        album: some(&f.album),
        album_artist: some(&f.album_artist),
        genre: some(&f.genre).map(|g| genres::name(&g)),
        file_type: audio.file_type,
        size,
        length_ms: audio.length_ms,
        samples: audio.samples,
        gapless: audio.gapless,
        bitrate: audio.bitrate,
        sample_rate: audio.sample_rate,
        vbr: audio.vbr,
        track_number: number(&f.track),
        track_count: total(&f.track),
        disc_number: number(&f.disc),
        disc_count: total(&f.disc),
        year: number(&f.year),
        compilation: !matches!(f.compilation.trim(), "" | "0"),
        modified: Stamp {
            unix: modified,
            offset: offset_at(modified),
        },
        ..Song::default()
    })
}

impl Device {
    /// A free place for a new file: an existing `Fnn` folder under
    /// `iPod_Control/Music/`, and four random capital letters with `extension`.
    fn place(&self, extension: &str) -> Result<String, Error> {
        let music = self.root.join("iPod_Control").join("Music");
        let mut folders: Vec<String> = std::fs::read_dir(&music)
            .map_err(io(&music))?
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.len() == 3 && n.starts_with('F') && n[1..].chars().all(|c| c.is_ascii_digit()))
            .collect();
        folders.sort();
        if folders.is_empty() {
            return Err(err(format!("{} has no Fnn folder", music.display())));
        }
        // The places the databases already give songs (their files may be
        // missing, or not yet on a copy of the iPod): the library's, and the songs' own.
        let mut known: std::collections::HashSet<String> = self
            .ipod
            .rows
            .iter()
            .find(|r| r.file == "Locations.itdb")
            .and_then(|r| r.table("location"))
            .map(|t| {
                t.rows
                    .iter()
                    .filter_map(|row| match t.get(row, "location") {
                        library::Value::Text(p) => Some(p.to_ascii_uppercase()),
                        _ => None,
                    })
                    .collect()
            })
            .unwrap_or_default();
        known.extend(
            jackbird_ipod::itunesdb::songs(&self.ipod.tree)
                .into_iter()
                .map(|song| song.path.to_ascii_uppercase()),
        );
        loop {
            let r = random_u64();
            let folder = &folders[(r % folders.len() as u64) as usize];
            let name: String = (0..4)
                .map(|i| char::from(b'A' + ((r >> (16 + i * 8)) % 26) as u8))
                .collect();
            let place = format!("{folder}/{name}.{extension}");
            if !music.join(&place).exists()
                && !known.contains(&place.to_ascii_uppercase())
                && !self.copies.iter().any(|(_, p)| *p == place)
            {
                return Ok(place);
            }
        }
    }

    /// Adds a song (an MP3 or an AAC file) to the databases in memory, into the master playlist and
    /// `playlist` when one is named; the file is copied on [`Device::commit`].
    /// `now` is when it is added, with its local offset.
    /// With a `cover`, the song shows it: its album's image when another of
    /// its songs has one already (the album's songs share it), else a new image
    /// at every size the iPod shows.
    pub fn add(
        &mut self,
        file: &Path,
        song: Song,
        playlist: Option<&str>,
        now: Stamp,
        cover: Option<&Cover>,
    ) -> Result<Song, Error> {
        let path = self.place(song.file_type.extension())?;
        let song = Song {
            path: path.clone(),
            ..song
        };
        let mut added = match self.kind {
            Kind::Signed { .. } => add::add(&mut self.ipod, song, playlist, now, &mut random_u64).map_err(err)?,
            Kind::Plain { .. } => {
                jackbird_ipod::itunesdb::add(&mut self.ipod.tree, song, playlist, now, &mut random_u64).map_err(err)?
            }
        };
        self.copies.push((file.to_path_buf(), path));
        if let Some(cover) = cover.filter(|c| c.width > 0 && c.height > 0 && !self.formats.is_empty()) {
            let id = match artwork::album_image(&self.ipod, added.pid) {
                Some(id) if self.artwork.share(id) => id,
                _ => self.add_image(added.pid, cover)?,
            };
            artwork::set_image(&mut self.ipod, added.pid, id, cover.bytes);
            added.artwork_id = Some(id);
            self.artwork_changed = true;
        }
        Ok(added)
    }

    /// Scales a cover to every size, queues its pixels for the image files,
    /// and adds its image to the `ArtworkDB`.
    fn add_image(&mut self, song: i64, cover: &Cover) -> Result<u32, Error> {
        let dir = artwork_dir(&self.root);
        let mut thumbs = Vec::new();
        for format in self.formats.clone() {
            let (w, h) = artwork::fit(cover.width, cover.height, format.width.min(format.height));
            let rgb = artwork::scale(&cover.rgb, cover.width, cover.height, w, h);
            let slot = artwork::encode(&rgb, w, h, format.row_bytes(format.width), format.slot());
            let name = format.file();
            let on_disk = std::fs::metadata(dir.join(&name)).map_or(0, |m| m.len());
            let queued: u64 = self
                .appends
                .iter()
                .filter(|(f, _)| *f == name)
                .map(|(_, b)| b.len() as u64)
                .sum();
            let offset = u32::try_from(on_disk + queued).map_err(|_| err(format!("{name} is full")))?;
            thumbs.push(Thumb {
                format: format.id,
                file: format!(":{name}"),
                offset,
                size: slot.len() as u32,
                height: h,
                width: w,
                top: 0,
                left: 0,
            });
            self.appends.push((name, slot));
        }
        self.artwork
            .add(song, &thumbs)
            .ok_or_else(|| err("the ArtworkDB lacks its sections"))
    }

    /// Takes the song `pid` out of the databases in memory; its file is
    /// deleted on [`Device::commit`] (or not copied, if it was added in this
    /// same session).
    pub fn remove(&mut self, pid: i64) -> Result<jackbird_ipod::remove::Removed, Error> {
        let image = artwork::image_of(&self.ipod, pid);
        let removed = match self.kind {
            Kind::Signed { .. } => jackbird_ipod::remove::remove(&mut self.ipod, pid).map_err(err)?,
            Kind::Plain { .. } => jackbird_ipod::itunesdb::remove(&mut self.ipod.tree, pid).map_err(err)?,
        };
        if let Some(id) = image {
            let other = artwork::other_song_of(&self.ipod, id, pid);
            self.artwork.unshare(id, pid, other);
            self.artwork_changed = true;
        }
        if let Some(path) = &removed.path {
            let before = self.copies.len();
            self.copies.retain(|(_, p)| p != path);
            if self.copies.len() == before {
                self.removals.push(path.clone());
            }
        }
        Ok(removed)
    }

    /// Writes what [`Device::add`] added and [`Device::remove`] took out: see the module's documentation.
    /// Gives back the backups it kept.
    pub fn commit(&self) -> Result<Vec<PathBuf>, Error> {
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
            .and_then(|()| self.copy_and_swap(&targets, &backup, &backups.join("Music")));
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

    /// Makes the new databases in `staging` and checks them.
    fn stage(&self, staging: &Path) -> Result<(), Error> {
        let Kind::Signed { guid, extended, hash72 } = &self.kind else {
            return self.stage_plain(staging);
        };
        let itlp = staging.join("iTunes Library.itlp");
        std::fs::create_dir_all(&itlp).map_err(io(&itlp))?;
        let commands = library::post_process(extended, FILES[0].user_version).map_err(err)?;
        let failed = sqlite::write(&itlp, &self.ipod.rows, &commands).map_err(err)?;
        if self.artwork_changed {
            let bytes = self.artwork.write().map_err(|e| err(format!("ArtworkDB: {e}")))?;
            ArtworkDb::parse(&bytes).map_err(|e| err(format!("the new ArtworkDB: {e}")))?;
            write_synced(&staging.join("ArtworkDB"), &bytes)?;
        }
        if let Some(f) = failed.iter().find(|f| !f.is_duplicate_column()) {
            return Err(err(format!(
                "the library's post-process failed at {}: {}",
                f.name, f.error
            )));
        }
        let locations_path = itlp.join("Locations.itdb");
        let locations = std::fs::read(&locations_path).map_err(io(&locations_path))?;
        let book = match hash72 {
            Some(secret) => hash72::checksum_book(&locations, secret),
            None => hashab::checksum_book(&locations, &guid.0, &random_bytes()),
        };
        write_synced(&itlp.join("Locations.itdb.cbk"), &book)?;

        let inflated = self.ipod.tree.write().map_err(|e| err(format!("iTunesCDB: {e}")))?;
        let mut cdb = cdb::compress(&inflated, cdb::LEVEL).map_err(|e| err(format!("iTunesCDB: {e}")))?;
        let signed = match hash72 {
            Some(secret) => hash72::sign_database(&mut cdb, secret),
            None => hashab::sign_database(&mut cdb, &guid.0, &random_bytes()),
        };
        if !signed {
            return Err(err("the iTunesCDB is too short to sign"));
        }
        // Read back as the iPod will, before anything on it changes.
        let back = cdb::inflate(&cdb).map_err(|e| err(format!("the new iTunesCDB: {e}")))?;
        db::parse(&back).map_err(|e| err(format!("the new iTunesCDB: {e}")))?;
        let verified = match hash72 {
            Some(secret) => {
                hash72::verify_database(&cdb, secret) && hash72::verify_checksum_book(&book, &locations, secret)
            }
            None => hashab::verify_database(&cdb, &guid.0) && hashab::verify_checksum_book(&book, &locations, &guid.0),
        };
        if !verified {
            return Err(err("a new signature does not verify"));
        }
        write_synced(&staging.join("iTunesCDB"), &cdb)?;
        for f in &FILES {
            sync(&itlp.join(f.name))?;
        }
        Ok(())
    }

    /// The 5G's (and the `hash58` iPods'): the new `iTunesDB` (and `ArtworkDB`) in `staging`, each
    /// read back as the iPod will before anything on it changes. No library; the `iTunesDB` signed
    /// with `hash58` for the iPod's GUID, and that verified, when it was signed so.
    fn stage_plain(&self, staging: &Path) -> Result<(), Error> {
        let Kind::Plain { hash58: guid } = &self.kind else {
            return Err(err("not an iPod with an iTunesDB alone"));
        };
        std::fs::create_dir_all(staging).map_err(io(staging))?;
        if self.artwork_changed {
            let bytes = self.artwork.write().map_err(|e| err(format!("ArtworkDB: {e}")))?;
            ArtworkDb::parse(&bytes).map_err(|e| err(format!("the new ArtworkDB: {e}")))?;
            write_synced(&staging.join("ArtworkDB"), &bytes)?;
        }
        let mut bytes = self.ipod.tree.write().map_err(|e| err(format!("iTunesDB: {e}")))?;
        if let Some(guid) = guid {
            if !hash58::sign_database(&mut bytes, &guid.0) {
                return Err(err("the iTunesDB is too short to sign"));
            }
            if !hash58::verify_database(&bytes, &guid.0) {
                return Err(err("the new hash58 signature does not verify"));
            }
        }
        let back = db::parse(&bytes).map_err(|e| err(format!("the new iTunesDB: {e}")))?;
        let expected = if guid.is_some() { hash58::SCHEME } else { 0 };
        if back.checksum_scheme != expected {
            return Err(err("the new iTunesDB names another checksum"));
        }
        write_synced(&staging.join("iTunesDB"), &bytes)
    }

    /// Copies the MP3s, then swaps each staged database in; undoes all of it
    /// on any failure.
    fn copy_and_swap(
        &self,
        targets: &[(PathBuf, PathBuf)],
        backup: &dyn Fn(&Path) -> PathBuf,
        trash: &Path,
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
            for (from, to) in &self.copies {
                let to = music.join(to);
                if to.exists() {
                    return Err(err(format!("{} is already there", to.display())));
                }
                copied.push(to.clone());
                std::fs::copy(from, &to).map_err(io(&to))?;
                sync(&to)?;
            }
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

    #[test]
    fn numbers_of_tags() {
        assert_eq!(number("3/12"), 3);
        assert_eq!(total("3/12"), 12);
        assert_eq!(total("3"), 0);
        assert_eq!(number("1999-05-01"), 1999);
        assert_eq!(number(""), 0);
        assert_eq!(some("  "), None);
        assert_eq!(some(" a "), Some("a".into()));
    }
}
