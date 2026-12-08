//! Android's AAudio output for jackbird's own player (M0, RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md,
//! 2026-12-07 22:40 and 23:05): a stream at a song's rate, channels and sample format, filled from
//! Rust as AAudio asks for more.
//!
//! The stream is for media and music (`AAUDIO_USAGE_MEDIA`, `AAUDIO_CONTENT_TYPE_MUSIC`), shared,
//! with no particular performance mode: that keeps it off AAudio's MMAP path and on its legacy
//! path, an `AudioTrack` inside Android, where a USB DAC's bit-perfect mixer is matched on those
//! attributes, the format and the device (`AudioManager.setPreferredMixerAttributes`, which the
//! app asks for in Kotlin before it opens the stream).
//!
//! Everything here is the `ndk` crate's safe API but for one block: AAudio's data callback hands
//! its buffer as a pointer and a count of frames, made a slice in [`Stream::open`]. Elsewhere than
//! Android the crate is empty.

#![cfg(target_os = "android")]

use ndk::audio::{
    AudioCallbackResult, AudioContentType, AudioDirection, AudioFormat, AudioPerformanceMode, AudioSharingMode,
    AudioStream, AudioStreamBuilder, AudioUsage,
};

/// A sample format AAudio takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sample {
    /// 16-bit integers.
    I16,
    /// 24-bit integers in three bytes, the lowest first (Android 12).
    I24Packed,
    /// 32-bit integers (Android 12).
    I32,
    /// 32-bit floats, from -1 to 1.
    F32,
}

impl Sample {
    /// Bytes a sample takes.
    pub fn bytes(self) -> usize {
        match self {
            Sample::I16 => 2,
            Sample::I24Packed => 3,
            Sample::I32 | Sample::F32 => 4,
        }
    }

    /// AAudio's name for it (`aaudio_format_t`; the `ndk` crate names only the first two).
    fn format(self) -> AudioFormat {
        match self {
            Sample::I16 => AudioFormat::PCM_I16,
            Sample::F32 => AudioFormat::PCM_Float,
            // AAUDIO_FORMAT_PCM_I24_PACKED and AAUDIO_FORMAT_PCM_I32.
            Sample::I24Packed => AudioFormat::from(3),
            Sample::I32 => AudioFormat::from(4),
        }
    }
}

/// What a stream is opened for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Config {
    /// Frames a second.
    pub rate: u32,
    /// Channels in each frame.
    pub channels: u16,
    /// The samples' format.
    pub sample: Sample,
    /// The device (`AudioDeviceInfo.getId()`); none: where Android routes media.
    pub device: Option<i32>,
}

/// An AAudio output stream, playing once started; closed when dropped. It stays on the thread
/// that opened it.
pub struct Stream {
    inner: AudioStream,
}

impl Stream {
    /// Opens a stream for `config`, not started. `fill` is given the bytes to write each time
    /// AAudio asks (in the stream's format, interleaved, native order), on AAudio's own thread;
    /// `failed` is told why the stream stopped working (the device went away).
    pub fn open(
        config: Config,
        mut fill: impl FnMut(&mut [u8]) + Send + 'static,
        mut failed: impl FnMut(String) + Send + 'static,
    ) -> Result<Stream, String> {
        let frame = config.sample.bytes() * usize::from(config.channels);
        let mut builder = AudioStreamBuilder::new()
            .map_err(|error| error.to_string())?
            .direction(AudioDirection::Output)
            .sharing_mode(AudioSharingMode::Shared)
            .performance_mode(AudioPerformanceMode::None)
            .usage(AudioUsage::Media)
            .content_type(AudioContentType::Music)
            .sample_rate(config.rate as i32)
            .channel_count(i32::from(config.channels))
            .format(config.sample.format())
            .data_callback(Box::new(move |_, data, frames| {
                let Ok(frames) = usize::try_from(frames) else {
                    return AudioCallbackResult::Continue;
                };
                if data.is_null() || frames == 0 {
                    return AudioCallbackResult::Continue;
                }
                // SAFETY: AAudio hands an output stream's callback a buffer of `frames` frames in the
                // stream's format, which is `config`'s (checked after the stream opens, before it
                // starts: `open` refuses another), so `frames * frame` bytes, writable, and not read
                // by anything else until the callback returns. The slice lives only for this call.
                #[allow(unsafe_code)]
                let bytes = unsafe { std::slice::from_raw_parts_mut(data.cast::<u8>(), frames * frame) };
                fill(bytes);
                AudioCallbackResult::Continue
            }))
            .error_callback(Box::new(move |_, error| failed(error.to_string())));
        if let Some(device) = config.device {
            builder = builder.device_id(device);
        }
        let inner = builder.open_stream().map_err(|error| error.to_string())?;
        let opened = (inner.sample_rate(), inner.channel_count(), i32::from(inner.format()));
        let wanted = (
            config.rate as i32,
            i32::from(config.channels),
            i32::from(config.sample.format()),
        );
        if opened != wanted {
            return Err(format!(
                "AAudio opened {} Hz, {} channels, format {} for {} Hz, {} channels, format {}",
                opened.0, opened.1, opened.2, wanted.0, wanted.1, wanted.2
            ));
        }
        Ok(Stream { inner })
    }

    /// Starts it: AAudio asks for samples from now on.
    pub fn start(&self) -> Result<(), String> {
        self.inner.request_start().map_err(|error| error.to_string())
    }

    /// The device it plays to, as Android numbers its devices.
    pub fn device(&self) -> i32 {
        self.inner.device_id()
    }

    /// How many times AAudio found the buffer empty (an underrun) since the stream opened.
    pub fn xruns(&self) -> i32 {
        self.inner.x_run_count()
    }

    /// Frames AAudio moves at a time (its burst).
    pub fn burst(&self) -> i32 {
        self.inner.frames_per_burst()
    }

    /// Frames the buffer holds now, and at most.
    pub fn buffer(&self) -> (i32, i32) {
        (
            self.inner.buffer_size_in_frames(),
            self.inner.buffer_capacity_in_frames(),
        )
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        let _ = self.inner.request_stop();
    }
}
