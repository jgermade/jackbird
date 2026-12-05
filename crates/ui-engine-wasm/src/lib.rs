//! jackbird's UI engine for the browser's page (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md,
//! D3), built for `wasm32-unknown-unknown` by `scripts/build-wasm.mjs` and driven by
//! `src/lib/ui-engine/wasm.ts`. `crates/tags-wasm`'s pattern: no bindings crate, the module owns an
//! input and an output buffer and exports a few functions over them; here the requests and answers
//! are the wire's JSON (`jackbird_ui_engine::wire`).
//!
//! A call goes: `engine_input(len)` gives where to copy an `Input` into the module's memory;
//! `engine_run` takes it and returns 0 (the output is the `Output`) or 1 (the output is the error,
//! as text); `engine_snapshot` puts every view model in the output; `engine_output_ptr` and
//! `engine_output_len` say where the answer is, and `engine_release` drops it. The page's effects
//! (its folders, its files) are run by the page, which gives their outcomes back as inputs.
//!
//! Text is sorted by the page (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, P1): the module's
//! one import, `jackbird.compare`, is the page's `Intl.Collator`, CLDR's collation as ICU4X's is
//! natively, so the module carries no collation data of its own.

use jackbird_ui_engine::library::{self, Clock, Library};
use jackbird_ui_engine::text::Collator;
use jackbird_ui_engine::{Engine, Input};
use std::cell::RefCell;
use std::cmp::Ordering;

#[cfg(target_arch = "wasm32")]
#[allow(unsafe_code)]
#[link(wasm_import_module = "jackbird")]
unsafe extern "C" {
    /// The page's `Intl.Collator`: the two texts (UTF-8 in the module's memory) compared in a
    /// language (0: English, 1: Spanish), as -1, 0 or 1. It only reads the memory it is given.
    safe fn compare(left: usize, left_len: usize, right: usize, right_len: usize, locale: u32) -> i32;
    /// `Date.now()`.
    safe fn now() -> f64;
    /// `crypto.getRandomValues` over 16 bytes of the module's memory, from `at`. It only writes
    /// the memory it is given.
    safe fn random(at: usize);
}

/// The page's clock (`Date.now()`), the library's time (P2).
struct PageClock;

impl Clock for PageClock {
    #[cfg(target_arch = "wasm32")]
    fn now(&self) -> f64 {
        now()
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn now(&self) -> f64 {
        0.0
    }

    #[cfg(target_arch = "wasm32")]
    fn random(&self, bytes: &mut [u8; 16]) {
        random(bytes.as_mut_ptr() as usize);
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn random(&self, bytes: &mut [u8; 16]) {
        bytes.fill(0);
    }
}

/// Text compared by the page.
struct Page;

impl Collator for Page {
    #[cfg(target_arch = "wasm32")]
    fn compare(&self, left: &str, right: &str, locale: &str) -> Ordering {
        let locale = u32::from(locale == "es");
        let order = compare(
            left.as_ptr() as usize,
            left.len(),
            right.as_ptr() as usize,
            right.len(),
            locale,
        );
        order.cmp(&0)
    }

    /// The crate's own tests run natively, with no page: the texts' bytes.
    #[cfg(not(target_arch = "wasm32"))]
    fn compare(&self, left: &str, right: &str, _locale: &str) -> Ordering {
        left.cmp(right)
    }
}

thread_local! {
    static ENGINE: RefCell<Engine> = RefCell::new(Engine::with_collator(Box::new(Page)));
    static LIBRARY: RefCell<Library> = RefCell::new(Library::new(Box::new(PageClock), Box::new(Page)));
    static INPUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static OUTPUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

/// Makes the input buffer `len` bytes long (zeroed), and gives where it starts, for the caller to
/// copy the request into. The output is dropped.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn engine_input(len: usize) -> *mut u8 {
    engine_release();
    INPUT.with_borrow_mut(|input| {
        *input = vec![0; len];
        input.as_mut_ptr()
    })
}

/// Runs the input on the engine: 0 and the `Output` as JSON, or 1 and why the input was refused.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn engine_run() -> u32 {
    let request = INPUT.with_borrow_mut(std::mem::take);
    // Read as text, as `.meta/` is: one JSON reader in the module, not two (P2 step 8's measure).
    let read = std::str::from_utf8(&request).map_err(|error| error.to_string());
    let (status, answer) =
        match read.and_then(|text| serde_json::from_str::<Input>(text).map_err(|error| error.to_string())) {
            Ok(input) => {
                let output = ENGINE.with_borrow_mut(|engine| engine.input(input));
                (0, serde_json::to_vec(&output).unwrap_or_default())
            }
            Err(error) => (1, format!("the input: {error}").into_bytes()),
        };
    OUTPUT.with_borrow_mut(|output| *output = answer);
    status
}

/// Puts every view model in the output, as JSON: what a page that starts draws first.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn engine_snapshot() -> u32 {
    let patches = ENGINE.with_borrow_mut(Engine::snapshot);
    OUTPUT.with_borrow_mut(|output| *output = serde_json::to_vec(&patches).unwrap_or_default());
    0
}

/// The library's `engine_run` (P2, `jackbird_ui_engine::library`): its `Input` taken from the
/// input buffer, 0 and its `Output`, or 1 and the error.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn library_run() -> u32 {
    let request = INPUT.with_borrow_mut(std::mem::take);
    // Read as text, as `.meta/` is: one JSON reader in the module, not two (P2 step 8's measure).
    let read = std::str::from_utf8(&request).map_err(|error| error.to_string());
    let (status, answer) =
        match read.and_then(|text| serde_json::from_str::<library::Input>(text).map_err(|error| error.to_string())) {
            Ok(input) => {
                let output = LIBRARY.with_borrow_mut(|library| library.input(input));
                (0, serde_json::to_vec(&output).unwrap_or_default())
            }
            Err(error) => (1, format!("the input: {error}").into_bytes()),
        };
    OUTPUT.with_borrow_mut(|output| *output = answer);
    status
}

/// Every view model of the library in the output.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn library_snapshot() -> u32 {
    let patches = LIBRARY.with_borrow_mut(Library::snapshot);
    OUTPUT.with_borrow_mut(|output| *output = serde_json::to_vec(&patches).unwrap_or_default());
    0
}

/// Where the last answer starts.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn engine_output_ptr() -> *const u8 {
    OUTPUT.with_borrow(|output| output.as_ptr())
}

/// How long the last answer is.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn engine_output_len() -> usize {
    OUTPUT.with_borrow(Vec::len)
}

/// Drops the last answer, once the caller has copied it out.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn engine_release() {
    OUTPUT.with_borrow_mut(|output| *output = Vec::new());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call(request: &[u8]) -> (u32, String) {
        engine_input(request.len());
        INPUT.with_borrow_mut(|input| input.copy_from_slice(request));
        let status = engine_run();
        let out = OUTPUT.with_borrow(Clone::clone);
        assert_eq!(engine_output_len(), out.len());
        engine_release();
        (status, String::from_utf8(out).unwrap())
    }

    #[test]
    fn an_intent_gives_its_requests_and_patches() {
        let (status, out) = call(br#"{"intent":{"type":"openFolder"}}"#);
        assert_eq!(status, 0);
        assert!(
            out.starts_with(r#"{"requests":[{"id":1,"effect":{"type":"pickFolder"}}]"#),
            "{out}"
        );
        assert_eq!(engine_snapshot(), 0);
        let snapshot = OUTPUT.with_borrow(Clone::clone);
        assert!(String::from_utf8(snapshot).unwrap().contains(r#""part":"tabs""#));
    }

    #[test]
    fn the_library_takes_its_inputs_too() {
        let request = br#"{"intent":{"type":"addRoot","id":"r","label":"Music"}}"#;
        engine_input(request.len());
        INPUT.with_borrow_mut(|input| input.copy_from_slice(request));
        assert_eq!(library_run(), 0);
        let out = String::from_utf8(OUTPUT.with_borrow(Clone::clone)).unwrap();
        assert!(out.contains(r#"{"type":"readMeta","root":"r"}"#), "{out}");
        assert_eq!(library_snapshot(), 0);
        let out = String::from_utf8(OUTPUT.with_borrow(Clone::clone)).unwrap();
        assert!(out.contains(r#""part":"roots""#), "{out}");
        engine_input(1);
        INPUT.with_borrow_mut(|input| input.copy_from_slice(b"{"));
        assert_eq!(library_run(), 1);
    }

    #[test]
    fn a_bad_input_is_refused_with_why() {
        let (status, out) = call(b"{");
        assert_eq!(status, 1);
        assert!(out.starts_with("the input:"));
    }
}
