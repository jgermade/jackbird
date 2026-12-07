//! The album lookup's requests asked natively (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, P6
//! step 4): the engine's [`Effect::Fetch`] and [`Effect::FetchCover`], as `src/lib/lookup.ts` asks
//! them in a browser. A database is asked for JSON after the wait its pace needs; a cover is
//! fetched, and scaled down to the engine's largest side and written as a JPEG (quality 0.9) when
//! it is larger or not a JPEG, as the page's canvas does. A JPEG that already fits is kept as it is.
//!
//! [`Effect::Fetch`]: jackbird_ui_engine::library::Effect::Fetch
//! [`Effect::FetchCover`]: jackbird_ui_engine::library::Effect::FetchCover

use jackbird_ui_engine::domain::js::base64_encode;
use jackbird_ui_engine::library::Outcome;
use std::collections::BTreeMap;
use std::time::Duration;
use zune_jpeg::zune_core::bytestream::ZCursor;
use zune_jpeg::zune_core::colorspace::ColorSpace;
use zune_jpeg::zune_core::options::DecoderOptions;

/// How long a request may take, all told (the page's `TIMEOUT_MS`).
const TIMEOUT: Duration = Duration::from_secs(20);

/// The largest picture fetched, and the largest side decoded: a bound on what a wrong answer can
/// make the host allocate.
const MOST_BYTES: u64 = 32 * 1024 * 1024;
const MAX_SIDE: usize = 8192;

/// The JPEG's quality, as the page's `toBlob(…, "image/jpeg", 0.9)`.
const QUALITY: u8 = 90;

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_global(Some(TIMEOUT))
        .build()
        .into()
}

fn failed(code: &str, message: impl Into<String>) -> Outcome {
    Outcome::Failed {
        code: code.into(),
        message: message.into(),
    }
}

/// A database asked for JSON after `delay_ms`: its status, and its body when it answered well.
pub fn fetch(url: &str, headers: &BTreeMap<String, String>, delay_ms: f64) -> Outcome {
    if delay_ms > 0.0 {
        std::thread::sleep(Duration::from_millis(delay_ms as u64));
    }
    let mut asked = agent().get(url).header("accept", "application/json");
    for (name, value) in headers {
        asked = asked.header(name.as_str(), value.as_str());
    }
    match asked.call() {
        Ok(mut response) => {
            let status = response.status();
            let text = if status.is_success() {
                response
                    .body_mut()
                    .with_config()
                    .limit(MOST_BYTES)
                    .read_to_string()
                    .unwrap_or_default()
            } else {
                String::new()
            };
            Outcome::Fetched {
                status: status.as_u16(),
                text,
            }
        }
        Err(error) => failed("io", error.to_string()),
    }
}

/// A picture, scaled down to `max` pixels on its longer side at most, as a data URL.
pub fn fetch_cover(url: &str, max: u32) -> Outcome {
    let mut response = match agent().get(url).call() {
        Ok(response) => response,
        Err(error) => return failed("io", error.to_string()),
    };
    if !response.status().is_success() {
        return failed("source", response.status().as_u16().to_string());
    }
    match response.body_mut().with_config().limit(MOST_BYTES).read_to_vec() {
        Ok(bytes) => match scaled(&bytes, max) {
            Some(jpeg) => Outcome::Picture {
                data_url: format!("data:image/jpeg;base64,{}", base64_encode(&jpeg)),
            },
            None => failed("format", "the picture is neither a JPEG nor a PNG that can be read"),
        },
        Err(error) => failed("io", error.to_string()),
    }
}

/// A picture's pixels, as RGB.
struct Pixels {
    width: usize,
    height: usize,
    rgb: Vec<u8>,
}

/// A JPEG or PNG fitted to `max` on its longer side, as a JPEG: the same bytes when it is a JPEG
/// that already fits. `None` when it cannot be read.
pub fn scaled(bytes: &[u8], max: u32) -> Option<Vec<u8>> {
    let jpeg = bytes.starts_with(&[0xff, 0xd8]);
    let pixels = if jpeg {
        decode_jpeg(bytes)
    } else if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        decode_png(bytes)
    } else {
        None
    }?;
    let max = (max as usize).max(1);
    let longer = pixels.width.max(pixels.height);
    if jpeg && longer <= max {
        return Some(bytes.to_vec());
    }
    let pixels = if longer > max { shrink(&pixels, max) } else { pixels };
    let mut out = Vec::new();
    let encoder = jpeg_encoder::Encoder::new(&mut out, QUALITY);
    encoder
        .encode(
            &pixels.rgb,
            u16::try_from(pixels.width).ok()?,
            u16::try_from(pixels.height).ok()?,
            jpeg_encoder::ColorType::Rgb,
        )
        .ok()?;
    Some(out)
}

/// Pixels an interface drew (RGBA, its alpha left out: a picture cropped by the Flutter app, P7
/// step 3), written as a JPEG at the page canvas's quality. `None` when they are not `width` by
/// `height` or too large for a JPEG.
pub fn jpeg_of_rgba(rgba: &[u8], width: u32, height: u32) -> Option<Vec<u8>> {
    let (width, height) = (u16::try_from(width).ok()?, u16::try_from(height).ok()?);
    if width == 0 || height == 0 || rgba.len() != usize::from(width) * usize::from(height) * 4 {
        return None;
    }
    let mut out = Vec::new();
    jpeg_encoder::Encoder::new(&mut out, QUALITY)
        .encode(rgba, width, height, jpeg_encoder::ColorType::Rgba)
        .ok()?;
    Some(out)
}

fn decode_jpeg(bytes: &[u8]) -> Option<Pixels> {
    let options = DecoderOptions::default()
        .jpeg_set_out_colorspace(ColorSpace::RGB)
        .set_max_width(MAX_SIDE)
        .set_max_height(MAX_SIDE);
    let mut decoder = zune_jpeg::JpegDecoder::new_with_options(ZCursor::new(bytes), options);
    let pixels = decoder.decode().ok()?;
    let info = decoder.info()?;
    let components = decoder.output_colorspace()?.num_components();
    rgb_of(pixels, usize::from(info.width), usize::from(info.height), components)
}

fn decode_png(bytes: &[u8]) -> Option<Pixels> {
    let mut decoder = png::Decoder::new_with_limits(
        std::io::Cursor::new(bytes),
        png::Limits {
            bytes: MAX_SIDE * MAX_SIDE * 4,
        },
    );
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().ok()?;
    let mut buf = vec![0; reader.output_buffer_size()?];
    let frame = reader.next_frame(&mut buf).ok()?;
    buf.truncate(frame.buffer_size());
    let components = match frame.color_type {
        png::ColorType::Grayscale => 1,
        png::ColorType::GrayscaleAlpha => 2,
        png::ColorType::Rgb => 3,
        png::ColorType::Rgba => 4,
        png::ColorType::Indexed => return None,
    };
    rgb_of(buf, frame.width as usize, frame.height as usize, components)
}

/// Pixels of 1 to 4 components as RGB: grey spread to three; alpha laid over black, as a canvas
/// writes a transparent picture to a JPEG.
fn rgb_of(pixels: Vec<u8>, width: usize, height: usize, components: usize) -> Option<Pixels> {
    let count = width.checked_mul(height)?;
    if width == 0 || height == 0 || width > MAX_SIDE || height > MAX_SIDE || pixels.len() < count * components {
        return None;
    }
    let over = |value: u8, alpha: u8| ((u16::from(value) * u16::from(alpha) + 127) / 255) as u8;
    let rgb = match components {
        3 => pixels[..count * 3].to_vec(),
        1 => pixels[..count].iter().flat_map(|&grey| [grey; 3]).collect(),
        2 => pixels
            .chunks(2)
            .take(count)
            .flat_map(|p| [over(p[0], p[1]); 3])
            .collect(),
        4 => pixels
            .chunks(4)
            .take(count)
            .flat_map(|p| [over(p[0], p[3]), over(p[1], p[3]), over(p[2], p[3])])
            .collect(),
        _ => return None,
    };
    Some(Pixels { width, height, rgb })
}

/// Fitted to `max` on its longer side: each pixel the average of the area it covers.
fn shrink(from: &Pixels, max: usize) -> Pixels {
    let ratio = max as f64 / from.width.max(from.height) as f64;
    let width = ((from.width as f64 * ratio).round() as usize).max(1);
    let height = ((from.height as f64 * ratio).round() as usize).max(1);
    // The source's span for each of the new columns and rows.
    let spans = |size: usize, to: usize| -> Vec<(usize, usize)> {
        (0..to)
            .map(|at| {
                let start = at * size / to;
                let end = ((at + 1) * size / to).max(start + 1).min(size);
                (start, end)
            })
            .collect()
    };
    let columns = spans(from.width, width);
    let rows = spans(from.height, height);
    let mut rgb = Vec::with_capacity(width * height * 3);
    for &(top, bottom) in &rows {
        for &(left, right) in &columns {
            let mut sum = [0u32; 3];
            for y in top..bottom {
                let line = &from.rgb[(y * from.width + left) * 3..(y * from.width + right) * 3];
                for pixel in line.chunks(3) {
                    for (total, &value) in sum.iter_mut().zip(pixel) {
                        *total += u32::from(value);
                    }
                }
            }
            let area = ((bottom - top) * (right - left)) as u32;
            rgb.extend(sum.map(|total| ((total + area / 2) / area) as u8));
        }
    }
    Pixels { width, height, rgb }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png_of(color: png::ColorType, width: u32, height: u32, data: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut out, width, height);
            encoder.set_color(color);
            encoder.set_depth(png::BitDepth::Eight);
            encoder.write_header().unwrap().write_image_data(data).unwrap();
        }
        out
    }

    fn jpeg_of(width: u16, height: u16, rgb: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        jpeg_encoder::Encoder::new(&mut out, 95)
            .encode(rgb, width, height, jpeg_encoder::ColorType::Rgb)
            .unwrap();
        out
    }

    #[test]
    fn a_large_png_becomes_a_jpeg_fitted_to_the_largest_side() {
        // 40 × 20, the left half red, the right half blue.
        let rgb: Vec<u8> = (0..20 * 40)
            .flat_map(|at| if at % 40 < 20 { [255, 0, 0] } else { [0, 0, 255] })
            .collect();
        let jpeg = scaled(&png_of(png::ColorType::Rgb, 40, 20, &rgb), 10).unwrap();
        let back = decode_jpeg(&jpeg).unwrap();
        assert_eq!((back.width, back.height), (10, 5));
        let (left, right) = (&back.rgb[..3], &back.rgb[back.rgb.len() - 3..]);
        assert!(left[0] > 200 && left[2] < 60, "red on the left: {left:?}");
        assert!(right[2] > 200 && right[0] < 60, "blue on the right: {right:?}");
    }

    #[test]
    fn a_jpeg_that_fits_is_kept_as_it_is_and_a_larger_one_shrunk() {
        let jpeg = jpeg_of(8, 4, &[128; 8 * 4 * 3]);
        assert_eq!(scaled(&jpeg, 8).unwrap(), jpeg);
        let smaller = decode_jpeg(&scaled(&jpeg, 2).unwrap()).unwrap();
        assert_eq!((smaller.width, smaller.height), (2, 1));
        assert!(smaller.rgb.iter().all(|&value| value.abs_diff(128) < 6));
    }

    #[test]
    fn a_small_png_is_written_as_a_jpeg_its_alpha_over_black() {
        let jpeg = scaled(&png_of(png::ColorType::Rgba, 1, 1, &[255, 255, 255, 0]), 100).unwrap();
        let back = decode_jpeg(&jpeg).unwrap();
        assert!(back.rgb.iter().all(|&value| value < 10), "{:?}", back.rgb);
        let grey = scaled(&png_of(png::ColorType::Grayscale, 2, 1, &[10, 200]), 100).unwrap();
        assert_eq!(decode_jpeg(&grey).unwrap().width, 2);
    }

    #[test]
    fn pixels_drawn_by_an_interface_are_written_as_a_jpeg() {
        // 4 × 2, the top row green, the bottom row white; its alpha left out.
        let rgba: Vec<u8> = (0..8)
            .flat_map(|at| if at < 4 { [0, 255, 0, 255] } else { [255, 255, 255, 0] })
            .collect();
        let back = decode_jpeg(&jpeg_of_rgba(&rgba, 4, 2).unwrap()).unwrap();
        assert_eq!((back.width, back.height), (4, 2));
        assert!(
            back.rgb[1] > 200 && back.rgb[0] < 60,
            "green on top: {:?}",
            &back.rgb[..3]
        );
        assert!(back.rgb[back.rgb.len() - 3..].iter().all(|&value| value > 200));
        // Pixels that are not the size given, or none.
        assert_eq!(jpeg_of_rgba(&rgba, 3, 2), None);
        assert_eq!(jpeg_of_rgba(&[], 0, 0), None);
    }

    /// A server of one answer per request on this machine: `status` and `body` for every request,
    /// the requests' heads kept. Its address.
    fn serving(status: u16, body: Vec<u8>, heads: std::sync::mpsc::Sender<String>) -> String {
        use std::io::{BufRead, BufReader, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { break };
                let mut head = String::new();
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                loop {
                    let mut line = String::new();
                    if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                        break;
                    }
                    head.push_str(&line);
                }
                let _ = heads.send(head);
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status} X\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(&body);
            }
        });
        address
    }

    #[test]
    fn a_database_is_asked_for_json_with_its_headers() {
        let (heads, asked) = std::sync::mpsc::channel();
        let url = serving(200, br#"{"releases":[]}"#.to_vec(), heads);
        let headers = BTreeMap::from([("user-agent".to_string(), "jackbird-test".to_string())]);
        let outcome = fetch(&format!("{url}/ws/2/release?query=x"), &headers, 1.0);
        assert_eq!(
            outcome,
            Outcome::Fetched {
                status: 200,
                text: r#"{"releases":[]}"#.into()
            }
        );
        let head = asked.recv().unwrap().to_lowercase();
        assert!(head.starts_with("get /ws/2/release?query=x "), "{head}");
        assert!(head.contains("accept: application/json"), "{head}");
        assert!(head.contains("user-agent: jackbird-test"), "{head}");
    }

    #[test]
    fn a_refusal_is_its_status_with_no_text() {
        let (heads, _asked) = std::sync::mpsc::channel();
        let url = serving(503, b"busy".to_vec(), heads);
        assert_eq!(
            fetch(&url, &BTreeMap::new(), 0.0),
            Outcome::Fetched {
                status: 503,
                text: String::new()
            }
        );
        assert_eq!(fetch_cover(&url, 100), failed("source", "503"));
    }

    #[test]
    fn a_cover_comes_back_scaled_as_a_data_url() {
        let (heads, _asked) = std::sync::mpsc::channel();
        let url = serving(200, jpeg_of(12, 6, &[200; 12 * 6 * 3]), heads);
        let Outcome::Picture { data_url } = fetch_cover(&url, 4) else {
            panic!("no picture");
        };
        let encoded = data_url.strip_prefix("data:image/jpeg;base64,").unwrap();
        let back = decode_jpeg(&jackbird_core::base64_decode(encoded).unwrap()).unwrap();
        assert_eq!((back.width, back.height), (4, 2));
    }

    #[test]
    fn what_is_not_a_picture_is_refused() {
        assert!(scaled(b"GIF89a", 100).is_none());
        assert!(scaled(&[0xff, 0xd8, 0, 0], 100).is_none());
    }
}
