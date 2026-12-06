//! Sending songs to an iPod, worked out before anything is sent: which files can go (MP3 and AAC to
//! Apple's library; to Rockbox's, where in its `Music/` each lands, by a pattern as a drop's), and
//! which look like songs the iPod has already (the same title and artist, case, accents and
//! punctuation aside). And an iPod opened in a browser: where its databases are, its covers' names,
//! its songs' fields. From `src/helpers/ipod.ts`.

use super::cover::cover_ref;
use super::drop::drop_path;
use super::format::decimal;
use super::js;
use super::metadata::is_compilation;
use super::rename::safe_name;
use super::search::{is_letter_or_number, is_mark};
use super::types::TrackMetadata;
use icu_normalizer::DecomposingNormalizerBorrowed;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// A song as compared: its title and artist.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[serde(default)]
pub struct SongName {
    /// Its title.
    pub title: String,
    /// Its artist.
    pub artist: String,
}

/// A name in lower case, without accents, spaces or punctuation: "Don’t Stop" and "dont stop" match.
pub fn folded(name: &str) -> String {
    let decomposed = DecomposingNormalizerBorrowed::new_nfd().normalize(name);
    let unmarked: String = decomposed.chars().filter(|&c| !is_mark(c)).collect();
    unmarked
        .to_lowercase()
        .chars()
        .filter(|&c| is_letter_or_number(c))
        .collect()
}

/// The key two songs match by.
pub fn song_key(title: &str, artist: &str) -> String {
    format!("{}\u{0}{}", folded(title), folded(artist))
}

/// The positions of the `candidates` that look like songs already in `existing` (or like an
/// earlier candidate: one file sent twice). A song with no title is never a duplicate: there is
/// nothing to tell it by.
pub fn likely_duplicates(candidates: &[SongName], existing: &[SongName]) -> Vec<usize> {
    let mut seen: HashSet<String> = existing
        .iter()
        .filter(|song| !folded(&song.title).is_empty())
        .map(|song| song_key(&song.title, &song.artist))
        .collect();
    let mut out = Vec::new();
    for (index, song) in candidates.iter().enumerate() {
        if folded(&song.title).is_empty() {
            continue;
        }
        if !seen.insert(song_key(&song.title, &song.artist)) {
            out.push(index);
        }
    }
    out
}

/// Where a song sent to an iPod's Rockbox library lands in its root folder, by the owner's layout.
pub const DEFAULT_ROCKBOX_PATTERN: &str = "%artist% - %album%/%track% - %title%";
/// The pattern a compilation sent to Rockbox's library lands by.
pub const DEFAULT_ROCKBOX_COMPILATION_PATTERN: &str = "%album%/%track% - %artist% - %title%";
/// The part of a root folder that is a song's format's folder, as the drive names it.
pub const ROCKBOX_FORMAT: &str = "%format%";
/// The folder of the drive songs sent to Rockbox's library go in, from its root.
pub const DEFAULT_ROCKBOX_ROOT: &str = "Music/%format%";

/// Where songs sent to Rockbox's library go: a root folder and a pattern, and a pair for the
/// compilations.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RockboxLayout {
    /// Everyone's root folder.
    pub root: String,
    /// Everyone's pattern.
    pub pattern: String,
    /// The compilations' root folder; blank, everyone's.
    pub compilation_root: String,
    /// The compilations' pattern; blank, everyone's.
    pub compilation_pattern: String,
}

impl Default for RockboxLayout {
    fn default() -> Self {
        RockboxLayout {
            root: DEFAULT_ROCKBOX_ROOT.into(),
            pattern: DEFAULT_ROCKBOX_PATTERN.into(),
            compilation_root: DEFAULT_ROCKBOX_ROOT.into(),
            compilation_pattern: DEFAULT_ROCKBOX_COMPILATION_PATTERN.into(),
        }
    }
}

/// A root folder as written, tidied: its parts trimmed and made safe, empty ones left out,
/// `%format%` kept (any case). Empty when it is none Rockbox's library may have: the drive's root,
/// Apple's folder (`iPod_Control`), or with a hidden part (`.rockbox`) or `..`.
pub fn rockbox_folder(root: &str) -> String {
    let parts: Vec<String> = root
        .split('/')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(|part| {
            if part.to_lowercase() == ROCKBOX_FORMAT {
                ROCKBOX_FORMAT.into()
            } else if part.starts_with('.') {
                part.into()
            } else {
                safe_name(part)
            }
        })
        .collect();
    if parts.is_empty()
        || parts.iter().any(|part| part.is_empty() || part.starts_with('.'))
        || parts[0].to_lowercase() == "ipod_control"
    {
        return String::new();
    }
    parts.join("/")
}

fn ends_with_any(path: &str, extensions: &[&str]) -> bool {
    let lower = path.to_lowercase();
    extensions.iter().any(|extension| lower.ends_with(extension))
}

/// Which files Rockbox's library takes from jackbird: what it plays and the app reads.
pub fn is_rockbox_sendable(path: &str) -> bool {
    ends_with_any(path, &[".mp3", ".flac", ".m4a"])
}

/// Where a song lands in Rockbox's library: its root folder (tidied; empty when refused), and its
/// path in it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct RockboxPlace {
    /// The root folder.
    pub folder: String,
    /// The path in it.
    pub path: String,
}

/// Where a song goes in Rockbox's library by `layout`: the compilations' root and pattern for one
/// its tags mark so (each, when blank, everyone's), else everyone's; its path by the pattern as a
/// dropped song's, its file's extension kept.
pub fn rockbox_place(name: &str, metadata: &TrackMetadata, layout: &RockboxLayout) -> RockboxPlace {
    let compilation = is_compilation(metadata);
    let root = if compilation && !layout.compilation_root.trim().is_empty() {
        &layout.compilation_root
    } else {
        &layout.root
    };
    let pattern = if compilation && !layout.compilation_pattern.trim().is_empty() {
        &layout.compilation_pattern
    } else {
        &layout.pattern
    };
    RockboxPlace {
        folder: rockbox_folder(root),
        path: drop_path(pattern, name, metadata),
    }
}

/// A place as the send dialog shows it, from the drive's root: `%format%` the file's extension.
pub fn rockbox_shown(place: &RockboxPlace) -> String {
    let path = &place.path;
    let name_start = path.rfind('/').map_or(0, |slash| slash + 1);
    let format = match path.rfind('.') {
        Some(dot) if dot > name_start => path[dot + 1..].to_lowercase(),
        _ => String::new(),
    };
    let folder = place
        .folder
        .split('/')
        .map(|part| if part == ROCKBOX_FORMAT { format.as_str() } else { part })
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("/");
    if folder.is_empty() {
        path.clone()
    } else {
        format!("{folder}/{path}")
    }
}

/// A song of the app's folders that could be sent: to Apple's library, and whether Rockbox's takes
/// it, with its name and tags.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct SendCandidate {
    /// Its root's id.
    pub root: String,
    /// Its path in the root.
    pub path: String,
    /// Its file's name.
    pub name: String,
    /// Its tags.
    pub metadata: TrackMetadata,
    /// Its title, as compared.
    pub title: String,
    /// Its artist, as compared.
    pub artist: String,
    /// Apple's library takes it.
    pub apple: bool,
    /// Rockbox's takes it.
    pub rockbox: bool,
}

/// The library of an iPod a send goes to.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum SendLibrary {
    /// Apple's database.
    Apple,
    /// The drive as Rockbox lists it.
    Rockbox,
}

/// What a send takes, and how many stay out.
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
pub struct Sendable {
    /// The files it takes.
    pub files: Vec<SendCandidate>,
    /// How many stay out.
    pub skipped: usize,
}

/// What a send to `library` takes of `candidates`, and how many stay out.
pub fn sendable_to(candidates: &[SendCandidate], library: SendLibrary) -> Sendable {
    let files: Vec<SendCandidate> = candidates
        .iter()
        .filter(|one| match library {
            SendLibrary::Apple => one.apple,
            SendLibrary::Rockbox => one.rockbox,
        })
        .cloned()
        .collect();
    Sendable {
        skipped: candidates.len() - files.len(),
        files,
    }
}

/// Whether a file can be sent to an iPod: an MP3, or an AAC song (`.m4a`; one whose audio has bits
/// per sample is Apple Lossless, which stays out for now). `bits`: its audio's, where known.
pub fn is_sendable(path: &str, bits: Option<f64>) -> bool {
    let name = path.to_lowercase();
    name.ends_with(".mp3") || (name.ends_with(".m4a") && !bits.is_some_and(|bits| bits > 0.0))
}

/// An iPod's databases, where its firmware keeps them, the one read first first.
pub const IPOD_DATABASES: [&str; 2] = ["iPod_Control/iTunes/iTunesCDB", "iPod_Control/iTunes/iTunesDB"];

/// Where an iPod keeps its covers' database and image files.
pub const IPOD_ARTWORK: &str = "iPod_Control/Artwork";

/// The name a cover of image `id` on the iPod at `root` goes by, as the desktop app names it:
/// `root`'s UTF-8 hashed twice (FNV-1a, two seeds), a dash, the ID in hex, ".png".
pub fn ipod_cover_name(root: &str, id: u64) -> String {
    let hash = |seed: u32| {
        root.bytes()
            .fold(seed, |h, byte| (h ^ u32::from(byte)).wrapping_mul(0x0100_0193))
    };
    format!(
        "{:08x}{:08x}-{id:x}.png",
        hash(0x811c_9dc5),
        hash(0x0100_0193 ^ 0x6970_6f64)
    )
}

/// A song of an iPod's database, as listed.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ListedSong {
    /// Its title.
    pub title: String,
    /// Its artist.
    pub artist: String,
    /// Its album.
    pub album: String,
    /// Its album's artist.
    pub album_artist: String,
    /// Its genre.
    pub genre: String,
    /// Its year.
    pub year: String,
    /// Its track.
    pub track_number: String,
    /// Its disc.
    pub disc_number: String,
    /// Part of a compilation.
    pub compilation: bool,
    /// Beats per minute, 0 for none.
    pub bpm: Option<f64>,
}

/// A listed song's fields as the library holds them, its cover by reference when it has one.
pub fn ipod_song_metadata(song: &ListedSong, cover: Option<&str>) -> TrackMetadata {
    TrackMetadata {
        title: song.title.clone(),
        artist: song.artist.clone(),
        album: song.album.clone(),
        year: song.year.clone(),
        genre: song.genre.clone(),
        track_number: song.track_number.clone(),
        disc_number: song.disc_number.clone(),
        album_artist: song.album_artist.clone(),
        compilation: if song.compilation { "1".into() } else { String::new() },
        bpm: match song.bpm {
            Some(bpm) if bpm != 0.0 && !bpm.is_nan() => js::number_text(bpm),
            _ => String::new(),
        },
        cover_data_url: cover.map(cover_ref),
        ..TrackMetadata::default()
    }
}

/// `items` in groups of `size` (the last one shorter), in order.
pub fn in_groups<T: Clone>(items: &[T], size: f64) -> Vec<Vec<T>> {
    let step = size.floor().max(1.0) as usize;
    items.chunks(step).map(<[T]>::to_vec).collect()
}

/// The row key that shows the iPod's own sheet in Details: no row of the tree has it.
pub const IPOD_ROW: &str = "@ipod";

/// What the model is known by: the locale key of its name (`ipod.model.*`).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
#[allow(missing_docs)]
pub enum IpodModelKey {
    Nano7,
    Nano67,
    Nano5,
    Hash58,
    Older,
    Unknown,
}

/// What an iPod's device facts and database tell of its model.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ModelClues {
    /// `SysInfoExtended`'s `FamilyID`.
    pub family_id: Option<String>,
    /// The database's checksum scheme.
    pub checksum: Option<i64>,
}

/// The iPod's model, as far as its files tell: `SysInfoExtended`'s `FamilyID` where it is known
/// (18, the nano 7G), else the family its database's checksum scheme points to.
pub fn ipod_model(clues: &ModelClues) -> IpodModelKey {
    if clues.family_id.as_deref().map(str::trim) == Some("18") {
        return IpodModelKey::Nano7;
    }
    match clues.checksum {
        Some(3) => IpodModelKey::Nano67,
        Some(2) => IpodModelKey::Nano5,
        Some(1) => IpodModelKey::Hash58,
        Some(0) => IpodModelKey::Older,
        _ => IpodModelKey::Unknown,
    }
}

/// What a drive's space is: known where the system said (the desktop app), else only the music's.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Default)]
#[serde(default)]
pub struct IpodUsage {
    /// Its size.
    pub total: Option<f64>,
    /// What is free.
    pub free: Option<f64>,
    /// What is used.
    pub used: Option<f64>,
    /// What is used, of its size.
    pub fraction: Option<f64>,
    /// Its music's bytes.
    pub music: f64,
}

/// The space of an iPod's drive (`total` and `free`, none where unknown) and its music's bytes.
pub fn ipod_usage(total: Option<f64>, free: Option<f64>, music: f64) -> IpodUsage {
    match (total, free) {
        (Some(total), Some(free)) if total > 0.0 => {
            let used = (total - free).max(0.0);
            IpodUsage {
                total: Some(total),
                free: Some(free),
                used: Some(used),
                fraction: Some((used / total).min(1.0)),
                music,
            }
        }
        _ => IpodUsage {
            music,
            ..IpodUsage::default()
        },
    }
}

/// A library's songs, albums, artists and bytes.
#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
pub struct LibraryCounts {
    /// Its songs.
    pub songs: usize,
    /// Its albums.
    pub albums: usize,
    /// Its artists.
    pub artists: usize,
    /// Its bytes.
    pub bytes: f64,
}

/// A library's songs, albums, artists and bytes, from each song's size and tags. An album is told
/// by its artist and title.
pub fn library_counts<'a>(tracks: impl IntoIterator<Item = (f64, &'a TrackMetadata)>) -> LibraryCounts {
    let mut albums = HashSet::new();
    let mut artists = HashSet::new();
    let mut songs = 0;
    let mut bytes = 0.0;
    for (size, metadata) in tracks {
        songs += 1;
        bytes += size;
        let artist = if metadata.album_artist.is_empty() {
            &metadata.artist
        } else {
            &metadata.album_artist
        }
        .trim();
        if !metadata.artist.trim().is_empty() {
            artists.insert(folded(&metadata.artist));
        }
        if !metadata.album.trim().is_empty() {
            albums.insert(format!("{}\u{0}{}", folded(artist), folded(&metadata.album)));
        }
    }
    LibraryCounts {
        songs,
        albums: albums.len(),
        artists: artists.len(),
        bytes,
    }
}

/// A drive's size as its system shows it: decimal units, one decimal ("15.8 GB", "980 MB"), in
/// `language`.
pub fn format_drive_size(bytes: f64, language: &str) -> String {
    let (value, unit) = if bytes >= 1e9 {
        (bytes / 1e9, "GB")
    } else if bytes >= 1e6 {
        (bytes / 1e6, "MB")
    } else {
        (bytes / 1e3, "KB")
    };
    format!("{} {unit}", decimal(value, language, 1))
}

/// The kinds of content an iPod's space bar tells apart, in its order.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
#[allow(missing_docs)]
pub enum ContentKind {
    Music,
    Covers,
    Photos,
    Rockbox,
    Other,
}

/// A part of the space bar: a kind and its bytes.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct UsagePart {
    /// Its kind.
    pub kind: ContentKind,
    /// Its bytes.
    pub bytes: f64,
}

/// The bytes of what an iPod holds besides its music, each where known.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Default)]
#[serde(default)]
pub struct IpodContent {
    /// Its covers.
    pub artwork: Option<f64>,
    /// Its photos.
    pub photos: Option<f64>,
    /// Rockbox's own folder.
    pub rockbox: Option<f64>,
}

/// The parts of an iPod's used space, in the bar's order: its music, covers, photos and Rockbox
/// (each as known, unknown ones as 0), then "other", what is used and is none of them (never below
/// 0). Parts of 0 bytes are left out. None when the drive's use is unknown.
pub fn usage_parts(usage: &IpodUsage, content: &IpodContent) -> Vec<UsagePart> {
    let Some(used) = usage.used else {
        return Vec::new();
    };
    let part = |kind, bytes| UsagePart { kind, bytes };
    let mut parts = vec![
        part(ContentKind::Music, usage.music),
        part(ContentKind::Covers, content.artwork.unwrap_or(0.0)),
        part(ContentKind::Photos, content.photos.unwrap_or(0.0)),
        part(ContentKind::Rockbox, content.rockbox.unwrap_or(0.0)),
    ];
    let told: f64 = parts.iter().map(|part| part.bytes).sum();
    parts.push(part(ContentKind::Other, (used - told).max(0.0)));
    parts.retain(|part| part.bytes > 0.0);
    parts
}

/// The files of an iPod's drive that Rockbox's library holds, as its database lists them: every
/// file, but none under a folder that holds a `database.ignore` (a folder below it that holds a
/// `database.unignore` counts again), none whose path has a part starting with ".", and none of
/// Apple's songs under `iPod_Control/`, which the Apple library shows.
pub fn rockbox_library_paths(paths: &[String]) -> Vec<String> {
    let marked = |name: &str| -> HashSet<&str> {
        let suffix = format!("/{name}");
        paths
            .iter()
            .filter(|path| path.as_str() == name || path.ends_with(&suffix))
            .map(|path| &path[..path.len().saturating_sub(name.len() + 1)])
            .collect()
    };
    let ignore = marked("database.ignore");
    let unignore = marked("database.unignore");
    let ignored = |path: &str| {
        let parts: Vec<&str> = path.split('/').collect();
        let folders = &parts[..parts.len() - 1];
        let mut out = false;
        for depth in 0..=folders.len() {
            let folder = folders[..depth].join("/");
            if ignore.contains(folder.as_str()) {
                out = true;
            }
            if unignore.contains(folder.as_str()) {
                out = false;
            }
        }
        out
    };
    let apple = |path: &str| path.split('/').next().unwrap_or_default().to_lowercase() == "ipod_control";
    paths
        .iter()
        .filter(|path| !apple(path) && !path.split('/').any(|part| part.starts_with('.')) && !ignored(path))
        .cloned()
        .collect()
}
