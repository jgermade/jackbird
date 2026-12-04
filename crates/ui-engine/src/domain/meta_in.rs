//! A folder's `.meta/` kept elsewhere in it: an iPod's Rockbox library keeps its own in
//! `iPod_Control/jackbird/`. The adapter is the host's; its rule is here. From
//! `src/helpers/meta-in.ts`.

/// Where a path of `.meta/` lives when it is kept in `dir`; none for a path elsewhere.
pub fn meta_path(path: &str, dir: &str) -> Option<String> {
    let clean = path.trim_start_matches('/');
    let rest = clean.strip_prefix(".meta")?;
    (rest.is_empty() || rest.starts_with('/')).then(|| format!("{dir}{rest}"))
}
