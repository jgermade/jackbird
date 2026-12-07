//! The server machine's load and temperatures, for its owners (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md,
//! P7 step 6), as the page's Preferences, Server shows them (`src/lib/machine.ts` asks
//! `GET /api/machine`, `src/views/server-details.html` draws it): an answer read only when it is
//! one (`is_machine_reading`), its loads kept within 0–100 and written in the person's language,
//! each bar's tone by how busy or hot, and the sensors worth showing (`domain/machine.rs`).

use crate::api::library::{GpuShown, MachineShown, SensorShown};
use jackbird_ui_engine::domain::machine::{
    MachineSensor, MachineTone, clamp_percent, format_celsius, format_percent, is_machine_reading, machine_tone,
    shown_sensors,
};
use serde_json::Value;

/// What the page shows of `answer`, in `language`; none when it is not a reading (an older
/// service's, a refusal).
pub fn shown(answer: &Value, language: &str) -> Option<MachineShown> {
    if !is_machine_reading(answer) {
        return None;
    }
    let cpu = &answer["cpu"];
    let percent = cpu["percent"].as_f64().unwrap_or(0.0);
    let gpus = answer["gpus"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|gpu| {
            let percent = gpu["percent"].as_f64();
            let celsius = gpu["celsius"].as_f64();
            Some(GpuShown {
                name: gpu["name"].as_str()?.to_string(),
                percent: percent.map(clamp_percent),
                percent_text: percent.map(|value| format_percent(value, language)).unwrap_or_default(),
                celsius_text: celsius.map(|value| format_celsius(value, language)).unwrap_or_default(),
                hot: machine_tone(percent, celsius) == MachineTone::Accent,
            })
        })
        .collect();
    let sensors: Vec<MachineSensor> = answer["temperatures"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|sensor| {
            Some(MachineSensor {
                label: sensor["label"].as_str()?.to_string(),
                celsius: sensor["celsius"].as_f64()?,
            })
        })
        .collect();
    Some(MachineShown {
        cpu_percent: clamp_percent(percent),
        cpu_text: format_percent(percent, language),
        cpu_cores: cpu["cores"].as_u64().unwrap_or(0) as u32,
        cpu_name: cpu["name"].as_str().unwrap_or_default().to_string(),
        cpu_hot: machine_tone(Some(percent), None) == MachineTone::Accent,
        gpus,
        sensors: shown_sensors(&sensors)
            .into_iter()
            .map(|sensor| SensorShown {
                celsius_text: format_celsius(sensor.celsius, language),
                hot: machine_tone(None, Some(sensor.celsius)) == MachineTone::Accent,
                label: sensor.label,
            })
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_reading_as_the_page_shows_it_and_none_for_what_is_not_one() {
        let answer = json!({
            "cpu": { "percent": 93.4, "cores": 8, "name": "Ryzen" },
            "gpus": [{ "name": "Radeon", "percent": 12.0, "celsius": 85.0 }, { "name": "Intel" }],
            "temperatures": [
                { "label": "CPU", "celsius": 61.2 },
                { "label": "CPU", "celsius": 55.0 },
                { "label": "", "celsius": 99.0 },
                { "label": "NVMe", "celsius": 40.0 }
            ]
        });
        let shown = shown(&answer, "es").unwrap();
        assert_eq!(shown.cpu_text, "93\u{a0}%");
        assert!(shown.cpu_hot, "busy");
        assert_eq!((shown.cpu_cores, shown.cpu_name.as_str()), (8, "Ryzen"));
        assert_eq!(shown.gpus[0].celsius_text, "85 °C");
        assert!(shown.gpus[0].hot, "hot");
        assert_eq!((shown.gpus[1].percent, shown.gpus[1].percent_text.as_str()), (None, ""));
        let sensors: Vec<(&str, &str)> = shown
            .sensors
            .iter()
            .map(|sensor| (sensor.label.as_str(), sensor.celsius_text.as_str()))
            .collect();
        assert_eq!(sensors, [("CPU", "61 °C"), ("NVMe", "40 °C")]);
        assert_eq!(super::shown(&answer, "en").unwrap().cpu_text, "93%");
        assert!(super::shown(&json!({ "error": "not here" }), "en").is_none());
    }
}
