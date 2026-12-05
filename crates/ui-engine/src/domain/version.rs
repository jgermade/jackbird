//! Versions as jackbird's releases name them (`0.1.8`; `v0.1.8` too): whether one is newer than
//! another, part by part as numbers. The desktop app offers to update an installed service older
//! than its own copy (S2). From `src/helpers/version.ts`.

/// The first three parts, each as JavaScript's `parseInt` reads it (leading digits, else 0).
fn parts(version: &str) -> [u64; 3] {
    let trimmed = version.trim();
    let trimmed = trimmed
        .strip_prefix('v')
        .or_else(|| trimmed.strip_prefix('V'))
        .unwrap_or(trimmed);
    let mut found = trimmed.split(['.', '+', '-']);
    std::array::from_fn(|_| {
        let part = found.next().unwrap_or_default().trim_start();
        let digits = part.len() - part.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        part[..digits].parse().unwrap_or(0)
    })
}

/// Whether `candidate` is newer than `installed`; false when either is missing or empty.
pub fn is_newer_version(candidate: Option<&str>, installed: Option<&str>) -> bool {
    match (candidate, installed) {
        (Some(candidate), Some(installed)) if !candidate.is_empty() && !installed.is_empty() => {
            parts(candidate) > parts(installed)
        }
        _ => false,
    }
}
