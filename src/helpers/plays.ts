// The songs of a playlist of one's own folder (F3). When a play counts is the engine's
// (crates/ui-engine/src/domain/plays.rs).

/** The library paths a playlist of one's own folder lists (`../Music/a.mp3` → `Music/a.mp3`). */
export function ownPlaylistPaths(text: string): string[] {
  return text
    .split(/\r?\n/)
    .map((line) => line.trim())
    .filter((line) => line && !line.startsWith("#"))
    .map((line) => line.replace(/^\.\.\//, ""));
}
