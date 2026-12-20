//! The iPod in the Flutter app (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, P7 step 7), as
//! the page's desktop app has it (`src/lib/ipod.ts`, `src-tauri/src/ipod.rs`): on a computer only,
//! where an iPod is a drive the system mounts. The iPods plugged in, the mount points (cheap, for
//! watching what is plugged in), and one opened as a tab, its Apple library answered from its
//! database by the host (`jackbird_ui_engine_host::ipod_root`). On a phone there is none.

use flutter_rust_bridge::frb;

/// An iPod mounted on this computer.
pub struct IpodFound {
    /// Its mount point: its tab's drive once opened.
    pub path: String,
    /// Its name (its master playlist's, else its volume's).
    pub name: String,
    /// Whether jackbird can send songs to it.
    pub writable: bool,
    /// Why not, when it cannot (in English).
    pub reason: Option<String>,
    /// Whether all it lacks is its SysInfoExtended, read over USB as it is opened.
    pub needs_sysinfo: bool,
    /// Whether Rockbox is on its drive (a `.rockbox` folder).
    pub rockbox: bool,
    /// The library songs sent to it go to (the page's `sendLibraryOf`): `rockbox` when its tab
    /// last showed Rockbox's and Rockbox is on its drive, else `apple` when jackbird can write
    /// that; "" for none.
    pub sends_to: String,
}

/// Where songs sent to Rockbox's library go (`domain/ipod.rs`'s `RockboxLayout`): a root folder of
/// the drive and a pattern, and a pair for the compilations (blank, everyone's).
pub struct IpodLayout {
    pub root: String,
    pub pattern: String,
    pub compilation_root: String,
    pub compilation_pattern: String,
}

/// A send to an iPod, as its dialog shows it (the page's `IpodDialog`, worked out by
/// `domain/ipod.rs`): the library it goes to, the songs it takes, how many stay out.
pub struct IpodSendPlan {
    /// To Rockbox's library (its folders), not Apple's database.
    pub rockbox: bool,
    /// The songs it takes, in the selection's order.
    pub songs: Vec<IpodSong>,
    /// The songs of the selection that cannot go to that library.
    pub skipped: u32,
}

/// A song a send takes.
pub struct IpodSong {
    /// Its track's id in its tab.
    pub track: String,
    /// Its path in its folder.
    pub path: String,
    /// Its title (its file's name without one).
    pub title: String,
    /// It looks like a song the iPod has already: left out unless kept.
    pub duplicate: bool,
    /// Its tags mark it as part of a compilation (the compilations' root and pattern then show).
    pub compilation: bool,
    /// Where it goes in Rockbox's library, from the drive's root ("" for Apple's).
    pub place: String,
    /// The root folder it would go in is none of Rockbox's: nothing is sent until it is mended.
    pub refused: bool,
}

/// What a send did.
pub struct IpodSent {
    /// The songs sent.
    pub count: u32,
    /// Those that went with their cover (Apple's library).
    pub covers: u32,
    /// They went to Rockbox's library.
    pub rockbox: bool,
}

/// What an iPod's tab shows of it, at its foot and in its sheet (`ipod-foot.html`,
/// `ipod-sheet.html`): what it says of itself and of its drive (asked once, `again` after songs
/// are sent or taken off), and its songs as the tab holds them, counted by `domain/ipod.rs`.
pub struct IpodShown {
    /// Its drive's mount point.
    pub drive: String,
    /// Its model, as `ipod.model.<model>` names it (`nano7`, `nano67`, `nano5`, `hash58`,
    /// `older`, `unknown`).
    pub model: String,
    /// Its songs, albums and artists, as the tab holds them.
    pub songs: u32,
    pub albums: u32,
    pub artists: u32,
    /// Its music's bytes.
    pub music: f64,
    /// Its drive's space, where the system told it.
    pub space: Option<IpodSpace>,
    /// What it says of itself, where it does.
    pub firmware: Option<String>,
    pub serial: Option<String>,
    pub model_number: Option<String>,
    /// Rockbox's version when Rockbox is installed ("" where it names none); none without.
    pub rockbox: Option<String>,
    /// Whether jackbird can send songs to it, as a catalogue's key: `ipod.sheet.writable`,
    /// `ipod.sheet.needsSysinfo` or `sources.ipodReadOnly`.
    pub writing: String,
}

/// An iPod's drive's space: its size, what is used and free, and what fills it, part by part.
pub struct IpodSpace {
    pub total: f64,
    pub used: f64,
    pub free: f64,
    /// In the bar's order, those of 0 bytes left out.
    pub parts: Vec<IpodPart>,
}

/// A part of an iPod's used space: its kind (`music`, `covers`, `photos`, `rockbox`, `other`, as
/// `ipod.content.<kind>` names it) and its bytes.
pub struct IpodPart {
    pub kind: String,
    pub bytes: f64,
}

/// Whether this device can reach an iPod: a computer, not a phone.
#[frb(sync)]
pub fn ipods_here() -> bool {
    cfg!(not(target_os = "android"))
}

#[cfg(not(target_os = "android"))]
mod here {
    use super::IpodFound;
    use crate::api::library::bridge;
    use jackbird_ipod_sync::listing::{self, Found};
    use jackbird_ui_engine::library::Intent;
    use std::path::{Path, PathBuf};
    use std::sync::Arc;

    pub(super) fn found(found: Found) -> IpodFound {
        let reason = found.writable.err();
        let rockbox = found.root.join(".rockbox").is_dir();
        let library = if rockbox && shows_rockbox(&found.root) {
            "rockbox"
        } else if reason.is_none() {
            "apple"
        } else {
            ""
        };
        IpodFound {
            path: found.root.to_string_lossy().into_owned(),
            name: found.name,
            writable: reason.is_none(),
            needs_sysinfo: reason.as_deref().is_some_and(|why| why.contains(listing::NO_SYSINFO)),
            rockbox,
            sends_to: library.into(),
            reason,
        }
    }

    /// Tells the engine which open iPods' tabs can take songs dropped or copied on them (staged,
    /// then sent to Apple's library): those whose iPod jackbird can write.
    pub(super) fn tell_writable(plugged: &[IpodFound]) {
        let Ok(bridge) = bridge() else { return };
        let tabs: Vec<(String, PathBuf)> = crate::api::library::held(&bridge.ipods)
            .iter()
            .map(|(id, drive)| (id.clone(), drive.clone()))
            .collect();
        for (root, drive) in tabs {
            let writable = plugged.iter().any(|one| one.writable && Path::new(&one.path) == drive);
            bridge.tell(Intent::IpodWritable { root, writable });
        }
    }

    /// `path` if it is a mounted iPod's root (one holding an `iPod_Control/iTunes` folder): what
    /// it is found as. Refused otherwise, so that nothing here touches another drive.
    pub(super) fn ipod_at(path: &str) -> Result<Found, String> {
        listing::find_in([PathBuf::from(path)])
            .pop()
            .ok_or_else(|| format!("{path:?} is not an iPod"))
    }

    /// What the system and the iPod's files said of an iPod, by its drive: asked once (a drive's
    /// size and its covers' and Rockbox's folders' bytes take a moment over USB).
    pub(super) struct Told {
        info: listing::Info,
        writable: Result<(), String>,
    }

    fn told() -> std::sync::MutexGuard<'static, std::collections::HashMap<PathBuf, Arc<Told>>> {
        static TOLD: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<PathBuf, Arc<Told>>>> =
            std::sync::OnceLock::new();
        TOLD.get_or_init(Default::default)
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The drive of an iPod's tab.
    pub(super) fn drive_of(root: &str) -> Result<PathBuf, String> {
        let bridge = bridge()?;
        crate::api::library::held(&bridge.ipods)
            .get(root)
            .cloned()
            .ok_or_else(|| format!("{root:?} is no iPod's tab"))
    }

    pub(super) fn shown(root: &str, again: bool) -> Result<super::IpodShown, String> {
        use jackbird_ui_engine::domain::ipod::{
            ContentKind, IpodContent, ModelClues, ipod_model, ipod_usage, library_counts, usage_parts,
        };
        let drive = drive_of(root)?;
        let cached = if again { None } else { told().get(&drive).cloned() };
        let told_now = match cached {
            Some(told) => told,
            None => {
                let fresh = Arc::new(Told {
                    info: listing::info(&drive),
                    writable: listing::writable(&drive),
                });
                told().insert(drive.clone(), Arc::clone(&fresh));
                fresh
            }
        };
        let counts = bridge()?
            .host
            .read_tracks(root, |tracks| {
                library_counts(tracks.iter().map(|track| (track.size, &track.metadata)))
            })
            .ok_or_else(|| format!("{root:?} is not open"))?;
        let info = &told_now.info;
        let model = ipod_model(&ModelClues {
            family_id: info.facts.family_id.clone(),
            checksum: info.checksum.map(i64::from),
        });
        let model = serde_json::to_value(model)
            .ok()
            .and_then(|key| key.as_str().map(str::to_owned))
            .unwrap_or_else(|| "unknown".into());
        let usage = ipod_usage(
            info.space.map(|space| space.total as f64),
            info.space.map(|space| space.free as f64),
            counts.bytes,
        );
        let parts = usage_parts(
            &usage,
            &IpodContent {
                artwork: Some(info.content.artwork as f64),
                photos: Some(info.content.photos as f64),
                rockbox: Some(info.content.rockbox as f64),
            },
        );
        let space = match (usage.total, usage.used, usage.free) {
            (Some(total), Some(used), Some(free)) => Some(super::IpodSpace {
                total,
                used,
                free,
                parts: parts
                    .into_iter()
                    .map(|part| super::IpodPart {
                        kind: match part.kind {
                            ContentKind::Music => "music",
                            ContentKind::Covers => "covers",
                            ContentKind::Photos => "photos",
                            ContentKind::Rockbox => "rockbox",
                            ContentKind::Other => "other",
                        }
                        .into(),
                        bytes: part.bytes,
                    })
                    .collect(),
            }),
            _ => None,
        };
        let writing = match &told_now.writable {
            Ok(()) => "ipod.sheet.writable",
            Err(why) if why.contains(listing::NO_SYSINFO) => "ipod.sheet.needsSysinfo",
            Err(_) => "sources.ipodReadOnly",
        };
        Ok(super::IpodShown {
            drive: drive.to_string_lossy().into_owned(),
            model,
            songs: counts.songs as u32,
            albums: counts.albums as u32,
            artists: counts.artists as u32,
            music: counts.bytes,
            space,
            firmware: info.facts.firmware.clone(),
            serial: info.facts.serial.clone(),
            model_number: info.facts.model_number.clone(),
            rockbox: info
                .facts
                .rockbox
                .clone()
                .or_else(|| drive.join(".rockbox").is_dir().then(String::new)),
            writing: writing.into(),
        })
    }

    /// Ejects the iPod of a tab: its tabs closed first (the queue lets go of their songs), then
    /// the system asked to let its drive go.
    pub(super) fn eject(root: &str) -> Result<(), String> {
        let bridge = bridge()?;
        let drive = drive_of(root)?;
        let tabs: Vec<String> = crate::api::library::held(&bridge.ipods)
            .iter()
            .filter(|(_, at)| **at == drive)
            .map(|(id, _)| id.clone())
            .collect();
        for root in tabs {
            bridge.tell(Intent::CloseRoot { root, sure: true });
        }
        told().remove(&drive);
        listing::eject(&drive)
    }

    /// A drive's name, as the library last shown of it is kept: the last part of its mount point
    /// (the page's `driveName`).
    fn drive_name(drive: &Path) -> String {
        drive.file_name().map_or_else(
            || drive.display().to_string(),
            |name| name.to_string_lossy().into_owned(),
        )
    }

    /// The libraries last shown, by drive's name (`"apple"` or `"rockbox"`), as kept beside the
    /// session; none before it is named.
    fn kept_libraries() -> (Option<PathBuf>, serde_json::Map<String, serde_json::Value>) {
        let file = bridge()
            .ok()
            .and_then(|bridge| crate::api::library::held(&bridge.ipod_libraries).clone());
        let kept = file
            .as_ref()
            .and_then(|file| std::fs::read(file).ok())
            .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
            .and_then(|value| value.as_object().cloned())
            .unwrap_or_default();
        (file, kept)
    }

    /// Whether the library last shown of the iPod at `drive` was Rockbox's.
    pub(super) fn shows_rockbox(drive: &Path) -> bool {
        kept_libraries()
            .1
            .get(&drive_name(drive))
            .and_then(|value| value.as_str())
            == Some("rockbox")
    }

    /// The library shown of the iPod at `drive`, kept for the next time it opens.
    fn remember(drive: &Path, rockbox: bool) {
        let (Some(file), mut kept) = kept_libraries() else {
            return;
        };
        kept.insert(drive_name(drive), (if rockbox { "rockbox" } else { "apple" }).into());
        let text = serde_json::Value::Object(kept).to_string();
        if let Err(error) = std::fs::write(&file, text) {
            eprintln!("jackbird: could not keep {}: {error}", file.display());
        }
    }

    /// The tab `root` shows its iPod's Rockbox library, or its Apple one; kept for next time.
    pub(super) fn show_library(root: &str, rockbox: bool) -> Result<(), String> {
        let bridge = bridge()?;
        let drive = drive_of(root)?;
        if rockbox && !drive.join(".rockbox").is_dir() {
            return Err(format!("{}: Rockbox is not on this iPod", drive.display()));
        }
        remember(&drive, rockbox);
        let label = bridge.label_of(root).unwrap_or_else(|| drive_name(&drive));
        bridge.ipod_library(root, &drive, label, rockbox)
    }

    /// The iPods' tabs whose iPod is no longer plugged in, closed (the queue lets go of their
    /// songs).
    pub(super) fn close_unplugged(plugged: &[IpodFound]) {
        let Ok(bridge) = bridge() else { return };
        let gone: Vec<String> = crate::api::library::held(&bridge.ipods)
            .iter()
            .filter(|(_, drive)| !plugged.iter().any(|one| Path::new(&one.path) == drive.as_path()))
            .map(|(id, _)| id.clone())
            .collect();
        for root in gone {
            bridge.tell(Intent::CloseRoot { root, sure: true });
        }
    }
}

impl From<jackbird_ui_engine::domain::ipod::RockboxLayout> for IpodLayout {
    fn from(layout: jackbird_ui_engine::domain::ipod::RockboxLayout) -> IpodLayout {
        IpodLayout {
            root: layout.root,
            pattern: layout.pattern,
            compilation_root: layout.compilation_root,
            compilation_pattern: layout.compilation_pattern,
        }
    }
}

impl From<&IpodLayout> for jackbird_ui_engine::domain::ipod::RockboxLayout {
    fn from(layout: &IpodLayout) -> Self {
        Self {
            root: layout.root.clone(),
            pattern: layout.pattern.clone(),
            compilation_root: layout.compilation_root.clone(),
            compilation_pattern: layout.compilation_pattern.clone(),
        }
    }
}

#[cfg(not(target_os = "android"))]
mod sending {
    use super::{IpodLayout, IpodSendPlan, IpodSent, IpodSong};
    use crate::api::library::{bridge, held};
    use jackbird_ipod_sync::listing;
    use jackbird_ui_engine::domain::ipod::{
        RockboxLayout, SendCandidate, SendLibrary, SongName, is_rockbox_sendable, is_sendable, likely_duplicates,
        rockbox_place, rockbox_shown, sendable_to,
    };
    use jackbird_ui_engine::domain::metadata::is_compilation;
    use jackbird_ui_engine::library::Intent;
    use std::collections::HashMap;
    use std::path::{Path, PathBuf};

    /// Where the Rockbox layout is kept: beside the session.
    fn layout_file() -> Option<PathBuf> {
        let bridge = bridge().ok()?;
        let beside = held(&bridge.ipod_libraries).clone()?;
        Some(beside.with_file_name("rockbox-layout.json"))
    }

    /// The Rockbox layout kept from last time: each field kept, else its default (a blank one
    /// stays blank), as the page's `storedLayout`.
    pub(super) fn layout() -> IpodLayout {
        let defaults = RockboxLayout::default();
        let kept = layout_file()
            .and_then(|file| std::fs::read(file).ok())
            .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
            .unwrap_or_default();
        let field = |key: &str, default: String| kept[key].as_str().map_or(default, str::to_owned);
        IpodLayout {
            root: field("root", defaults.root),
            pattern: field("pattern", defaults.pattern),
            compilation_root: field("compilationRoot", defaults.compilation_root),
            compilation_pattern: field("compilationPattern", defaults.compilation_pattern),
        }
    }

    pub(super) fn keep_layout(layout: &IpodLayout) {
        let Some(file) = layout_file() else { return };
        let text = serde_json::to_string(&RockboxLayout::from(layout)).unwrap_or_default();
        if let Err(error) = std::fs::write(&file, text) {
            eprintln!("jackbird: could not keep {}: {error}", file.display());
        }
    }

    /// A folder of this computer a tab's songs are in (one the app opened, with paths): none for
    /// an iPod's, a server's or a phone's.
    fn folder_of(root: &str) -> Option<jackbird_core::Root> {
        let bridge = bridge().ok()?;
        if held(&bridge.ipods).contains_key(root) {
            return None;
        }
        held(&bridge.folders)
            .get(root)
            .filter(|folder| !folder.is_tree())
            .cloned()
    }

    pub(super) fn can_send_from(root: &str) -> bool {
        folder_of(root).is_some()
    }

    /// The iPod at `target` as songs are sent to it, and the library they go to.
    fn sending_to(target: &str) -> Result<(PathBuf, SendLibrary), String> {
        let found = super::here::ipod_at(target)?;
        let library = match super::here::found(found.clone()).sends_to.as_str() {
            "rockbox" => SendLibrary::Rockbox,
            "apple" => SendLibrary::Apple,
            _ => return Err(format!("{target:?}: jackbird cannot send songs to this iPod")),
        };
        Ok((found.root, library))
    }

    /// The songs of `tracks` of the tab `root`, as candidates to send (the page's `askSend`), and
    /// their tracks' ids by their paths.
    fn candidates(root: &str, tracks: &[String]) -> Result<(Vec<SendCandidate>, HashMap<String, String>), String> {
        let bridge = bridge()?;
        let mut ids = HashMap::new();
        let candidates = bridge
            .host
            .read_tracks(root, |held| {
                tracks
                    .iter()
                    .filter_map(|id| held.iter().find(|track| &track.id == id))
                    .inspect(|track| {
                        ids.insert(track.relative_path.clone(), track.id.clone());
                    })
                    .map(|track| SendCandidate {
                        root: root.to_owned(),
                        path: track.relative_path.clone(),
                        name: track.name.clone(),
                        title: if track.metadata.title.is_empty() {
                            track.name.clone()
                        } else {
                            track.metadata.title.clone()
                        },
                        artist: track.metadata.artist.clone(),
                        apple: is_sendable(&track.relative_path, track.audio.as_ref().map(|audio| audio.bits)),
                        rockbox: is_rockbox_sendable(&track.relative_path),
                        metadata: track.metadata.clone(),
                    })
                    .collect()
            })
            .ok_or_else(|| format!("{root:?} is not open"))?;
        Ok((candidates, ids))
    }

    /// The songs the iPod at `drive` has, as its open tab lists them (none when it is not open).
    fn on_ipod(drive: &Path) -> Vec<SongName> {
        let Ok(bridge) = bridge() else { return Vec::new() };
        let tabs: Vec<String> = held(&bridge.ipods)
            .iter()
            .filter(|(_, at)| at.as_path() == drive)
            .map(|(id, _)| id.clone())
            .collect();
        tabs.iter()
            .filter_map(|tab| {
                bridge.host.read_tracks(tab, |held| {
                    held.iter()
                        .map(|track| SongName {
                            title: track.metadata.title.clone(),
                            artist: track.metadata.artist.clone(),
                        })
                        .collect::<Vec<_>>()
                })
            })
            .flatten()
            .collect()
    }

    pub(super) fn plan(
        root: &str,
        tracks: &[String],
        target: &str,
        layout: &IpodLayout,
    ) -> Result<IpodSendPlan, String> {
        if folder_of(root).is_none() {
            return Err(format!("{root:?} is no folder of this computer"));
        }
        let (drive, library) = sending_to(target)?;
        let (candidates, ids) = candidates(root, tracks)?;
        let sendable = sendable_to(&candidates, library);
        let names: Vec<SongName> = sendable
            .files
            .iter()
            .map(|song| SongName {
                title: song.title.clone(),
                artist: song.artist.clone(),
            })
            .collect();
        let duplicates = likely_duplicates(&names, &on_ipod(&drive));
        let layout = RockboxLayout::from(layout);
        let rockbox = library == SendLibrary::Rockbox;
        Ok(IpodSendPlan {
            rockbox,
            skipped: sendable.skipped as u32,
            songs: sendable
                .files
                .iter()
                .enumerate()
                .map(|(at, song)| {
                    let place = rockbox_place(&song.name, &song.metadata, &layout);
                    IpodSong {
                        track: ids.get(&song.path).cloned().unwrap_or_default(),
                        path: song.path.clone(),
                        title: song.title.clone(),
                        duplicate: duplicates.contains(&at),
                        compilation: is_compilation(&song.metadata),
                        place: if rockbox { rockbox_shown(&place) } else { String::new() },
                        refused: rockbox && place.folder.is_empty(),
                    }
                })
                .collect(),
        })
    }

    /// The open tab of the iPod at `drive` read again when it shows the library songs went to
    /// (Apple's database, or Rockbox's folders).
    pub(super) fn read_again(drive: &Path, rockbox: bool) {
        let Ok(bridge) = bridge() else { return };
        let tabs: Vec<String> = held(&bridge.ipods)
            .iter()
            .filter(|(_, at)| at.as_path() == drive)
            .map(|(id, _)| id.clone())
            .collect();
        for root in tabs {
            if held(&bridge.ipod_rockbox).contains(&root) == rockbox {
                bridge.tell(Intent::RescanRoot { root });
            }
        }
    }

    /// Sends files of this computer to Apple's library of the iPod at `drive` (its database, with
    /// their covers), as the desktop app's `ipod_send`: all or nothing. How many, and how many with
    /// their cover.
    pub(super) fn send_apple(drive: &Path, files: &[PathBuf]) -> Result<(u32, u32), String> {
        let failed = |error: jackbird_ipod_sync::Error| error.0;
        let mut device = jackbird_ipod_sync::open(drive).map_err(failed)?;
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| since.as_secs() as i64);
        let offset = jackbird_ipod_sync::local_offset(now);
        let mut covers = 0;
        for file in files {
            let song = jackbird_ipod_sync::read_song(file, &jackbird_ipod_sync::local_offset).map_err(failed)?;
            let cover = jackbird_ipod_sync::read_cover(file);
            let added = device
                .add(
                    file,
                    song,
                    None,
                    jackbird_ipod::song::Stamp { unix: now, offset },
                    cover.as_ref(),
                )
                .map_err(failed)?;
            covers += u32::from(added.artwork_id.is_some());
        }
        device.commit().map_err(failed)?;
        Ok((files.len() as u32, covers))
    }

    pub(super) fn send(root: &str, tracks: &[String], target: &str, layout: &IpodLayout) -> Result<IpodSent, String> {
        let folder = folder_of(root).ok_or_else(|| format!("{root:?} is no folder of this computer"))?;
        let (drive, library) = sending_to(target)?;
        let sendable = sendable_to(&candidates(root, tracks)?.0, library);
        let file = |song: &SendCandidate| folder.resolve(&song.path).map_err(|error| error.to_string());
        let sent = match library {
            SendLibrary::Apple => {
                let files = sendable.files.iter().map(file).collect::<Result<Vec<_>, _>>()?;
                let (count, covers) = send_apple(&drive, &files)?;
                IpodSent {
                    count,
                    covers,
                    rockbox: false,
                }
            }
            SendLibrary::Rockbox => {
                let layout_now = RockboxLayout::from(layout);
                let mut songs = Vec::new();
                for song in &sendable.files {
                    let place = rockbox_place(&song.name, &song.metadata, &layout_now);
                    if place.folder.is_empty() {
                        return Err(format!("{}: its root folder is none of Rockbox's", song.path));
                    }
                    songs.push(jackbird_ipod_sync::rockbox::Outgoing {
                        from: file(song)?,
                        root: place.folder,
                        to: place.path,
                    });
                }
                if !drive.join(".rockbox").is_dir() {
                    return Err(format!("{}: Rockbox is not on this iPod", drive.display()));
                }
                let placed = jackbird_ipod_sync::rockbox::send(&drive, &songs).map_err(|error| error.0)?;
                keep_layout(layout);
                IpodSent {
                    count: placed.len() as u32,
                    covers: 0,
                    rockbox: true,
                }
            }
        };
        read_again(&drive, sent.rockbox);
        Ok(sent)
    }

    /// Takes songs of an iPod's tab off it, by their database's ids (the page's `confirmRemove`):
    /// all or nothing; they leave the tab as they left the iPod.
    pub(super) fn remove(root: &str, tracks: &[String]) -> Result<u32, String> {
        let bridge = bridge()?;
        let drive = super::here::drive_of(root)?;
        let paths: Vec<String> = bridge
            .host
            .read_tracks(root, |held| {
                tracks
                    .iter()
                    .filter_map(|id| held.iter().find(|track| &track.id == id))
                    .map(|track| track.relative_path.clone())
                    .collect()
            })
            .ok_or_else(|| format!("{root:?} is not open"))?;
        let listed = listing::list(&drive).map_err(|error| error.0)?;
        let pids: Vec<i64> = paths
            .iter()
            .filter_map(|path| listed.songs.iter().find(|song| &song.path == path))
            .map(|song| song.track.database_id as i64)
            .collect();
        let failed = |error: jackbird_ipod_sync::Error| error.0;
        let mut device = jackbird_ipod_sync::open(&drive).map_err(failed)?;
        for pid in &pids {
            device.remove(*pid).map_err(failed)?;
        }
        device.commit().map_err(failed)?;
        bridge.tell(Intent::TracksGone {
            root: root.to_owned(),
            tracks: tracks.to_vec(),
        });
        Ok(pids.len() as u32)
    }
}

/// Songs staged on this computer sent to Apple's library of the iPod at `drive` (a drop on its
/// tab, or "Copy to…" it): how many. Its tab read again when it shows that library.
#[cfg(not(target_os = "android"))]
pub(crate) fn send_staged(drive: &std::path::Path, files: &[std::path::PathBuf]) -> Result<u32, String> {
    let (count, _) = sending::send_apple(drive, files)?;
    sending::read_again(drive, false);
    Ok(count)
}

/// Whether songs of the tab `root` can be sent to an iPod from: a folder of this computer (the
/// menu's "Send to iPod…", with an iPod that can take them).
#[frb(sync)]
pub fn ipod_can_send_from(root: String) -> bool {
    #[cfg(not(target_os = "android"))]
    {
        sending::can_send_from(&root)
    }
    #[cfg(target_os = "android")]
    {
        let _ = root;
        false
    }
}

/// Where songs sent to Rockbox's library go, as kept from last time (each field kept, else its
/// default; a blank one stays blank).
pub fn rockbox_layout() -> IpodLayout {
    #[cfg(not(target_os = "android"))]
    {
        sending::layout()
    }
    #[cfg(target_os = "android")]
    jackbird_ui_engine::domain::ipod::RockboxLayout::default().into()
}

/// Keeps where songs sent to Rockbox's library go, for the next time (beside the session).
pub fn keep_rockbox_layout(layout: IpodLayout) {
    #[cfg(not(target_os = "android"))]
    sending::keep_layout(&layout);
    #[cfg(target_os = "android")]
    let _ = layout;
}

/// A send of songs of the tab `root` (`tracks`) to the iPod at `target`, as its dialog shows it:
/// the library they go to, each song it takes (where it goes in Rockbox's by `layout`; whether the
/// iPod seems to have it), how many stay out.
pub fn ipod_send_plan(
    root: String,
    tracks: Vec<String>,
    target: String,
    layout: IpodLayout,
) -> Result<IpodSendPlan, String> {
    #[cfg(not(target_os = "android"))]
    {
        sending::plan(&root, &tracks, &target, &layout)
    }
    #[cfg(target_os = "android")]
    Err(format!(
        "{root:?} {tracks:?} {target:?} {}: a phone reaches no iPod",
        layout.root
    ))
}

/// Sends songs of the tab `root` (`tracks`, those the dialog keeps) to the iPod at `target`: to
/// Apple's database (with their covers), or copied into Rockbox's folders by `layout` (then kept
/// for next time). All or nothing. The iPod's tab read again when it shows that library.
pub fn send_to_ipod(root: String, tracks: Vec<String>, target: String, layout: IpodLayout) -> Result<IpodSent, String> {
    #[cfg(not(target_os = "android"))]
    {
        sending::send(&root, &tracks, &target, &layout)
    }
    #[cfg(target_os = "android")]
    Err(format!(
        "{root:?} {tracks:?} {target:?} {}: a phone reaches no iPod",
        layout.root
    ))
}

/// Takes songs of an iPod's tab off it (its files deleted from the iPod, by their database's ids;
/// the iPod's old databases kept in its backups folder): how many. They leave the tab.
pub fn remove_from_ipod(root: String, tracks: Vec<String>) -> Result<u32, String> {
    #[cfg(not(target_os = "android"))]
    {
        sending::remove(&root, &tracks)
    }
    #[cfg(target_os = "android")]
    Err(format!("{root:?} {tracks:?}: a phone reaches no iPod"))
}

/// The iPods mounted on this computer (none on a phone). The tabs of those no longer plugged in
/// are closed.
pub fn ipods() -> Vec<IpodFound> {
    #[cfg(not(target_os = "android"))]
    {
        let found: Vec<IpodFound> = jackbird_ipod_sync::listing::find_ipods()
            .into_iter()
            .map(here::found)
            .collect();
        here::close_unplugged(&found);
        here::tell_writable(&found);
        found
    }
    #[cfg(target_os = "android")]
    Vec::new()
}

/// The mount points that hold an iPod, looked at cheaply: "Open"'s iPod tab asks every few
/// seconds, and reads the iPods again ([`ipods`]) when they change.
pub fn ipod_mounts() -> Vec<String> {
    #[cfg(not(target_os = "android"))]
    {
        jackbird_ipod_sync::listing::ipod_mounts()
            .into_iter()
            .map(|path| path.to_string_lossy().into_owned())
            .collect()
    }
    #[cfg(target_os = "android")]
    Vec::new()
}

/// Opens the iPod mounted at `path` as a tab in front (its tab, if it is open): its root's id; why
/// not, when it is no iPod. When all it lacks to be written is its SysInfoExtended, that is read
/// over USB first (the one plugged in), as the desktop app does; where it cannot be (another
/// plugged in too, Windows), the iPod opens all the same, only read, as its sheet says. It shows
/// the library last shown of it: Rockbox's, when that was and Rockbox is still on its drive.
pub fn open_ipod(path: String) -> Result<String, String> {
    #[cfg(not(target_os = "android"))]
    {
        let bridge = crate::api::library::bridge()?;
        let found = here::ipod_at(&path)?;
        if here::found(found.clone()).needs_sysinfo
            && let Err(why) = jackbird_ipod_usb::keep_sysinfo_extended(&found.root)
        {
            eprintln!("jackbird: could not read the SysInfoExtended of {path}: {why}");
        }
        // The library last shown of it, Rockbox's while Rockbox is still on its drive.
        let rockbox = here::shows_rockbox(&found.root) && found.root.join(".rockbox").is_dir();
        bridge.add_ipod(&found.root, found.name, rockbox)
    }
    #[cfg(target_os = "android")]
    Err(format!("{path:?}: a phone reaches no iPod"))
}

/// What the iPod of the tab `root` shows at its foot and in its sheet: what it said of itself
/// asked once (`again`: after songs were sent to it or taken off), its songs counted as the tab
/// holds them now.
pub fn ipod_shown(root: String, again: bool) -> Result<IpodShown, String> {
    #[cfg(not(target_os = "android"))]
    {
        here::shown(&root, again)
    }
    #[cfg(target_os = "android")]
    Err(format!("{root:?}: a phone reaches no iPod"))
}

/// Ejects the iPod of the tab `root` (the page's W6): its tabs closed first, then the system asked
/// to let its drive go; what the system said, when it would not.
pub fn eject_ipod(root: String) -> Result<(), String> {
    #[cfg(not(target_os = "android"))]
    {
        here::eject(&root)
    }
    #[cfg(target_os = "android")]
    Err(format!("{root:?}: a phone reaches no iPod"))
}

/// The tab `root` shows its iPod's Rockbox library (`rockbox`), or its Apple one (the foot's
/// switch, the page's W7): read again from it in the same tab, its view kept; the library shown
/// kept for the next time the iPod opens (beside the session, by its drive's name). Refused when
/// Rockbox is not on its drive.
pub fn show_ipod_library(root: String, rockbox: bool) -> Result<(), String> {
    #[cfg(not(target_os = "android"))]
    {
        here::show_library(&root, rockbox)
    }
    #[cfg(target_os = "android")]
    Err(format!("{root:?}: a phone reaches no iPod ({rockbox})"))
}
