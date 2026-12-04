//! A root's `.meta/mp3-manager.json` and what the background verifier, the scan and its second
//! pass write to it and to the root's tracks. From `src/helpers/snapshot.ts`. A root here is its
//! tracks and its snapshot: the rest of it is the host's, and stays as it is.

use super::types::{AudioProps, MetaRecord, MetaSnapshot, Ordered, Track, TrackMetadata};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// A snapshot with no tracks.
pub fn empty_snapshot() -> MetaSnapshot {
    MetaSnapshot {
        version: 1,
        tracks: Ordered::default(),
        artists: None,
    }
}

/// Reads `.meta/mp3-manager.json` from its text; anything that is not a version-1 snapshot with
/// tracks reads as empty.
pub fn parse_meta_snapshot(raw: &str) -> MetaSnapshot {
    let text = raw.trim();
    if text.is_empty() {
        return empty_snapshot();
    }
    match serde_json::from_str::<MetaSnapshot>(text) {
        Ok(snapshot) if snapshot.version == 1 => snapshot,
        _ => empty_snapshot(),
    }
}

/// The snapshot as the file stores it: JSON, indented by two spaces, its keys in their order and
/// its whole numbers as JavaScript writes them.
pub fn serialize_meta_snapshot(snapshot: &MetaSnapshot) -> String {
    serde_json::to_string_pretty(snapshot).expect("a snapshot as JSON")
}

/// The checksum the library holds for a track: the full one, else the legacy one.
pub fn checksum_of(track: &Track) -> &str {
    track
        .full_checksum
        .as_deref()
        .filter(|sum| !sum.is_empty())
        .unwrap_or(&track.checksum)
}

/// The file as it is now, when it changed outside the app.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ChangedFile {
    /// Its tags.
    pub metadata: TrackMetadata,
    /// Its size.
    pub size: f64,
    /// Its date.
    #[serde(default)]
    pub last_modified: Option<f64>,
}

/// What the background verifier found in a track's file.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Verification {
    /// The whole file's checksum.
    pub full_checksum: String,
    /// Its audio's.
    pub audio_checksum: String,
    /// The file, when it changed.
    #[serde(default)]
    pub file: Option<ChangedFile>,
}

/// A root's tracks and snapshot, after a change.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Recorded {
    /// Its tracks.
    pub tracks: Vec<Track>,
    /// Its snapshot.
    pub meta_snapshot: MetaSnapshot,
}

/// A root after the verifier checked one track; none when the result no longer applies (the
/// track gone, or its checksum not `read_from`).
pub fn apply_verification(
    tracks: &[Track],
    snapshot: &MetaSnapshot,
    track_id: &str,
    read_from: &str,
    found: &Verification,
    now_iso: &str,
) -> Option<Recorded> {
    let track = tracks.iter().find(|item| item.id == track_id)?;
    if checksum_of(track) != read_from {
        return None;
    }
    let (metadata, size, last_modified) = match &found.file {
        Some(file) => (file.metadata.clone(), file.size, file.last_modified),
        None => (track.metadata.clone(), track.size, track.last_modified),
    };
    let verified = Track {
        metadata: metadata.clone(),
        size,
        last_modified,
        checksum: found.full_checksum.clone(),
        full_checksum: Some(found.full_checksum.clone()),
        audio_checksum: Some(found.audio_checksum.clone()),
        last_verified_at: Some(now_iso.into()),
        ..track.clone()
    };
    let previous = snapshot.tracks.get(&track.relative_path);
    let mut meta_snapshot = snapshot.clone();
    meta_snapshot.tracks.set(
        &track.relative_path,
        MetaRecord {
            checksum: found.full_checksum.clone(),
            full_checksum: Some(found.full_checksum.clone()),
            audio_checksum: Some(found.audio_checksum.clone()),
            size: Some(size),
            last_modified,
            last_verified_at: Some(now_iso.into()),
            metadata,
            audio: None,
            updated_at: match previous {
                Some(previous) if found.file.is_none() => previous.updated_at.clone(),
                _ => now_iso.into(),
            },
        },
    );
    let tracks = tracks
        .iter()
        .map(|item| {
            if std::ptr::eq(item, track) {
                verified.clone()
            } else {
                item.clone()
            }
        })
        .collect();
    Some(Recorded { tracks, meta_snapshot })
}

/// One file's checksums worked out in bulk, with its size and date then.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Sums {
    /// The track.
    pub track_id: String,
    /// The checksum it had when read.
    pub read_from: String,
    /// The whole file's checksum.
    pub full_checksum: String,
    /// Its audio's.
    pub audio_checksum: String,
    /// Its size then.
    pub size: f64,
    /// Its date then.
    pub last_modified: f64,
}

/// A root after a batch of checksums, and which tracks took them; none when none applies.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Summed {
    /// The root's tracks and snapshot.
    #[serde(flatten)]
    pub root: Recorded,
    /// The tracks that took theirs.
    pub applied: Vec<String>,
}

/// A root after a batch of checksums worked out in bulk, in one pass; left out a track gone, saved
/// since, or whose file changed since its tags were read. None when none applies.
pub fn apply_sums(tracks: &[Track], snapshot: &MetaSnapshot, sums: &[Sums], now_iso: &str) -> Option<Summed> {
    let by_id: HashMap<&str, &Track> = tracks.iter().map(|item| (item.id.as_str(), item)).collect();
    let mut changed: Ordered<Track> = Ordered::default();
    let mut records: Ordered<MetaRecord> = Ordered::default();
    for sum in sums {
        let Some(track) = by_id.get(sum.track_id.as_str()) else {
            continue;
        };
        if checksum_of(track) != sum.read_from
            || track.size != sum.size
            || track.last_modified != Some(sum.last_modified)
        {
            continue;
        }
        changed.set(
            &track.id,
            Track {
                checksum: sum.full_checksum.clone(),
                full_checksum: Some(sum.full_checksum.clone()),
                audio_checksum: Some(sum.audio_checksum.clone()),
                last_verified_at: Some(now_iso.into()),
                ..(*track).clone()
            },
        );
        let previous = snapshot.tracks.get(&track.relative_path);
        records.set(
            &track.relative_path,
            MetaRecord {
                checksum: sum.full_checksum.clone(),
                full_checksum: Some(sum.full_checksum.clone()),
                audio_checksum: Some(sum.audio_checksum.clone()),
                size: Some(track.size),
                last_modified: track.last_modified,
                last_verified_at: Some(now_iso.into()),
                metadata: track.metadata.clone(),
                audio: None,
                updated_at: previous.map_or_else(|| now_iso.into(), |previous| previous.updated_at.clone()),
            },
        );
    }
    if changed.0.is_empty() {
        return None;
    }
    let mut meta_snapshot = snapshot.clone();
    for (path, record) in records.0 {
        meta_snapshot.tracks.set(&path, record);
    }
    Some(Summed {
        root: Recorded {
            tracks: tracks
                .iter()
                .map(|item| changed.get(&item.id).unwrap_or(item).clone())
                .collect(),
            meta_snapshot,
        },
        applied: changed.0.into_iter().map(|(id, _)| id).collect(),
    })
}

/// What the initial scan read from one file.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ScanResult {
    /// The track.
    pub track_id: String,
    /// The checksum its track had when the file was read.
    pub read_from: String,
    /// The file's record, as read.
    pub record: MetaRecord,
}

/// A root after the initial scan read a batch of files; a file new to the library, among
/// `adding`, becomes a track at the end. None when no result applies.
pub fn apply_scan_results(
    tracks: &[Track],
    snapshot: &MetaSnapshot,
    results: &[ScanResult],
    adding: &HashSet<String>,
) -> Option<Recorded> {
    let by_id: HashMap<&str, &Track> = tracks.iter().map(|item| (item.id.as_str(), item)).collect();
    let mut changed: Ordered<Track> = Ordered::default();
    let mut added: Vec<String> = Vec::new();
    let mut records: Ordered<MetaRecord> = Ordered::default();
    for ScanResult {
        track_id,
        read_from,
        record,
    } in results
    {
        let mut track = changed
            .get(track_id)
            .cloned()
            .or_else(|| by_id.get(track_id.as_str()).map(|track| (*track).clone()));
        if track.is_none() && adding.contains(track_id) && read_from.is_empty() {
            track = Some(Track {
                id: track_id.clone(),
                name: track_id.rsplit('/').next().unwrap_or(track_id).into(),
                relative_path: track_id.clone(),
                size: record.size.unwrap_or(0.0),
                checksum: String::new(),
                metadata: record.metadata.clone(),
                ..Track::default()
            });
            added.push(track_id.clone());
        }
        let Some(track) = track.filter(|track| checksum_of(track) == read_from) else {
            continue;
        };
        changed.set(
            track_id,
            Track {
                pending: None,
                checksum: record.checksum.clone(),
                full_checksum: record.full_checksum.clone(),
                audio_checksum: record.audio_checksum.clone(),
                size: record.size.unwrap_or(track.size),
                last_modified: record.last_modified,
                last_verified_at: record.last_verified_at.clone(),
                metadata: record.metadata.clone(),
                audio: match &record.audio {
                    Some(audio) => audio.clone(),
                    None => track.audio.clone(),
                },
                ..track.clone()
            },
        );
        records.set(&track.relative_path, record.clone());
    }
    if changed.0.is_empty() {
        return None;
    }
    let mut out: Vec<Track> = tracks
        .iter()
        .map(|item| changed.get(&item.id).unwrap_or(item).clone())
        .collect();
    for track_id in &added {
        if let Some(track) = changed.get(track_id) {
            out.push(track.clone());
        }
    }
    let mut meta_snapshot = snapshot.clone();
    for (path, record) in records.0 {
        meta_snapshot.tracks.set(&path, record);
    }
    Some(Recorded {
        tracks: out,
        meta_snapshot,
    })
}

/// A file's cover by reference, as a scan's second pass gives it.
#[derive(Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Covered {
    /// The file.
    pub path: String,
    /// Its cover.
    pub cover: String,
}

/// A root after a scan's second pass named its files' covers: each track, and its record, takes
/// its cover where it has none. None when none applies.
pub fn apply_covers(tracks: &[Track], snapshot: &MetaSnapshot, covered: &[Covered]) -> Option<Recorded> {
    let cover_of: HashMap<&str, &str> = covered
        .iter()
        .map(|one| (one.path.as_str(), one.cover.as_str()))
        .collect();
    let has = |cover: &Option<String>| cover.as_deref().is_some_and(|cover| !cover.is_empty());
    let mut meta_snapshot = snapshot.clone();
    let mut changed = false;
    let out = tracks
        .iter()
        .map(|track| {
            let Some(cover) = cover_of.get(track.id.as_str()).filter(|cover| !cover.is_empty()) else {
                return track.clone();
            };
            if has(&track.metadata.cover_data_url) {
                return track.clone();
            }
            changed = true;
            if let Some(record) = snapshot
                .tracks
                .get(&track.relative_path)
                .filter(|record| !has(&record.metadata.cover_data_url))
            {
                let mut record = record.clone();
                record.metadata.cover_data_url = Some((*cover).into());
                meta_snapshot.tracks.set(&track.relative_path, record);
            }
            let mut track = track.clone();
            track.metadata.cover_data_url = Some((*cover).into());
            track
        })
        .collect();
    changed.then_some(Recorded {
        tracks: out,
        meta_snapshot,
    })
}

/// A snapshot without the records of `paths`; none when it has none of them.
pub fn omit_records(snapshot: &MetaSnapshot, paths: &[String]) -> Option<MetaSnapshot> {
    if !paths.iter().any(|path| snapshot.tracks.contains(path)) {
        return None;
    }
    let gone: HashSet<&str> = paths.iter().map(String::as_str).collect();
    Some(MetaSnapshot {
        tracks: Ordered(
            snapshot
                .tracks
                .0
                .iter()
                .filter(|(path, _)| !gone.contains(path.as_str()))
                .cloned()
                .collect(),
        ),
        ..snapshot.clone()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As `snapshot.test.ts` has it: the files new to the library are a set, which JSON cannot carry.
    #[test]
    fn a_file_new_to_the_library_becomes_a_track_at_the_end_once() {
        let known = Track {
            id: "Jazz/hunter.mp3".into(),
            name: "hunter.mp3".into(),
            relative_path: "Jazz/hunter.mp3".into(),
            checksum: "old".into(),
            ..Track::default()
        };
        let record = MetaRecord {
            checksum: String::new(),
            size: Some(2000.0),
            metadata: TrackMetadata {
                title: "Freddie".into(),
                ..TrackMetadata::default()
            },
            updated_at: "now".into(),
            ..MetaRecord::default()
        };
        let result = |read_from: &str| ScanResult {
            track_id: "Jazz/freddie.mp3".into(),
            read_from: read_from.into(),
            record: record.clone(),
        };
        let adding = HashSet::from(["Jazz/freddie.mp3".to_string()]);
        let snapshot = empty_snapshot();
        let next = apply_scan_results(
            std::slice::from_ref(&known),
            &snapshot,
            &[result(""), result("")],
            &adding,
        )
        .expect("applied");
        assert_eq!(next.tracks.len(), 2);
        let added = &next.tracks[1];
        assert_eq!(
            (
                added.id.as_str(),
                added.name.as_str(),
                added.metadata.title.as_str(),
                added.size
            ),
            ("Jazz/freddie.mp3", "freddie.mp3", "Freddie", 2000.0)
        );
        assert_eq!(next.meta_snapshot.tracks.get("Jazz/freddie.mp3"), Some(&record));
        assert_eq!(
            apply_scan_results(std::slice::from_ref(&known), &snapshot, &[result("")], &HashSet::new()),
            None
        );
        assert_eq!(
            apply_scan_results(std::slice::from_ref(&known), &snapshot, &[result("old")], &adding),
            None
        );
    }
}
