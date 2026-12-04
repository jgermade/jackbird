/**
 * What the page still does with playlists: a playlist file's text from its bytes (the executor
 * reads them; the engine parses them), and whether a track is liked (the display's heart). The
 * engine reads, edits and writes them (crates/ui-engine/src/domain/{m3u,playlists}.rs and
 * src/library/playlist.rs, P3's step 4). See RECORD/2026-11-04.github-actions-workflows.WIP.md
 * (22:00, 22:12 and W8's plan) and RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md.
 */

import type { Playlist } from "../types.ts";

/**
 * A playlist file's text: `.m3u8` is UTF-8; a `.m3u` is read as UTF-8 when
 * it is valid UTF-8, else as Windows-1252, what players wrote before.
 */
export function decodePlaylist(bytes: Uint8Array, path: string): string {
  if (/\.m3u8$/i.test(path)) {
    return new TextDecoder("utf-8").decode(bytes);
  }
  try {
    return new TextDecoder("utf-8", { fatal: true }).decode(bytes);
  } catch {
    return new TextDecoder("windows-1252").decode(bytes);
  }
}

/**
 * The liked songs' list (the owner, 2026-11-20): a playlist like any other, at a fixed path at the
 * folder's root, so it is found again whatever the language, and goes wherever the folder goes.
 */
export const LIKED_PATH = "Liked.m3u8";

/** Whether `path` is the liked songs' list (compared without case). */
export function isLikedPath(path: string): boolean {
  return path.toLowerCase() === LIKED_PATH.toLowerCase();
}

/** The liked songs' list among a folder's playlists; null while none is liked. */
export function likedOf(playlists: readonly Playlist[]): Playlist | null {
  return playlists.find((playlist) => isLikedPath(playlist.path)) ?? null;
}

/** Whether a track (by its path in the folder) is in the liked songs' list. */
export function isLiked(playlists: readonly Playlist[], relativePath: string): boolean {
  return !!likedOf(playlists)?.entries.some((entry) => entry.path === relativePath);
}
