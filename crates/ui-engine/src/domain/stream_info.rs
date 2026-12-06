//! What a track's audio is, read from the start of its file: the codec, the sample rate, and the bit
//! depth (FLAC) or the bitrate (MP3, with whether it varies). An ID3v2 tag in front is skipped. From
//! `src/helpers/stream-info.ts`.

use serde::Serialize;

/// The audio's codec and its numbers.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(tag = "codec")]
pub enum StreamInfo {
    /// FLAC: its depth.
    #[serde(rename = "FLAC")]
    Flac {
        /// Hz.
        rate: u32,
        /// Bits per sample.
        bits: u32,
        /// Channels.
        channels: u32,
    },
    /// MP3: its bitrate, a VBR file's mean.
    #[serde(rename = "MP3")]
    Mp3 {
        /// Hz.
        rate: u32,
        /// kbit/s.
        kbps: u32,
        /// A variable bitrate.
        vbr: bool,
        /// Channels.
        channels: u32,
    },
}

fn ascii(bytes: &[u8], at: usize, text: &str) -> bool {
    bytes.get(at..at + text.len()) == Some(text.as_bytes())
}

fn byte(bytes: &[u8], at: usize) -> u32 {
    u32::from(bytes.get(at).copied().unwrap_or(0))
}

/// Where the audio starts: after an ID3v2 tag (its header, size and footer), or at 0.
pub fn audio_start(bytes: &[u8]) -> usize {
    if !ascii(bytes, 0, "ID3") || bytes.len() < 10 {
        return 0;
    }
    let size = ((byte(bytes, 6) & 0x7f) << 21)
        | ((byte(bytes, 7) & 0x7f) << 14)
        | ((byte(bytes, 8) & 0x7f) << 7)
        | (byte(bytes, 9) & 0x7f);
    let footer = if byte(bytes, 5) & 0x10 != 0 { 10 } else { 0 };
    10 + size as usize + footer
}

/// How many bytes of a file's start `stream_info` needs, once it has the first ten.
pub fn stream_info_needs(head: &[u8]) -> usize {
    audio_start(head) + 8192
}

fn flac_info(bytes: &[u8], at: usize) -> Option<StreamInfo> {
    if byte(bytes, at + 4) & 0x7f != 0 || at + 8 + 18 > bytes.len() {
        return None;
    }
    let data = at + 8;
    let rate = (byte(bytes, data + 10) << 12) | (byte(bytes, data + 11) << 4) | (byte(bytes, data + 12) >> 4);
    let channels = ((byte(bytes, data + 12) >> 1) & 0x07) + 1;
    let bits = (((byte(bytes, data + 12) & 0x01) << 4) | (byte(bytes, data + 13) >> 4)) + 1;
    (rate > 0).then_some(StreamInfo::Flac { rate, bits, channels })
}

const KBPS_V1: [u32; 15] = [0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320];
const KBPS_V2: [u32; 15] = [0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160];
const RATES: [u32; 3] = [44100, 48000, 32000];

struct Frame {
    at: usize,
    length: usize,
    rate: u32,
    kbps: u32,
    mpeg1: bool,
    mono: bool,
}

fn frame_at(bytes: &[u8], at: usize) -> Option<Frame> {
    if at + 4 > bytes.len() || bytes[at] != 0xff || bytes[at + 1] & 0xe0 != 0xe0 {
        return None;
    }
    let version = (bytes[at + 1] >> 3) & 0x03;
    let layer = (bytes[at + 1] >> 1) & 0x03;
    let bitrate_index = usize::from(bytes[at + 2] >> 4);
    let rate_index = usize::from((bytes[at + 2] >> 2) & 0x03);
    if version == 1 || layer != 1 || bitrate_index == 0 || bitrate_index == 15 || rate_index == 3 {
        return None;
    }
    let mpeg1 = version == 3;
    let rate = RATES[rate_index]
        / if mpeg1 {
            1
        } else if version == 2 {
            2
        } else {
            4
        };
    let kbps = if mpeg1 { KBPS_V1 } else { KBPS_V2 }[bitrate_index];
    let padding = usize::from((bytes[at + 2] >> 1) & 0x01);
    let length = ((if mpeg1 { 144 } else { 72 }) * kbps as usize * 1000) / rate as usize + padding;
    let mono = bytes[at + 3] >> 6 == 3;
    Some(Frame {
        at,
        length,
        rate,
        kbps,
        mpeg1,
        mono,
    })
}

fn word(bytes: &[u8], at: usize) -> u32 {
    (byte(bytes, at) << 24) | (byte(bytes, at + 1) << 16) | (byte(bytes, at + 2) << 8) | byte(bytes, at + 3)
}

/// The mean bitrate of `size` bytes over `frames` frames, as JavaScript's `Math.round` rounds it.
fn mean_kbps(size: u32, frames: u32, samples: u32, rate: u32) -> Option<u32> {
    let seconds = f64::from(frames) * f64::from(samples) / f64::from(rate);
    (frames > 0 && seconds > 0.0).then(|| (f64::from(size) * 8.0 / seconds / 1000.0 + 0.5).floor() as u32)
}

fn mp3_info(bytes: &[u8], start: usize) -> Option<StreamInfo> {
    // The first frame whose next one follows it where its length says (or that ends the bytes read).
    let frame = (start..bytes.len().saturating_sub(3)).find_map(|at| {
        let found = frame_at(bytes, at)?;
        let next = found.at + found.length;
        (next + 4 > bytes.len() || frame_at(bytes, next).is_some()).then_some(found)
    })?;
    let channels = if frame.mono { 1 } else { 2 };
    let side = match (frame.mpeg1, frame.mono) {
        (true, true) => 17,
        (true, false) => 32,
        (false, true) => 9,
        (false, false) => 17,
    };
    let xing = frame.at + 4 + side;
    let samples = if frame.mpeg1 { 1152 } else { 576 };
    let mp3 = |kbps, vbr| {
        Some(StreamInfo::Mp3 {
            rate: frame.rate,
            kbps,
            vbr,
            channels,
        })
    };
    if ascii(bytes, xing, "Xing") || ascii(bytes, xing, "Info") {
        let vbr = ascii(bytes, xing, "Xing");
        let flags = word(bytes, xing + 4);
        if vbr
            && flags & 0x01 != 0
            && flags & 0x02 != 0
            && let Some(kbps) = mean_kbps(word(bytes, xing + 12), word(bytes, xing + 8), samples, frame.rate)
        {
            return mp3(kbps, vbr);
        }
        return mp3(frame.kbps, vbr);
    }
    if ascii(bytes, frame.at + 36, "VBRI") {
        let size = word(bytes, frame.at + 36 + 10);
        let frames = word(bytes, frame.at + 36 + 14);
        return mp3(mean_kbps(size, frames, samples, frame.rate).unwrap_or(frame.kbps), true);
    }
    mp3(frame.kbps, false)
}

/// The audio's codec, rate and depth or bitrate, from the start of its file; none when it is neither.
pub fn stream_info(bytes: &[u8]) -> Option<StreamInfo> {
    let start = audio_start(bytes);
    if ascii(bytes, start, "fLaC") {
        flac_info(bytes, start)
    } else {
        mp3_info(bytes, start)
    }
}

/// A rate in kHz as a display writes it: "44.1", "96", "22.05".
pub fn kilohertz(rate: f64) -> String {
    let kilo = ((rate / 1000.0) * 1000.0).round() / 1000.0;
    format!("{kilo}")
}

/// The quality line: "24 bit · 96 kHz", "320 kbps · 44.1 kHz".
pub fn stream_quality(info: &StreamInfo) -> String {
    match info {
        StreamInfo::Flac { rate, bits, .. } => format!("{bits} bit · {} kHz", kilohertz(f64::from(*rate))),
        StreamInfo::Mp3 { rate, kbps, .. } => format!("{kbps} kbps · {} kHz", kilohertz(f64::from(*rate))),
    }
}
