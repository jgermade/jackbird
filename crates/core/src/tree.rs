//! A folder with no paths (P6 step 6): one Android's folder picker gave, a `content://` tree whose
//! files only Android's document provider reaches. Whoever holds it answers for it (the Flutter
//! app's bridge, through its plugin's `Folders.kt`); a [`crate::Root`] made of it (`Root::tree`)
//! reads, writes and saves through it as a folder of paths does through the file system, and the
//! tags and checksums are read from the files it opens, streamed as ever.

use crate::root::{Entry, Error, Stat};
use std::fs::File;

/// A folder reached through someone else: each call with a path relative to it (with `/`), never
/// one with `..` or a leading `/` (the root refuses those before asking).
pub trait Tree: Send + Sync {
    /// Its address (a `content://` tree), which names it across restarts.
    fn address(&self) -> String;
    /// Its name, for its tab.
    fn name(&self) -> String;
    /// Every file under it, with its size and date.
    fn walk(&self) -> Result<Vec<Entry>, Error>;
    /// The entries of one of its folders.
    fn list(&self, relative: &str) -> Result<Vec<Entry>, Error>;
    /// A path's size and date, or `None` when nothing is there.
    fn stat(&self, relative: &str) -> Result<Option<Stat>, Error>;
    /// A small file's bytes.
    fn read(&self, relative: &str) -> Result<Vec<u8>, Error>;
    /// A file written whole (its folders made if missing).
    fn write(&self, relative: &str, bytes: &[u8]) -> Result<(), Error>;
    /// A file, or an empty folder, deleted.
    fn delete(&self, relative: &str) -> Result<(), Error>;
    /// A file moved (the folders of its new place made if missing).
    fn rename(&self, from: &str, to: &str) -> Result<(), Error>;
    /// A folder made, and those above it.
    fn mkdir(&self, relative: &str) -> Result<(), Error>;
    /// A file opened, for reading, or for reading and writing.
    fn open(&self, relative: &str, write: bool) -> Result<File, Error>;
    /// A new, empty file beside one (for a save whose tags no longer fit), open for reading and
    /// writing: its path and the file.
    fn beside(&self, relative: &str) -> Result<(String, File), Error>;
    /// The file at `from` put in the place of the one at `to`.
    fn replace(&self, from: &str, to: &str) -> Result<(), Error>;
    /// Where a player opens a file (a `content://` address).
    fn media(&self, relative: &str) -> Result<String, Error>;
}
