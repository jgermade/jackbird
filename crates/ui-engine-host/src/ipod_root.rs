//! An iPod's Apple library as a root (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, P7 step
//! 7a): its songs as its database lists them (`jackbird-ipod-sync`'s `listing`), so the AAC ones
//! show too, as the desktop app's `src-tauri/src/ipod.rs` and `src/lib/sources/ipod.ts` give them
//! to the page. Never written as a folder: its `.meta/` is held here while the root is open, and
//! songs reach it and leave it only through the iPod's own sends and removals.
//!
//! - Walked: its songs, by their files' paths on its drive (`iPod_Control/Music/F00/ABCD.mp3`).
//! - Their tags read in bulk: all of them at once from the database, no cover; then the covers,
//!   each image made into a PNG once and kept among the app's (`covers`, the embedder's folder:
//!   one there already is not made again), named in batches (`covered`), as a folder's second pass
//!   does (the owner's rule, 2026-11-16: the information first, the pictures in the background).
//! - One inspected: from the database too (an iPod's files are not hashed: reading them all would
//!   take long over USB).

use crate::server_root::{unsafe_name, write_into};
use jackbird_api::CoverJson;
use jackbird_ipod_sync::listing::{self, Listing};
use jackbird_ui_engine::domain::ipod::ipod_cover_name;
use jackbird_ui_engine::domain::js::base64_encode;
use jackbird_ui_engine::domain::snapshot::Covered;
use jackbird_ui_engine::domain::types::{AudioProps, TrackMetadata};
use jackbird_ui_engine::library::{Effect, Inspection, Outcome, Scanned, WalkedFile};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::SystemTime;

/// How many images a batch of covers names: each takes a few milliseconds to make, so the rows
/// draw them as they come (the desktop app's `COVERS_BATCH`).
const COVERS_BATCH: usize = 16;

/// An iPod whose Apple library is a root, by its drive's mount point.
#[derive(Clone)]
pub struct OnIpod {
    inner: Arc<Inner>,
}

struct Inner {
    drive: PathBuf,
    /// The root's `.meta/`, as the engine last wrote it (none until it has).
    meta: Mutex<Option<String>>,
    /// Its songs as last read, and when its database had changed then.
    listing: Mutex<Option<(Option<SystemTime>, Arc<Listing>)>>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl OnIpod {
    /// The iPod mounted at `drive`.
    pub fn new(drive: &Path) -> OnIpod {
        OnIpod {
            inner: Arc::new(Inner {
                drive: drive.to_path_buf(),
                meta: Mutex::new(None),
                listing: Mutex::new(None),
            }),
        }
    }

    /// Its mount point.
    pub fn drive(&self) -> &Path {
        &self.inner.drive
    }

    /// When its database last changed (none when it cannot be told).
    fn changed(&self) -> Option<SystemTime> {
        ["iTunesCDB", "iTunesDB"].iter().find_map(|name| {
            let at = self.inner.drive.join("iPod_Control").join("iTunes").join(name);
            at.metadata().and_then(|found| found.modified()).ok()
        })
    }

    /// Its songs: read again when its database changed since (a send, a removal).
    pub fn listing(&self) -> Result<Arc<Listing>, String> {
        let changed = self.changed();
        let mut held = lock(&self.inner.listing);
        if let Some((when, listing)) = held.as_ref()
            && changed.is_some()
            && *when == changed
        {
            return Ok(Arc::clone(listing));
        }
        let listing = Arc::new(listing::list(&self.inner.drive).map_err(|error| error.0)?);
        *held = Some((changed, Arc::clone(&listing)));
        Ok(listing)
    }

    /// The name a cover of image `id` goes by among the app's: unique to this iPod.
    pub fn cover_name(&self, id: u32) -> String {
        ipod_cover_name(&self.inner.drive.to_string_lossy(), u64::from(id))
    }
}

/// A number as the library's fields hold it: `n`, `n/total`, or nothing for 0.
fn numbered(n: u32, total: u32) -> String {
    match (n, total) {
        (0, _) => String::new(),
        (n, 0) => n.to_string(),
        (n, total) => format!("{n}/{total}"),
    }
}

/// A song's fields as the library holds them, from the database (`cover` by reference).
fn metadata(track: &jackbird_ipod_sync::listing::Listed, cover: Option<String>) -> TrackMetadata {
    let t = &track.track;
    let text = |s: &Option<String>| s.clone().unwrap_or_default();
    TrackMetadata {
        title: text(&t.title),
        artist: text(&t.artist),
        album: text(&t.album),
        year: if t.year == 0 { String::new() } else { t.year.to_string() },
        genre: text(&t.genre),
        track_number: numbered(t.track_number, t.track_count),
        disc_number: numbered(t.disc_number, t.disc_count),
        album_artist: text(&t.album_artist),
        compilation: if t.compilation { "1".into() } else { String::new() },
        composer: text(&t.composer),
        bpm: if t.bpm == 0 { String::new() } else { t.bpm.to_string() },
        cover_data_url: cover,
        // Its database keeps no comment, lyrics or ids jackbird reads: they live in the file.
        ..TrackMetadata::default()
    }
}

/// A song's audio as its database keeps it: its length, bit rate and type; no sample rate there.
fn audio(track: &jackbird_ipod_sync::listing::Listed) -> Option<AudioProps> {
    let t = &track.track;
    (t.length_ms > 0).then(|| AudioProps {
        duration_ms: f64::from(t.length_ms),
        bitrate: f64::from(t.bitrate),
        sample_rate: 0.0,
        channels: 0.0,
        bits: 0.0,
        vbr: false,
        kind: t.file_type.clone().filter(|kind| !kind.trim().is_empty()),
    })
}

fn scanned(track: &jackbird_ipod_sync::listing::Listed, cover: Option<String>) -> Scanned {
    Scanned {
        path: track.path.clone(),
        size: f64::from(track.track.size),
        last_modified: 0.0,
        metadata: metadata(track, cover),
        audio: audio(track),
    }
}

fn read_only(path: &str) -> Outcome {
    Outcome::Failed {
        code: "readOnly".into(),
        message: format!("{path}: an iPod's songs change only by sending songs to it or taking them off"),
    }
}

fn failed(message: String) -> Outcome {
    Outcome::Failed {
        code: "ipod".into(),
        message,
    }
}

/// Makes image `id`'s cover, kept among the app's (`covers`), unless it is there: its reference,
/// or none when it cannot be made. Without a folder, the picture is handed over whole.
fn keep_cover(
    on: &OnIpod,
    images: &mut listing::Covers,
    id: u32,
    covers: Option<&Path>,
    whole: &mut Vec<CoverJson>,
) -> Option<String> {
    let name = on.cover_name(id);
    if unsafe_name(&name) {
        return None;
    }
    match covers {
        Some(folder) if folder.join(&name).is_file() => {}
        Some(folder) => write_into(folder, &name, &images.png(id)?),
        None => whole.push(CoverJson {
            name: name.clone(),
            data: base64_encode(&images.png(id)?),
        }),
    }
    Some(jackbird_api::cover_ref(&name))
}

/// An effect for the iPod's root, answered: each outcome handed to `give` with the covers that go
/// whole (a scan gives several, its last one `done`).
pub fn answer(on: &OnIpod, effect: Effect, covers: Option<&Path>, give: &mut dyn FnMut(Outcome, Vec<CoverJson>)) {
    let outcome = match effect {
        Effect::ReadMeta { .. } => Outcome::Meta {
            text: lock(&on.inner.meta).clone(),
            older: false,
        },
        Effect::WriteMeta { text, .. } => {
            *lock(&on.inner.meta) = Some(text);
            Outcome::Finished
        }
        Effect::Walk { .. } => match on.listing() {
            Ok(listing) => Outcome::Walked {
                files: listing
                    .songs
                    .iter()
                    .map(|song| WalkedFile {
                        path: song.path.clone(),
                        size: f64::from(song.track.size),
                        modified: 0.0,
                    })
                    .collect(),
            },
            Err(why) => failed(why),
        },
        Effect::MissingCovers { names, .. } => Outcome::Missing {
            names: names
                .into_iter()
                .filter(|name| covers.is_none_or(|folder| unsafe_name(name) || !folder.join(name).is_file()))
                .collect(),
        },
        Effect::ScanTags { paths, .. } => {
            scan(on, &paths, covers, give);
            return;
        }
        Effect::Inspect { path, .. } => match on.listing() {
            Ok(listing) => match listing.songs.iter().find(|song| song.path == path) {
                Some(song) => {
                    let mut whole = Vec::new();
                    let cover = song
                        .track
                        .artwork_id
                        .and_then(|id| keep_cover(on, &mut listing::Covers::open(on.drive()), id, covers, &mut whole));
                    let inspection = Inspection {
                        size: f64::from(song.track.size),
                        last_modified: Some(0.0),
                        full_checksum: String::new(),
                        audio_checksum: String::new(),
                        metadata: Some(metadata(song, cover)),
                        audio: audio(song),
                    };
                    give(Outcome::Inspected { inspection }, whole);
                    return;
                }
                None => Outcome::Failed {
                    code: "notFound".into(),
                    message: format!("{path} is not on the iPod"),
                },
            },
            Err(why) => failed(why),
        },
        Effect::Stat { path, .. } => match on.listing() {
            Ok(listing) => Outcome::Stat {
                found: listing.songs.iter().any(|song| song.path == path),
            },
            Err(why) => failed(why),
        },
        // No list of its own: its songs are walked.
        Effect::ListTracks { .. } => Outcome::Listed { tracks: None },
        Effect::ReadPlaylists { .. } => Outcome::Texts { texts: Vec::new() },
        Effect::Sums { .. } => Outcome::Sums {
            done: true,
            sums: Vec::new(),
            unread: Vec::new(),
        },
        // Nothing is ever deleted from its quarantine: it has none.
        Effect::Delete { .. } => return,
        Effect::SaveTags { path, .. }
        | Effect::Rename { from: path, .. }
        | Effect::Mkdir { path, .. }
        | Effect::Trash { path, .. }
        | Effect::WritePlaylist { path, .. }
        | Effect::DeletePlaylist { path, .. } => read_only(&path),
        // The host's or the embedder's, never asked here.
        _ => return,
    };
    give(outcome, Vec::new());
}

/// The tags of `paths`: every song's at once, no cover; then their covers, by reference, in
/// batches of [`COVERS_BATCH`] images, the last batch `done`.
fn scan(on: &OnIpod, paths: &[String], covers: Option<&Path>, give: &mut dyn FnMut(Outcome, Vec<CoverJson>)) {
    let listing = match on.listing() {
        Ok(listing) => listing,
        Err(why) => {
            give(failed(why), Vec::new());
            return;
        }
    };
    let by_path: HashMap<&str, &jackbird_ipod_sync::listing::Listed> =
        listing.songs.iter().map(|song| (song.path.as_str(), song)).collect();
    let wanted: Vec<_> = paths
        .iter()
        .filter_map(|path| by_path.get(path.as_str()).copied())
        .collect();
    let unread = paths
        .iter()
        .filter(|path| !by_path.contains_key(path.as_str()))
        .map(|path| jackbird_ui_engine::library::Unread {
            path: path.clone(),
            message: "not in the iPod's database".into(),
        })
        .collect();
    give(
        Outcome::Tags {
            done: false,
            tracks: wanted.iter().map(|song| scanned(song, None)).collect(),
            covered: Vec::new(),
            unread,
        },
        Vec::new(),
    );
    // Each image once, in the order of its songs, with the songs that show it.
    let mut images: Vec<(u32, Vec<String>)> = Vec::new();
    let mut at: HashMap<u32, usize> = HashMap::new();
    for song in &wanted {
        if let Some(id) = song.track.artwork_id {
            let index = *at.entry(id).or_insert_with(|| {
                images.push((id, Vec::new()));
                images.len() - 1
            });
            images[index].1.push(song.path.clone());
        }
    }
    let mut files = listing::Covers::open(on.drive());
    for (number, group) in images.chunks(COVERS_BATCH).enumerate() {
        let mut covered = Vec::new();
        let mut whole = Vec::new();
        for (id, songs) in group {
            if let Some(cover) = keep_cover(on, &mut files, *id, covers, &mut whole) {
                covered.extend(songs.iter().map(|path| Covered {
                    path: path.clone(),
                    cover: cover.clone(),
                }));
            }
        }
        let done = (number + 1) * COVERS_BATCH >= images.len();
        give(
            Outcome::Tags {
                done,
                tracks: Vec::new(),
                covered,
                unread: Vec::new(),
            },
            whole,
        );
    }
    if images.is_empty() {
        give(
            Outcome::Tags {
                done: true,
                tracks: Vec::new(),
                covered: Vec::new(),
                unread: Vec::new(),
            },
            Vec::new(),
        );
    }
}
