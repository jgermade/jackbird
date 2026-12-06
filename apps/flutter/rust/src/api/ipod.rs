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
        IpodFound {
            path: found.root.to_string_lossy().into_owned(),
            name: found.name,
            writable: reason.is_none(),
            needs_sysinfo: reason.as_deref().is_some_and(|why| why.contains(listing::NO_SYSINFO)),
            rockbox: found.root.join(".rockbox").is_dir(),
            reason,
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
            bridge.tell(Intent::CloseRoot { root });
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
            bridge.tell(Intent::CloseRoot { root });
        }
    }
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
