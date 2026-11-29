//! An MP3's audio, as the iPod's databases need it: from its first MPEG frame,
//! its bit rate and sample rate, and whether a Xing or VBRI header says the bit
//! rate varies (LAME's `Info` header marks a constant one); and its length, from
//! the frame count such a header gives, or by walking every frame.
//! And its gapless numbers ([`gapless`]), from LAME's header and its frames.
//!
//! Apple's own numbers, on the owner's nano 7G: the length is the frames
//! times their samples (no gapless trim; a Xing header's count, else every
//! frame, LAME's `Info` one included), and a variable bit rate is the audio's
//! bytes over that length (`RECORD/2026-11-14.ipod-sync.WIP.md`, N4c).
//!
//! The header's layout is MPEG-1 and MPEG-2's (ISO/IEC 11172-3, 13818-3), and
//! the Xing and VBRI headers' are as LAME and Fraunhofer write them.

/// What the first frame says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frame {
    /// Samples in each frame: 1152 for MPEG-1, 576 for MPEG-2 and 2.5.
    pub samples_per_frame: u32,
    /// Where it starts in the file.
    pub offset: usize,
    /// Its bit rate, kbit/s.
    pub bitrate: u32,
    /// Its sample rate, Hz.
    pub sample_rate: u32,
    /// One channel (mono), else two.
    pub mono: bool,
    /// The Xing or VBRI header of a variable bit rate file.
    pub vbr: Option<Vbr>,
}

/// A Xing or VBRI header's counts (0 when it leaves one out).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Vbr {
    /// Frames in the file.
    pub frames: u32,
    /// Bytes of audio in the file.
    pub bytes: u32,
}

/// The parts of a frame header.
struct Header {
    mpeg1: bool,
    mono: bool,
    bitrate: u32,
    sample_rate: u32,
    length: usize,
}

const BITRATES_V1_L3: [u32; 15] = [0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320];
const BITRATES_V2_L3: [u32; 15] = [0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160];

/// The header at the start of `b`, if it is a valid Layer III one.
fn header(b: &[u8]) -> Option<Header> {
    let h = u32::from_be_bytes(b.get(..4)?.try_into().ok()?);
    if h >> 21 != 0x7ff {
        return None;
    }
    let version = (h >> 19) & 3; // 0: 2.5, 2: 2, 3: 1
    let layer = (h >> 17) & 3; // 1: III
    let bitrate_index = ((h >> 12) & 0xf) as usize;
    let rate_index = ((h >> 10) & 3) as usize;
    if version == 1 || layer != 1 || bitrate_index == 0 || bitrate_index == 15 || rate_index == 3 {
        return None;
    }
    let mpeg1 = version == 3;
    let bitrate = if mpeg1 { BITRATES_V1_L3 } else { BITRATES_V2_L3 }[bitrate_index];
    let base = [44_100, 48_000, 32_000][rate_index];
    let sample_rate = match version {
        3 => base,
        2 => base / 2,
        _ => base / 4,
    };
    let padding = ((h >> 9) & 1) as usize;
    let mono = (h >> 6) & 3 == 3;
    let per_frame = if mpeg1 { 144 } else { 72 };
    let length = (per_frame * bitrate * 1000 / sample_rate) as usize + padding;
    Some(Header {
        mpeg1,
        mono,
        bitrate,
        sample_rate,
        length,
    })
}

/// Where the audio starts: after an ID3v2 tag (and its footer), if any.
fn audio_start(bytes: &[u8]) -> usize {
    if bytes.len() >= 10 && &bytes[..3] == b"ID3" {
        let size = bytes[6..10]
            .iter()
            .fold(0usize, |s, b| (s << 7) | usize::from(b & 0x7f));
        let footer = if bytes[5] & 0x10 != 0 { 10 } else { 0 };
        10 + size + footer
    } else {
        0
    }
}

fn be32(b: &[u8], at: usize) -> u32 {
    b.get(at..at + 4)
        .map_or(0, |s| u32::from_be_bytes(s.try_into().expect("four bytes")))
}

/// The first frame: the first valid header after the tags whose next frame
/// starts with a valid header too (so a stray sync in junk is skipped).
pub fn first_frame(bytes: &[u8]) -> Option<Frame> {
    let mut at = audio_start(bytes);
    while at + 4 <= bytes.len() {
        let Some(h) = header(&bytes[at..]) else {
            at += 1;
            continue;
        };
        let next = at + h.length;
        if next + 4 <= bytes.len() && header(&bytes[next..]).is_none() {
            at += 1;
            continue;
        }
        let frame = &bytes[at..(at + h.length).min(bytes.len())];
        let side = match (h.mpeg1, h.mono) {
            (true, false) => 32,
            (true, true) => 17,
            (false, false) => 17,
            (false, true) => 9,
        };
        let xing = 4 + side;
        let vbr = match frame.get(xing..xing + 4) {
            Some(b"Xing") => {
                let flags = be32(frame, xing + 4);
                let mut field = xing + 8;
                let mut take = |present: bool| {
                    if present {
                        let v = be32(frame, field);
                        field += 4;
                        v
                    } else {
                        0
                    }
                };
                let frames = take(flags & 1 != 0);
                let bytes = take(flags & 2 != 0);
                Some(Vbr { frames, bytes })
            }
            _ if frame.get(36..40) == Some(b"VBRI") => Some(Vbr {
                bytes: be32(frame, 36 + 10),
                frames: be32(frame, 36 + 14),
            }),
            _ => None,
        };
        return Some(Frame {
            samples_per_frame: if h.mpeg1 { 1152 } else { 576 },
            offset: at,
            bitrate: h.bitrate,
            sample_rate: h.sample_rate,
            mono: h.mono,
            vbr,
        });
    }
    None
}

/// An MP3's audio as a whole.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Audio {
    /// Its first frame.
    pub first: Frame,
    /// Its frames: the Xing or VBRI header's count, else every whole frame
    /// walked (LAME's `Info` frame included, junk between frames skipped).
    pub frames: u64,
    /// Its samples: the frames times their samples.
    pub samples: u64,
    /// Its length in milliseconds, rounded down.
    pub length_ms: u32,
    /// Its bit rate, kbit/s: the first frame's, or for a variable one its
    /// bytes over its length, rounded down.
    pub bitrate: u32,
}

/// The whole of an MP3's audio.
pub fn audio(bytes: &[u8]) -> Option<Audio> {
    let first = first_frame(bytes)?;
    let frames = match first.vbr {
        Some(v) if v.frames > 0 => u64::from(v.frames),
        _ => {
            let mut count = 0u64;
            let mut at = first.offset;
            // A Xing header's frame holds no audio; LAME's Info frame counts,
            // as it does in Apple's lengths.
            if first.vbr.is_some() {
                at += header(&bytes[at..])?.length;
            }
            // Whole frames only, before an ID3v1 tag; past anything that is not
            // a frame, to the next one.
            let id3v1 = bytes.len() >= 128 && &bytes[bytes.len() - 128..bytes.len() - 125] == b"TAG";
            let end = bytes.len() - if id3v1 { 128 } else { 0 };
            while at + 4 <= end {
                match header(&bytes[at..end]) {
                    Some(h) if at + h.length <= end => {
                        count += 1;
                        at += h.length;
                    }
                    _ => at += 1,
                }
            }
            count
        }
    };
    let samples = frames * u64::from(first.samples_per_frame);
    let length_ms = samples * 1000 / u64::from(first.sample_rate);
    let length_ms = u32::try_from(length_ms).ok()?;
    let bitrate = match first.vbr {
        Some(v) if v.bytes > 0 && length_ms > 0 => (u64::from(v.bytes) * 8 / u64::from(length_ms)) as u32,
        _ => first.bitrate,
    };
    Some(Audio {
        first,
        frames,
        samples,
        length_ms,
        bitrate,
    })
}

/// An MP3's gapless numbers as an iPod keeps them (`RECORD/2026-11-28.aac-m4a.WIP.md`, G), when
/// its file gives them: iTunes' `iTunSMPB` comment, or its LAME header.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gapless {
    /// Samples of the encoder's delay at the start.
    pub delay: u32,
    /// Samples of padding at the end.
    pub padding: u32,
    /// Its samples without them: its audio frames (the Xing or Info frame not one) times their
    /// samples, less the delay and the padding.
    pub samples: u64,
    /// The bytes from its first frame (the Xing or Info frame) to its eighth frame from the end.
    pub resync: u64,
}

/// The encoders whose LAME header jackbird reads: LAME's own, and ffmpeg's (`Lavc`, `Lavf`), which
/// writes LAME's.
const LAME_ENCODERS: [&[u8]; 3] = [b"LAME", b"Lavc", b"Lavf"];

/// An MP3's gapless numbers, as Music writes them on the owner's nano when it takes the file's
/// own (heuristic 1):
///
/// - from iTunes' `iTunSMPB` comment, which iTunes' MP3 encoder writes: its words in hexadecimal,
///   the second the delay, the third the padding, the fourth the samples, the sixth the resync
///   (exact in the nano's 20 such songs);
/// - else from a Xing or Info first frame with a LAME header that gives a delay or a padding: the
///   delay and the padding the header's, the samples the audio frames' less them, and the resync
///   the bytes to the eighth frame from the end (Music's numbers for each of the 13 whose header
///   it took; the resync Music's in 283 of the 291).
///
/// The frames are walked from the first one while each starts with a valid header (an ID3v1 tag,
/// or anything else, ends them).
pub fn gapless(bytes: &[u8]) -> Option<Gapless> {
    if let Some(found) = crate::mp3::itunes_smpb(bytes).and_then(|text| smpb(&text)) {
        return Some(found);
    }
    let first = first_frame(bytes)?;
    let h = header(&bytes[first.offset..])?;
    let frame = &bytes[first.offset..(first.offset + h.length).min(bytes.len())];
    let side = match (h.mpeg1, h.mono) {
        (true, false) => 32,
        (true, true) => 17,
        (false, false) => 17,
        (false, true) => 9,
    };
    let xing = 4 + side;
    if !matches!(frame.get(xing..xing + 4), Some(b"Xing" | b"Info")) {
        return None;
    }
    // The Xing header's fields its flags say are there: frames, bytes, the table of contents,
    // the quality; LAME's header follows them.
    let flags = be32(frame, xing + 4);
    let xing_frames = (flags & 1 != 0).then(|| be32(frame, xing + 8));
    let mut lame = xing + 8;
    for (flag, size) in [(1, 4), (2, 4), (4, 100), (8, 4)] {
        if flags & flag != 0 {
            lame += size;
        }
    }
    let tag = frame.get(lame..lame + 24)?;
    if !LAME_ENCODERS.iter().any(|name| tag.starts_with(name)) {
        return None;
    }
    let delay = (u32::from(tag[21]) << 4) | (u32::from(tag[22]) >> 4);
    let padding = (u32::from(tag[22] & 0x0f) << 8) | u32::from(tag[23]);
    if delay == 0 && padding == 0 {
        return None;
    }
    // Every frame's start, kept for the last eight.
    let mut last = std::collections::VecDeque::with_capacity(8);
    let mut walked = 0u64;
    let mut at = first.offset;
    while at + 4 <= bytes.len() {
        let Some(next) = header(&bytes[at..]) else {
            break;
        };
        if last.len() == 8 {
            last.pop_front();
        }
        last.push_back(at);
        walked += 1;
        at += next.length;
    }
    if last.len() < 8 || walked < 9 {
        return None;
    }
    let audio_frames = xing_frames.filter(|n| *n > 0).map_or(walked - 1, u64::from);
    let samples = (audio_frames * u64::from(first.samples_per_frame)).checked_sub(u64::from(delay + padding))?;
    Some(Gapless {
        delay,
        padding,
        samples,
        resync: (last[0] - first.offset) as u64,
    })
}

/// iTunes' `iTunSMPB` words: `None` unless it gives the samples.
fn smpb(text: &str) -> Option<Gapless> {
    let words: Vec<u64> = text
        .split_whitespace()
        .map(|word| u64::from_str_radix(word, 16).ok())
        .collect::<Option<_>>()?;
    let samples = *words.get(3).filter(|samples| **samples > 0)?;
    Some(Gapless {
        delay: u32::try_from(*words.get(1)?).ok()?,
        padding: u32::try_from(*words.get(2)?).ok()?,
        samples,
        resync: words.get(5).copied().unwrap_or(0),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A frame header: MPEG-1 Layer III, the bit rate index, 44.1 kHz, stereo.
    fn frame(bitrate_index: u8, body: &[u8]) -> Vec<u8> {
        let h = [0xff, 0xfb, bitrate_index << 4, 0x00];
        let length = 144 * BITRATES_V1_L3[bitrate_index as usize] as usize * 1000 / 44_100;
        let mut f = h.to_vec();
        f.extend_from_slice(body);
        f.resize(length, 0);
        f
    }

    #[test]
    fn constant_and_variable() {
        let mut cbr = b"ID3\x03\x00\x00\x00\x00\x00\x05abcde".to_vec();
        for _ in 0..3 {
            cbr.extend(frame(9, &[]));
        }
        assert_eq!(
            first_frame(&cbr),
            Some(Frame {
                samples_per_frame: 1152,
                offset: 15,
                bitrate: 128,
                sample_rate: 44_100,
                mono: false,
                vbr: None
            })
        );
        let whole = audio(&cbr).unwrap();
        assert_eq!(whole.frames, 3);
        assert_eq!(whole.samples, 3456);
        assert_eq!(whole.length_ms, 78);
        assert_eq!(whole.bitrate, 128);

        let mut xing = vec![0u8; 32];
        xing.extend_from_slice(b"Xing");
        xing.extend_from_slice(&3u32.to_be_bytes());
        xing.extend_from_slice(&1000u32.to_be_bytes());
        xing.extend_from_slice(&4_000_000u32.to_be_bytes());
        let mut vbr = frame(9, &xing);
        vbr.extend(frame(11, &[]));
        assert_eq!(
            first_frame(&vbr).unwrap().vbr,
            Some(Vbr {
                frames: 1000,
                bytes: 4_000_000
            })
        );
        let whole = audio(&vbr).unwrap();
        assert_eq!(whole.samples, 1_152_000);
        assert_eq!(whole.length_ms, 26_122);
        assert_eq!(whole.bitrate, 1225); // 4,000,000 bytes over 26.122 s

        // LAME's Info header: constant.
        let mut info = vec![0u8; 32];
        info.extend_from_slice(b"Info");
        let mut lame_cbr = frame(9, &info);
        lame_cbr.extend(frame(9, &[]));
        lame_cbr.extend(frame(9, &[]));
        assert_eq!(first_frame(&lame_cbr).unwrap().vbr, None);
        // The Info frame counts, as in Apple's lengths.
        assert_eq!(audio(&lame_cbr).unwrap().frames, 3);
        // Junk between frames, a cut last frame and an ID3v1 tag are not frames.
        let mut odd = frame(9, &[]);
        odd.extend(frame(9, &[]));
        odd.extend([1, 2, 3, 4, 5]);
        odd.extend(frame(9, &[]));
        odd.extend(&frame(9, &[])[..100]);
        let mut tail = b"TAG".to_vec();
        tail.resize(128, b' ');
        odd.extend(tail);
        assert_eq!(audio(&odd).unwrap().frames, 3);
    }

    /// An Info frame with LAME's header (delay 576, padding 1000), then `frames` frames.
    fn lame_file(encoder: &[u8; 4], frames: usize) -> Vec<u8> {
        let mut info = vec![0u8; 32];
        info.extend_from_slice(b"Info");
        info.extend_from_slice(&15u32.to_be_bytes()); // frames, bytes, table, quality
        info.extend_from_slice(&(frames as u32).to_be_bytes());
        info.extend_from_slice(&0u32.to_be_bytes());
        info.extend_from_slice(&[0; 100]);
        info.extend_from_slice(&0u32.to_be_bytes());
        let mut lame = encoder.to_vec();
        lame.extend_from_slice(b"3.100");
        lame.resize(21, 0);
        // Twelve bits each, the delay first.
        let (delay, padding) = (576u32, 1000u32);
        lame.extend_from_slice(&[
            (delay >> 4) as u8,
            (((delay & 15) << 4) | (padding >> 8)) as u8,
            padding as u8,
        ]);
        info.extend(lame);
        let mut file = b"ID3\x03\x00\x00\x00\x00\x00\x05abcde".to_vec();
        file.extend(frame(9, &info));
        for _ in 0..frames {
            file.extend(frame(9, &[]));
        }
        let mut tail = b"TAG".to_vec();
        tail.resize(128, b' ');
        file.extend(tail);
        file
    }

    #[test]
    fn gapless_numbers_come_from_lames_header_and_the_frames() {
        let file = lame_file(b"LAME", 20);
        let length = frame(9, &[]).len();
        assert_eq!(
            gapless(&file),
            Some(Gapless {
                delay: 576,
                padding: 1000,
                samples: 20 * 1152 - 576 - 1000,
                // The Info frame and 20 frames: the eighth from the end is the 14th.
                resync: (13 * length) as u64,
            })
        );
        assert_eq!(gapless(&lame_file(b"Lavc", 20)).unwrap().delay, 576);
        // Another encoder's header, too few frames, or no Info frame: none.
        assert_eq!(gapless(&lame_file(b"Xyzw", 20)), None);
        assert_eq!(gapless(&lame_file(b"LAME", 5)), None);
        let mut plain = frame(9, &[]);
        for _ in 0..20 {
            plain.extend(frame(9, &[]));
        }
        assert_eq!(gapless(&plain), None);
    }

    #[test]
    fn gapless_numbers_come_from_itunes_smpb_first() {
        // The nano's F34/ZFXB.mp3, encoded by iTunes 7.0.2: Music's numbers are these words.
        let text = " 00000000 00000210 00000834 0000000000A0653C 00000000 00573C3F 00000000 00000000";
        let mut content = vec![0u8];
        content.extend_from_slice(b"engiTunSMPB\0");
        content.extend_from_slice(text.as_bytes());
        let mut body = b"COMM".to_vec();
        body.extend_from_slice(&(content.len() as u32).to_be_bytes());
        body.extend_from_slice(&[0, 0]);
        body.extend(content);
        let mut file = b"ID3\x03\x00\x00".to_vec();
        let size = body.len() as u32;
        file.extend([
            (size >> 21) as u8 & 0x7f,
            (size >> 14) as u8 & 0x7f,
            (size >> 7) as u8 & 0x7f,
            size as u8 & 0x7f,
        ]);
        file.extend(body);
        for _ in 0..20 {
            file.extend(frame(9, &[]));
        }
        assert_eq!(
            gapless(&file),
            Some(Gapless {
                delay: 528,
                padding: 2100,
                samples: 10_511_676,
                resync: 5_717_055,
            })
        );
        assert_eq!(smpb(" 00000000 00000210 00000834 0000000000000000"), None);
        assert_eq!(smpb("not hex"), None);
    }

    #[test]
    fn junk_and_nothing() {
        // A stray sync before the real frames is skipped.
        let mut junk = vec![0xff, 0xfb, 0x90, 0x00, 1, 2, 3];
        junk.extend(frame(9, &[]));
        junk.extend(frame(9, &[]));
        assert_eq!(first_frame(&junk).unwrap().bitrate, 128);
        assert_eq!(first_frame(b"not audio at all"), None);
        assert_eq!(first_frame(&[]), None);
    }
}
