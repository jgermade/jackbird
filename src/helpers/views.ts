/**
 * The artists' group keys of the library's views (`@artist:…`) and the name an artist's picture is
 * kept by. The views themselves are the engine's (crates/ui-engine's `domain/views.rs`). See
 * RECORD/2026-11-04.github-actions-workflows.WIP.md (22:00 and W6's plan).
 */

/** An artist's name as their picture is kept by (`MetaSnapshot.artists`): without case or spaces round it. */
export function artistName(name: string): string {
  return name.trim().toLowerCase();
}

/** The artist an artist's group key names (`@artist:…`), as their picture is kept by; null for another key. */
export function artistOfKey(key: string): string | null {
  return key.startsWith("@artist:") ? key.slice("@artist:".length) : null;
}
