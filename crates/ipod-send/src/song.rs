//! A song read from its file's bytes, as the iPod's databases keep it: its tags (`jackbird-tags`),
//! its audio (an MP3's MPEG frames, an AAC file's sound track, `jackbird-mp4`) and its cover.

use jackbird_ipod::song::{FileType, GAPLESS_FROM_THE_FILE, Gapless, Song, Stamp};
use jackbird_tags::mpeg;

use crate::{Cover, cover, genres};

/// The leading number of `text`, such as `3` in `3/12` or `1999` in `1999-05-01`.
pub(crate) fn number(text: &str) -> u32 {
    let digits: String = text.trim().chars().take_while(char::is_ascii_digit).collect();
    digits.parse().unwrap_or(0)
}

/// The number after the `/` of `n/total`.
pub(crate) fn total(text: &str) -> u32 {
    text.split_once('/').map_or(0, |(_, t)| number(t))
}

pub(crate) fn some(text: &str) -> Option<String> {
    let t = text.trim();
    (!t.is_empty()).then(|| t.to_string())
}

/// What the iPod's databases keep of a song's audio.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SongAudio {
    /// Its file type.
    pub file_type: FileType,
    /// Its length in samples: without the delay and the padding when its gapless data is known.
    pub samples: u64,
    /// Its gapless data, when its file gives it: an MP3's LAME header, an AAC file's `iTunSMPB`
    /// or edit list.
    pub gapless: Option<Gapless>,
    /// Its length in milliseconds.
    pub length_ms: u32,
    /// Its bit rate, kbit/s.
    pub bitrate: u32,
    /// Its sample rate, Hz.
    pub sample_rate: u32,
    /// Whether its bit rate varies.
    pub vbr: bool,
}

/// An MP3's audio, from its MPEG frames; with its LAME header's delay and padding, its gapless
/// data as Music writes it when it takes that header as it is ([`mpeg::gapless`]).
fn mp3_audio(bytes: &[u8]) -> Result<SongAudio, String> {
    let audio = mpeg::audio(bytes).ok_or("no MPEG audio in it")?;
    let gapless = mpeg::gapless(bytes);
    Ok(SongAudio {
        file_type: FileType::Mp3,
        samples: gapless.map_or(audio.samples, |g| g.samples),
        gapless: gapless.map(|g| Gapless {
            delay: g.delay,
            drain: g.padding,
            resync: g.resync,
            heuristic: GAPLESS_FROM_THE_FILE,
        }),
        length_ms: audio.length_ms,
        bitrate: audio.bitrate,
        sample_rate: audio.first.sample_rate,
        vbr: audio.first.vbr.is_some(),
    })
}

/// An AAC file's audio, from its sound track: its frames without the priming and padding
/// (iTunes' `iTunSMPB`, else the edit list, else the whole track), with the priming and the
/// padding as its gapless data when the file says both (the resync 0: it is an MP3's number), the
/// length in milliseconds from
/// them, the bit rate its description gives (else its audio's bytes over its length), and a
/// constant bit rate, as Apple marks them. Apple Lossless is refused: no song on the owner's devices shows what Apple writes for
/// it.
pub fn aac_audio(bytes: &[u8]) -> Result<SongAudio, String> {
    let (boxes, _) = jackbird_mp4::top_level(bytes, bytes.len() as u64).map_err(|e| e.to_string())?;
    let content = |kind: &[u8; 4]| {
        boxes
            .iter()
            .find(|placed| placed.header.kind == *kind)
            .map(|placed| placed.content())
    };
    let moov = content(b"moov").ok_or("no moov")?;
    let moov = bytes
        .get(moov.start as usize..moov.end as usize)
        .ok_or("moov is cut short")?;
    let track = jackbird_mp4::audio_track(moov)
        .map_err(|e| e.to_string())?
        .ok_or("no sound track")?;
    match track.codec {
        jackbird_mp4::Codec::Aac => {}
        jackbird_mp4::Codec::Alac => return Err("Apple Lossless is not sent to an iPod yet".into()),
        _ => return Err("its audio is not AAC".into()),
    }
    if track.sample_rate == 0 || track.timescale == 0 {
        return Err("its length cannot be read".into());
    }
    let whole = track.duration * u64::from(track.sample_rate) / u64::from(track.timescale);
    let (samples, gapless) = match jackbird_mp4::trim(moov).map_err(|e| e.to_string())? {
        Some(jackbird_mp4::Trim {
            delay,
            frames: Some(frames),
        }) => {
            // The padding: what of the track is neither the priming nor the song.
            let gapless = whole
                .checked_sub(delay + frames)
                .zip(u32::try_from(delay).ok())
                .and_then(|(drain, delay)| {
                    Some(Gapless {
                        delay,
                        drain: u32::try_from(drain).ok()?,
                        resync: 0,
                        heuristic: GAPLESS_FROM_THE_FILE,
                    })
                });
            (frames, gapless)
        }
        Some(jackbird_mp4::Trim { delay, frames: None }) => (whole.saturating_sub(delay), None),
        None => (whole, None),
    };
    let length_ms = samples * 1000 / u64::from(track.sample_rate);
    let audio_bytes = content(b"mdat").map_or(0, |mdat| mdat.end - mdat.start);
    let bitrate = if track.avg_bitrate > 0 {
        (u64::from(track.avg_bitrate) + 500) / 1000
    } else {
        (audio_bytes * 8).checked_div(length_ms).unwrap_or(0)
    };
    Ok(SongAudio {
        file_type: FileType::Aac,
        samples,
        gapless,
        length_ms: u32::try_from(length_ms).map_err(|_| "too long")?,
        bitrate: u32::try_from(bitrate).map_err(|_| "its bit rate cannot be read")?,
        sample_rate: track.sample_rate,
        // Apple marks its AAC songs as of a constant bit rate (1465 of the nano's 1468, whatever
        // their esds says; `ipod-check`, 2026-11-28).
        vbr: false,
    })
}

/// A song's audio, by its format as the tag engine reads it: an MP3's, or an AAC file's.
pub fn song_audio(bytes: &[u8], format: jackbird_tags::Format) -> Result<SongAudio, String> {
    match format {
        jackbird_tags::Format::Mp3 => mp3_audio(bytes),
        jackbird_tags::Format::Mp4 => aac_audio(bytes),
        jackbird_tags::Format::Flac => Err("FLAC is not sent to an iPod".into()),
    }
}

/// The cover a song's tags show (`jackbird-tags`: the front cover, else the first picture),
/// decoded; `None` when it has none or it cannot be read.
pub fn cover_of(bytes: &[u8]) -> Option<Cover> {
    let cover = jackbird_tags::read(bytes).ok()?.cover?;
    cover::decode(&cover.data)
}

/// A song of an MP3 or AAC file's `bytes`: its tags, its audio and its size; its title the file's
/// `stem` when its tags have none, and `modified` when it was last changed. Its place on the iPod,
/// IDs and the rest are set when it is added. Its error says why, without the file's name.
pub fn song_of(bytes: &[u8], stem: Option<&str>, modified: Stamp) -> Result<Song, String> {
    let size = u32::try_from(bytes.len()).map_err(|_| "larger than 4 GB".to_string())?;
    let tags = jackbird_tags::read(bytes).map_err(|e| e.to_string())?;
    let audio = song_audio(bytes, tags.format)?;
    if audio.samples == 0 {
        return Err("its length cannot be read".into());
    }
    let f = &tags.fields;
    Ok(Song {
        title: some(&f.title).or_else(|| stem.map(str::to_string)),
        artist: some(&f.artist),
        album: some(&f.album),
        album_artist: some(&f.album_artist),
        genre: some(&f.genre).map(|g| genres::name(&g)),
        file_type: audio.file_type,
        size,
        length_ms: audio.length_ms,
        samples: audio.samples,
        gapless: audio.gapless,
        bitrate: audio.bitrate,
        sample_rate: audio.sample_rate,
        vbr: audio.vbr,
        track_number: number(&f.track),
        track_count: total(&f.track),
        disc_number: number(&f.disc),
        disc_count: total(&f.disc),
        year: number(&f.year),
        compilation: !matches!(f.compilation.trim(), "" | "0"),
        modified,
        ..Song::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_of_tags() {
        assert_eq!(number("3/12"), 3);
        assert_eq!(total("3/12"), 12);
        assert_eq!(total("3"), 0);
        assert_eq!(number("1999-05-01"), 1999);
        assert_eq!(number(""), 0);
        assert_eq!(some("  "), None);
        assert_eq!(some(" a "), Some("a".into()));
    }
}
