//! A folder the person chose in Android's picker, as a root (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md,
//! P6 step 6): a `content://` tree, with no paths, which only Android's document provider reaches.
//! Each thing asked of it goes to Dart as a `PhoneCall::Folder` and on to the app's plugin
//! (`Folders.kt`, the Tauri app's too), and the thread that asked waits for the answer
//! (`phone_answered`). A file is opened by the plugin and its descriptor handed over
//! (`jackbird-phone-fd`, the one place the workspace takes one); its tags and checksums are then
//! read, and saved, by `jackbird-core` as any file's.

use crate::api::phone::{FolderAnswer, FolderAsk, FolderEntry, PhoneCall, send};
use jackbird_core::{Entry, Error, Stat, Tree};
use std::collections::HashMap;
use std::fs::File;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

/// How long an answer is waited for: a walk of a large folder takes a while; nothing else should.
const WALK: Duration = Duration::from_secs(600);
const ANSWER: Duration = Duration::from_secs(120);

/// The calls waiting for an answer, by id.
fn waiting() -> &'static Mutex<HashMap<u64, Sender<FolderAnswer>>> {
    static WAITING: OnceLock<Mutex<HashMap<u64, Sender<FolderAnswer>>>> = OnceLock::new();
    WAITING.get_or_init(Mutex::default)
}

fn held<T>(lock: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// The answer to the call `id`, given to the thread waiting for it.
pub(crate) fn answered(id: u64, answer: FolderAnswer) {
    if let Some(waiter) = held(waiting()).remove(&id) {
        let _ = waiter.send(answer);
    }
}

/// Asks the plugin, with `send`, and waits for its answer (`answered`).
fn ask_with(send: impl FnOnce(PhoneCall), ask: FolderAsk) -> Result<FolderAnswer, Error> {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let (waiter, answer) = channel();
    held(waiting()).insert(id, waiter);
    let path = ask.path.clone();
    let long = if ask.method == "walk" { WALK } else { ANSWER };
    send(PhoneCall::Folder { id, ask });
    let answer = answer.recv_timeout(long).map_err(|_| {
        held(waiting()).remove(&id);
        Error::Io(format!("{path}: the phone did not answer"))
    })?;
    match answer.error {
        Some(_) if answer.missing => Err(Error::NotFound(path)),
        Some(why) => Err(Error::Io(format!("{path}: {why}"))),
        None => Ok(answer),
    }
}

fn entry(found: FolderEntry) -> Entry {
    Entry {
        path: found.path,
        name: found.name,
        stat: Stat {
            folder: found.folder,
            size: found.size,
            mtime: found.mtime,
        },
    }
}

/// The file behind a descriptor the plugin opened.
#[cfg(target_os = "android")]
fn take(fd: i32) -> Result<File, Error> {
    jackbird_phone_fd::take(fd).map_err(|error| Error::Io(error.to_string()))
}

/// Elsewhere, a descriptor is never handed over.
#[cfg(not(target_os = "android"))]
fn take(_fd: i32) -> Result<File, Error> {
    Err(Error::Io("only Android hands a file over".into()))
}

/// A song's file by its `content://` address (as a folder's `media` gives it), opened by the
/// plugin for jackbird's own player to decode (`crate::own`, M0).
#[cfg(target_os = "android")]
pub(crate) fn open_address(address: &str) -> Result<File, Error> {
    let ask = FolderAsk {
        method: "media".into(),
        tree: String::new(),
        path: address.into(),
        to: String::new(),
        data: None,
        write: false,
    };
    take(ask_with(send, ask)?.fd)
}

/// A folder from Android's picker.
pub struct PhoneTree {
    tree: String,
    name: String,
    send: fn(PhoneCall),
}

impl PhoneTree {
    /// The folder at `tree`, while the app may still reach it (its permission is kept across
    /// restarts; one given up is refused).
    pub fn open(tree: &str) -> Result<PhoneTree, Error> {
        PhoneTree::open_with(tree, send)
    }

    fn open_with(tree: &str, send: fn(PhoneCall)) -> Result<PhoneTree, Error> {
        let mut found = PhoneTree {
            tree: tree.to_string(),
            name: String::new(),
            send,
        };
        found.name = found.ask("check", "", "", None, false)?.text.unwrap_or_default();
        Ok(found)
    }

    fn ask(
        &self,
        method: &str,
        path: &str,
        to: &str,
        data: Option<Vec<u8>>,
        write: bool,
    ) -> Result<FolderAnswer, Error> {
        let ask = FolderAsk {
            method: method.into(),
            tree: self.tree.clone(),
            path: path.into(),
            to: to.into(),
            data,
            write,
        };
        ask_with(self.send, ask)
    }
}

impl Tree for PhoneTree {
    fn address(&self) -> String {
        self.tree.clone()
    }

    fn name(&self) -> String {
        self.name.clone()
    }

    fn walk(&self) -> Result<Vec<Entry>, Error> {
        let answer = self.ask("walk", "", "", None, false)?;
        Ok(answer.entries.into_iter().map(entry).collect())
    }

    fn list(&self, relative: &str) -> Result<Vec<Entry>, Error> {
        let answer = self.ask("list", relative, "", None, false)?;
        Ok(answer.entries.into_iter().map(entry).collect())
    }

    fn stat(&self, relative: &str) -> Result<Option<Stat>, Error> {
        let answer = self.ask("stat", relative, "", None, false)?;
        Ok(answer.entries.into_iter().next().map(|found| entry(found).stat))
    }

    fn read(&self, relative: &str) -> Result<Vec<u8>, Error> {
        Ok(self.ask("read", relative, "", None, false)?.data.unwrap_or_default())
    }

    fn write(&self, relative: &str, bytes: &[u8]) -> Result<(), Error> {
        self.ask("write", relative, "", Some(bytes.to_vec()), false).map(|_| ())
    }

    fn delete(&self, relative: &str) -> Result<(), Error> {
        self.ask("delete", relative, "", None, false).map(|_| ())
    }

    fn rename(&self, from: &str, to: &str) -> Result<(), Error> {
        self.ask("rename", from, to, None, false).map(|_| ())
    }

    fn mkdir(&self, relative: &str) -> Result<(), Error> {
        self.ask("mkdir", relative, "", None, false).map(|_| ())
    }

    fn open(&self, relative: &str, write: bool) -> Result<File, Error> {
        take(self.ask("open", relative, "", None, write)?.fd)
    }

    fn beside(&self, relative: &str) -> Result<(String, File), Error> {
        let answer = self.ask("beside", relative, "", None, true)?;
        let file = take(answer.fd)?;
        Ok((answer.text.unwrap_or_default(), file))
    }

    fn replace(&self, from: &str, to: &str) -> Result<(), Error> {
        self.ask("replace", from, to, None, false).map(|_| ())
    }

    fn media(&self, relative: &str) -> Result<String, Error> {
        self.ask("address", relative, "", None, false)?
            .text
            .ok_or_else(|| Error::NotFound(relative.into()))
    }
}

#[cfg(test)]
mod tests;
