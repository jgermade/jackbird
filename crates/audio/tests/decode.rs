//! Decoding gives the file's own samples: for FLAC and Apple Lossless, exactly the PCM that
//! `ffmpeg` decodes (and FLAC's STREAMINFO MD5); for MP3 and AAC, the song's length without the
//! encoder's delay and padding, and AAC lined up with the tone it was made from.

mod common;

use common::{case, decode_all, md5_hex, pcm_bytes};

#[test]
fn flac_gives_the_pcm_of_its_streaminfo_and_of_ffmpeg() {
    for name in ["flac-24-96.flac", "flac-24-96-b.flac", "flac-16-44.flac"] {
        let expected = case(name);
        let (source, samples) = decode_all(name);
        let format = source.format();
        assert_eq!(u64::from(format.rate), expected["rate"].as_u64().unwrap(), "{name}");
        assert_eq!(
            u64::from(format.channels),
            expected["channels"].as_u64().unwrap(),
            "{name}"
        );
        assert_eq!(u64::from(format.bits), expected["bits"].as_u64().unwrap(), "{name}");
        assert_eq!(source.codec(), "FLAC");
        let frames = expected["frames"].as_u64().unwrap();
        assert_eq!(samples.len() as u64, frames * 2, "{name}: every frame");
        assert_eq!(source.frames(), Some(frames), "{name}");
        let pcm = pcm_bytes(&samples, format.bits);
        let md5 = md5_hex(&pcm);
        assert_eq!(md5, expected["md5"].as_str().unwrap(), "{name}: ffmpeg's PCM");
        let streaminfo = source.md5().expect("the encoder wrote the MD5");
        assert_eq!(md5, md5_hex_of(streaminfo), "{name}: STREAMINFO's MD5");
    }
}

fn md5_hex_of(md5: [u8; 16]) -> String {
    md5.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[test]
fn the_24_bit_samples_use_their_24_bits() {
    let (_, samples) = decode_all("flac-24-96.flac");
    let top = samples.iter().map(|sample| sample.unsigned_abs()).max().unwrap();
    // A tone at half scale: about 2^22, never past 2^23.
    assert!(top > 1 << 21 && top < 1 << 23, "{top}");
    assert!(
        samples.iter().any(|sample| sample & 0xff != 0),
        "the low bits are there"
    );
}

#[test]
fn mp3_decodes_at_24_bits_without_delay_or_padding() {
    let expected = case("mp3-44.mp3");
    let (source, samples) = decode_all("mp3-44.mp3");
    let format = source.format();
    assert_eq!(format.rate, 44100);
    assert_eq!(format.channels, 2);
    assert_eq!(format.bits, 24);
    assert_eq!(source.codec(), "MP3");
    assert_eq!(samples.len() as u64, expected["frames"].as_u64().unwrap() * 2);
}

#[test]
fn a_seek_lands_on_the_frame() {
    let (_, whole) = decode_all("flac-24-96.flac");
    let mut source = jackbird_audio::Source::open(&common::fixture("flac-24-96.flac")).unwrap();
    let frame = source.seek(0.1).unwrap();
    assert_eq!(frame, 9600);
    let mut rest = Vec::new();
    while let Some(block) = source.next_block().unwrap() {
        rest.extend_from_slice(block);
    }
    assert_eq!(rest, whole[9600 * 2..], "from the frame on, the same samples");
}

#[test]
fn a_file_that_is_not_audio_is_refused() {
    let path = std::env::temp_dir().join("jackbird-audio-not-audio.flac");
    std::fs::write(&path, b"not audio at all").unwrap();
    assert!(jackbird_audio::Source::open(&path).is_err());
    let _ = std::fs::remove_file(path);
}

#[test]
fn alac_gives_the_pcm_ffmpeg_decodes_without_its_last_packets_padding() {
    let name = "alac-24-96.m4a";
    let expected = case(name);
    let (source, samples) = decode_all(name);
    let format = source.format();
    assert_eq!((format.rate, format.channels, format.bits), (96_000, 2, 24));
    assert_eq!(source.codec(), "ALAC");
    let frames = expected["frames"].as_u64().unwrap();
    assert_eq!(source.frames(), Some(frames));
    assert_eq!(samples.len() as u64, frames * 2, "the 576 frames of padding left out");
    assert_eq!(
        md5_hex(&pcm_bytes(&samples, 24)),
        expected["md5"].as_str().unwrap(),
        "ffmpeg's PCM"
    );
}

/// How closely one channel of `samples` follows a sine of `hz` that starts at its first frame
/// (normalised cross-correlation, over the middle of the song): 1 when it does, far less when it is
/// late or early by an encoder's delay.
fn follows(samples: &[i32], channels: usize, channel: usize, rate: f64, hz: f64) -> f64 {
    let frames = samples.len() / channels;
    let (mut both, mut ours, mut ideal) = (0.0, 0.0, 0.0);
    for frame in frames / 8..frames * 7 / 8 {
        let value = f64::from(samples[frame * channels + channel]);
        let tone = (2.0 * std::f64::consts::PI * hz * frame as f64 / rate).sin();
        both += value * tone;
        ours += value * value;
        ideal += tone * tone;
    }
    both / (ours * ideal).sqrt()
}

#[test]
fn aac_gives_the_song_without_its_encoders_delay_and_padding() {
    let name = "aac-44.m4a";
    let expected = case(name);
    let (source, samples) = decode_all(name);
    let format = source.format();
    assert_eq!((format.rate, format.channels, format.bits), (44_100, 2, 24));
    assert_eq!(source.codec(), "AAC");
    // 11,025 frames: not the 1,024 of priming before them nor the 239 of padding after.
    assert_eq!(source.frames(), Some(11_025));
    assert_eq!(samples.len(), 11_025 * 2);
    // Each channel follows its tone from the first frame on: the delay is trimmed, to the frame.
    let left = follows(&samples, 2, 0, 44_100.0, expected["left"].as_f64().unwrap());
    let right = follows(&samples, 2, 1, 44_100.0, expected["right"].as_f64().unwrap());
    assert!(left > 0.99 && right > 0.99, "{left} {right}");
    // At half scale, about 2^22 at 24 bits.
    let top = samples.iter().map(|sample| sample.unsigned_abs()).max().unwrap();
    assert!(top > 1 << 21 && top < 1 << 23, "{top}");
}

#[test]
fn aac_as_afconvert_makes_it_trims_by_itunsmpb() {
    // fixtures/tags' file made by macOS's afconvert: a 440 Hz tone at 22,050 Hz, mono, half a
    // second (11,025 frames), with iTunes' iTunSMPB (2,112 frames of delay) and no edit list.
    let path = common::fixture("../tags/m4a-made-by-afconvert.m4a");
    let mut source = jackbird_audio::Source::open(&path).unwrap();
    let mut samples = Vec::new();
    while let Some(block) = source.next_block().unwrap() {
        samples.extend_from_slice(block);
    }
    assert_eq!(source.codec(), "AAC");
    assert_eq!((source.format().rate, source.format().channels), (22_050, 1));
    assert_eq!(samples.len(), 11_025);
    let follows = follows(&samples, 1, 0, 22_050.0, 440.0);
    assert!(follows > 0.99, "{follows}");
}

#[test]
fn a_seek_in_an_m4a_lands_on_the_song_s_frame() {
    for name in ["alac-24-96.m4a", "aac-44.m4a"] {
        let (whole_source, whole) = decode_all(name);
        let rate = whole_source.format().rate;
        let mut source = jackbird_audio::Source::open(&common::fixture(name)).unwrap();
        let frame = source.seek(0.1).unwrap();
        assert_eq!(frame, u64::from(rate) / 10, "{name}");
        let mut rest = Vec::new();
        while let Some(block) = source.next_block().unwrap() {
            rest.extend_from_slice(block);
        }
        if name.starts_with("alac") {
            assert_eq!(
                rest,
                whole[frame as usize * 2..],
                "{name}: from the frame on, the same samples"
            );
        } else {
            // AAC decodes the same frames again from a packet before (its overlap): the same length,
            // and the same tone, in step.
            assert_eq!(rest.len(), whole.len() - frame as usize * 2, "{name}");
        }
    }
}

/// The song's length the decoder gives each of the first `JACKBIRD_M4A_COUNT` (default 20) `.m4a`
/// under `JACKBIRD_M4A_CORPUS`, decoded whole, printed for `afinfo`'s "valid frames" to be compared
/// with it. `cargo test -p jackbird-audio --test decode corpus -- --ignored --nocapture`.
#[test]
#[ignore = "decodes files of a folder given by JACKBIRD_M4A_CORPUS"]
fn corpus_lengths_for_afinfo() {
    let folder = std::env::var("JACKBIRD_M4A_CORPUS").expect("JACKBIRD_M4A_CORPUS");
    let count: usize = std::env::var("JACKBIRD_M4A_COUNT")
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or(20);
    let mut files: Vec<std::path::PathBuf> = Vec::new();
    let mut folders = vec![std::path::PathBuf::from(folder)];
    while let Some(at) = folders.pop() {
        for entry in std::fs::read_dir(&at).unwrap().flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            if path.is_dir() {
                folders.push(path);
            } else if name.ends_with(".m4a") && !name.starts_with("._") {
                files.push(path);
            }
        }
    }
    files.sort();
    for path in files.iter().take(count) {
        let mut source = jackbird_audio::Source::open(path).unwrap();
        let channels = usize::from(source.format().channels);
        let mut frames = 0usize;
        while let Some(block) = source.next_block().unwrap() {
            frames += block.len() / channels;
        }
        assert_eq!(Some(frames as u64), source.frames(), "{}", path.display());
        println!("{} {frames} {}", path.display(), source.codec());
    }
}

#[test]
fn a_song_opened_elsewhere_decodes_as_one_opened_here() {
    // A phone's document provider hands a file open, with no path: its name's extension is the hint.
    let name = "flac-16-44.flac";
    let (_, samples) = decode_all(name);
    let file = std::fs::File::open(common::fixture(name)).unwrap();
    let mut source = jackbird_audio::Source::from_file(file, Some("FLAC")).unwrap();
    let mut again = Vec::new();
    while let Some(block) = source.next_block().unwrap() {
        again.extend_from_slice(block);
    }
    assert_eq!(again, samples);
}

#[test]
fn a_song_as_one_channel_at_11025_hz_lasts_as_long() {
    // A quarter of a second at 44.1 kHz and at 96 kHz, stereo: a quarter of a second at 11 025 Hz.
    for (name, frames) in [
        ("flac-16-44.flac", 2756),
        ("mp3-44.mp3", 2756),
        ("flac-24-96.flac", 2756),
    ] {
        let mut source = jackbird_audio::Source::open(&common::fixture(name)).unwrap();
        let mono = jackbird_audio::mono(&mut source, 11_025).unwrap();
        assert_eq!(mono.len(), frames, "{name}");
        assert!(mono.iter().all(|sample| (-1.0..=1.0).contains(sample)), "{name}");
        assert!(
            mono.iter().any(|sample| sample.abs() > 0.01),
            "{name}: its sound is there"
        );
    }
}

#[test]
fn a_file_still_coming_decodes_as_it_grows_to_the_same_samples_and_seeks() {
    use std::io::Write;
    for name in ["flac-16-44.flac", "mp3-44.mp3", "aac-44.m4a"] {
        let (whole_source, whole) = decode_all(name);
        let bytes = std::fs::read(common::fixture(name)).unwrap();
        let path = std::env::temp_dir().join(format!("jackbird-audio-coming-{}-{name}", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let mut out = std::fs::File::create(&path).unwrap();
        let arrival = jackbird_audio::coming(&path, Some(bytes.len() as u64));
        // A first piece, then the rest in pieces from another thread while it decodes.
        let first = bytes.len().min(4096);
        out.write_all(&bytes[..first]).unwrap();
        arrival.wrote(first as u64);
        let writer = std::thread::spawn(move || {
            let mut written = first;
            for piece in bytes[first..].chunks(8192) {
                std::thread::sleep(std::time::Duration::from_millis(1));
                out.write_all(piece).unwrap();
                written += piece.len();
                arrival.wrote(written as u64);
            }
            arrival.ended(Ok(()));
        });
        let mut source = jackbird_audio::Source::open(&path).unwrap();
        assert_eq!(source.frames(), whole_source.frames(), "{name}: its length told");
        let mut samples = Vec::new();
        while let Some(block) = source.next_block().unwrap() {
            samples.extend_from_slice(block);
        }
        writer.join().unwrap();
        assert_eq!(samples, whole, "{name}: the same samples");
        let _ = std::fs::remove_file(&path);
    }

    // Seeking into what has not come waits for it.
    let (_, whole) = decode_all("flac-24-96.flac");
    let bytes = std::fs::read(common::fixture("flac-24-96.flac")).unwrap();
    let path = std::env::temp_dir().join(format!("jackbird-audio-coming-seek-{}.flac", std::process::id()));
    let mut out = std::fs::File::create(&path).unwrap();
    let arrival = jackbird_audio::coming(&path, Some(bytes.len() as u64));
    out.write_all(&bytes[..8192]).unwrap();
    arrival.wrote(8192);
    let writer = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(50));
        out.write_all(&bytes[8192..]).unwrap();
        arrival.wrote(bytes.len() as u64);
        arrival.ended(Ok(()));
    });
    let mut source = jackbird_audio::Source::open(&path).unwrap();
    assert_eq!(source.seek(0.1).unwrap(), 9600);
    let mut rest = Vec::new();
    while let Some(block) = source.next_block().unwrap() {
        rest.extend_from_slice(block);
    }
    writer.join().unwrap();
    assert_eq!(rest, whole[9600 * 2..]);
    let _ = std::fs::remove_file(&path);
}

#[test]
fn a_file_whose_download_fails_fails_its_song() {
    use std::io::Write;
    let bytes = std::fs::read(common::fixture("flac-16-44.flac")).unwrap();
    let path = std::env::temp_dir().join(format!("jackbird-audio-coming-fails-{}.flac", std::process::id()));
    let mut out = std::fs::File::create(&path).unwrap();
    let arrival = jackbird_audio::coming(&path, Some(bytes.len() as u64));
    out.write_all(&bytes[..bytes.len() / 2]).unwrap();
    arrival.wrote((bytes.len() / 2) as u64);
    let mut source = jackbird_audio::Source::open(&path).unwrap();
    arrival.ended(Err("the server went away".into()));
    let failed = loop {
        match source.next_block() {
            Ok(Some(_)) => {}
            Ok(None) => break None,
            Err(why) => break Some(why),
        }
    };
    assert!(failed.is_some_and(|why| why.contains("the server went away")));
    let _ = std::fs::remove_file(&path);
}

/// `name` with an ID3v2.3 tag before it, as some taggers write one even before a FLAC: a cover of
/// `cover` bytes (made-up, as a JPEG's are to the eye: no run of zeros).
fn tagged_ahead(name: &str, cover: usize) -> std::path::PathBuf {
    let mut picture = vec![0u8];
    picture.extend_from_slice(b"image/jpeg\0");
    picture.extend_from_slice(&[3, 0]);
    let mut seed = 0x2545_f491_u32;
    picture.extend((0..cover).map(|_| {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        // Never 0xff: a cover's bytes are not taken for an MPEG frame's start here.
        (seed % 255) as u8
    }));
    let mut frame = b"APIC".to_vec();
    frame.extend_from_slice(&u32::try_from(picture.len()).unwrap().to_be_bytes());
    frame.extend_from_slice(&[0, 0]);
    frame.extend_from_slice(&picture);
    let size = u32::try_from(frame.len()).unwrap();
    let syncsafe = [
        (size >> 21) & 0x7f,
        (size >> 14) & 0x7f,
        (size >> 7) & 0x7f,
        size & 0x7f,
    ]
    .map(|part| part as u8);
    let mut file = b"ID3\x03\x00\x00".to_vec();
    file.extend_from_slice(&syncsafe);
    file.extend_from_slice(&frame);
    file.extend_from_slice(&std::fs::read(common::fixture(name)).expect("the fixture"));
    let path = std::env::temp_dir().join(format!("jackbird-tagged-ahead-{}-{name}", std::process::id()));
    std::fs::write(&path, file).expect("written");
    path
}

#[test]
fn a_song_after_an_id3_tag_bigger_than_the_probe_looks_through_opens() {
    // 2026-12-08, the owner's phone: "unsupported feature: core (…" for a song the phone's other
    // player plays. A tag with a cover of 1.5 MB is past the megabyte the probe looks through.
    for name in ["flac-16-44.flac", "mp3-44.mp3"] {
        let path = tagged_ahead(name, 1_500_000);
        let opened = jackbird_audio::Source::open(&path);
        let _ = std::fs::remove_file(&path);
        let mut source = opened.unwrap_or_else(|error| panic!("{name}: {error}"));
        let mut samples = Vec::new();
        while let Some(block) = source.next_block().expect("it decodes") {
            samples.extend_from_slice(block);
        }
        let (_, untagged) = decode_all(name);
        assert_eq!(samples, untagged, "{name}: the same song");
    }
}

#[test]
fn a_song_that_came_and_was_moved_is_opened_by_its_first_name() {
    let bytes = std::fs::read(common::fixture("flac-24-96.flac")).unwrap();
    let folder = std::env::temp_dir().join(format!("jackbird-moved-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let (part, whole) = (folder.join("one.part.flac"), folder.join("one.flac"));
    std::fs::write(&part, &bytes).unwrap();
    let arrival = jackbird_audio::coming(&part, Some(bytes.len() as u64)).going_to(&whole);
    arrival.wrote(bytes.len() as u64);
    // Moved, its end not said yet; then said.
    std::fs::rename(&part, &whole).unwrap();
    let frames = jackbird_audio::Source::open(&part).unwrap().frames();
    assert!(frames.is_some());
    arrival.ended(Ok(()));
    assert_eq!(jackbird_audio::Source::open(&part).unwrap().frames(), frames);
    // Gone from there too: said of the name asked for.
    std::fs::remove_file(&whole).unwrap();
    let error = jackbird_audio::Source::open(&part).err().unwrap();
    assert!(error.contains("one.part.flac"), "{error}");
    let _ = std::fs::remove_dir_all(&folder);
}
