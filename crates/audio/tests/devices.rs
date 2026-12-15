//! The player on this machine's own devices (the `device` feature; by hand, as it opens real
//! outputs): it plays silence at 44.1 kHz, which every device takes, made by `ffmpeg`; nothing is
//! heard. `cargo test -p jackbird-audio --features device --test devices -- --ignored --nocapture
//! --test-threads 1`.

#![cfg(feature = "device")]

use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use jackbird_audio::{DeviceOutput, Event, Mode, Output, Player, Settings, devices};

fn device_player() -> (Player, Receiver<Event>) {
    let outputs = Box::new(|settings: &Settings| Box::new(DeviceOutput::new(settings)) as Box<dyn Output>);
    let (sender, events) = channel();
    let player = Player::new(outputs, Settings::default(), move |event| {
        let _ = sender.send(event);
    });
    (player, events)
}

/// The next song start, and the device it sounds on (five seconds at most).
fn started_on(events: &Receiver<Event>) -> String {
    let deadline = Instant::now() + Duration::from_secs(5);
    while let Some(left) = deadline.checked_duration_since(Instant::now()) {
        match events.recv_timeout(left) {
            Ok(Event::Started { route, .. }) => return route.device,
            Ok(Event::Failed { message, .. }) => panic!("failed: {message}"),
            Ok(_) => {}
            Err(_) => break,
        }
    }
    panic!("no start in five seconds");
}

/// Silence at 44.1 kHz, stereo, 16 bits, `seconds` long, made by `ffmpeg` in the temporary folder.
fn silence(seconds: u32) -> std::path::PathBuf {
    silence_at(seconds, 44_100, 16)
}

/// Silence at `rate`, stereo, `bits` (16 or 24), `seconds` long, made by `ffmpeg`.
fn silence_at(seconds: u32, rate: u32, bits: u32) -> std::path::PathBuf {
    let path = std::env::temp_dir().join(format!("jackbird-silence-{seconds}-{rate}-{bits}.flac"));
    let sample = if bits > 16 { "s32" } else { "s16" };
    let made = std::process::Command::new("ffmpeg")
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-y",
            "-f",
            "lavfi",
            "-i",
            &format!("anullsrc=r={rate}:cl=stereo"),
        ])
        .args(["-t", &seconds.to_string(), "-c:a", "flac", "-sample_fmt", sample])
        .args(["-bits_per_raw_sample", &bits.to_string()])
        .arg(&path)
        .status()
        .expect("ffmpeg");
    assert!(made.success());
    path
}

#[test]
#[ignore = "opens this machine's devices"]
fn choosing_a_device_moves_the_song_to_it() {
    let list = devices();
    println!(
        "{:#?}",
        list.iter().map(|device| (&device.name, &device.id)).collect::<Vec<_>>()
    );
    let (player, events) = device_player();
    player.load(&silence(30), "silence", 0.0, true);
    println!("default: {}", started_on(&events));
    // A healthy opening is left alone: three seconds playing, three paused, then playing again,
    // and no second opening (the health check finds nothing to mend).
    std::thread::sleep(Duration::from_secs(3));
    player.pause();
    std::thread::sleep(Duration::from_secs(3));
    player.play();
    std::thread::sleep(Duration::from_millis(500));
    let again: Vec<Event> = events
        .try_iter()
        .filter(|event| matches!(event, Event::Started { .. }))
        .collect();
    assert!(again.is_empty(), "opened again for nothing: {again:?}");
    assert!(player.status().playing);
    for device in list.iter().filter(|device| device.modes.contains(&Mode::Shared)) {
        player.configure(Settings {
            mode: Mode::Shared,
            device: Some(device.id.clone()),
        });
        let on = started_on(&events);
        println!("chose {:?}: sounds on {on:?}", device.name);
        assert_eq!(on, device.name);
    }
}

#[test]
#[ignore = "opens this machine's devices"]
fn a_rate_the_default_device_does_not_list_is_resampled_to_its_own() {
    // fixtures/audio's twenty seconds of silence at 8 kHz, which a DAC rarely lists: shared, it
    // plays at the device's own rate, converted, where it used to fail.
    let (player, events) = device_player();
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/audio/silence-20s.flac");
    player.load(&path, "silence", 0.0, true);
    let deadline = Instant::now() + Duration::from_secs(5);
    while let Some(left) = deadline.checked_duration_since(Instant::now()) {
        match events.recv_timeout(left) {
            Ok(Event::Started { route, format, .. }) => {
                println!(
                    "{} Hz song on {:?} at {} Hz, {:?}",
                    format.rate, route.device, route.rate, route.fidelity
                );
                return;
            }
            Ok(Event::Failed { message, .. }) => panic!("failed: {message}"),
            Ok(_) => {}
            Err(_) => break,
        }
    }
    panic!("no start");
}

#[test]
#[ignore = "opens this machine's devices"]
fn an_integer_dac_is_set_to_carry_each_song() {
    // The device whose name holds JACKBIRD_DEVICE (a DAC of integers, as the FiiO K3), shared: a
    // 24-bit song at 96 kHz, then a 16-bit one at 44.1 kHz; its physical format after each.
    let Ok(wanted) = std::env::var("JACKBIRD_DEVICE") else {
        println!("JACKBIRD_DEVICE not set");
        return;
    };
    let device = devices()
        .into_iter()
        .find(|device| device.name.contains(&wanted))
        .expect("the device");
    let settings = Settings {
        mode: Mode::Shared,
        device: Some(device.id.clone()),
    };
    let outputs = Box::new(|settings: &Settings| Box::new(DeviceOutput::new(settings)) as Box<dyn Output>);
    let (sender, events) = channel();
    let player = Player::new(outputs, settings, move |event| {
        let _ = sender.send(event);
    });
    for (rate, bits) in [(96_000, 24), (44_100, 16)] {
        player.load(&silence_at(4, rate, bits), &format!("silence-{rate}-{bits}"), 0.0, true);
        let deadline = Instant::now() + Duration::from_secs(5);
        let route = loop {
            let left = deadline
                .checked_duration_since(Instant::now())
                .expect("a start in five seconds");
            match events.recv_timeout(left) {
                Ok(Event::Started { route, .. }) => break route,
                Ok(Event::Failed { message, .. }) => panic!("failed: {message}"),
                _ => {}
            }
        };
        std::thread::sleep(Duration::from_millis(500));
        let now = devices()
            .into_iter()
            .find(|one| one.id == device.id)
            .and_then(|one| one.now);
        println!(
            "{bits}-bit song at {rate} Hz: {:?} at {} Hz, {:?}; the DAC at {now:?}",
            route.sample, route.rate, route.fidelity
        );
        let now = now.expect("its physical format");
        assert_eq!(now.rate, rate);
        assert!(u32::from(now.bits) >= bits, "the DAC carries the song's {bits} bits");
    }
    drop(player);
}
