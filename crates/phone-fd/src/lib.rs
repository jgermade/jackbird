//! The one place jackbird takes a file descriptor it did not open itself (E6b-D9): one Android's
//! document provider opened for a folder the person chose, detached from its
//! `ParcelFileDescriptor` by the app's plugin and handed to Rust alone, never by a page. The Tauri
//! app (`src-tauri`, through its plugin) and the Flutter app (`apps/flutter/rust`, through its
//! channel) both take theirs here. Android only: elsewhere a folder has paths.

#[cfg(target_os = "android")]
use std::fs::File;

/// The file behind a descriptor the plugin opened and gave up for Rust alone: owned here, closed
/// when the file is dropped. A negative one is the plugin's "none".
#[cfg(target_os = "android")]
pub fn take(fd: i32) -> std::io::Result<File> {
    use std::os::fd::FromRawFd;
    if fd < 0 {
        return Err(std::io::Error::other("Android opened no file"));
    }
    // SAFETY: `fd` was opened by Android's document provider and detached from its
    // ParcelFileDescriptor (`detachFd`) for this call alone, so it is open and owned by nothing
    // else; the `File` takes it over and is its only owner.
    #[allow(unsafe_code)]
    let file = unsafe { File::from_raw_fd(fd) };
    Ok(file)
}
