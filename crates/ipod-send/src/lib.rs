//! Sending to an iPod with no I/O: what the desktop app (`jackbird-ipod-sync`, which reads and
//! writes the drive) and the web (`jackbird-ipod-wasm`, through the browser's file handles) share.
//! B1 of `RECORD/2026-12-23.ipod-web-writing.WIP.md`.
//!
//! - [`song::song_of`] makes a [`Song`] of a file's bytes, and [`song::cover_of`] its cover.
//! - [`open`] reads an iPod from what the caller read of its drive ([`Drive`]): its databases, its
//!   `SysInfo` and `SysInfoExtended`, its folders' names, its image files' sizes; and its SQLite
//!   library, through a function the caller gives (the desktop's `rusqlite`, the web's SQLite).
//! - [`Device::add`] and [`Device::remove`] change its databases in memory, and note the files
//!   to copy, to append to and to delete.
//! - [`Device::stage`] makes the new databases ([`Staged`]): the `iTunesCDB` or `iTunesDB`
//!   signed and read back, the `ArtworkDB`, and the library's rows and post-process for the caller
//!   to write; [`Device::checksum_book`] signs the `Locations.itdb` the caller wrote.
//!
//! The random numbers (pids, file names, signatures) come from a function the caller gives: the
//! system's on the desktop, `crypto.getRandomValues` in the web.

pub mod cover;
pub mod genres;
pub mod json;
pub mod song;
pub mod wire;

use std::collections::{BTreeMap, HashSet};

use jackbird_ipod::add::{self, Ipod};
use jackbird_ipod::artwork::{self, ArtworkDb, Format, Thumb};
use jackbird_ipod::device::{Checksum, Guid, find_guid};
use jackbird_ipod::library::{self, Command, Rows, schema::FILES};
use jackbird_ipod::song::{Song, Stamp};
use jackbird_ipod::{cdb, chunk, db, hash58, hash72, hashab, sysinfo};

pub use song::SongAudio;

/// Why the iPod could not be read or written: what failed, in words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error(pub String);

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

/// An [`Error`] of `what`.
pub fn err(what: impl std::fmt::Display) -> Error {
    Error(what.to_string())
}

/// What [`open`] says when the iPod lacks its `SysInfoExtended`, as a reason the apps tell apart.
pub const NO_SYSINFO: &str = "no SysInfoExtended on the iPod yet";

/// `N` random bytes, eight from each call of `random`.
fn random_bytes<const N: usize>(random: &mut dyn FnMut() -> u64) -> [u8; N] {
    let mut bytes = [0u8; N];
    for chunk in bytes.chunks_mut(8) {
        let r = random().to_le_bytes();
        chunk.copy_from_slice(&r[..chunk.len()]);
    }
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

/// What [`open`] reads of a mounted iPod, as the caller read it from the drive. Paths are under
/// `iPod_Control/`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Drive {
    /// `Device/SysInfo`, when it has one.
    pub sysinfo: Option<String>,
    /// `Device/SysInfoExtended`, when it has one.
    pub extended: Option<String>,
    /// `iTunes/iTunesCDB`, when it has one.
    pub cdb: Option<Vec<u8>>,
    /// `iTunes/iTunesDB`, when it has one.
    pub db: Option<Vec<u8>>,
    /// `Artwork/ArtworkDB`, when it has one.
    pub artwork: Option<Vec<u8>>,
    /// The sizes of the files in `Artwork/` (its `.ithmb`), by name.
    pub images: BTreeMap<String, u64>,
    /// The folders in `Music/` (`F00`…) and the names of the files in each.
    pub music: BTreeMap<String, Vec<String>>,
}

/// The FireWire GUID an iPod's `SysInfoExtended` names, else its `SysInfo`'s `FirewireGuid`.
pub fn guid_of(sysinfo: Option<&str>, extended: Option<&str>) -> Option<Guid> {
    let extended = extended.map(sysinfo::extended_values).unwrap_or_default();
    let plain = sysinfo.map(sysinfo::parse_sysinfo).unwrap_or_default();
    find_guid(&extended, &plain, None).map(|(guid, _)| guid)
}

/// Whether jackbird may write an `iTunesDB` that names checksum `scheme`, and with which `hash58`
/// GUID: none for no checksum; for `hash58`, the GUID `SysInfoExtended` or `SysInfo` names, only
/// when the database's present signature verifies with it (so a wrong key refuses before anything
/// changes). `hash72` and the rest are refused.
pub fn plain_signing(
    sysinfo: Option<&str>,
    extended: Option<&str>,
    raw: &[u8],
    scheme: u16,
) -> Result<Option<Guid>, Error> {
    match scheme {
        0 => Ok(None),
        hash58::SCHEME => {
            let guid = guid_of(sysinfo, extended).ok_or_else(|| {
                err(format!(
                    "the iTunesDB is signed with hash58, and the iPod names no GUID on its disk: {NO_SYSINFO} (the app reads it over USB, as `ipod-info --save-sysinfo` does)"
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

/// Whether jackbird can write to an iPod with these files (each `None` when the drive lacks it): a
/// nano 5G, 6G or 7G (an `iTunesCDB` signed with `hash72` or `hashAB`) whose `SysInfoExtended` is
/// on its disk, or an iPod with an `iTunesDB` laid out as the 5G's that names no checksum (the
/// iPod video 5G) or `hash58` verified for its GUID (the classic, the nano 3G/4G). Its error is
/// the reason, in words; [`NO_SYSINFO`] when all it lacks is its `SysInfoExtended`.
pub fn writable(
    cdb: Option<&[u8]>,
    db: Option<&[u8]>,
    sysinfo: Option<&str>,
    extended: Option<&str>,
) -> Result<(), String> {
    let only = "jackbird writes only to an iPod nano 5G, 6G or 7G, an iPod video 5G, or an iPod classic or nano 3G/4G";
    let Some(raw) = cdb else {
        let raw = db.ok_or_else(|| only.to_string())?;
        let database = db::parse(raw).map_err(|e| e.to_string())?;
        plain_signing(sysinfo, extended, raw, database.checksum_scheme).map_err(|e| format!("{only}: {}", e.0))?;
        let tree = chunk::parse(raw).map_err(|e| e.to_string())?;
        if !jackbird_ipod::itunesdb::is_plain_database(&tree) {
            return Err(format!("{only}: this one's iTunesDB is laid out otherwise"));
        }
        return Ok(());
    };
    let data = cdb::inflate(raw).map_err(|e| e.to_string())?;
    let database = db::parse(&data).map_err(|e| e.to_string())?;
    // The nano 5G's Music names hash58 in the header, and signs with hash72.
    if Checksum::from_scheme(database.checksum_scheme) != Some(Checksum::HashAb)
        && hash72::Secret::from_database(raw).is_none()
    {
        return Err("jackbird writes only to an iPod nano 5G (hash72), 6G or 7G (hashAB)".into());
    }
    let text = extended.ok_or_else(|| NO_SYSINFO.to_string())?;
    if sysinfo::extended_values(text).is_empty() {
        return Err("its SysInfoExtended is empty".into());
    }
    Ok(())
}

/// Whether the library's post-process went as Apple's does: every command that failed failed
/// only because the column it adds is there already (SQLite's message starts "duplicate column
/// name", as its own `sqlite3_errmsg` gives it), as Apple's commands do on Apple's own schema.
/// Each failure is a command's name and SQLite's message.
pub fn post_process_failure(failed: &[(String, String)]) -> Result<(), Error> {
    match failed
        .iter()
        .find(|(_, error)| !error.starts_with("duplicate column name"))
    {
        Some((name, error)) => Err(err(format!("the library's post-process failed at {name}: {error}"))),
        None => Ok(()),
    }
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

/// An iPod, its databases in memory, and what changing them asks of its drive. `S` is how the
/// caller names a song's file to copy (a path on the desktop, an index in the web).
pub struct Device<S> {
    /// How it keeps its databases.
    pub kind: Kind,
    /// Its databases.
    pub ipod: Ipod,
    /// Files to copy onto it: from, and to (under `iPod_Control/Music/`).
    pub copies: Vec<(S, String)>,
    /// Files to delete from it (under `iPod_Control/Music/`).
    pub removals: Vec<String>,
    /// Its `ArtworkDB` (an empty one when it has none yet).
    pub artwork: ArtworkDb,
    /// The cover sizes it shows (its `SysInfoExtended`'s `AlbumArt2` or `AlbumArt`; the 5G's,
    /// those its `ArtworkDB` already holds).
    pub formats: Vec<Format>,
    /// Pixels to append to its image files: the file (under `iPod_Control/Artwork/`) and the
    /// bytes, in order.
    pub appends: Vec<(String, Vec<u8>)>,
    /// Whether the `ArtworkDB` changed.
    pub artwork_changed: bool,
    /// The sizes of its image files before this write.
    images: BTreeMap<String, u64>,
    /// Its `Music/Fnn` folders, sorted.
    folders: Vec<String>,
    /// The places under `Music/` already taken, in capitals: the files there, and the places its
    /// databases give songs (their files may be missing, or not yet on a copy of the iPod).
    taken: HashSet<String>,
}

/// Reads an iPod from `drive`: a nano 5G, 6G or 7G (an `iTunesCDB` signed with `hash72` or for
/// its GUID with `hashAB`; its library read by `library`), or an iPod with an `iTunesDB` alone
/// ([`plain_signing`], laid out as the 5G's).
pub fn open<S>(drive: Drive, library: &mut dyn FnMut() -> Result<Vec<Rows>, String>) -> Result<Device<S>, Error> {
    let (kind, ipod) = match &drive.cdb {
        Some(raw) => open_signed(&drive, raw, library)?,
        None => open_plain(&drive)?,
    };
    let artwork = match &drive.artwork {
        Some(bytes) => ArtworkDb::parse(bytes).map_err(|e| err(format!("ArtworkDB: {e}")))?,
        None => ArtworkDb::empty(),
    };
    let formats = match &kind {
        Kind::Signed { extended, .. } => artwork::album_art_formats(extended),
        Kind::Plain { .. } => artwork::formats_in(&artwork),
    };
    let mut folders: Vec<String> = drive
        .music
        .keys()
        .filter(|n| n.len() == 3 && n.starts_with('F') && n[1..].chars().all(|c| c.is_ascii_digit()))
        .cloned()
        .collect();
    folders.sort();
    let mut taken: HashSet<String> = drive
        .music
        .iter()
        .flat_map(|(folder, files)| files.iter().map(move |f| format!("{folder}/{f}").to_ascii_uppercase()))
        .collect();
    taken.extend(known_places(&ipod));
    Ok(Device {
        kind,
        ipod,
        copies: Vec::new(),
        removals: Vec::new(),
        artwork,
        formats,
        appends: Vec::new(),
        artwork_changed: false,
        images: drive.images,
        folders,
        taken,
    })
}

/// The places the databases give songs, in capitals: the library's, and the songs' own.
fn known_places(ipod: &Ipod) -> Vec<String> {
    let mut places: Vec<String> = ipod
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
    places.extend(
        jackbird_ipod::itunesdb::songs(&ipod.tree)
            .into_iter()
            .map(|song| song.path.to_ascii_uppercase()),
    );
    places
}

fn open_signed(
    drive: &Drive,
    raw: &[u8],
    library: &mut dyn FnMut() -> Result<Vec<Rows>, String>,
) -> Result<(Kind, Ipod), Error> {
    let extended = drive.extended.clone().ok_or_else(|| {
        err(format!(
            "iPod_Control/Device/SysInfoExtended: {NO_SYSINFO} (run `ipod-info --save-sysinfo` with the iPod plugged in first)"
        ))
    })?;
    let values = sysinfo::extended_values(&extended);
    let (guid, _) =
        find_guid(&values, &Default::default(), None).ok_or_else(|| err("SysInfoExtended names no GUID"))?;
    // hashAB for its GUID (the nano 6G, 7G), else a hash72 signature of its own bytes (the 5G).
    let hash72 = if hashab::verify_database(raw, &guid.0) {
        None
    } else {
        Some(hash72::Secret::from_database(raw).ok_or_else(|| {
            err("the iTunesCDB on the iPod is not signed for its GUID, nor with hash72; jackbird leaves it alone")
        })?)
    };
    let inflated = cdb::inflate(raw).map_err(|e| err(format!("iTunesCDB: {e}")))?;
    let tree = chunk::parse(&inflated).map_err(|e| err(format!("iTunesCDB: {e}")))?;
    let mut rows = library().map_err(err)?;
    if rows.len() != FILES.len() {
        return Err(err("the iPod's iTunes Library.itlp lacks some of its files"));
    }
    for r in &mut rows {
        if r.file == "Library.itdb" {
            library::strip_post_processed(r);
        }
    }
    Ok((Kind::Signed { guid, extended, hash72 }, Ipod { tree, rows }))
}

/// An iPod with an `iTunesDB` alone: it must name no checksum, or `hash58` signed for its GUID
/// ([`plain_signing`]), and be laid out as the 5G's ([`jackbird_ipod::itunesdb::is_plain_database`]).
fn open_plain(drive: &Drive) -> Result<(Kind, Ipod), Error> {
    let raw = drive
        .db
        .as_deref()
        .ok_or_else(|| err("the iPod has no iTunesCDB or iTunesDB"))?;
    let scheme = db::parse(raw)
        .map_err(|e| err(format!("iTunesDB: {e}")))?
        .checksum_scheme;
    let hash58 = plain_signing(drive.sysinfo.as_deref(), drive.extended.as_deref(), raw, scheme)?;
    let tree = chunk::parse(raw).map_err(|e| err(format!("iTunesDB: {e}")))?;
    if !jackbird_ipod::itunesdb::is_plain_database(&tree) {
        return Err(err(
            "the iTunesDB is not laid out as an iPod video 5G's: jackbird leaves it alone",
        ));
    }
    Ok((Kind::Plain { hash58 }, Ipod { tree, rows: Vec::new() }))
}

/// The new databases, made by [`Device::stage`], for the caller to write.
pub struct Staged<'a> {
    /// The database's file under `iPod_Control/iTunes/` (`iTunesCDB` or `iTunesDB`) and its
    /// bytes, signed and read back.
    pub database: (&'static str, Vec<u8>),
    /// The new `ArtworkDB`, when it changed.
    pub artwork: Option<Vec<u8>>,
    /// The nanos' library, for the caller to write ([`Device::checksum_book`] then signs its
    /// `Locations.itdb`).
    pub library: Option<Library<'a>>,
}

/// The SQLite library to write: its five files' rows, then its post-process.
pub struct Library<'a> {
    /// The rows of each file ([`FILES`]).
    pub rows: &'a [Rows],
    /// The post-process its `SysInfoExtended` gives, run across the five files.
    pub commands: Vec<Command>,
}

impl<S> Device<S> {
    /// A free place for a new file: an `Fnn` folder under `iPod_Control/Music/`, and four random
    /// capital letters with `extension`.
    fn place(&self, extension: &str, random: &mut dyn FnMut() -> u64) -> Result<String, Error> {
        if self.folders.is_empty() {
            return Err(err("iPod_Control/Music has no Fnn folder"));
        }
        loop {
            let r = random();
            let folder = &self.folders[(r % self.folders.len() as u64) as usize];
            let name: String = (0..4)
                .map(|i| char::from(b'A' + ((r >> (16 + i * 8)) % 26) as u8))
                .collect();
            let place = format!("{folder}/{name}.{extension}");
            if !self.taken.contains(&place.to_ascii_uppercase()) && !self.copies.iter().any(|(_, p)| *p == place) {
                return Ok(place);
            }
        }
    }

    /// Adds a song (an MP3 or an AAC file, named `file` by the caller) to the databases in memory,
    /// into the master playlist and `playlist` when one is named; the file is to be copied to the
    /// place the song is given. `now` is when it is added, with its local offset. With a `cover`,
    /// the song shows it: its album's image when another of its songs has one already (the
    /// album's songs share it), else a new image at every size the iPod shows.
    pub fn add(
        &mut self,
        file: S,
        song: Song,
        playlist: Option<&str>,
        now: Stamp,
        cover: Option<&Cover>,
        random: &mut dyn FnMut() -> u64,
    ) -> Result<Song, Error> {
        let path = self.place(song.file_type.extension(), &mut *random)?;
        let song = Song {
            path: path.clone(),
            ..song
        };
        let mut added = match self.kind {
            Kind::Signed { .. } => add::add(&mut self.ipod, song, playlist, now, random).map_err(err)?,
            Kind::Plain { .. } => {
                jackbird_ipod::itunesdb::add(&mut self.ipod.tree, song, playlist, now, random).map_err(err)?
            }
        };
        self.copies.push((file, path));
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
        let mut thumbs = Vec::new();
        for format in self.formats.clone() {
            let (w, h) = artwork::fit(cover.width, cover.height, format.width.min(format.height));
            let rgb = artwork::scale(&cover.rgb, cover.width, cover.height, w, h);
            let slot = artwork::encode(&rgb, w, h, format.row_bytes(format.width), format.slot());
            let name = format.file();
            let on_disk = self.images.get(&name).copied().unwrap_or(0);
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

    /// Takes the song `pid` out of the databases in memory; its file is to be deleted (or not
    /// copied, if it was added in this same session).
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

    /// The new databases, each read back as the iPod will before anything on it changes: the
    /// nanos' `iTunesCDB` compressed and signed (`hash72` or `hashAB`), and their library to
    /// write; the others' `iTunesDB`, signed with `hash58` for the iPod's GUID when it was signed
    /// so; the `ArtworkDB` when it changed.
    pub fn stage(&self, random: &mut dyn FnMut() -> u64) -> Result<Staged<'_>, Error> {
        let artwork = if self.artwork_changed {
            let bytes = self.artwork.write().map_err(|e| err(format!("ArtworkDB: {e}")))?;
            ArtworkDb::parse(&bytes).map_err(|e| err(format!("the new ArtworkDB: {e}")))?;
            Some(bytes)
        } else {
            None
        };
        match &self.kind {
            Kind::Signed { guid, extended, hash72 } => {
                let commands = library::post_process(extended, FILES[0].user_version).map_err(err)?;
                let inflated = self.ipod.tree.write().map_err(|e| err(format!("iTunesCDB: {e}")))?;
                let mut cdb = cdb::compress(&inflated, cdb::LEVEL).map_err(|e| err(format!("iTunesCDB: {e}")))?;
                let signed = match hash72 {
                    Some(secret) => hash72::sign_database(&mut cdb, secret),
                    None => hashab::sign_database(&mut cdb, &guid.0, &random_bytes(random)),
                };
                if !signed {
                    return Err(err("the iTunesCDB is too short to sign"));
                }
                // Read back as the iPod will, before anything on it changes.
                let back = cdb::inflate(&cdb).map_err(|e| err(format!("the new iTunesCDB: {e}")))?;
                db::parse(&back).map_err(|e| err(format!("the new iTunesCDB: {e}")))?;
                let verified = match hash72 {
                    Some(secret) => hash72::verify_database(&cdb, secret),
                    None => hashab::verify_database(&cdb, &guid.0),
                };
                if !verified {
                    return Err(err("a new signature does not verify"));
                }
                Ok(Staged {
                    database: ("iTunesCDB", cdb),
                    artwork,
                    library: Some(Library {
                        rows: &self.ipod.rows,
                        commands,
                    }),
                })
            }
            Kind::Plain { hash58: guid } => {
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
                Ok(Staged {
                    database: ("iTunesDB", bytes),
                    artwork,
                    library: None,
                })
            }
        }
    }

    /// `Locations.itdb.cbk` for the `Locations.itdb` the caller wrote from [`Staged::library`],
    /// signed as the `iTunesCDB` is and verified. An error for an iPod with no library.
    pub fn checksum_book(&self, locations: &[u8], random: &mut dyn FnMut() -> u64) -> Result<Vec<u8>, Error> {
        let Kind::Signed { guid, hash72, .. } = &self.kind else {
            return Err(err("this iPod has no library to sign"));
        };
        let (book, verified) = match hash72 {
            Some(secret) => {
                let book = hash72::checksum_book(locations, secret);
                let ok = hash72::verify_checksum_book(&book, locations, secret);
                (book, ok)
            }
            None => {
                let book = hashab::checksum_book(locations, &guid.0, &random_bytes(random));
                let ok = hashab::verify_checksum_book(&book, locations, &guid.0);
                (book, ok)
            }
        };
        if !verified {
            return Err(err("a new signature does not verify"));
        }
        Ok(book)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_column_added_twice_is_the_only_failure_the_post_process_may_have() {
        let duplicate = (
            "AddAlbumArtistOrder".to_string(),
            "duplicate column name: artist_order".to_string(),
        );
        assert_eq!(post_process_failure(&[]), Ok(()));
        assert_eq!(post_process_failure(std::slice::from_ref(&duplicate)), Ok(()));
        let other = ("InsertAlbumArtistOrder".to_string(), "no such table: album".to_string());
        assert_eq!(
            post_process_failure(&[duplicate, other]).unwrap_err().0,
            "the library's post-process failed at InsertAlbumArtistOrder: no such table: album"
        );
    }

    #[test]
    fn random_bytes_take_eight_a_call() {
        let mut n = 0u64;
        let mut counter = || {
            n += 1;
            n
        };
        let bytes: [u8; 23] = random_bytes(&mut counter);
        assert_eq!(bytes[..8], 1u64.to_le_bytes());
        assert_eq!(bytes[8..16], 2u64.to_le_bytes());
        assert_eq!(bytes[16..], 3u64.to_le_bytes()[..7]);
    }

    #[test]
    fn an_itunesdb_is_written_unsigned_or_with_a_hash58_that_verifies_for_the_guid_it_names() {
        let guid = [0x00, 0x0A, 0x27, 0x00, 0x13, 0x9B, 0x5E, 0x1F];
        let mut raw: Vec<u8> = (0..0x200u32).map(|i| (i * 13) as u8).collect();
        // No checksum: nothing to sign with, whatever the disk says.
        assert_eq!(plain_signing(None, None, &raw, 0).unwrap(), None);
        // hash58 with no GUID: refused, with the reason the desktop app offers to read
        // SysInfoExtended over USB for.
        assert!(hash58::sign_database(&mut raw, &guid));
        let reason = plain_signing(None, None, &raw, 1).unwrap_err().0;
        assert!(reason.contains("no GUID") && reason.contains(NO_SYSINFO));
        // With SysInfo's GUID, and the signature its own: that GUID.
        let sysinfo = "ModelNumStr: xB150\nFirewireGuid: 0x000A2700139B5E1F\n";
        assert_eq!(plain_signing(Some(sysinfo), None, &raw, 1).unwrap(), Some(Guid(guid)));
        // A signature that does not verify (another GUID's, or the database changed): refused.
        let other = "FirewireGuid: 0x000A2700139B5E1E\n";
        assert!(
            plain_signing(Some(other), None, &raw, 1)
                .unwrap_err()
                .0
                .contains("does not verify")
        );
        // hash72, and schemes not known: refused.
        assert!(plain_signing(None, None, &raw, 2).unwrap_err().0.contains("hash72"));
        assert!(plain_signing(None, None, &raw, 9).is_err());
    }
}
