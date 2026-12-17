//! The library's songs analysed in the background (RECORD/2026-12-15.song-classification.WIP.md,
//! 1d part three): each blob once (`jackbird_store::Library::to_analyse`), on one thread of its
//! own, while no import runs; the results kept in the catalogue, where OpenSubsonic reads them.
//! A blob that cannot be analysed is not tried again until the service starts again.

use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;

use jackbird_store::Library;

use crate::Service;

/// How long the worker rests when nothing is left, or while an import runs.
const REST: Duration = Duration::from_secs(60);

/// Starts the worker, if the service has a library.
pub fn spawn_analysis(service: Arc<Service>) {
    let Some(library) = service.library.clone() else { return };
    let spawned = std::thread::Builder::new()
        .name("jackbird-analysis".into())
        .spawn(move || {
            let mut failed = HashSet::new();
            loop {
                let importing = || service.importing.lock().map(|state| state.running).unwrap_or(true);
                let done = analyse_pending(&library, &mut failed, importing);
                if done > 0 {
                    service
                        .store
                        .log("jackbird", "analyse", "Library", &format!("{done} songs"));
                }
                std::thread::sleep(REST);
            }
        });
    if let Err(error) = spawned {
        eprintln!("jackbird-service: the analysis cannot start: {error}");
    }
}

/// Analyses the blobs that want it, one by one, until none is left or `wait` says to stop for now
/// (an import running); those that fail go into `failed` and are left. How many were analysed.
pub fn analyse_pending(library: &Library, failed: &mut HashSet<String>, wait: impl Fn() -> bool) -> usize {
    let pending = match library.to_analyse() {
        Ok(pending) => pending,
        Err(error) => {
            eprintln!("jackbird-service: the songs to analyse: {error}");
            return 0;
        }
    };
    let mut done = 0;
    for one in pending {
        if failed.contains(&one.blob) {
            continue;
        }
        if wait() {
            break;
        }
        let kept = jackbird_analysis::analyse_file(&one.path).and_then(|analysis| {
            library
                .set_analysis(&one.blob, &analysis)
                .map_err(|error| error.to_string())
        });
        match kept {
            Ok(()) => done += 1,
            Err(error) => {
                eprintln!("jackbird-service: {} not analysed: {error}", one.path.display());
                failed.insert(one.blob);
            }
        }
    }
    done
}
