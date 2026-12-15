//! The devices (the `device` feature): `cpal` for every system's shared output and for the
//! exclusive paths it can take, and each system's own exclusive path where it cannot.
//!
//! - **macOS**: CoreAudio through `cpal`, which sets the device's rate and physical format to the
//!   song's; exclusive is *hog mode* (`coreaudio-rs`), taken before the stream opens and given
//!   back when it closes.
//! - **Linux**: ALSA through `cpal`. Shared plays to the system's default (PipeWire or PulseAudio
//!   behind it); exclusive opens a `hw:` device itself, with no mixer and no resampling between.
//! - **Windows**: shared is WASAPI's shared mode through `cpal`; exclusive is WASAPI's exclusive
//!   mode (`wasapi`), which `cpal` does not speak.
//!
//! Each opening runs on a thread of its own, which owns the stream until it closes.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::thread::JoinHandle;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Device, DeviceId, SampleFormat, StreamConfig};

use crate::{
    DeviceFormat, DeviceInfo, DeviceSample, Fidelity, Mode, Output, PcmFormat, Pipe, Route, Settings, to_device,
};

/// Whether a device's id names an ALSA hardware device (Linux's exclusive path).
fn is_hardware(id: &str) -> bool {
    id.starts_with("hw:")
}

/// ALSA's names for the same hardware through plugins, left out of the list.
fn is_plugin_alias(id: &str) -> bool {
    [
        "plughw:",
        "front:",
        "surround",
        "dmix",
        "dsnoop",
        "iec958:",
        "hdmi:",
        "usbstream:",
        "sysdefault:",
    ]
    .iter()
    .any(|prefix| id.starts_with(prefix))
}

fn inner_id(device: &Device) -> Option<String> {
    device.id().ok().map(|id| id.id().to_string())
}

fn name_of(device: &Device) -> String {
    device
        .description()
        .map(|description| description.name().to_string())
        .unwrap_or_else(|_| inner_id(device).unwrap_or_default())
}

/// The usual rates, in Hz: the CD's and the studio's, and their multiples up to 768 kHz.
const USUAL_RATES: [u32; 10] = [
    44_100, 48_000, 88_200, 96_000, 176_400, 192_000, 352_800, 384_000, 705_600, 768_000,
];

/// The rates and depths a device can be set to, at the usual rates, and what it is set to now.
/// From what the system says it can be opened at (`supported_output_configs`); on macOS, which
/// lists floats alone there (CoreAudio's own format), from its physical formats (what the DAC is
/// sent).
fn takes(device: &Device) -> (Vec<DeviceFormat>, Option<DeviceFormat>) {
    #[cfg(target_os = "macos")]
    if let Some((formats, now)) = macos::physical(&name_of(device)).filter(|(formats, _)| !formats.is_empty()) {
        return (formats, now);
    }
    let ranges: Vec<_> = device
        .supported_output_configs()
        .map(|ranges| ranges.collect())
        .unwrap_or_default();
    let mut formats: Vec<DeviceFormat> = ranges
        .iter()
        .filter_map(|range| bits_of(range.sample_format()).map(|bits| (range, bits)))
        .flat_map(|(range, bits)| {
            USUAL_RATES
                .into_iter()
                .filter(|rate| range.contains_rate(*rate))
                .map(move |rate| DeviceFormat { rate, bits })
        })
        .collect();
    formats.sort_unstable();
    formats.dedup();
    (formats, None)
}

/// A physical format a device lists: its depth, whether floats, its channels, and its rates. Only
/// macOS sets a device's physical format (`macos::carry`); elsewhere these serve the tests alone.
#[cfg(any(target_os = "macos", test))]
#[derive(Clone, Copy, Debug, PartialEq)]
struct Physical {
    bits: u16,
    float: bool,
    channels: u16,
    rates: (f64, f64),
}

#[cfg(any(target_os = "macos", test))]
impl Physical {
    /// The bits of a song it carries whole: an integer's own, a float's 24 (its mantissa).
    fn carries(self) -> u16 {
        if self.float { self.bits.min(24) } else { self.bits }
    }
}

/// The physical format for a song of `bits` at `rate` and `channels`, among a device's: the
/// integer one with the fewest bits that carries them all, else the integer one with the most;
/// none when it lists no integer one there (a float one is left as the system has it).
#[cfg(any(target_os = "macos", test))]
fn pick_physical(listed: &[Physical], rate: u32, channels: u16, bits: u32) -> Option<usize> {
    let wanted = bits.max(16);
    let fits = |one: &Physical| {
        !one.float && one.channels >= channels && (one.rates.0..=one.rates.1).contains(&f64::from(rate))
    };
    let candidates = || listed.iter().enumerate().filter(|(_, one)| fits(one));
    candidates()
        .filter(|(_, one)| u32::from(one.bits) >= wanted)
        .min_by_key(|(_, one)| one.bits)
        .or_else(|| candidates().max_by_key(|(_, one)| one.bits))
        .map(|(at, _)| at)
}

/// A sample format's depth in bits (32 for floats).
fn bits_of(format: SampleFormat) -> Option<u16> {
    match format {
        SampleFormat::I16 | SampleFormat::U16 => Some(16),
        SampleFormat::I24 => Some(24),
        SampleFormat::I32 | SampleFormat::U32 | SampleFormat::F32 => Some(32),
        SampleFormat::I64 | SampleFormat::U64 | SampleFormat::F64 => Some(64),
        _ => None,
    }
}

/// The devices that can be chosen, the system's default first.
pub fn devices() -> Vec<DeviceInfo> {
    let host = cpal::default_host();
    let default = host.default_output_device().and_then(|device| inner_id(&device));
    let mut list: Vec<DeviceInfo> = host
        .output_devices()
        .map(|devices| devices.collect::<Vec<_>>())
        .unwrap_or_default()
        .iter()
        .filter_map(|device| {
            let id = device.id().ok()?;
            let inner = id.id().to_string();
            if cfg!(target_os = "linux") && is_plugin_alias(&inner) {
                return None;
            }
            let modes = if cfg!(target_os = "linux") {
                if is_hardware(&inner) {
                    vec![Mode::Exclusive]
                } else {
                    vec![Mode::Shared]
                }
            } else {
                vec![Mode::Shared, Mode::Exclusive]
            };
            let (formats, now) = takes(device);
            Some(DeviceInfo {
                id: id.to_string(),
                name: name_of(device),
                default: default.as_deref() == Some(inner.as_str()),
                modes,
                formats,
                now,
            })
        })
        .collect();
    list.sort_by_key(|device| !device.default);
    list
}

/// The device the settings name, or the system's default (on Linux, exclusive: its first `hw:`).
fn find(settings: &Settings) -> Result<Device, String> {
    let host = cpal::default_host();
    if let Some(id) = &settings.device
        && let Ok(id) = id.parse::<DeviceId>()
        && let Some(device) = host.device_by_id(&id)
    {
        return Ok(device);
    }
    if cfg!(target_os = "linux") && settings.mode == Mode::Exclusive {
        return host
            .output_devices()
            .map_err(|error| error.to_string())?
            .find(|device| inner_id(device).is_some_and(|id| is_hardware(&id)))
            .ok_or_else(|| "no sound card to play to exclusively".to_string());
    }
    host.default_output_device()
        .ok_or_else(|| "no device to play to".to_string())
}

fn device_sample(format: SampleFormat) -> Option<DeviceSample> {
    match format {
        SampleFormat::I16 => Some(DeviceSample::I16),
        SampleFormat::I24 => Some(DeviceSample::I24),
        SampleFormat::I32 => Some(DeviceSample::I32),
        SampleFormat::F32 => Some(DeviceSample::F32),
        _ => None,
    }
}

/// The device's formats that carry `bits`, best first; then the ones that reduce them.
fn preferences(bits: u32) -> [SampleFormat; 4] {
    if bits <= 16 {
        [
            SampleFormat::I16,
            SampleFormat::I24,
            SampleFormat::I32,
            SampleFormat::F32,
        ]
    } else if bits <= 24 {
        [
            SampleFormat::I24,
            SampleFormat::I32,
            SampleFormat::F32,
            SampleFormat::I16,
        ]
    } else {
        [
            SampleFormat::I32,
            SampleFormat::F32,
            SampleFormat::I24,
            SampleFormat::I16,
        ]
    }
}

/// The stream's format for a song: its rate and channels, in the format that carries its depth
/// best; `None` when the device lists no such rate (a shared device may still take it, converted).
fn choose(device: &Device, format: PcmFormat) -> Option<SampleFormat> {
    let ranges: Vec<_> = device
        .supported_output_configs()
        .map(|ranges| ranges.collect())
        .unwrap_or_default();
    preferences(format.bits).into_iter().find(|wanted| {
        ranges.iter().any(|range| {
            range.sample_format() == *wanted && range.channels() == format.channels && range.contains_rate(format.rate)
        })
    })
}

/// A device output, shared or exclusive.
pub struct DeviceOutput {
    settings: Settings,
    stop: Option<Sender<()>>,
    thread: Option<JoinHandle<()>>,
    /// Set when the stream says it failed (the device went away, the system took it back).
    failed: Arc<AtomicBool>,
    /// The device opened, by its inner id: on the system's default, whether it still is.
    opened: Option<String>,
}

/// The system's default output, by its inner id.
fn default_id() -> Option<String> {
    cpal::default_host()
        .default_output_device()
        .and_then(|device| inner_id(&device))
}

impl DeviceOutput {
    /// The output for these settings; nothing is opened until a song plays.
    pub fn new(settings: &Settings) -> DeviceOutput {
        DeviceOutput {
            settings: settings.clone(),
            stop: None,
            thread: None,
            failed: Arc::new(AtomicBool::new(false)),
            opened: None,
        }
    }
}

impl Output for DeviceOutput {
    fn open(&mut self, format: PcmFormat, pipe: Arc<Pipe>) -> Result<Route, String> {
        self.close();
        let (ready, answer) = channel();
        let (stop, stopped) = channel::<()>();
        let settings = self.settings.clone();
        self.failed = Arc::new(AtomicBool::new(false));
        self.opened = if settings.device.is_none() { default_id() } else { None };
        let failed = Arc::clone(&self.failed);
        let thread = std::thread::Builder::new()
            .name("jackbird-audio-device".into())
            .spawn(move || {
                #[cfg(windows)]
                if settings.mode == Mode::Exclusive {
                    windows::run(&settings, format, pipe, ready, stopped);
                    return;
                }
                run(&settings, format, pipe, ready, stopped, failed);
            })
            .map_err(|error| error.to_string())?;
        match answer.recv() {
            Ok(Ok(route)) => {
                self.stop = Some(stop);
                self.thread = Some(thread);
                Ok(route)
            }
            Ok(Err(message)) => {
                let _ = thread.join();
                Err(message)
            }
            Err(_) => {
                let _ = thread.join();
                Err("the device's thread ended".to_string())
            }
        }
    }

    fn close(&mut self) {
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }

    fn shared_format(&self, format: PcmFormat) -> Option<PcmFormat> {
        if self.settings.mode != Mode::Shared {
            return None;
        }
        let device = find(&self.settings).ok()?;
        if choose(&device, format).is_some() {
            return None;
        }
        // The device's own rate, and as many channels as the song when it takes them.
        let config = device.default_output_config().ok()?;
        let channels = if device
            .supported_output_configs()
            .is_ok_and(|mut ranges| ranges.any(|range| range.channels() == format.channels))
        {
            format.channels
        } else {
            config.channels()
        };
        let wanted = PcmFormat {
            rate: config.sample_rate(),
            channels,
            bits: format.bits.max(16),
        };
        (wanted != format).then_some(wanted)
    }

    fn healthy(&self) -> bool {
        if self.failed.load(Ordering::SeqCst) {
            return false;
        }
        // On the system's default: the default it opened is still the default.
        match (&self.settings.device, &self.opened) {
            (None, Some(opened)) => default_id().is_none_or(|now| now == *opened),
            _ => true,
        }
    }
}

impl Drop for DeviceOutput {
    fn drop(&mut self) {
        self.close();
    }
}

/// Opens the stream with `cpal`, says how, and keeps it until told to stop.
fn run(
    settings: &Settings,
    format: PcmFormat,
    pipe: Arc<Pipe>,
    ready: Sender<Result<Route, String>>,
    stopped: std::sync::mpsc::Receiver<()>,
    failed: Arc<AtomicBool>,
) {
    let device = match find(settings) {
        Ok(device) => device,
        Err(message) => {
            let _ = ready.send(Err(message));
            return;
        }
    };
    let name = name_of(&device);
    #[cfg(target_os = "macos")]
    let hogged = if settings.mode == Mode::Exclusive {
        match macos::hog(settings.device.as_ref().map(|_| name.as_str())) {
            Ok(id) => Some(id),
            Err(message) => {
                let _ = ready.send(Err(message));
                return;
            }
        }
    } else {
        None
    };
    let listed = choose(&device, format);
    // A shared device may take a rate it does not list (WASAPI converts it), as floats.
    let sample_format = match listed {
        Some(chosen) => chosen,
        None if settings.mode == Mode::Shared => SampleFormat::F32,
        None => {
            #[cfg(target_os = "macos")]
            if let Some(id) = hogged {
                macos::release(id);
            }
            let _ = ready.send(Err(format!(
                "{name} does not play {} channels at {} Hz",
                format.channels, format.rate
            )));
            return;
        }
    };
    let Some(sample) = device_sample(sample_format) else {
        return;
    };
    // macOS: CoreAudio is given floats, which cpal cannot ask an integer DAC for: the DAC's
    // physical format is set here to the integer one that carries the song (or left as it was).
    #[cfg(target_os = "macos")]
    let physical = macos::carry(settings.device.as_ref().map(|_| name.as_str()), format);
    let config = StreamConfig {
        channels: format.channels,
        sample_rate: format.rate,
        buffer_size: cpal::BufferSize::Default,
    };
    let feed = Arc::clone(&pipe);
    let mut scratch: Vec<i32> = Vec::new();
    let stream = device.build_output_stream_raw(
        config,
        sample_format,
        move |data: &mut cpal::Data, _: &cpal::OutputCallbackInfo| {
            let bytes = data.bytes_mut();
            let count = bytes.len() / sample.bytes();
            if scratch.len() != count {
                scratch.resize(count, 0);
            }
            feed.pull(&mut scratch);
            to_device(&scratch, format.bits, sample, bytes);
        },
        move |error| {
            eprintln!("jackbird-audio: {error}");
            failed.store(true, Ordering::SeqCst);
        },
        None,
    );
    let stream = match stream.and_then(|stream| stream.play().map(|()| stream)) {
        Ok(stream) => stream,
        Err(error) => {
            #[cfg(target_os = "macos")]
            if let Some(id) = hogged {
                macos::release(id);
            }
            let _ = ready.send(Err(format!("{name}: {error}")));
            return;
        }
    };
    // On macOS also what the DAC is sent, as it is now: it carries the song's bits.
    #[cfg(target_os = "macos")]
    let reaches = physical.is_none_or(|carried| u32::from(carried) >= format.bits);
    #[cfg(not(target_os = "macos"))]
    let reaches = true;
    let carries = sample.carries(format.bits) && listed.is_some() && reaches;
    let fidelity = match (settings.mode, carries) {
        (_, false) => Fidelity::Converted,
        (Mode::Exclusive, true) => Fidelity::BitPerfect,
        (Mode::Shared, true) => Fidelity::Mixer,
    };
    #[cfg(target_os = "macos")]
    let dac = macos::is_dac(settings.device.as_ref().map(|_| name.as_str()));
    #[cfg(not(target_os = "macos"))]
    let dac = false;
    let _ = ready.send(Ok(Route {
        device: name,
        mode: settings.mode,
        rate: format.rate,
        sample,
        fidelity,
        dac,
        silent: false,
    }));
    let _ = stopped.recv();
    drop(stream);
    #[cfg(target_os = "macos")]
    if let Some(id) = hogged {
        macos::release(id);
    }
}

#[cfg(target_os = "macos")]
mod macos {
    //! Hog mode: the device for this process alone, given back when the stream closes.

    use crate::DeviceFormat;
    use coreaudio::audio_unit::macos_helpers::{
        get_default_device_id, get_device_id_from_name, get_device_transport_type, get_hogging_pid,
        get_supported_physical_stream_formats, toggle_hog_mode,
    };
    use objc2_core_audio::{
        AudioObjectGetPropertyData, AudioObjectPropertyAddress, kAudioObjectPropertyElementMain,
        kAudioObjectPropertyScopeGlobal, kAudioStreamPropertyPhysicalFormat,
    };
    use objc2_core_audio_types::{AudioStreamBasicDescription, kAudioFormatFlagIsFloat, kAudioFormatLinearPCM};

    use super::{Physical, pick_physical};
    use crate::PcmFormat;
    use coreaudio::audio_unit::macos_helpers::set_device_physical_stream_format;

    /// No process holds the device.
    const NOBODY: i32 = -1;

    fn me() -> i32 {
        std::process::id() as i32
    }

    /// Takes the device (by name; the default output when none) for this process.
    pub fn hog(name: Option<&str>) -> Result<u32, String> {
        let id = match name {
            Some(name) => get_device_id_from_name(name, false),
            None => get_default_device_id(false),
        }
        .ok_or_else(|| "the device is not there".to_string())?;
        let owner = get_hogging_pid(id).map_err(|error| format!("{error:?}"))?;
        if owner == me() {
            return Ok(id);
        }
        if owner != NOBODY {
            return Err("another app has the device for itself".to_string());
        }
        let owner = toggle_hog_mode(id).map_err(|error| format!("{error:?}"))?;
        if owner != me() {
            return Err("the device could not be taken for this app alone".to_string());
        }
        Ok(id)
    }

    /// A transport type, from its four letters (as CoreAudio's `kAudioDeviceTransportType*` are).
    const fn four(code: &[u8; 4]) -> u32 {
        u32::from_be_bytes(*code)
    }

    /// The ways a DAC of one's own is reached: USB, Thunderbolt, FireWire, PCI (a card), AVB.
    const DAC_TRANSPORTS: [u32; 5] = [
        four(b"usb "),
        four(b"thun"),
        four(b"1394"),
        four(b"pci "),
        four(b"eavb"),
    ];

    /// Whether the device (by name; the default output when none) is a DAC of one's own.
    pub fn is_dac(name: Option<&str>) -> bool {
        let id = match name {
            Some(name) => get_device_id_from_name(name, false),
            None => get_default_device_id(false),
        };
        id.and_then(|id| get_device_transport_type(id).ok())
            .is_some_and(|transport| DAC_TRANSPORTS.contains(&transport))
    }

    /// The physical formats the device (by name) can be set to, at the usual rates, and the one
    /// it is set to now.
    pub fn physical(name: &str) -> Option<(Vec<DeviceFormat>, Option<DeviceFormat>)> {
        let id = get_device_id_from_name(name, false)?;
        let mut formats: Vec<DeviceFormat> = get_supported_physical_stream_formats(id)
            .ok()?
            .iter()
            .filter_map(|ranged| {
                let bits = u16::try_from(ranged.mFormat.mBitsPerChannel)
                    .ok()
                    .filter(|bits| *bits > 0)?;
                let range = ranged.mSampleRateRange;
                let (low, high) = if range.mMaximum > 0.0 {
                    (range.mMinimum, range.mMaximum)
                } else {
                    (ranged.mFormat.mSampleRate, ranged.mFormat.mSampleRate)
                };
                Some((bits, low, high))
            })
            .flat_map(|(bits, low, high)| {
                super::USUAL_RATES
                    .into_iter()
                    .filter(move |rate| (low..=high).contains(&f64::from(*rate)))
                    .map(move |rate| DeviceFormat { rate, bits })
            })
            .collect();
        formats.sort_unstable();
        formats.dedup();
        Some((formats, physical_now(id).map(|(now, _)| now)))
    }

    /// Sets the device's (by name; the default output when none) physical format to the integer
    /// one that carries a song of `format` best ([`pick_physical`]), and gives the bits of the song
    /// the physical format it is at then carries; none when that is not known.
    pub fn carry(name: Option<&str>, format: PcmFormat) -> Option<u16> {
        let id = match name {
            Some(name) => get_device_id_from_name(name, false),
            None => get_default_device_id(false),
        }?;
        let listed = get_supported_physical_stream_formats(id).ok()?;
        let described: Vec<Physical> = listed
            .iter()
            .map(|ranged| {
                let range = ranged.mSampleRateRange;
                let rates = if range.mMaximum > 0.0 {
                    (range.mMinimum, range.mMaximum)
                } else {
                    (ranged.mFormat.mSampleRate, ranged.mFormat.mSampleRate)
                };
                Physical {
                    bits: u16::try_from(ranged.mFormat.mBitsPerChannel).unwrap_or(0),
                    float: ranged.mFormat.mFormatID != kAudioFormatLinearPCM
                        || ranged.mFormat.mFormatFlags & kAudioFormatFlagIsFloat != 0,
                    channels: u16::try_from(ranged.mFormat.mChannelsPerFrame).unwrap_or(0),
                    rates,
                }
            })
            .collect();
        if let Some(at) = pick_physical(&described, format.rate, format.channels, format.bits) {
            let mut wanted = listed[at].mFormat;
            wanted.mSampleRate = f64::from(format.rate);
            let now = physical_now(id);
            let already = now.is_some_and(|(now, float)| {
                !float && now.rate == format.rate && u32::from(now.bits) == wanted.mBitsPerChannel
            });
            if !already && let Err(error) = set_device_physical_stream_format(id, wanted) {
                eprintln!("jackbird-audio: the DAC's physical format was not set: {error:?}");
            }
        }
        physical_now(id).map(|(now, float)| {
            Physical {
                bits: now.bits,
                float,
                channels: 0,
                rates: (0.0, 0.0),
            }
            .carries()
        })
    }

    /// The physical format the device is set to now (what the DAC is sent), and whether floats.
    fn physical_now(id: u32) -> Option<(DeviceFormat, bool)> {
        let address = AudioObjectPropertyAddress {
            mSelector: kAudioStreamPropertyPhysicalFormat,
            mScope: kAudioObjectPropertyScopeGlobal,
            mElement: kAudioObjectPropertyElementMain,
        };
        let mut format = AudioStreamBasicDescription {
            mSampleRate: 0.0,
            mFormatID: 0,
            mFormatFlags: 0,
            mBytesPerPacket: 0,
            mFramesPerPacket: 0,
            mBytesPerFrame: 0,
            mChannelsPerFrame: 0,
            mBitsPerChannel: 0,
            mReserved: 0,
        };
        let size = u32::try_from(std::mem::size_of::<AudioStreamBasicDescription>()).ok()?;
        // The one `unsafe` of the crate (Cargo.toml's lints): CoreAudio's C call. It writes at most
        // `size` bytes, an `AudioStreamBasicDescription`, into `format`, which is one; `address`
        // and `size` outlive the call.
        #[allow(unsafe_code)]
        let status = unsafe {
            AudioObjectGetPropertyData(
                id,
                std::ptr::NonNull::from(&address),
                0,
                std::ptr::null(),
                std::ptr::NonNull::from(&size),
                std::ptr::NonNull::from(&mut format).cast(),
            )
        };
        if status != 0 {
            return None;
        }
        let bits = u16::try_from(format.mBitsPerChannel).ok().filter(|bits| *bits > 0)?;
        let rate = format.mSampleRate.round();
        if !(1.0..=f64::from(u32::MAX)).contains(&rate) {
            return None;
        }
        // In range, checked above.
        let rate = rate as u32;
        let float = format.mFormatID != kAudioFormatLinearPCM || format.mFormatFlags & kAudioFormatFlagIsFloat != 0;
        Some((DeviceFormat { rate, bits }, float))
    }

    /// Gives the device back, if this process still holds it.
    pub fn release(id: u32) {
        if get_hogging_pid(id).is_ok_and(|owner| owner == me()) {
            let _ = toggle_hog_mode(id);
        }
    }
}

#[cfg(windows)]
mod windows {
    //! WASAPI's exclusive mode: the device opened at the song's rate in a format that carries its
    //! depth, fed from the pipe each time it asks.

    use std::sync::Arc;
    use std::sync::mpsc::{Receiver, Sender, TryRecvError};

    use wasapi::{DeviceEnumerator, Direction, SampleType, StreamMode, WaveFormat, initialize_mta};

    use crate::{DeviceSample, Fidelity, Mode, PcmFormat, Pipe, Route, Settings, to_device};

    fn text(error: impl std::fmt::Display) -> String {
        error.to_string()
    }

    /// The device's formats to try, best first: (bits stored, bits valid).
    fn candidates(bits: u32) -> [(usize, usize); 3] {
        if bits <= 16 {
            [(16, 16), (32, 24), (32, 32)]
        } else if bits <= 24 {
            [(32, 24), (32, 32), (16, 16)]
        } else {
            [(32, 32), (32, 24), (16, 16)]
        }
    }

    pub fn run(
        settings: &Settings,
        format: PcmFormat,
        pipe: Arc<Pipe>,
        ready: Sender<Result<Route, String>>,
        stopped: Receiver<()>,
    ) {
        let _ = initialize_mta();
        let opened = (|| -> Result<_, String> {
            let enumerator = DeviceEnumerator::new().map_err(text)?;
            let wanted = settings
                .device
                .as_ref()
                .and_then(|id| id.parse::<cpal::DeviceId>().ok())
                .map(|id| id.id().to_string());
            let device = match wanted.and_then(|id| enumerator.get_device(&id).ok()) {
                Some(device) => device,
                None => enumerator.get_default_device(Direction::Render).map_err(text)?,
            };
            let name = device.get_friendlyname().unwrap_or_else(|_| "the device".to_string());
            let mut client = device.get_iaudioclient().map_err(text)?;
            let mut chosen = None;
            for (stored, valid) in candidates(format.bits) {
                let wanted = WaveFormat::new(
                    stored,
                    valid,
                    SampleType::Int,
                    format.rate as usize,
                    usize::from(format.channels),
                    None,
                );
                if let Ok(supported) = client.is_supported_exclusive_with_quirks(&wanted) {
                    let sample = match (supported.get_bitspersample(), supported.get_validbitspersample()) {
                        (16, 16) => DeviceSample::I16,
                        (32, 24) => DeviceSample::I24High,
                        (32, 32) => DeviceSample::I32,
                        _ => continue,
                    };
                    chosen = Some((supported, sample));
                    break;
                }
            }
            let (wave, sample) =
                chosen.ok_or_else(|| format!("{name} does not play {} Hz exclusively", format.rate))?;
            let (default_period, _) = client.get_device_period().map_err(text)?;
            let period = client
                .calculate_aligned_period_near(default_period, Some(128), &wave)
                .unwrap_or(default_period);
            let mode = StreamMode::EventsExclusive { period_hns: period };
            if client.initialize_client(&wave, Direction::Render, mode, None).is_err() {
                // Some devices want the buffer aligned to their own size: once more with it.
                let frames = client.get_buffer_size().map_err(text)?;
                let period = wasapi::calculate_period_100ns(i64::from(frames), i64::from(format.rate));
                client = device.get_iaudioclient().map_err(text)?;
                let mode = StreamMode::EventsExclusive { period_hns: period };
                client
                    .initialize_client(&wave, Direction::Render, mode, None)
                    .map_err(|error| format!("{name}: {error}"))?;
            }
            let event = client.set_get_eventhandle().map_err(text)?;
            let render = client.get_audiorenderclient().map_err(text)?;
            Ok((name, client, event, render, wave, sample))
        })();
        let (name, client, event, render, wave, sample) = match opened {
            Ok(opened) => opened,
            Err(message) => {
                let _ = ready.send(Err(message));
                return;
            }
        };
        let channels = usize::from(format.channels);
        let block = wave.get_blockalign() as usize;
        let mut samples: Vec<i32> = Vec::new();
        let mut bytes: Vec<u8> = Vec::new();
        let mut write = |frames: usize| -> Result<(), String> {
            samples.resize(frames * channels, 0);
            bytes.resize(frames * block, 0);
            pipe.pull(&mut samples);
            to_device(&samples, format.bits, sample, &mut bytes);
            render.write_to_device(&bytes, None).map_err(text)
        };
        let started = client
            .get_available_space_in_frames()
            .map_err(text)
            .and_then(|frames| write(frames as usize))
            .and_then(|()| client.start_stream().map_err(text));
        if let Err(message) = started {
            let _ = ready.send(Err(format!("{name}: {message}")));
            return;
        }
        let _ = ready.send(Ok(Route {
            device: name,
            mode: Mode::Exclusive,
            rate: format.rate,
            sample,
            fidelity: if sample.carries(format.bits) {
                Fidelity::BitPerfect
            } else {
                Fidelity::Converted
            },
            dac: false,
            silent: false,
        }));
        loop {
            match stopped.try_recv() {
                Ok(()) | Err(TryRecvError::Disconnected) => break,
                Err(TryRecvError::Empty) => {}
            }
            if event.wait_for_event(1000).is_err() {
                break;
            }
            let frames = match client.get_available_space_in_frames() {
                Ok(frames) => frames as usize,
                Err(_) => break,
            };
            if frames > 0 && write(frames).is_err() {
                break;
            }
        }
        let _ = client.stop_stream();
    }
}

#[cfg(test)]
mod physical {
    use super::{Physical, pick_physical};

    fn int(bits: u16, low: f64, high: f64) -> Physical {
        Physical {
            bits,
            float: false,
            channels: 2,
            rates: (low, high),
        }
    }

    #[test]
    fn the_fewest_bits_that_carry_the_song() {
        // The FiiO K3's: 16 and 32-bit integers, 44.1 to 384 kHz.
        let k3 = [int(16, 44_100.0, 384_000.0), int(32, 44_100.0, 384_000.0)];
        assert_eq!(pick_physical(&k3, 96_000, 2, 24), Some(1));
        assert_eq!(pick_physical(&k3, 44_100, 2, 16), Some(0));
        assert_eq!(pick_physical(&k3, 44_100, 2, 0), Some(0), "a depth not known: 16");
        let display = [
            int(16, 44_100.0, 192_000.0),
            int(20, 44_100.0, 192_000.0),
            int(24, 44_100.0, 192_000.0),
        ];
        assert_eq!(pick_physical(&display, 48_000, 2, 24), Some(2));
        assert_eq!(
            pick_physical(&display, 48_000, 2, 32),
            Some(2),
            "none carries 32: the most"
        );
    }

    #[test]
    fn only_integers_at_its_rate_and_channels() {
        let float = Physical {
            bits: 32,
            float: true,
            channels: 2,
            rates: (44_100.0, 96_000.0),
        };
        assert_eq!(
            pick_physical(&[float], 44_100, 2, 24),
            None,
            "a float one is left alone"
        );
        assert_eq!(float.carries(), 24);
        let listed = [
            int(24, 44_100.0, 48_000.0),
            Physical {
                channels: 1,
                ..int(32, 44_100.0, 192_000.0)
            },
        ];
        assert_eq!(pick_physical(&listed, 96_000, 2, 24), None, "no rate, no channels");
        assert_eq!(pick_physical(&listed, 48_000, 2, 24), Some(0));
    }
}

#[cfg(test)]
mod probe {
    use super::*;

    /// Every device listed is found again by its id (`find`), on this machine:
    /// `cargo test -p jackbird-audio --features device probe -- --ignored --nocapture`.
    #[test]
    #[ignore = "lists this machine's devices"]
    fn each_listed_device_is_found_by_its_id() {
        for info in devices() {
            let settings = Settings {
                mode: Mode::Shared,
                device: Some(info.id.clone()),
            };
            let parsed = info.id.parse::<DeviceId>();
            let found = find(&settings).map(|device| name_of(&device));
            println!(
                "{:?} id={:?} parses={} found={:?} now={:?} formats={:?}",
                info.name,
                info.id,
                parsed.is_ok(),
                found,
                info.now,
                info.formats
                    .iter()
                    .map(|f| format!("{}/{}", f.rate, f.bits))
                    .collect::<Vec<_>>()
            );
        }
    }
}
