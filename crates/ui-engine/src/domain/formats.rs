//! The audio formats jackbird opens, by extension: which files of a folder are tracks, and the MIME
//! type the player gives each; and the codec a track's mark shows. From `src/helpers/formats.ts`.

use super::types::AudioProps;
use serde::Serialize;

/// A format jackbird opens.
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct AudioFormat {
    /// Its extension (lower case, with the dot).
    pub extension: &'static str,
    /// Its MIME type.
    pub mime: &'static str,
    /// Its name.
    pub name: &'static str,
}

/// The formats, in order.
pub const AUDIO_FORMATS: [AudioFormat; 3] = [
    AudioFormat {
        extension: ".mp3",
        mime: "audio/mpeg",
        name: "MP3",
    },
    AudioFormat {
        extension: ".flac",
        mime: "audio/flac",
        name: "FLAC",
    },
    // MPEG-4 audio, AAC or Apple Lossless: its codec is told apart by `codec_label`.
    AudioFormat {
        extension: ".m4a",
        mime: "audio/mp4",
        name: "M4A",
    },
];

/// The format of a path, by its extension in any case; none for any other file.
pub fn audio_format_of(path: &str) -> Option<AudioFormat> {
    let lower = path.to_lowercase();
    AUDIO_FORMATS
        .into_iter()
        .find(|format| lower.ends_with(format.extension))
}

/// Whether a path is a track jackbird opens.
pub fn is_audio_file(path: &str) -> bool {
    audio_format_of(path).is_some()
}

/// The MIME type a track is played with, by its extension; "" for a file that is not one.
pub fn audio_mime_type(path: &str) -> &'static str {
    audio_format_of(path).map_or("", |format| format.mime)
}

/// The word a track's row shows for its format: a known format's name, else its extension in
/// capitals; "" with none.
pub fn format_label(path: &str) -> String {
    if let Some(known) = audio_format_of(path) {
        return known.name.into();
    }
    let name = path.rsplit('/').next().unwrap_or(path);
    match name.rfind('.') {
        Some(dot) if dot > 0 && dot < name.len() - 1 => name[dot + 1..].to_uppercase(),
        _ => String::new(),
    }
}

/// Above this bitrate (kbit/s) an MPEG-4 song with nothing else to tell is Apple Lossless.
const LOSSLESS_KBPS: f64 = 400.0;

/// The codec an iPod's database names (`AudioProps::kind`), in any of iTunes' languages; "" when
/// it names none.
pub fn codec_of_kind(kind: &str) -> &'static str {
    let text = kind.to_lowercase();
    if text.contains("lossless") || text.contains("alac") {
        "ALAC"
    } else if text.contains("aac") {
        "AAC"
    } else if text.contains("mpeg") || text.contains("mp3") {
        "MP3"
    } else if text.contains("aiff") {
        "AIFF"
    } else if text.contains("wav") {
        "WAV"
    } else {
        ""
    }
}

/// The codec a track's mark shows: what an iPod's database names first; else by its extension, an
/// MPEG-4 song as its sound track was read (ALAC with bits per sample, AAC with a rate), else by
/// its bitrate. `audio` is the track's.
pub fn codec_label(path: &str, audio: Option<&AudioProps>) -> String {
    let named = audio.and_then(|audio| audio.kind.as_deref()).map_or("", codec_of_kind);
    if !named.is_empty() {
        return named.into();
    }
    let label = format_label(path);
    let value = |get: fn(&AudioProps) -> f64| audio.map_or(0.0, get);
    match label.as_str() {
        "M4A" if value(|audio| audio.bits) > 0.0 => "ALAC".into(),
        "M4A" if value(|audio| audio.sample_rate) > 0.0 => "AAC".into(),
        "M4A" if value(|audio| audio.bitrate) > LOSSLESS_KBPS => "ALAC".into(),
        "M4A" | "M4P" | "M4B" | "AAC" => "AAC".into(),
        "AIF" | "AIFF" => "AIFF".into(),
        "OGG" | "OGA" => "OGG".into(),
        _ => label,
    }
}

/// The family a codec takes its colour from (`--mm-codec-<family>`); "other" for any other.
pub fn codec_family(label: &str) -> &'static str {
    match label.trim().to_uppercase().as_str() {
        "FLAC" => "flac",
        "MP3" => "mp3",
        "AAC" => "aac",
        "ALAC" => "alac",
        "WAV" | "AIFF" => "pcm",
        "OGG" | "VORBIS" | "OPUS" => "ogg",
        _ => "other",
    }
}
