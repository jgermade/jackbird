//! jackbird's own identity of a song (the owner, 2026-11-25): a UUID v4, given once, the first time
//! jackbird writes a file's tags, and kept through renames and later edits (`TXXX:jackbird
//! track_id`, `JACKBIRD_TRACK_ID`). Was `src/helpers/track-id.ts`; writing tags gives it (`library/save.rs`).

/// A UUID v4 from 16 random bytes (the first 16 of `bytes`); an error with fewer.
pub fn uuid_of(bytes: &[u8]) -> Result<String, String> {
    let mut b: [u8; 16] = bytes
        .get(..16)
        .and_then(|first| first.try_into().ok())
        .ok_or("a UUID needs 16 bytes")?;
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let hex: String = b.iter().map(|byte| format!("{byte:02x}")).collect();
    Ok(format!(
        "{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..]
    ))
}

/// A new track id, from `random`'s 16 bytes.
pub fn new_track_id(random: impl FnOnce(&mut [u8; 16])) -> String {
    let mut bytes = [0; 16];
    random(&mut bytes);
    uuid_of(&bytes).unwrap_or_default()
}

/// The track id to write with tags: the one they carry, else the file's, else `make`'s (an empty
/// one is none).
pub fn with_track_id(given: Option<&str>, current: Option<&str>, make: impl FnOnce() -> String) -> String {
    match (given, current) {
        (Some(id), _) if !id.is_empty() => id.to_string(),
        (_, Some(id)) if !id.is_empty() => id.to_string(),
        _ => make(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_one_is_a_uuid_v4_from_its_random_bytes() {
        let id = new_track_id(|bytes| bytes.fill(0xab));
        assert_eq!(id, "abababab-abab-4bab-abab-abababababab");
    }

    #[test]
    fn it_is_given_once() {
        assert_eq!(with_track_id(Some("mine"), Some("file"), || "new".into()), "mine");
        assert_eq!(with_track_id(None, Some("file"), || "new".into()), "file");
        assert_eq!(with_track_id(Some(""), None, || "new".into()), "new");
        assert_eq!(with_track_id(None, Some(""), || "new".into()), "new");
    }
}
