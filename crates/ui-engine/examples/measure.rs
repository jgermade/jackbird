//! P0's measures (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md): 20,000 tracks in 2,000
//! albums of 200 artists, opened, read in batches, scrolled, opened and picked; each step's time in
//! the engine and the size of what crosses as JSON. `cargo run --release -p jackbird-ui-engine
//! --example measure`.

use jackbird_ui_engine::*;
use std::time::{Duration, Instant};

fn json<T: serde::Serialize>(value: &T) -> usize {
    serde_json::to_string(value).map(|text| text.len()).unwrap_or(0)
}

/// One input: what came out, and how long the engine took.
fn step(engine: &mut Engine, input: Input) -> (Output, Duration) {
    let start = Instant::now();
    let output = engine.input(input);
    (output, start.elapsed())
}

fn tags_for(paths: &[String]) -> Outcome {
    Outcome::Tags {
        tracks: paths
            .iter()
            .map(|path| ReadTrack {
                path: path.clone(),
                metadata: Metadata {
                    title: "A song with a title".into(),
                    artist: "An artist".into(),
                    album: "An album".into(),
                    track_number: "3/10".into(),
                    year: "1999".into(),
                    ..Metadata::default()
                },
                audio: Some(Audio {
                    duration_ms: 200_000,
                    bitrate: 900,
                    sample_rate: 44_100,
                    bits: 16,
                }),
            })
            .collect(),
        unread: Vec::new(),
    }
}

fn main() {
    let files: Vec<WalkedFile> = (0..20_000)
        .map(|n| WalkedFile {
            path: format!(
                "Artist {:03}/Album {:02}/{:02} Song number {}.flac",
                n / 100,
                (n / 10) % 10,
                n % 10,
                n % 10
            ),
            size: 30_000_000,
            modified: 1_700_000_000_000,
        })
        .collect();
    println!("tracks: {}", files.len());

    let mut engine = Engine::new();
    engine.input(Input::Intent(Intent::OpenFolder));
    engine.input(Input::Done(Done {
        id: 1,
        outcome: Outcome::Picked {
            handle: "/music".into(),
            name: "music".into(),
        },
    }));
    let walked = Input::Done(Done {
        id: 2,
        outcome: Outcome::Walked { files },
    });
    println!("walk's outcome in: {} bytes", json(&walked));
    let (output, took) = step(&mut engine, walked);
    println!("walked: {took:?}, out {} bytes", json(&output));
    let mut asked = output.requests;

    let (output, took) = step(&mut engine, Input::Intent(Intent::ShowRows { start: 0, count: 40 }));
    println!("40 rows on screen: {took:?}, out {} bytes", json(&output));
    engine.input(Input::Intent(Intent::ToggleFolder {
        path: "Artist 000".into(),
    }));
    engine.input(Input::Intent(Intent::ToggleFolder {
        path: "Artist 000/Album 00".into(),
    }));

    // The tags, batch by batch, as a host gives them back.
    let (mut batches, mut time, mut worst, mut bytes, mut bytes_in) = (0u32, Duration::ZERO, Duration::ZERO, 0, 0);
    while let Some(request) = asked.pop() {
        let Effect::ReadTags { paths, .. } = request.effect else {
            continue;
        };
        let input = Input::Done(Done {
            id: request.id,
            outcome: tags_for(&paths),
        });
        bytes_in += json(&input);
        let (output, took) = step(&mut engine, input);
        batches += 1;
        time += took;
        worst = worst.max(took);
        bytes += json(&output);
        asked.extend(output.requests);
    }
    println!(
        "tags: {batches} batches of {BATCH}, {time:?} in all; each {:?} on average, {worst:?} the worst; \
         in {} bytes, out {} bytes on average",
        time / batches,
        bytes_in / batches as usize,
        bytes / batches as usize
    );

    let (output, took) = step(&mut engine, Input::Intent(Intent::ShowRows { start: 5, count: 40 }));
    println!("scrolled by 5 rows: {took:?}, out {} bytes", json(&output));
    let (output, took) = step(
        &mut engine,
        Input::Intent(Intent::ToggleFolder {
            path: "Artist 150".into(),
        }),
    );
    println!("a folder opened: {took:?}, out {} bytes", json(&output));
    let (output, took) = step(
        &mut engine,
        Input::Intent(Intent::PickTrack {
            track: "Artist 000/Album 00/03 Song number 3.flac".into(),
        }),
    );
    println!("a track picked: {took:?}, out {} bytes", json(&output));
    let start = Instant::now();
    let snapshot = engine.snapshot();
    println!("snapshot: {:?}, {} bytes", start.elapsed(), json(&snapshot));
}
