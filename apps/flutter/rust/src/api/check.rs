//! The phone's unattended check, the bridge's part (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md,
//! P7 step 9b): what `src/lib/phone-check.ts` asks of a folder of the phone through its source, asked
//! of the folder's `Root` here, the same calls the app's library makes on it. The app's check
//! (`lib/phone_check.dart`) opens the folder (Android's picker), plays its FLAC and posts the report;
//! this gives the rest: its songs counted, the tagged FLAC's title and checksum read, and what is
//! written there (a title saved in place, one saved beside and put in its place, a rename into a
//! folder, a playlist written and read back). Only a build made for the check calls it.

use crate::api::library::{bridge, held};
use jackbird_core::Root;
use jackbird_tags::Edit;
use jackbird_ui_engine::domain::formats::is_audio_file;
use serde_json::{Value, json};

/// A folder open as the tab `root` checked as the page checks its source: its report's `device`
/// part (but `picked`, `played` and `failures`, the app's), as JSON. Fails when no folder is open
/// under that id.
pub fn check_phone_folder(root: String) -> Result<String, String> {
    let folder = held(&bridge()?.folders)
        .get(&root)
        .cloned()
        .ok_or("its folder is not open")?;
    Ok(check_folder(&folder).to_string())
}

/// The tagged fixture (`fixtures/tags/flac-full.flac`, titled "Before") and the FLAC to play (the
/// first that is not the silence): their paths, the songs counted, the tagged one's title and
/// checksum, and what is written.
pub(crate) fn check_folder(folder: &Root) -> Value {
    let tracks: Vec<String> = match folder.walk() {
        Ok(entries) => entries
            .into_iter()
            .map(|entry| entry.path)
            .filter(|path| is_audio_file(path))
            .collect(),
        Err(error) => return json!({ "error": error.to_string() }),
    };
    let Some(flac) = tracks
        .iter()
        .find(|path| path.to_lowercase().ends_with(".flac") && !path.contains("silence"))
    else {
        return json!({ "tracks": tracks.len() });
    };
    let tagged = if tracks.iter().any(|path| path == "flac-full.flac") {
        "flac-full.flac"
    } else {
        flac.as_str()
    };
    let inspection = jackbird_core::inspect(folder, tagged, None);
    let (title, checksum) = match &inspection {
        Ok(found) => (
            found.tags.as_ref().map(|(fields, _)| fields.title.clone()),
            Some(found.full_checksum.clone()),
        ),
        Err(_) => (None, None),
    };
    let written = writes(folder, tagged).unwrap_or_else(|error| json!({ "error": error }));
    json!({
        "written": written,
        "tracks": tracks.len(),
        "path": flac,
        "tagged": tagged,
        "title": title,
        "checksum": checksum,
    })
}

/// A title saved into a file and read back: what it reads, what the save returned, and whether its
/// audio is the same.
fn save_title(folder: &Root, path: &str, title: &str) -> Result<Value, String> {
    let before = jackbird_core::inspect(folder, path, None).map_err(|error| error.to_string())?;
    let edit = Edit {
        title: Some(title.to_owned()),
        ..Edit::default()
    };
    let saved = jackbird_core::save(folder, path, &edit).map_err(|error| error.to_string())?;
    let after = jackbird_core::inspect(folder, path, None).map_err(|error| error.to_string())?;
    let title_of =
        |inspection: &jackbird_core::Inspection| inspection.tags.as_ref().map(|(fields, _)| fields.title.clone());
    Ok(json!({
        "title": title_of(&after),
        "audioKept": after.audio_checksum == before.audio_checksum,
        "returned": title_of(&saved),
    }))
}

/// The paths of the folder's files.
fn paths(folder: &Root) -> Result<Vec<String>, String> {
    folder
        .walk()
        .map(|entries| entries.into_iter().map(|entry| entry.path).collect())
        .map_err(|error| error.to_string())
}

/// What a folder is written, as the page's `checkPhoneWrites`: tags in place (`tagged`) and beside
/// (`mp3-no-tag.mp3`, whose tags any title makes longer), nothing left beside, a rename into a
/// folder, a playlist.
fn writes(folder: &Root, tagged: &str) -> Result<Value, String> {
    let in_place = save_title(folder, tagged, "Saved on the phone")?;
    let bare = "mp3-no-tag.mp3";
    let mut beside = save_title(folder, bare, "Grown on the phone")?;
    let left = paths(folder)?;
    // What a save writes beside: `.<name>.jackbird-save` in a phone's folder, `.<name>.jackbird-<pid>.tmp`
    // in one of this machine's.
    let leftovers: Vec<&String> = left.iter().filter(|path| path.contains(".jackbird-")).collect();
    beside["kept"] = json!(left.iter().any(|path| path == bare));
    beside["leftovers"] = json!(leftovers);
    let moved = "renamed/Grown on the phone.mp3";
    folder.rename(bare, moved).map_err(|error| error.to_string())?;
    let after = paths(folder)?;
    let renamed = after.iter().any(|path| path == moved) && !after.iter().any(|path| path == bare);
    let renamed_title = if renamed {
        jackbird_core::inspect(folder, moved, None)
            .ok()
            .and_then(|inspection| inspection.tags.map(|(fields, _)| fields.title))
    } else {
        None
    };
    let text = "#EXTM3U\n#EXTINF:-1,Grown on the phone\nrenamed/Grown on the phone.mp3\n";
    folder
        .write("check.m3u8", text.as_bytes())
        .map_err(|error| error.to_string())?;
    let playlist = folder.read("check.m3u8").map_err(|error| error.to_string())? == text.as_bytes();
    Ok(json!({
        "inPlace": in_place,
        "beside": beside,
        "renamed": renamed,
        "renamedTitle": renamed_title,
        "playlist": playlist,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn fixture(name: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../../fixtures/tags")
            .join(name)
    }

    /// The check's folder as the script fills it (`scripts/phone-check.mjs`): the tagged FLAC, an
    /// MP3 with no tags, a FLAC to play and the silence; here a folder of this machine, the same
    /// `Root` calls a phone's tree answers.
    #[test]
    fn a_folder_is_checked_as_the_pages_source() {
        let folder = std::env::temp_dir().join(format!("jackbird-check-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        for (from, to) in [
            ("flac-full.flac", "flac-full.flac"),
            ("mp3-no-tag.mp3", "mp3-no-tag.mp3"),
            ("flac-full.flac", "another.flac"),
        ] {
            std::fs::copy(fixture(from), folder.join(to)).unwrap();
        }
        std::fs::write(folder.join("notes.txt"), "not a song").unwrap();
        let root = Root::open(&folder).unwrap();
        let report = check_folder(&root);
        let _ = std::fs::remove_dir_all(&folder);
        assert_eq!(report["tracks"], 3, "{report}");
        assert_eq!(report["tagged"], "flac-full.flac");
        assert_eq!(report["title"], "Before");
        assert!(
            report["checksum"].as_str().is_some_and(|sum| sum.len() == 40),
            "{report}"
        );
        let written = &report["written"];
        assert_eq!(
            written["inPlace"],
            json!({ "title": "Saved on the phone", "audioKept": true, "returned": "Saved on the phone" })
        );
        assert_eq!(written["beside"]["title"], "Grown on the phone", "{report}");
        assert_eq!(written["beside"]["audioKept"], true);
        assert_eq!(written["beside"]["kept"], true);
        assert_eq!(written["beside"]["leftovers"], json!([]));
        assert_eq!(written["renamed"], true);
        assert_eq!(written["renamedTitle"], "Grown on the phone");
        assert_eq!(written["playlist"], true);
    }
}
