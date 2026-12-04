//! The desktop app's output: which one plays (embedded, the webview's `<audio>`; or the native
//! player, shared or exclusive), the devices each can use, and how a song's format and its way to
//! the device are written. From `src/helpers/output.ts`.

use super::js;
use serde::{Deserialize, Serialize};

/// Which output plays.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum OutputKind {
    /// The webview's `<audio>`.
    Embedded,
    /// The native player, through the system's mixer: the default.
    #[default]
    Shared,
    /// The native player, the device to itself.
    Exclusive,
}

/// How the native player uses a device.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum OutputMode {
    /// Through the system's mixer.
    Shared,
    /// The device to itself.
    Exclusive,
}

/// What a song decodes to.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Default)]
#[serde(default)]
pub struct PcmFormat {
    /// Hz.
    pub rate: f64,
    /// Its channels.
    pub channels: u32,
    /// Bits per sample; 0 or less where not known.
    pub bits: i32,
}

/// A device the native player can use.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct DeviceInfo {
    /// Its id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// The system's default.
    pub default: bool,
    /// The modes it takes.
    pub modes: Vec<OutputMode>,
}

/// The native player's settings.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct OutputSettings {
    /// Shared or exclusive.
    pub mode: OutputMode,
    /// The device; none for the system's default.
    pub device: Option<String>,
}

/// A stored choice, or the default.
pub fn parse_output_kind(value: Option<&str>) -> OutputKind {
    match value {
        Some("embedded") => OutputKind::Embedded,
        Some("exclusive") => OutputKind::Exclusive,
        _ => OutputKind::Shared,
    }
}

fn mode_of(kind: OutputKind) -> Option<OutputMode> {
    match kind {
        OutputKind::Embedded => None,
        OutputKind::Shared => Some(OutputMode::Shared),
        OutputKind::Exclusive => Some(OutputMode::Exclusive),
    }
}

/// The native player's settings for a choice; none when the embedded output plays.
pub fn settings_for(kind: OutputKind, device: Option<&str>) -> Option<OutputSettings> {
    mode_of(kind).map(|mode| OutputSettings {
        mode,
        device: device.map(String::from),
    })
}

/// The devices a choice can use (none for the embedded output).
pub fn devices_for(kind: OutputKind, devices: &[DeviceInfo]) -> Vec<DeviceInfo> {
    let Some(mode) = mode_of(kind) else {
        return Vec::new();
    };
    devices
        .iter()
        .filter(|device| device.modes.contains(&mode))
        .cloned()
        .collect()
}

/// kHz as written: whole, or to a tenth.
fn kilo_text(hertz: f64) -> String {
    let kilo = hertz / 1000.0;
    if kilo.fract() == 0.0 {
        js::number_text(kilo)
    } else {
        format!("{kilo:.1}")
    }
}

/// A rate as people read it: "96 kHz", "44.1 kHz".
pub fn format_rate(hertz: f64) -> String {
    format!("{} kHz", kilo_text(hertz))
}

/// A song's format: "FLAC 24 bit · 96 kHz"; MP3 has no depth of its own, nor a song whose depth is
/// not known: "MP3 · 44.1 kHz".
pub fn describe_format(codec: &str, format: PcmFormat) -> String {
    let depth = if codec == "MP3" || format.bits <= 0 {
        String::new()
    } else {
        format!(" {} bit", format.bits)
    };
    format!("{codec}{depth} · {}", format_rate(format.rate))
}

/// The short form the display shows: "24/96", "16/44.1"; "MP3" for MP3.
pub fn short_format(codec: &str, format: PcmFormat) -> String {
    if codec == "MP3" || format.bits <= 0 {
        return codec.into();
    }
    format!("{}/{}", format.bits, kilo_text(format.rate))
}

/// A file of a folder opened on the device, as a `file://` URL a native player opens: the folder's
/// absolute path and the file's path in it, each name escaped.
pub fn file_url(root: &str, path: &str) -> String {
    let joined = format!("{}/{}", root.trim_end_matches('/'), path.trim_start_matches('/'));
    let names: Vec<String> = joined.split('/').map(js::encode_uri_component).collect();
    format!("file://{}", names.join("/"))
}

/// A file's kind as a display shows it, from its name: "MP3", "FLAC"; empty without an extension.
pub fn file_kind(path: &str) -> String {
    let name = path.rsplit('/').next().unwrap_or_default();
    match name.rfind('.') {
        Some(dot) if dot > 0 => name[dot + 1..].to_uppercase(),
        _ => String::new(),
    }
}

/// The depth a device takes its samples at, as a display writes it, from what an output reports:
/// the desktop's sample formats ("i16", "i24", "i24high", "i32", "f32") and Android's ("16-bit",
/// "24-bit", "32-bit", "float"). "24 bit", "32 bit float"; empty for one it does not know.
pub fn sample_depth(sample: &str) -> String {
    let name = sample.trim().to_lowercase();
    if name == "f32" || name == "float" {
        return "32 bit float".into();
    }
    let digits = |text: &str| !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    let depth = name
        .strip_prefix('i')
        .map(|rest| rest.strip_suffix("high").unwrap_or(rest))
        .filter(|rest| digits(rest))
        .or_else(|| name.strip_suffix("-bit").filter(|rest| digits(rest)));
    depth.map_or(String::new(), |depth| format!("{depth} bit"))
}
