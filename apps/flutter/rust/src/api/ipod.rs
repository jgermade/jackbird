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
/// plugged in too, Windows), the iPod opens all the same, only read, as its sheet says.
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
        Ok(bridge.add_ipod(&found.root, found.name))
    }
    #[cfg(target_os = "android")]
    Err(format!("{path:?}: a phone reaches no iPod"))
}
