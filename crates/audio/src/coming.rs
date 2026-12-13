//! Files still coming (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, P7 step 6e): a server's
//! song played while it downloads, as the page's element plays its URL. Whoever writes the file
//! says it is coming ([`coming`]), how much of it is written as it goes, and that it ended or why
//! it failed ([`Arrival`]); a song opened from it ([`crate::Source::open`]) reads what has come,
//! waits for more, knows its whole length (to seek and to tell its duration), and fails when the
//! download does, or when nothing has come for a while. A file moved once it is whole is known by
//! its first name still ([`Arrival::going_to`]): a song handed over by that name and opened later
//! (the next of the queue, or one opened again) is opened where it went.

use std::collections::{HashMap, VecDeque};
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use symphonia::core::io::MediaSource;

/// How long a song waits for more of its file before it gives up.
const STALLED: Duration = Duration::from_secs(20);

#[derive(Default)]
struct State {
    /// Bytes written so far, from its start.
    written: u64,
    /// Its whole length, when the server told it.
    length: Option<u64>,
    /// It ended: all of it written, or why not.
    ended: Option<Result<(), String>>,
}

#[derive(Default)]
struct Shared {
    state: Mutex<State>,
    grown: Condvar,
}

impl Shared {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The files coming, by their path.
fn files() -> MutexGuard<'static, HashMap<PathBuf, Arc<Shared>>> {
    static FILES: OnceLock<Mutex<HashMap<PathBuf, Arc<Shared>>>> = OnceLock::new();
    FILES
        .get_or_init(Mutex::default)
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
}

/// How many files moved are remembered, the last ones.
const MOVED: usize = 64;

/// Where the files coming go once they are whole, by the path they come at; the oldest first.
fn going() -> MutexGuard<'static, VecDeque<(PathBuf, PathBuf)>> {
    static GOING: OnceLock<Mutex<VecDeque<(PathBuf, PathBuf)>>> = OnceLock::new();
    GOING
        .get_or_init(Mutex::default)
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
}

/// Where the file that came, or comes, at `path` goes; none when it was not said.
pub(crate) fn gone_to(path: &Path) -> Option<PathBuf> {
    going()
        .iter()
        .rev()
        .find(|(from, _)| from == path)
        .map(|(_, to)| to.clone())
}

/// What the writer of a file coming tells of it. Dropped before it [`ended`](Arrival::ended), the
/// file failed.
pub struct Arrival {
    path: PathBuf,
    shared: Arc<Shared>,
}

/// A file at `path` is coming, `length` bytes in all when that is known: until it ends, a song
/// opened from it waits for what has not come.
pub fn coming(path: &Path, length: Option<u64>) -> Arrival {
    let shared = Arc::new(Shared {
        state: Mutex::new(State {
            length,
            ..State::default()
        }),
        grown: Condvar::new(),
    });
    files().insert(path.to_path_buf(), Arc::clone(&shared));
    Arrival {
        path: path.to_path_buf(),
        shared,
    }
}

impl Arrival {
    /// The file is moved to `to` once it is whole: opened by its first name after that, it is
    /// opened there. Said before it moves, so there is no moment it is at neither.
    pub fn going_to(self, to: &Path) -> Arrival {
        let mut going = going();
        going.retain(|(from, _)| *from != self.path);
        going.push_back((self.path.clone(), to.to_path_buf()));
        while going.len() > MOVED {
            going.pop_front();
        }
        drop(going);
        self
    }

    /// `written` bytes of it are in the file now, from its start.
    pub fn wrote(&self, written: u64) {
        self.shared.state().written = written;
        self.shared.grown.notify_all();
    }

    /// It ended: all of it written (the file may have been moved since: what opened it reads on),
    /// or why not.
    pub fn ended(self, outcome: Result<(), String>) {
        self.end(outcome);
    }

    fn end(&self, outcome: Result<(), String>) {
        {
            let mut state = self.shared.state();
            if state.ended.is_some() {
                return;
            }
            if outcome.is_ok() {
                state.length = Some(state.written);
            }
            state.ended = Some(outcome);
        }
        self.shared.grown.notify_all();
        let mut files = files();
        if files
            .get(&self.path)
            .is_some_and(|shared| Arc::ptr_eq(shared, &self.shared))
        {
            files.remove(&self.path);
        }
    }
}

impl Drop for Arrival {
    fn drop(&mut self) {
        self.end(Err("its download stopped".into()));
    }
}

/// A file coming, opened to be read as it grows; none when no file is coming at `path`.
pub(crate) fn open(path: &Path) -> Option<io::Result<Growing>> {
    let shared = files().get(path).cloned()?;
    Some(File::open(path).map(|file| Growing { file, at: 0, shared }))
}

/// A file coming, read as it grows.
pub(crate) struct Growing {
    file: File,
    /// Where the next read starts.
    at: u64,
    shared: Arc<Shared>,
}

impl Growing {
    /// Its whole length, when known.
    pub(crate) fn length(&self) -> Option<u64> {
        self.shared.state().length
    }

    /// Waits until bytes from `at` are written (how many), or it ended there (0), or failed.
    fn available(&self) -> io::Result<u64> {
        let mut state = self.shared.state();
        let since = Instant::now();
        loop {
            if state.written > self.at {
                return Ok(state.written - self.at);
            }
            match &state.ended {
                Some(Ok(())) => return Ok(0),
                Some(Err(why)) => return Err(io::Error::other(why.clone())),
                None => {}
            }
            let waited = since.elapsed();
            if waited >= STALLED {
                return Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    "nothing more of it came from the server",
                ));
            }
            state = self
                .shared
                .grown
                .wait_timeout(state, STALLED - waited)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
    }
}

impl Read for Growing {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        if into.is_empty() {
            return Ok(0);
        }
        let available = self.available()?;
        let take = into.len().min(usize::try_from(available).unwrap_or(usize::MAX));
        if take == 0 {
            return Ok(0);
        }
        self.file.seek(SeekFrom::Start(self.at))?;
        let read = self.file.read(&mut into[..take])?;
        self.at += read as u64;
        Ok(read)
    }
}

impl Seek for Growing {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let at = match to {
            SeekFrom::Start(at) => Some(at),
            SeekFrom::Current(by) => self.at.checked_add_signed(by),
            SeekFrom::End(by) => {
                let length = self
                    .length()
                    .ok_or_else(|| io::Error::new(io::ErrorKind::Unsupported, "its length is not known yet"))?;
                length.checked_add_signed(by)
            }
        };
        self.at = at.ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "before its start"))?;
        Ok(self.at)
    }
}

impl MediaSource for Growing {
    fn is_seekable(&self) -> bool {
        true
    }

    fn byte_len(&self) -> Option<u64> {
        self.length()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("jackbird-coming-{name}-{}", std::process::id()))
    }

    #[test]
    fn what_has_come_is_read_more_waited_for_and_its_end_heard() {
        let path = scratch("grows");
        std::fs::write(&path, b"").unwrap();
        let arrival = coming(&path, Some(8));
        let mut file = open(&path).unwrap().unwrap();
        assert_eq!(file.byte_len(), Some(8));
        let writer = {
            let path = path.clone();
            std::thread::spawn(move || {
                use std::io::Write;
                let mut out = std::fs::OpenOptions::new().append(true).open(&path).unwrap();
                for (part, written) in [(&b"abcd"[..], 4), (b"efgh", 8)] {
                    std::thread::sleep(Duration::from_millis(30));
                    out.write_all(part).unwrap();
                    arrival.wrote(written);
                }
                arrival.ended(Ok(()));
            })
        };
        let mut read = Vec::new();
        file.read_to_end(&mut read).unwrap();
        writer.join().unwrap();
        assert_eq!(read, b"abcdefgh");
        assert_eq!(file.seek(SeekFrom::End(-3)).unwrap(), 5);
        let mut end = String::new();
        file.read_to_string(&mut end).unwrap();
        assert_eq!(end, "fgh");
        assert!(open(&path).is_none(), "no longer coming once it ended");
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn a_download_that_failed_or_was_dropped_fails_the_read() {
        let path = scratch("fails");
        std::fs::write(&path, b"ab").unwrap();
        let arrival = coming(&path, None);
        arrival.wrote(2);
        let mut file = open(&path).unwrap().unwrap();
        assert!(file.seek(SeekFrom::End(0)).is_err(), "its length is not known");
        let mut two = [0; 2];
        file.read_exact(&mut two).unwrap();
        arrival.ended(Err("the server went away".into()));
        let error = file.read(&mut two).unwrap_err();
        assert_eq!(error.to_string(), "the server went away");

        let arrival = coming(&path, None);
        let mut file = open(&path).unwrap().unwrap();
        drop(arrival);
        assert_eq!(file.read(&mut two).unwrap_err().to_string(), "its download stopped");
        std::fs::remove_file(&path).unwrap();
    }
}
