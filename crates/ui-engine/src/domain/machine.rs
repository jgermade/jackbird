//! The server machine's load and temperatures as Preferences, Server shows them (owners): what
//! `GET /api/machine` answers, its numbers formatted in the person's language, a bar's tone by how
//! busy or hot, and the sensors worth showing. From `src/helpers/machine.ts`.

use super::format::decimal;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// From this load (percent) on, a bar is drawn in the accent: worth a look.
pub const BUSY_PERCENT: f64 = 90.0;
/// From this temperature (°C) on, the same.
pub const HOT_CELSIUS: f64 = 80.0;
/// The most sensors shown: the hottest.
pub const MAX_SENSORS: usize = 6;

/// A temperature sensor.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct MachineSensor {
    /// Its name.
    pub label: String,
    /// °C.
    pub celsius: f64,
}

/// A bar's tone.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum MachineTone {
    /// Busy or hot.
    Accent,
    /// Otherwise.
    Info,
}

/// "23 %" in the person's language, no decimals (Spanish keeps a no-break space before the sign).
pub fn format_percent(percent: f64, language: &str) -> String {
    let number = decimal(clamp_percent(percent), language, 0);
    if language.split('-').next() == Some("es") {
        format!("{number}\u{a0}%")
    } else {
        format!("{number}%")
    }
}

/// "61 °C", no decimals.
pub fn format_celsius(celsius: f64, language: &str) -> String {
    format!("{} °C", decimal(celsius, language, 0))
}

/// A load kept within 0–100 (a system may round a little past either end).
pub fn clamp_percent(percent: f64) -> f64 {
    if percent.is_finite() {
        percent.clamp(0.0, 100.0)
    } else {
        0.0
    }
}

/// A bar's tone: the accent when busy or hot, otherwise `info`.
pub fn machine_tone(percent: Option<f64>, celsius: Option<f64>) -> MachineTone {
    if percent.unwrap_or(0.0) >= BUSY_PERCENT || celsius.unwrap_or(0.0) >= HOT_CELSIUS {
        MachineTone::Accent
    } else {
        MachineTone::Info
    }
}

/// The sensors worth showing: named ones, one per label (the hottest), the hottest first, at most
/// `MAX_SENSORS`.
pub fn shown_sensors(sensors: &[MachineSensor]) -> Vec<MachineSensor> {
    let mut hottest: Vec<MachineSensor> = Vec::new();
    for sensor in sensors {
        let label = sensor.label.trim();
        if label.is_empty() || !sensor.celsius.is_finite() {
            continue;
        }
        match hottest.iter_mut().find(|kept| kept.label == label) {
            Some(kept) if sensor.celsius > kept.celsius => kept.celsius = sensor.celsius,
            Some(_) => {}
            None => hottest.push(MachineSensor {
                label: label.into(),
                celsius: sensor.celsius,
            }),
        }
    }
    hottest.sort_by(|a, b| b.celsius.total_cmp(&a.celsius));
    hottest.truncate(MAX_SENSORS);
    hottest
}

/// Whether an answer is one: the service's shape, so an old service's or an error page is not read.
pub fn is_machine_reading(value: &Value) -> bool {
    let cpu = &value["cpu"];
    cpu["percent"].is_number()
        && cpu["cores"].is_number()
        && value["gpus"].is_array()
        && value["temperatures"].is_array()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamps_what_json_cannot_carry() {
        assert_eq!(clamp_percent(f64::NAN), 0.0);
        assert_eq!(clamp_percent(f64::INFINITY), 0.0);
        assert_eq!(machine_tone(None, None), MachineTone::Info);
    }

    #[test]
    fn shows_named_sensors_once_each_the_hottest() {
        let sensor = |label: &str, celsius: f64| MachineSensor {
            label: label.into(),
            celsius,
        };
        let shown = shown_sensors(&[
            sensor("CPU", 50.0),
            sensor(" CPU ", 61.0),
            sensor("", 99.0),
            sensor("GPU", f64::NAN),
            sensor("NVMe", 40.0),
            sensor("CPU", 55.0),
        ]);
        assert_eq!(shown, vec![sensor("CPU", 61.0), sensor("NVMe", 40.0)]);
    }
}
