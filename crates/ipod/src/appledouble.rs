//! The AppleDouble files (`._<name>`) macOS leaves beside what jackbird writes to an iPod's FAT32
//! drive.
//!
//! macOS gives every file and folder a process of a downloaded app creates or changes an extended
//! attribute, `com.apple.provenance`. FAT32 has no room for one, so macOS keeps it in a file of its
//! own beside it: `._iTunesDB`, `._F1060_1.ithmb`, `._ILXT.mp3`. Apple's firmware ignored them on
//! the owner's classic 7G and nano 4G, but they are clutter that Music never leaves, and Rockbox
//! lists them. `xattr -d` cannot take the attribute away (macOS keeps it), but removing the `._`
//! file does, until the file is written again. See RECORD/2026-11-14.ipod-sync.WIP.md
//! (2026-11-30 13:20).
//!
//! [`remove_beside`] removes one only when it holds nothing a person put there: an AppleDouble
//! whose Finder info is zero, whose resource fork is empty, and whose attributes are all ones
//! macOS adds by itself ([`SYSTEM`]). Anything else (a Finder tag, a comment, a resource fork) is
//! left, with its file.

use std::path::Path;

/// The attributes macOS gives a file by itself.
pub const SYSTEM: [&str; 2] = ["com.apple.provenance", "com.apple.quarantine"];

const MAGIC: [u8; 4] = [0x00, 0x05, 0x16, 0x07];
const FINDER_INFO: u32 = 9;
const RESOURCE_FORK: u32 = 2;
/// The resource fork macOS writes when there is none: a 286-byte empty map.
const EMPTY_FORK: usize = 0x11E;

fn be32(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

fn be16(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes(b.get(at..at + 2)?.try_into().ok()?))
}

/// The attributes an AppleDouble file holds, if it is one with zero Finder info and an empty
/// resource fork; `None` otherwise (not an AppleDouble, or one holding more than attributes).
pub fn attributes_only(bytes: &[u8]) -> Option<Vec<String>> {
    if bytes.get(..4)? != MAGIC || be32(bytes, 4)? != 0x0002_0000 {
        return None;
    }
    let mut names = Vec::new();
    for i in 0..usize::from(be16(bytes, 0x18)?) {
        let entry = 0x1A + i * 12;
        let (id, offset, length) = (be32(bytes, entry)?, be32(bytes, entry + 4)?, be32(bytes, entry + 8)?);
        let (offset, length) = (offset as usize, length as usize);
        match id {
            FINDER_INFO => {
                // 32 bytes of Finder info, all zero, then (after two bytes) the attributes' header.
                if bytes.get(offset..offset + 32)?.iter().any(|&b| b != 0) {
                    return None;
                }
                if length <= 32 {
                    continue;
                }
                let header = offset + 34;
                if bytes.get(header..header + 4)? != b"ATTR" {
                    return None;
                }
                let mut at = header + 0x24;
                for _ in 0..be16(bytes, header + 0x22)? {
                    let len = usize::from(*bytes.get(at + 10)?);
                    let name = bytes.get(at + 11..at + 11 + len)?;
                    names.push(String::from_utf8_lossy(name.strip_suffix(&[0]).unwrap_or(name)).into_owned());
                    at = (at + 11 + len).div_ceil(4) * 4;
                }
            }
            RESOURCE_FORK => {
                let fork = bytes.get(offset..offset + length)?;
                if length != 0 && !(length == EMPTY_FORK && fork.windows(13).any(|w| w == b"left blank   ")) {
                    return None;
                }
            }
            _ => return None,
        }
    }
    Some(names)
}

/// Removes the AppleDouble file beside `path` (`._<name>` in its folder) when it holds only
/// attributes macOS adds by itself ([`SYSTEM`]). True when one was removed.
pub fn remove_beside(path: &Path) -> bool {
    let (Some(parent), Some(name)) = (path.parent(), path.file_name()) else {
        return false;
    };
    let double = parent.join(format!("._{}", name.to_string_lossy()));
    let Ok(bytes) = std::fs::read(&double) else {
        return false;
    };
    let ours = attributes_only(&bytes).is_some_and(|names| names.iter().all(|n| SYSTEM.contains(&n.as_str())));
    ours && std::fs::remove_file(&double).is_ok()
}

/// [`remove_beside`] for `dir` and everything under it: a folder jackbird made, with what it
/// holds (a write's backups).
pub fn remove_under(dir: &Path) {
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if entry.file_name().to_string_lossy().starts_with("._") {
                continue;
            }
            if entry.file_type().is_ok_and(|t| t.is_dir()) {
                remove_under(&path);
            } else {
                remove_beside(&path);
            }
        }
    }
    remove_beside(dir);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An AppleDouble file as macOS writes one on FAT32 (its layout, read from macOS's own on
    /// 2026-11-30): `names` as attributes, Finder info `finder`, and the empty resource fork.
    pub(crate) fn double(names: &[&str], finder: u8) -> Vec<u8> {
        let mut b = vec![0u8; 0x1000];
        b[..4].copy_from_slice(&MAGIC);
        b[4..8].copy_from_slice(&0x0002_0000u32.to_be_bytes());
        b[8..0x18].copy_from_slice(b"Mac OS X        ");
        b[0x18..0x1A].copy_from_slice(&2u16.to_be_bytes());
        for (i, (id, offset, length)) in [(FINDER_INFO, 0x32u32, 0xEB0u32), (RESOURCE_FORK, 0xEE2, 0x11E)]
            .into_iter()
            .enumerate()
        {
            let e = 0x1A + i * 12;
            b[e..e + 4].copy_from_slice(&id.to_be_bytes());
            b[e + 4..e + 8].copy_from_slice(&offset.to_be_bytes());
            b[e + 8..e + 12].copy_from_slice(&length.to_be_bytes());
        }
        b[0x32] = finder;
        let header = 0x54;
        b[header..header + 4].copy_from_slice(b"ATTR");
        b[header + 0x22..header + 0x24].copy_from_slice(&(names.len() as u16).to_be_bytes());
        let mut at = header + 0x24;
        for name in names {
            let len = name.len() + 1;
            b[at + 10] = len as u8;
            b[at + 11..at + 11 + name.len()].copy_from_slice(name.as_bytes());
            at = (at + 11 + len).div_ceil(4) * 4;
        }
        let text = b"This resource fork intentionally left blank   ";
        b[0xEE2 + 0x10..0xEE2 + 0x10 + text.len()].copy_from_slice(text);
        b
    }

    #[test]
    fn the_attributes_of_an_apple_double() {
        assert_eq!(
            attributes_only(&double(&["com.apple.provenance"], 0)),
            Some(vec!["com.apple.provenance".to_string()])
        );
        assert_eq!(
            attributes_only(&double(&["user.test", "com.apple.provenance"], 0)),
            Some(vec!["user.test".to_string(), "com.apple.provenance".to_string()])
        );
        // Finder info set (a label, a type): not only attributes.
        assert_eq!(attributes_only(&double(&["com.apple.provenance"], 1)), None);
        // Not an AppleDouble at all.
        assert_eq!(attributes_only(b"ID3\x03 not one"), None);
        assert_eq!(attributes_only(&[]), None);
    }

    #[test]
    fn only_what_macos_added_is_removed() {
        let dir = std::env::temp_dir().join(format!("jackbird-appledouble-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        for name in ["a.mp3", "b.mp3", "c.mp3", "sub/d.mp3"] {
            std::fs::write(dir.join(name), b"x").unwrap();
        }
        std::fs::write(dir.join("._a.mp3"), double(&["com.apple.provenance"], 0)).unwrap();
        std::fs::write(dir.join("._b.mp3"), double(&["com.apple.provenance", "user.tag"], 0)).unwrap();
        std::fs::write(dir.join("._c.mp3"), b"not an AppleDouble").unwrap();
        std::fs::write(dir.join("sub/._d.mp3"), double(&["com.apple.quarantine"], 0)).unwrap();
        std::fs::write(dir.join("._sub"), double(&["com.apple.provenance"], 0)).unwrap();
        assert!(remove_beside(&dir.join("a.mp3")));
        assert!(!dir.join("._a.mp3").exists());
        // A person's attribute, or a file that is not one: left.
        assert!(!remove_beside(&dir.join("b.mp3")));
        assert!(!remove_beside(&dir.join("c.mp3")));
        assert!(dir.join("._b.mp3").exists() && dir.join("._c.mp3").exists());
        // None there: nothing to do.
        assert!(!remove_beside(&dir.join("a.mp3")));
        // A folder and what it holds.
        remove_under(&dir.join("sub"));
        assert!(!dir.join("sub/._d.mp3").exists() && !dir.join("._sub").exists());
        // The files themselves are never touched.
        assert!(
            ["a.mp3", "b.mp3", "c.mp3", "sub/d.mp3"]
                .iter()
                .all(|n| dir.join(n).exists())
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
