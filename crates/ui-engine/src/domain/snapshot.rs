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

/// A record's audio as it was, else the track's when it has one; else none (read again).
fn kept_audio(previous: Option<&MetaRecord>, track: &Track) -> Option<Option<AudioProps>> {
    previous
        .and_then(|previous| previous.audio.clone())
        .or_else(|| track.audio.clone().map(Some))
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
            // What its audio is, kept: a record without it is read again whole when the root opens
            // (`Library::hydrate`). A file that changed is, its audio unknown.
            audio: match &found.file {
                Some(_) => None,
                None => kept_audio(previous, track),
            },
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
                audio: kept_audio(previous, track),
                updated_at: previous.map_or_else(|| now_iso.into(), |previous| previous.updated_at.clone()),
            },
        );
    }
    if changed.is_empty() {
        return None;
    }
    let mut meta_snapshot = snapshot.clone();
    for (path, record) in records {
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
        applied: changed.into_iter().map(|(id, _)| id).collect(),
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
    let mut out = tracks.to_vec();
    let mut meta_snapshot = snapshot.clone();
    apply_scan_results_to(&mut out, &mut meta_snapshot, results, adding).then_some(Recorded {
        tracks: out,
        meta_snapshot,
    })
}

/// [`apply_scan_results`] on the root itself, with nothing else copied (a batch of a large
/// library's scan: P2, step 7); whether any result applied.
pub fn apply_scan_results_to(
    tracks: &mut Vec<Track>,
    snapshot: &mut MetaSnapshot,
    results: &[ScanResult],
    adding: &HashSet<String>,
) -> bool {
    let wanted: HashSet<&str> = results.iter().map(|result| result.track_id.as_str()).collect();
    let mut at: HashMap<String, usize> = tracks
        .iter()
        .enumerate()
        .filter(|(_, track)| wanted.contains(track.id.as_str()))
        .map(|(index, track)| (track.id.clone(), index))
        .collect();
    let mut any = false;
    for ScanResult {
        track_id,
        read_from,
        record,
    } in results
    {
        let index = match at.get(track_id) {
            Some(index) => *index,
            None if adding.contains(track_id) && read_from.is_empty() => {
                tracks.push(Track {
                    id: track_id.clone(),
                    name: track_id.rsplit('/').next().unwrap_or(track_id).into(),
                    relative_path: track_id.clone(),
                    size: record.size.unwrap_or(0.0),
                    checksum: String::new(),
                    metadata: record.metadata.clone(),
                    ..Track::default()
                });
                at.insert(track_id.clone(), tracks.len() - 1);
                tracks.len() - 1
            }
            None => continue,
        };
        let track = &mut tracks[index];
        if checksum_of(track) != read_from {
            continue;
        }
        track.pending = None;
        track.checksum = record.checksum.clone();
        track.full_checksum = record.full_checksum.clone();
        track.audio_checksum = record.audio_checksum.clone();
        track.size = record.size.unwrap_or(track.size);
        track.last_modified = record.last_modified;
        track.last_verified_at = record.last_verified_at.clone();
        track.metadata = record.metadata.clone();
        if let Some(audio) = &record.audio {
            track.audio = audio.clone();
        }
        snapshot.tracks.set(&track.relative_path, record.clone());
        any = true;
    }
    any
}

/// A file's cover by reference, as a scan's second pass gives it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Covered {
    /// The file.
    pub path: String,
    /// Its cover.
    pub cover: String,
}

/// A root after a scan's second pass named its files' covers: each track, and its record, takes
/// its cover where it has none. None when none applies.
pub fn apply_covers(tracks: &[Track], snapshot: &MetaSnapshot, covered: &[Covered]) -> Option<Recorded> {
    let mut out = tracks.to_vec();
    let mut meta_snapshot = snapshot.clone();
    apply_covers_to(&mut out, &mut meta_snapshot, covered).then_some(Recorded {
        tracks: out,
        meta_snapshot,
    })
}

/// [`apply_covers`] on the root itself; whether any applied.
pub fn apply_covers_to(tracks: &mut [Track], snapshot: &mut MetaSnapshot, covered: &[Covered]) -> bool {
    let cover_of: HashMap<&str, &str> = covered
        .iter()
        .map(|one| (one.path.as_str(), one.cover.as_str()))
        .collect();
    let has = |cover: &Option<String>| cover.as_deref().is_some_and(|cover| !cover.is_empty());
    let mut changed = false;
    for track in tracks.iter_mut() {
        let Some(cover) = cover_of.get(track.id.as_str()).filter(|cover| !cover.is_empty()) else {
            continue;
        };
        if has(&track.metadata.cover_data_url) {
            continue;
        }
        changed = true;
        if let Some(record) = snapshot
            .tracks
            .get(&track.relative_path)
            .filter(|record| !has(&record.metadata.cover_data_url))
        {
            let mut record = record.clone();
            record.metadata.cover_data_url = Some((*cover).into());
            snapshot.tracks.set(&track.relative_path, record);
        }
        track.metadata.cover_data_url = Some((*cover).into());
    }
    changed
}

/// A snapshot without the records of `paths`; none when it has none of them.
pub fn omit_records(snapshot: &MetaSnapshot, paths: &[String]) -> Option<MetaSnapshot> {
    if !paths.iter().any(|path| snapshot.tracks.contains(path)) {
        return None;
    }
    let gone: HashSet<&str> = paths.iter().map(String::as_str).collect();
    Some(MetaSnapshot {
        tracks: snapshot
            .tracks
            .iter()
            .filter(|(path, _)| !gone.contains(path.as_str()))
            .cloned()
            .collect(),
        ..snapshot.clone()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A track read whole (`audio` among what it found), and the root's records of it.
    fn read_whole(record_audio: bool) -> (Vec<Track>, MetaSnapshot, AudioProps) {
        let audio = AudioProps {
            duration_ms: 574.0,
            ..AudioProps::default()
        };
        let track = Track {
            id: "a.mp3".into(),
            relative_path: "a.mp3".into(),
            size: 10.0,
            last_modified: Some(1.0),
            audio: Some(audio.clone()),
            ..Track::default()
        };
        let mut snapshot = MetaSnapshot::default();
        snapshot.tracks.set(
            "a.mp3",
            MetaRecord {
                size: Some(10.0),
                last_modified: Some(1.0),
                audio: record_audio.then(|| Some(audio.clone())),
                ..MetaRecord::default()
            },
        );
        (vec![track], snapshot, audio)
    }

    /// A record without its audio is read again whole when its root opens: the checksums found
    /// for a track keep it (they were what dropped it, so every other opening read all again).
    #[test]
    fn checksums_found_keep_the_records_audio() {
        let sums = |read_from: &str| Sums {
            track_id: "a.mp3".into(),
            read_from: read_from.into(),
            full_checksum: "f".into(),
            audio_checksum: "a".into(),
            size: 10.0,
            last_modified: 1.0,
        };
        for record_audio in [true, false] {
            let (tracks, snapshot, audio) = read_whole(record_audio);
            let summed = apply_sums(&tracks, &snapshot, &[sums("")], "now").expect("applied");
            let record = summed.root.meta_snapshot.tracks.get("a.mp3").unwrap();
            assert_eq!(record.audio, Some(Some(audio.clone())), "in bulk");
            assert_eq!(record.checksum, "f");

            let found = Verification {
                full_checksum: "f".into(),
                audio_checksum: "a".into(),
                file: None,
            };
            let verified = apply_verification(&tracks, &snapshot, "a.mp3", "", &found, "now").expect("applied");
            let record = verified.meta_snapshot.tracks.get("a.mp3").unwrap();
            assert_eq!(record.audio, Some(Some(audio)), "by the verifier");
        }
        // A file that changed under the verifier: its audio is unknown, read again next time.
        let (tracks, snapshot, _) = read_whole(true);
        let found = Verification {
            full_checksum: "g".into(),
            audio_checksum: "b".into(),
            file: Some(ChangedFile {
                metadata: TrackMetadata::default(),
                size: 11.0,
                last_modified: Some(2.0),
            }),
        };
        let verified = apply_verification(&tracks, &snapshot, "a.mp3", "", &found, "now").expect("applied");
        assert_eq!(verified.meta_snapshot.tracks.get("a.mp3").unwrap().audio, None);
    }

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
