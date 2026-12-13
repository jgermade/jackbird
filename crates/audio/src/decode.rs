//! A song decoded as it plays: `symphonia` reads the file from disk packet by packet; samples come
//! out interleaved, as integers at the file's own depth (right-aligned in an `i32`), so that what
//! reaches the device can be compared bit for bit with the file.
//!
//! MPEG-4 audio (`.m4a`: AAC, Apple Lossless; RECORD/2026-11-28.aac-m4a.WIP.md, A6): `symphonia`
//! gives every frame its packets hold, the encoder's delay and the last packet's padding included,
//! so the song's own frames are taken from what the file says of them (`jackbird_mp4::trim`:
//! iTunes' `iTunSMPB`, else the track's edit list), which keeps one song gapless after another.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use symphonia::core::audio::GenericAudioBufferRef;
use symphonia::core::codecs::audio::well_known::{CODEC_ID_AAC, CODEC_ID_ALAC, CODEC_ID_FLAC, CODEC_ID_MP3};
use symphonia::core::codecs::audio::{AudioDecoder, AudioDecoderOptions, VerificationCheck};
use symphonia::core::errors::Error as Failure;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo, TrackType};
use symphonia::core::io::{MediaSource, MediaSourceStream};
use symphonia::core::meta::MetadataOptions;
use symphonia::core::units::Time;

use crate::PcmFormat;

/// The depth a lossy format (MP3, AAC: decoded to floats) is given at: far below its precision's
/// limit.
const LOSSY_BITS: u32 = 24;

/// The largest `moov` read for an MPEG-4 file's trim: a song's is far smaller.
const MOOV_LIMIT: u64 = 64 << 20;

/// What an MPEG-4 file says of its song's frames ([`jackbird_mp4::Trim`]); `None` for any other
/// file, or one that says nothing.
fn mp4_trim(file: &mut (impl Read + Seek), len: u64) -> Option<jackbird_mp4::Trim> {
    let mut header = [0u8; 16];
    let mut at = 0u64;
    let mut first = true;
    while at < len {
        file.seek(SeekFrom::Start(at)).ok()?;
        let count = (len - at).min(16) as usize;
        file.read_exact(&mut header[..count]).ok()?;
        let found = jackbird_mp4::header(&header[..count], len - at, at).ok()??;
        if first && found.kind != *b"ftyp" {
            return None;
        }
        first = false;
        if found.kind == *b"moov" {
            let content = found.content(at);
            if content.end - content.start > MOOV_LIMIT {
                return None;
            }
            let mut moov = vec![0; (content.end - content.start) as usize];
            file.seek(SeekFrom::Start(content.start)).ok()?;
            file.read_exact(&mut moov).ok()?;
            return jackbird_mp4::trim(&moov).ok().flatten();
        }
        at += found.size;
    }
    None
}

/// A song being decoded.
pub struct Source {
    reader: Box<dyn FormatReader>,
    decoder: Box<dyn AudioDecoder>,
    track: u32,
    format: PcmFormat,
    codec: &'static str,
    frames: Option<u64>,
    md5: Option<[u8; 16]>,
    /// Whether the decoder gives floats (MP3, AAC), to be turned into integers at [`LOSSY_BITS`].
    lossy: bool,
    /// Frames of the stream before the song (an MPEG-4 file's encoder delay): a seek counts past them.
    delay: u64,
    /// Frames of the song still to give, when the file says how many it has (an MPEG-4 file's): its
    /// padding is not given.
    remaining: Option<u64>,
    block: Vec<i32>,
    floats: Vec<f32>,
    /// Frames to drop from the next blocks (after an accurate seek that landed before its time).
    skip: u64,
    done: bool,
}

fn failed(error: Failure) -> String {
    error.to_string()
}

impl Source {
    /// Opens a FLAC, MP3 or MPEG-4 audio (AAC, Apple Lossless) file to decode it from its start;
    /// one still coming ([`crate::coming`]) is read as it grows, and one that came and was moved is
    /// opened where it went.
    pub fn open(path: &Path) -> Result<Source, String> {
        match Source::open_at(path) {
            // Looked for after it was not found: it may have moved as it was being opened.
            Err(_) if !path.exists() && crate::coming::gone_to(path).is_some_and(|to| to.exists()) => {
                Source::open_at(&crate::coming::gone_to(path).unwrap_or_default())
            }
            opened => opened,
        }
    }

    fn open_at(path: &Path) -> Result<Source, String> {
        let extension = path.extension().and_then(|extension| extension.to_str());
        if let Some(growing) = crate::coming::open(path) {
            let mut growing = growing.map_err(|error| format!("{}: {error}", path.display()))?;
            let trim = growing.length().and_then(|len| mp4_trim(&mut growing, len));
            return Source::from_media(Box::new(growing), trim, extension);
        }
        let file = File::open(path).map_err(|error| format!("{}: {error}", path.display()))?;
        Source::from_file(file, extension)
    }

    /// A file already open (one a phone's document provider opened, which has no path) decoded
    /// from its start; `extension` is its name's, a hint of its format.
    pub fn from_file(mut file: File, extension: Option<&str>) -> Result<Source, String> {
        let trim = file
            .metadata()
            .ok()
            .and_then(|metadata| mp4_trim(&mut file, metadata.len()));
        Source::from_media(Box::new(file), trim, extension)
    }

    /// Bytes to decode from their start, what an MPEG-4 file says of its frames, and `extension`.
    fn from_media(
        mut media: Box<dyn MediaSource>,
        trim: Option<jackbird_mp4::Trim>,
        extension: Option<&str>,
    ) -> Result<Source, String> {
        media.seek(SeekFrom::Start(0)).map_err(|error| error.to_string())?;
        let stream = MediaSourceStream::new(media, Default::default());
        let mut hint = Hint::new();
        if let Some(extension) = extension {
            hint.with_extension(&extension.to_ascii_lowercase());
        }
        let reader = symphonia::default::get_probe()
            .probe(&hint, stream, FormatOptions::default(), MetadataOptions::default())
            .map_err(failed)?;
        let track = reader
            .default_track(TrackType::Audio)
            .ok_or_else(|| "no audio in the file".to_string())?;
        let id = track.id;
        let frames = track.num_frames;
        let params = track
            .codec_params
            .as_ref()
            .and_then(|params| params.audio())
            .ok_or_else(|| "no audio parameters in the file".to_string())?
            .clone();
        let decoder = symphonia::default::get_codecs()
            .make_audio_decoder(&params, &AudioDecoderOptions::default())
            .map_err(failed)?;
        let rate = params.sample_rate.ok_or("no sample rate in the file")?;
        let channels = params
            .channels
            .as_ref()
            .map(|channels| channels.count())
            .ok_or("no channels in the file")?;
        let lossy = params.bits_per_sample.is_none();
        let bits = params.bits_per_sample.unwrap_or(LOSSY_BITS);
        let codec = match params.codec {
            CODEC_ID_AAC => "AAC",
            CODEC_ID_ALAC => "ALAC",
            CODEC_ID_FLAC => "FLAC",
            CODEC_ID_MP3 => "MP3",
            _ if lossy => "MP3",
            _ => "FLAC",
        };
        let delay = trim.map_or(0, |trim| trim.delay);
        let frames = match trim {
            Some(jackbird_mp4::Trim {
                frames: Some(frames), ..
            }) => Some(frames),
            Some(trim) => frames.map(|all| all.saturating_sub(trim.delay)),
            None => frames,
        };
        let md5 = match params.verification_check {
            Some(VerificationCheck::Md5(md5)) if md5 != [0; 16] => Some(md5),
            _ => None,
        };
        Ok(Source {
            reader,
            decoder,
            track: id,
            format: PcmFormat {
                rate,
                channels: channels as u16,
                bits,
            },
            codec,
            frames,
            md5,
            lossy,
            delay,
            remaining: trim.and(frames),
            block: Vec::new(),
            floats: Vec::new(),
            skip: delay,
            done: false,
        })
    }

    /// The format of its samples.
    pub fn format(&self) -> PcmFormat {
        self.format
    }

    /// "FLAC", "MP3", "AAC" or "ALAC".
    pub fn codec(&self) -> &'static str {
        self.codec
    }

    /// Its length in frames, when the file says.
    pub fn frames(&self) -> Option<u64> {
        self.frames
    }

    /// Its length in seconds, when the file says.
    pub fn duration(&self) -> Option<f64> {
        self.frames.map(|frames| frames as f64 / f64::from(self.format.rate))
    }

    /// The MD5 of its PCM, from a FLAC file's STREAMINFO (none when the encoder left it out).
    pub fn md5(&self) -> Option<[u8; 16]> {
        self.md5
    }

    /// The next block of samples, interleaved; `None` at the end.
    pub fn next_block(&mut self) -> Result<Option<&[i32]>, String> {
        loop {
            if self.done {
                return Ok(None);
            }
            let packet = match self.reader.next_packet() {
                Ok(Some(packet)) => packet,
                Ok(None) => {
                    self.done = true;
                    return Ok(None);
                }
                Err(Failure::IoError(error)) if error.kind() == std::io::ErrorKind::UnexpectedEof => {
                    self.done = true;
                    return Ok(None);
                }
                Err(error) => return Err(failed(error)),
            };
            if packet.track_id != self.track {
                continue;
            }
            let decoded = match self.decoder.decode(&packet) {
                Ok(decoded) => decoded,
                // A damaged packet is skipped, as players do.
                Err(Failure::DecodeError(_)) => continue,
                Err(error) => return Err(failed(error)),
            };
            if decoded.frames() == 0 {
                continue;
            }
            let count = decoded.samples_interleaved();
            self.block.resize(count, 0);
            if self.lossy {
                self.floats.resize(count, 0.0);
                decoded.copy_to_slice_interleaved(&mut self.floats);
                let scale = f64::from(1u32 << (LOSSY_BITS - 1));
                let top = (1i64 << (LOSSY_BITS - 1)) - 1;
                for (out, sample) in self.block.iter_mut().zip(&self.floats) {
                    let value = (f64::from(*sample) * scale).round() as i64;
                    *out = value.clamp(-top - 1, top) as i32;
                }
            } else {
                full_scale(&decoded, &mut self.block);
                let shift = 32 - self.format.bits;
                if shift > 0 {
                    for sample in &mut self.block {
                        *sample >>= shift;
                    }
                }
            }
            let channels = usize::from(self.format.channels);
            if self.skip > 0 {
                let frames = (self.block.len() / channels) as u64;
                let dropped = self.skip.min(frames);
                self.skip -= dropped;
                self.block.drain(..dropped as usize * channels);
                if self.block.is_empty() {
                    continue;
                }
            }
            if let Some(remaining) = self.remaining.as_mut() {
                let frames = (self.block.len() / channels) as u64;
                let kept = frames.min(*remaining);
                *remaining -= kept;
                self.block.truncate(kept as usize * channels);
                if *remaining == 0 {
                    self.done = true;
                }
                if self.block.is_empty() {
                    return Ok(None);
                }
            }
            return Ok(Some(&self.block));
        }
    }

    /// Moves to `seconds` into the song, to the frame; returns the frame it is at.
    pub fn seek(&mut self, seconds: f64) -> Result<u64, String> {
        let seconds = seconds.max(0.0);
        let rate = u64::from(self.format.rate);
        let mut wanted = (seconds * rate as f64).round() as u64;
        if let Some(frames) = self.frames {
            wanted = wanted.min(frames);
        }
        // In the stream, past its delay.
        let time = Time::try_from_secs_f64((wanted + self.delay) as f64 / rate as f64).unwrap_or_default();
        let seeked = self
            .reader
            .seek(
                SeekMode::Accurate,
                SeekTo::Time {
                    time,
                    track_id: Some(self.track),
                },
            )
            .map_err(failed)?;
        self.decoder.reset();
        self.done = false;
        let actual = u64::try_from(seeked.actual_ts.get()).unwrap_or(0);
        let required = u64::try_from(seeked.required_ts.get()).unwrap_or(actual);
        self.skip = required.saturating_sub(actual);
        let at = required.saturating_sub(self.delay);
        if let (Some(frames), Some(remaining)) = (self.frames, self.remaining.as_mut()) {
            *remaining = frames.saturating_sub(at);
        }
        Ok(at)
    }
}

/// Copies a decoded buffer into `out` as full-scale `i32`s (integers widened by shifting, exactly).
fn full_scale(decoded: &GenericAudioBufferRef<'_>, out: &mut [i32]) {
    decoded.copy_to_slice_interleaved(out);
}
