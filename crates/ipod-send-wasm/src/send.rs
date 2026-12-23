//! Sending to an iPod from the web (B2 of `RECORD/2026-12-23.ipod-web-writing.WIP.md`): one
//! session of `jackbird-ipod-send` at a time, kept in the module between calls. Requests and
//! answers are `jackbird_ipod_send::wire`'s bytes, or JSON.
//!
//! A send goes: [`writable`] (whether the iPod can be written, and why not); [`open`] (the drive
//! read by the page, the library's rows when it has one, and random bytes); [`add`] for each song,
//! [`remove`] for each song taken off; [`stage`] (what to write: the databases, the library's rows
//! and post-process for the page's SQLite, the files to copy, delete and append to); for a nano,
//! [`book`] on the `Locations.itdb` the page wrote; then [`close`].

use std::cell::RefCell;

use jackbird_ipod::song::Stamp;
use jackbird_ipod_send::wire::{self, Reader, Writer};
use jackbird_ipod_send::{Device, Kind, song};

use jackbird_ipod_send::json::Json;

/// The random numbers of a session: the page's bytes (`crypto.getRandomValues`), eight a call;
/// once they are used up, SplitMix64 from the last of them, so a call never fails for want of them.
#[derive(Default)]
struct Pool {
    bytes: Vec<u8>,
    at: usize,
    state: u64,
}

impl Pool {
    fn next(&mut self) -> u64 {
        if let Some(chunk) = self.bytes.get(self.at..self.at + 8) {
            self.at += 8;
            self.state = u64::from_le_bytes(chunk.try_into().expect("eight bytes"));
            return self.state;
        }
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
}

struct Session {
    /// The songs to copy are named by the page's index of their file.
    device: Device<u32>,
    random: Pool,
}

thread_local! {
    static SESSION: RefCell<Option<Session>> = const { RefCell::new(None) };
}

fn with_session<T>(run: impl FnOnce(&mut Session) -> Result<T, String>) -> Result<T, String> {
    SESSION.with_borrow_mut(|s| run(s.as_mut().ok_or("no iPod is open")?))
}

/// Whether the iPod can be written. The request: a drive (`wire::write_drive`; only its texts
/// and databases are read). The answer: `{"writable":true}`, or `false` and the reason.
pub fn writable(request: &[u8]) -> Result<String, String> {
    let drive = wire::read_drive(&mut Reader::new(request))?;
    let answer = jackbird_ipod_send::writable(
        drive.cdb.as_deref(),
        drive.db.as_deref(),
        drive.sysinfo.as_deref(),
        drive.extended.as_deref(),
    );
    let mut json = Json::default();
    json.open(None).flag("writable", answer.is_ok());
    if let Err(reason) = answer {
        json.text("reason", &reason);
    }
    json.close();
    Ok(json.finish())
}

/// Opens an iPod, in place of any open one. The request: a drive, the library's rows
/// (`wire::write_rows`; an empty list for an iPod with none), then random bytes (a blob). The
/// answer: its kind, its signature, the cover sizes it shows, and its songs' count.
pub fn open(request: &[u8]) -> Result<String, String> {
    SESSION.with_borrow_mut(|s| *s = None);
    let mut r = Reader::new(request);
    let drive = wire::read_drive(&mut r)?;
    let rows = wire::read_rows(&mut r)?;
    let random = r.bytes()?.to_vec();
    let mut rows = Some(rows);
    let device: Device<u32> =
        jackbird_ipod_send::open(drive, &mut || Ok(rows.take().unwrap_or_default())).map_err(|e| e.0)?;
    let signature = match &device.kind {
        Kind::Signed { hash72: Some(_), .. } => "hash72",
        Kind::Signed { hash72: None, .. } => "hashAB",
        Kind::Plain { hash58: Some(_) } => "hash58",
        Kind::Plain { hash58: None } => "none",
    };
    let songs = jackbird_ipod::itunesdb::songs(&device.ipod.tree).len();
    let mut json = Json::default();
    json.open(None)
        .text(
            "kind",
            if matches!(device.kind, Kind::Signed { .. }) {
                "signed"
            } else {
                "plain"
            },
        )
        .text("signature", signature)
        .open_list(Some("formats"));
    for f in &device.formats {
        json.open(None)
            .number("id", f.id)
            .number("width", f.width)
            .number("height", f.height)
            .close();
    }
    json.close_list().number("songs", songs as u32).close();
    SESSION.with_borrow_mut(|s| {
        *s = Some(Session {
            device,
            random: Pool {
                bytes: random,
                ..Pool::default()
            },
        })
    });
    Ok(json.finish())
}

/// Adds a song to the open iPod. The request: the page's index for its file (`u32`), the
/// playlist's name (a text, or missing for the master playlist alone), when it is added (an `i64`
/// of seconds and an `i32` local offset), when its file was last changed (the same), its file's
/// name without the extension (a text, or missing), then the file's bytes (a blob). The answer:
/// the song as added.
pub fn add(request: &[u8]) -> Result<String, String> {
    let mut r = Reader::new(request);
    let file = r.u32()?;
    let playlist = r.maybe_text()?;
    let now = Stamp {
        unix: r.i64()?,
        offset: r.i32()?,
    };
    let modified = Stamp {
        unix: r.i64()?,
        offset: r.i32()?,
    };
    let stem = r.maybe_text()?;
    let bytes = r.bytes()?;
    let new = song::song_of(bytes, stem.as_deref(), modified)?;
    let cover = song::cover_of(bytes);
    with_session(|s| {
        let random = &mut s.random;
        let added = s
            .device
            .add(file, new, playlist.as_deref(), now, cover.as_ref(), &mut || {
                random.next()
            })
            .map_err(|e| e.0)?;
        let mut json = Json::default();
        json.open(None)
            .text("path", &added.path)
            .text("pid", &added.pid.to_string())
            .text("title", added.title.as_deref().unwrap_or_default())
            .text("artist", added.artist.as_deref().unwrap_or_default())
            .text("album", added.album.as_deref().unwrap_or_default())
            .number("lengthMs", added.length_ms)
            .number("bitrate", added.bitrate);
        match added.artwork_id {
            Some(id) => json.number("artwork", id),
            None => json.null("artwork"),
        };
        json.close();
        Ok(json.finish())
    })
}

/// Takes a song off the open iPod. The request: its pid (an `i64`). The answer: its title and
/// its file, as the database gave them.
pub fn remove(request: &[u8]) -> Result<String, String> {
    let pid = Reader::new(request).i64()?;
    with_session(|s| {
        let removed = s.device.remove(pid).map_err(|e| e.0)?;
        let mut json = Json::default();
        json.open(None);
        match &removed.title {
            Some(t) => json.text("title", t),
            None => json.null("title"),
        };
        match &removed.path {
            Some(p) => json.text("path", p),
            None => json.null("path"),
        };
        json.close();
        Ok(json.finish())
    })
}

/// What to write to the open iPod, made and checked. The answer: the database's name and bytes;
/// the `ArtworkDB` (a blob, or missing when it did not change); the library (a `u32` 1 then the
/// files to make, `wire::write_library`, or 0); the files to copy (a list of the page's index and the place
/// under `iPod_Control/Music/`); the files to delete (a list of places); the bytes to append (a
/// list of a file under `iPod_Control/Artwork/` and a blob).
pub fn stage() -> Result<Vec<u8>, String> {
    with_session(|s| {
        let random = &mut s.random;
        let staged = s.device.stage(&mut || random.next()).map_err(|e| e.0)?;
        let mut w = Writer::default();
        w.text(staged.database.0).bytes(&staged.database.1);
        w.maybe_bytes(staged.artwork.as_deref());
        match &staged.library {
            Some(library) => {
                w.u32(1);
                wire::write_library(&mut w, library.rows, &library.commands);
            }
            None => {
                w.u32(0);
            }
        }
        w.len(s.device.copies.len());
        for (file, place) in &s.device.copies {
            w.u32(*file).text(place);
        }
        w.len(s.device.removals.len());
        for place in &s.device.removals {
            w.text(place);
        }
        w.len(s.device.appends.len());
        for (file, bytes) in &s.device.appends {
            w.text(file).bytes(bytes);
        }
        Ok(w.0)
    })
}

/// `Locations.itdb.cbk` for the library the page made from [`stage`]'s, signed for the open iPod,
/// once its post-process went as Apple's ([`jackbird_ipod_send::post_process_failure`]). The
/// request: the commands that failed (a list of a name and SQLite's message), then the
/// `Locations.itdb` made (a blob).
pub fn book(request: &[u8]) -> Result<Vec<u8>, String> {
    let mut r = Reader::new(request);
    let failed = (0..r.count()?)
        .map(|_| Ok((r.text()?, r.text()?)))
        .collect::<Result<Vec<_>, String>>()?;
    let locations = r.bytes()?;
    jackbird_ipod_send::post_process_failure(&failed).map_err(|e| e.0)?;
    with_session(|s| {
        let random = &mut s.random;
        s.device
            .checksum_book(locations, &mut || random.next())
            .map_err(|e| e.0)
    })
}

/// Drops the open iPod.
pub fn close() {
    SESSION.with_borrow_mut(|s| *s = None);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pool_gives_the_pages_bytes_then_goes_on_by_itself() {
        let mut pool = Pool {
            bytes: [1u64.to_le_bytes(), 2u64.to_le_bytes()].concat(),
            ..Pool::default()
        };
        assert_eq!((pool.next(), pool.next()), (1, 2));
        let (a, b) = (pool.next(), pool.next());
        assert_ne!(a, b);
        assert!(a != 2 && b != 2);
    }

    /// A song's request for [`add`]: the fixture `name` under `fixtures/tags/`, as file `index`.
    fn song(index: u32, name: &str) -> Vec<u8> {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/tags")
            .join(name);
        let bytes = std::fs::read(path).unwrap();
        let mut w = Writer::default();
        w.u32(index).maybe_text(None).i64(1_798_000_000);
        w.0.extend_from_slice(&3600i32.to_le_bytes());
        w.i64(1_700_000_000);
        w.0.extend_from_slice(&3600i32.to_le_bytes());
        w.maybe_text(Some(name)).bytes(&bytes);
        w.0
    }

    #[test]
    fn a_send_to_an_ipod_video_5g_from_open_to_stage() {
        let files = jackbird_ipod_wasm::fixture::files();
        let drive = jackbird_ipod_send::Drive {
            db: Some(jackbird_ipod_wasm::fixture::video_5g()),
            artwork: Some(files.artwork.clone()),
            images: [("F1010_1.ithmb".to_string(), 288u64)].into_iter().collect(),
            music: [
                ("F00".to_string(), vec!["AAAA.mp3".to_string()]),
                ("F01".to_string(), vec!["BBBB.mp3".to_string()]),
                ("F02".to_string(), vec!["CCCC.m4a".to_string()]),
                ("Other".to_string(), vec![]),
            ]
            .into_iter()
            .collect(),
            ..Default::default()
        };
        let mut w = Writer::default();
        wire::write_drive(&mut w, &drive);
        assert_eq!(writable(&w.0).unwrap(), r#"{"writable":true}"#);
        wire::write_rows(&mut w, &[]);
        w.bytes(&(0..64u8).collect::<Vec<_>>());
        assert_eq!(
            open(&w.0).unwrap(),
            r#"{"kind":"plain","signature":"none","formats":[{"id":1010,"width":12,"height":10}],"songs":3}"#
        );

        // Two songs, each with its cover; then one of the iPod's own taken off.
        let first = add(&song(0, "m4a-faststart-padded.m4a")).unwrap();
        assert!(first.contains(r#""title":"Before","artist":"Artist""#), "{first}");
        assert!(first.contains(r#""artwork":101"#), "{first}");
        let second = add(&song(7, "mp3-v23-padded.mp3")).unwrap();
        assert!(second.contains(r#""path":"F0"#), "{second}");
        assert_eq!(
            remove(&2i64.to_le_bytes()).unwrap(),
            r#"{"title":"Second song","path":"F01/BBBB.mp3"}"#
        );
        assert!(remove(&99i64.to_le_bytes()).is_err());

        let staged = stage().unwrap();
        let mut r = Reader::new(&staged);
        assert_eq!(r.text().unwrap(), "iTunesDB");
        let database = jackbird_ipod::db::parse(r.bytes().unwrap()).unwrap();
        let titles: Vec<_> = database.tracks.iter().filter_map(|t| t.title.clone()).collect();
        assert_eq!(titles.len(), 4, "{titles:?}");
        assert!(titles.contains(&"Before".to_string()) && !titles.contains(&"Second song".to_string()));
        assert_eq!(database.checksum_scheme, 0);
        let artwork = jackbird_ipod::artwork::ArtworkDb::parse(r.maybe_bytes().unwrap().unwrap()).unwrap();
        assert!(artwork.images().iter().any(|i| i.id == 101));
        assert_eq!(r.u32().unwrap(), 0, "no library");
        let copies: Vec<(u32, String)> = (0..r.count().unwrap())
            .map(|_| (r.u32().unwrap(), r.text().unwrap()))
            .collect();
        assert_eq!(copies.iter().map(|c| c.0).collect::<Vec<_>>(), [0, 7]);
        assert!(
            copies
                .iter()
                .all(|(_, p)| ["F00/", "F01/", "F02/"].iter().any(|f| p.starts_with(f)))
        );
        assert!(copies[0].1.ends_with(".m4a") && copies[1].1.ends_with(".mp3"));
        let removals: Vec<String> = (0..r.count().unwrap()).map(|_| r.text().unwrap()).collect();
        assert_eq!(removals, ["F01/BBBB.mp3"]);
        let appends: Vec<(String, usize)> = (0..r.count().unwrap())
            .map(|_| (r.text().unwrap(), r.bytes().unwrap().len()))
            .collect();
        // The image file's slots (12 × 10, rows of 24 bytes), after its 288 bytes: one per cover.
        assert!(
            !appends.is_empty() && appends.iter().all(|(f, n)| f == "F1010_1.ithmb" && *n == 240),
            "{appends:?}"
        );
        assert!(r.done());
        // An iPod with no library has no book to sign.
        let mut w = Writer::default();
        w.len(0).bytes(&[0; 1024]);
        assert_eq!(book(&w.0).unwrap_err(), "this iPod has no library to sign");
        close();
        assert!(stage().is_err());
    }

    #[test]
    fn calls_with_no_ipod_open_say_so() {
        close();
        assert_eq!(stage().unwrap_err(), "no iPod is open");
        assert_eq!(remove(&1i64.to_le_bytes()).unwrap_err(), "no iPod is open");
        assert_eq!(book(&[0, 0, 0, 0, 0, 0, 0, 0]).unwrap_err(), "no iPod is open");
    }
}
