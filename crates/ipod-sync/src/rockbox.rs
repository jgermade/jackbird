//! Sending songs to an iPod's Rockbox library (C2 of `RECORD/2026-11-14.ipod-sync.WIP.md`): each
//! file copied as it is into its root folder of the drive (`Music/%format%` by default: the
//! format's folder, `Music/mp3/`, `Music/FLAC/`… as the drive names them), at the path the
//! interface worked out from its tags (`helpers/ipod.ts` `rockboxPath`; both are the owner's
//! settings since 2026-11-29). No database is written: Rockbox lists them after its own
//! database update. Nothing goes under `iPod_Control/` or a hidden folder, no AppleDouble file
//! (`._…`) is left beside what it writes, and a send is all or nothing: a failure removes what it
//! had copied.

use std::path::{Component, Path, PathBuf};

use crate::{Error, err, io};

/// A song to send: its file, the folder of the drive it goes in, and where in it
/// (`Music/%format%`, `Alter Bridge - Blackbird/01 - Ties That Bind.flac`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outgoing {
    /// The file to copy.
    pub from: PathBuf,
    /// The folder of the drive it goes in, from the drive's root, with `/` between parts; a part
    /// `%format%` is its format's folder (`format_folder`).
    pub root: String,
    /// Its path under `root`, with `/` between parts.
    pub to: String,
}

/// The part of a root folder that stands for a song's format's folder.
pub const FORMAT: &str = "%format%";

/// The folder of `music` (on the drive) a file of `extension` goes in: one there already whose name
/// is the extension, case aside (the owner's `FLAC`, `mp3`); else the extension in lower case.
pub fn format_folder(music: &Path, extension: &str) -> String {
    let wanted = extension.trim_start_matches('.').to_ascii_lowercase();
    std::fs::read_dir(music)
        .into_iter()
        .flatten()
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.eq_ignore_ascii_case(&wanted))
        .min()
        .unwrap_or(wanted)
}

/// Removes the AppleDouble file macOS leaves beside `path` on a FAT drive (`._<name>`, where it
/// keeps the extended attributes it gives every new file and folder): the owner's drive is FAT32,
/// and Rockbox would see them. Only one holding attributes macOS adds by itself
/// ([`jackbird_ipod::appledouble`]).
fn drop_apple_double(path: &Path) {
    jackbird_ipod::appledouble::remove_beside(path);
}

/// Whether `path` is a plain relative path of named parts, none hidden: no `..`, no root, no
/// `.name`, nothing empty.
fn plain(path: &str) -> bool {
    !path.is_empty()
        && Path::new(path).components().all(|part| match part {
            Component::Normal(name) => !name.to_string_lossy().starts_with('.'),
            _ => false,
        })
        && !path.split('/').any(str::is_empty)
}

/// The folder of the drive at `drive` that `root` names for a file of `extension`, each `%format%`
/// part its format's folder there (`format_folder`, in the folder before it). Refused when it is
/// not a plain folder of the drive (`plain`), or is Apple's (`iPod_Control/`).
fn root_folder(drive: &Path, root: &str, extension: &str) -> Result<PathBuf, Error> {
    if !plain(root)
        || root
            .split('/')
            .next()
            .is_some_and(|first| first.eq_ignore_ascii_case("iPod_Control"))
    {
        return Err(err(format!(
            "{root:?} is not a folder Rockbox's library may be sent to"
        )));
    }
    Ok(root.split('/').fold(drive.to_path_buf(), |folder, part| {
        if part.eq_ignore_ascii_case(FORMAT) {
            let name = format_folder(&folder, extension);
            folder.join(name)
        } else {
            folder.join(part)
        }
    }))
}

/// `path`, or with ` (2)`, ` (3)`… before its extension, whichever is not taken on the drive or by
/// this send (`helpers/drop.ts` `freePath`'s rule; the drive compares names without case).
fn free(path: PathBuf, taken: &[PathBuf]) -> PathBuf {
    let used = |candidate: &Path| {
        candidate.exists()
            || taken
                .iter()
                .any(|other| other.to_string_lossy().to_lowercase() == candidate.to_string_lossy().to_lowercase())
    };
    if !used(&path) {
        return path;
    }
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let extension = path
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();
    (2..)
        .map(|n| path.with_file_name(format!("{stem} ({n}){extension}")))
        .find(|candidate| !used(candidate))
        .unwrap_or(path)
}

/// Copies `songs` into the Rockbox library of the drive at `drive`, each into its root folder at its
/// path, a taken name given ` (2)`. Each file is written beside its place and renamed into it once
/// whole. Gives where each went, relative to the drive. All or nothing: a song whose root or path
/// is refused sends none, and on a failure, what this send copied is removed, and the folders it
/// made if they are left empty.
pub fn send(drive: &Path, songs: &[Outgoing]) -> Result<Vec<String>, Error> {
    send_telling(drive, songs, &|_| ())
}

/// [`send`], telling `tell` each song about to be copied.
pub fn send_telling(drive: &Path, songs: &[Outgoing], tell: &dyn Fn(crate::Writing)) -> Result<Vec<String>, Error> {
    for song in songs {
        root_folder(drive, &song.root, "")?;
        if !plain(&song.to) {
            return Err(err(format!("{:?} is not a path a song may be sent to", song.to)));
        }
    }
    let mut placed: Vec<PathBuf> = Vec::new();
    let mut made: Vec<PathBuf> = Vec::new();
    let outcome = (|| -> Result<(), Error> {
        for (index, song) in songs.iter().enumerate() {
            tell(crate::Writing::Song(index));
            let extension = Path::new(&song.to)
                .extension()
                .map(|e| e.to_string_lossy().into_owned())
                .unwrap_or_default();
            let folder = root_folder(drive, &song.root, &extension)?;
            let target = free(folder.join(&song.to), &placed);
            let parent = target.parent().ok_or_else(|| err("no folder"))?.to_path_buf();
            // The folders this send makes, outermost first, to remove if it fails.
            let mut missing: Vec<PathBuf> = parent
                .ancestors()
                .take_while(|dir| !dir.exists())
                .map(Path::to_path_buf)
                .collect();
            missing.reverse();
            std::fs::create_dir_all(&parent).map_err(io(&parent))?;
            missing.iter().for_each(|dir| drop_apple_double(dir));
            made.extend(missing);
            let partial = target.with_file_name(format!(
                ".{}.jackbird-partial",
                target
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default()
            ));
            let copied = std::fs::copy(&song.from, &partial)
                .map_err(io(&song.from))
                .and_then(|_| {
                    std::fs::File::open(&partial)
                        .and_then(|f| f.sync_all())
                        .map_err(io(&partial))
                })
                .and_then(|()| std::fs::rename(&partial, &target).map_err(io(&target)));
            drop_apple_double(&partial);
            if copied.is_err() {
                let _ = std::fs::remove_file(&partial);
            }
            copied?;
            drop_apple_double(&target);
            placed.push(target);
        }
        Ok(())
    })();
    if let Err(error) = outcome {
        for file in &placed {
            let _ = std::fs::remove_file(file);
            drop_apple_double(file);
        }
        for dir in made.iter().rev() {
            let _ = std::fs::remove_dir(dir);
            drop_apple_double(dir);
        }
        return Err(error);
    }
    Ok(placed
        .iter()
        .map(|path| {
            path.strip_prefix(drive)
                .unwrap_or(path)
                .components()
                .map(|part| part.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("/")
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A new, empty folder for one test.
    fn scratch(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!("jackbird-rockbox-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        path
    }

    fn song(from: &Path, to: &str) -> Outgoing {
        in_root(from, "Music/%format%", to)
    }

    fn in_root(from: &Path, root: &str, to: &str) -> Outgoing {
        Outgoing {
            from: from.to_path_buf(),
            root: root.into(),
            to: to.into(),
        }
    }

    #[test]
    fn songs_go_into_their_formats_folder_as_the_drive_names_it() {
        let drive = scratch("folders");
        std::fs::create_dir_all(drive.join("Music/FLAC")).unwrap();
        std::fs::create_dir_all(drive.join("Music/mp3/Artist - Album")).unwrap();
        std::fs::write(drive.join("Music/mp3/Artist - Album/01 - Song.mp3"), b"old").unwrap();
        let source = drive.join("source");
        std::fs::create_dir_all(&source).unwrap();
        std::fs::write(source.join("a.flac"), b"flac").unwrap();
        std::fs::write(source.join("b.mp3"), b"mp3").unwrap();
        std::fs::write(source.join("c.m4a"), b"m4a").unwrap();
        let sent = send(
            &drive,
            &[
                song(&source.join("a.flac"), "Artist - Album/01 - Song.flac"),
                song(&source.join("b.mp3"), "Artist - Album/01 - Song.mp3"),
                song(&source.join("b.mp3"), "Artist - Album/01 - Song.mp3"),
                song(&source.join("c.m4a"), "Artist - Album/02 - Other.m4a"),
            ],
        )
        .unwrap();
        assert_eq!(
            sent,
            [
                "Music/FLAC/Artist - Album/01 - Song.flac",
                "Music/mp3/Artist - Album/01 - Song (2).mp3",
                "Music/mp3/Artist - Album/01 - Song (3).mp3",
                "Music/m4a/Artist - Album/02 - Other.m4a",
            ]
        );
        assert_eq!(std::fs::read(drive.join(&sent[0])).unwrap(), b"flac");
        assert_eq!(
            std::fs::read(drive.join("Music/mp3/Artist - Album/01 - Song.mp3")).unwrap(),
            b"old"
        );
        // No partial file is left, and no AppleDouble file of what was sent.
        let leftovers = walk(&drive)
            .into_iter()
            .filter(|p| p.contains("jackbird-partial") || p.contains("._"))
            .count();
        assert_eq!(leftovers, 0);
    }

    #[test]
    fn a_failed_send_takes_back_what_it_copied_and_the_folders_it_made() {
        let drive = scratch("undo");
        std::fs::create_dir_all(drive.join("Music")).unwrap();
        let source = drive.join("a.mp3");
        std::fs::write(&source, b"mp3").unwrap();
        let before = walk(&drive);
        let error = send(
            &drive,
            &[
                song(&source, "New - Album/01 - A.mp3"),
                song(&drive.join("missing.mp3"), "New - Album/02 - B.mp3"),
            ],
        )
        .unwrap_err();
        assert!(error.0.contains("missing.mp3"), "{error}");
        assert_eq!(walk(&drive), before);
    }

    #[test]
    fn a_root_folder_is_any_plain_folder_its_format_part_the_drives_own() {
        let drive = scratch("roots");
        std::fs::create_dir_all(drive.join("Compilations/MP3")).unwrap();
        let source = drive.join("a.mp3");
        std::fs::write(&source, b"mp3").unwrap();
        let sent = send(
            &drive,
            &[
                in_root(&source, "Compilations/%format%", "Hits/01 - A.mp3"),
                in_root(&source, "Music", "Artist - Album/01 - A.mp3"),
                in_root(&source, "%FORMAT%/Rockbox", "A.mp3"),
            ],
        )
        .unwrap();
        assert_eq!(
            sent,
            [
                "Compilations/MP3/Hits/01 - A.mp3",
                "Music/Artist - Album/01 - A.mp3",
                "mp3/Rockbox/A.mp3",
            ]
        );
    }

    #[test]
    fn nothing_goes_outside_its_root_or_into_hidden_or_apples_folders() {
        let drive = scratch("refused");
        let source = drive.join("a.mp3");
        std::fs::write(&source, b"mp3").unwrap();
        for to in ["../a.mp3", "/a.mp3", ".hidden/a.mp3", "A//a.mp3", ""] {
            assert!(send(&drive, &[song(&source, to)]).is_err(), "{to:?}");
        }
        for root in [
            "iPod_Control",
            "ipod_control/Music",
            "../Music",
            ".rockbox",
            "Music/.x",
            "/Music",
            "",
        ] {
            assert!(send(&drive, &[in_root(&source, root, "a.mp3")]).is_err(), "{root:?}");
        }
        // One refused song sends none, even after good ones.
        assert!(
            send(
                &drive,
                &[song(&source, "a.mp3"), in_root(&source, "iPod_Control", "a.mp3")]
            )
            .is_err()
        );
        assert_eq!(walk(&drive), ["a.mp3"]);
    }

    /// Every file under `dir`, relative to it, sorted.
    fn walk(dir: &Path) -> Vec<String> {
        fn into(dir: &Path, base: &Path, out: &mut Vec<String>) {
            for entry in std::fs::read_dir(dir).unwrap().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    into(&path, base, out);
                } else {
                    out.push(path.strip_prefix(base).unwrap().to_string_lossy().into_owned());
                }
            }
        }
        let mut out = Vec::new();
        into(dir, dir, &mut out);
        out.sort();
        out
    }
}
