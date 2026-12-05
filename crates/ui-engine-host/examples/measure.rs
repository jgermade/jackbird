//! P0's measure of the native host (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md): a folder of
//! 20,000 small MP3s (one fixture copied, in 200 artists' 10 albums), opened and read; the time to
//! the first rows, and to every tag read, and what was published. `cargo run --release -p
//! jackbird-ui-engine-host --example measure` (the folder is made once in `.tmp/measure-20k/`).

use jackbird_ui_engine::{Intent, Patch};
use jackbird_ui_engine_host::{Host, Platform};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::channel;
use std::time::Instant;

struct Dialog(PathBuf);

impl Platform for Dialog {
    fn pick_folder(&self) -> Result<Option<PathBuf>, String> {
        Ok(Some(self.0.clone()))
    }
}

fn main() {
    let repo = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."));
    let folder = repo.join(".tmp/measure-20k");
    let fixture = std::fs::read(repo.join("fixtures/tags/mp3-v24-padded.mp3")).expect("the fixture");
    if !folder.join("Artist 199/Album 09/09.mp3").exists() {
        for n in 0..20_000 {
            let dir = folder.join(format!("Artist {:03}/Album {:02}", n / 100, (n / 10) % 10));
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join(format!("{:02}.mp3", n % 10)), &fixture).unwrap();
        }
    }

    let (sink, patches) = channel();
    let start = Instant::now();
    let host = Host::start(Arc::new(Dialog(folder)), move |changed| {
        let _ = sink.send((start.elapsed(), changed));
    });
    host.dispatch(Intent::OpenFolder);
    let (mut publishes, mut first_rows) = (0, None);
    loop {
        let (at, changed) = patches.recv().unwrap();
        publishes += 1;
        for patch in changed {
            match patch {
                Patch::Rows(rows) if first_rows.is_none() && rows.count > 0 => first_rows = Some(at),
                Patch::Tabs(tabs) if tabs.first().is_some_and(|tab| !tab.loading) => {
                    println!(
                        "20,000 files: first rows after {:?}, every tag read after {at:?}; {publishes} publishes",
                        first_rows.unwrap_or_default()
                    );
                    return;
                }
                _ => {}
            }
        }
    }
}
