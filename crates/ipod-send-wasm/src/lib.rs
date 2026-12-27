//! `jackbird-ipod-send` for the web app, built for `wasm32-unknown-unknown`
//! (`scripts/build-wasm.mjs`) and loaded only to send: B2 of
//! `RECORD/2026-12-23.ipod-web-writing.WIP.md`. Apart from `crates/ipod-wasm`, which lists an
//! iPod and is loaded whenever one is opened, so that its few hundred KB are not paid for sending
//! code that is not used.
//!
//! The same calling convention, with its own two buffers: `send_input(len)` gives where to copy
//! the request; `send_writable`, `send_open`, `send_add`, `send_remove`, `send_stage`, `send_book`
//! or `send_close` runs on it ([`send`]), empties the input and returns 0 (done) or 1 (an error,
//! its message in the output as UTF-8); `send_output_ptr` and `send_output_len` say where the
//! answer is; `send_release` drops it. No unsafe block: the only unsafe code is the exports'
//! attribute.

pub mod send;

use std::cell::RefCell;

thread_local! {
    static INPUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static OUTPUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

/// The request, taken out of the input buffer.
fn take_input() -> Vec<u8> {
    INPUT.with_borrow_mut(std::mem::take)
}

/// Puts the answer in the output buffer and gives the status.
fn answer(result: Result<Vec<u8>, String>) -> u32 {
    let (status, bytes) = match result {
        Ok(bytes) => (0, bytes),
        Err(message) => (1, message.into_bytes()),
    };
    OUTPUT.with_borrow_mut(|output| *output = bytes);
    status
}

/// Makes the input buffer `len` bytes long (zeroed), and gives where it starts, for the caller to
/// copy the request into. The output is dropped.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn send_input(len: usize) -> *mut u8 {
    send_release();
    INPUT.with_borrow_mut(|input| {
        *input = vec![0; len];
        input.as_mut_ptr()
    })
}

/// [`send::writable`] on the drive in the input.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn send_writable() -> u32 {
    answer(send::writable(&take_input()).map(String::into_bytes))
}

/// [`send::open`] on the request in the input.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn send_open() -> u32 {
    answer(send::open(&take_input()).map(String::into_bytes))
}

/// [`send::add`] on the request in the input.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn send_add() -> u32 {
    answer(send::add(&take_input()).map(String::into_bytes))
}

/// [`send::remove`] on the pid in the input.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn send_remove() -> u32 {
    answer(send::remove(&take_input()).map(String::into_bytes))
}

/// [`send::stage`]; the input is ignored.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn send_stage() -> u32 {
    take_input();
    answer(send::stage())
}

/// [`send::book`] on the `Locations.itdb` in the input.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn send_book() -> u32 {
    answer(send::book(&take_input()))
}

/// [`send::close`]; the input is ignored, and the answer is empty.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn send_close() -> u32 {
    take_input();
    send::close();
    answer(Ok(Vec::new()))
}

/// Where the last answer starts.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn send_output_ptr() -> *const u8 {
    OUTPUT.with_borrow(|output| output.as_ptr())
}

/// How long the last answer is.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn send_output_len() -> usize {
    OUTPUT.with_borrow(Vec::len)
}

/// Drops the last answer, once the caller has copied it out.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn send_release() {
    OUTPUT.with_borrow_mut(|output| *output = Vec::new());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call(request: &[u8], run: extern "C" fn() -> u32) -> (u32, Vec<u8>) {
        send_input(request.len());
        INPUT.with_borrow_mut(|input| input.copy_from_slice(request));
        let status = run();
        let out = OUTPUT.with_borrow(Clone::clone);
        assert_eq!(send_output_len(), out.len());
        send_release();
        assert_eq!(send_output_len(), 0);
        (status, out)
    }

    #[test]
    fn the_exports_answer_through_the_buffers() {
        let (status, out) = call(&[], send_close);
        assert_eq!((status, out), (0, Vec::new()));
        let (status, out) = call(&[], send_stage);
        assert_eq!((status, out), (1, b"no iPod is open".to_vec()));
        let (status, out) = call(&[1, 2], send_writable);
        assert_eq!(status, 1);
        assert!(String::from_utf8(out).unwrap().starts_with("the request ends"));
    }
}
