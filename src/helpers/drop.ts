// Songs dropped on the library (RECORD/2026-11-03.deck-design-system.WIP.md, 2026-11-19, plan H):
// what the page still does with them. The default patterns (the page keeps the person's), a song's
// tags tidied and whether they changed (a copy's bytes, written as it lands), and where a song lands
// by a pattern (the iPod's send, helpers/ipod.ts). The drop's dialog is the engine's
// (crates/ui-engine/src/library/drops.rs, P3's step 6).

import type { TrackMetadata } from "../types.ts";
import { fillPattern, safeName } from "./rename.ts";

/** The pattern a dropped song's path is made by, unless the person chose another: by album artist (the artist where there is none), so an album's songs by others land with it. */
export const DEFAULT_DROP_PATTERN = "%album_artist%/%year% - %album%/%track% %title%";

/** The default before 2026-12-15, by each song's artist: kept as it was, it is taken for the new one. */
const OLD_DROP_PATTERN = "%artist%/%year% - %album%/%track% %title%";

/** The pattern kept, or the default where the one kept is the old default (never chosen, only kept). */
export function currentDropPattern(pattern: string): string {
  return pattern === OLD_DROP_PATTERN ? DEFAULT_DROP_PATTERN : pattern;
}

/** The pattern a dropped compilation's path is made by (the owner's, 2026-11-19), unless the person chose another. */
export const DEFAULT_COMPILATION_PATTERN = "_compilations/%album%/%track% %title%";

/** The pattern names are read from, for a song missing tags, unless the person chose another. */
export const DEFAULT_READ_PATTERN = "%artist% - %album%/%track% %title%";

const TEXT: readonly (keyof TrackMetadata)[] = ["title", "artist", "album", "year", "genre", "trackNumber", "discNumber", "albumArtist", "composer", "comment"];

/** A song's tags tidied: spaces trimmed and runs of them made one; the year cut to its four digits (`2010-05-03` → `2010`). */
export function tidyTags(metadata: TrackMetadata): TrackMetadata {
  const tidy = { ...metadata };
  for (const key of TEXT) tidy[key] = String(tidy[key] ?? "").replace(/\s+/g, " ").trim();
  const year = /\b(\d{4})\b/.exec(String(tidy.year))?.[1];
  if (year) tidy.year = year;
  return tidy;
}

/** The fields a drop or a copy writes: the text ones, and the compilation mark, lyrics and BPM. */
const WRITTEN: readonly (keyof TrackMetadata)[] = [...TEXT, "compilation", "lyrics", "bpm"];

/** Whether two songs' tags differ in a field the drop or a copy writes (an absent one is empty). */
export function tagsChanged(before: TrackMetadata, after: TrackMetadata): boolean {
  return WRITTEN.some((key) => String(before[key] ?? "") !== String(after[key] ?? ""));
}

/** A part of a path whose fields were empty, tidied: the separators left at its ends, or doubled, go. */
function tidyPart(part: string): string {
  return part
    .replace(/\s*[-–—]\s*(?:[-–—]\s*)+/g, " - ")
    .replace(/^[\s\-–—_.,]+|[\s\-–—_,]+$/g, "")
    .replace(/\(\s*\)|\[\s*\]/g, "")
    .replace(/\s+/g, " ")
    .trim();
}

/**
 * Where a dropped song lands, by `pattern`: each part filled from its tags, tidied (a part with
 * fields: what an empty one leaves; a part of plain text, `_compilations`, stays as written) and
 * made safe for any file system, empty ones left out; its extension kept. With no name left, its own.
 * `%album_artist%` is the artist where the song has no album artist.
 */
export function dropPath(pattern: string, name: string, metadata: TrackMetadata): string {
  const dot = name.lastIndexOf(".");
  const extension = dot > 0 ? name.slice(dot) : "";
  const albumArtist = metadata.albumArtist.trim() ? metadata.albumArtist : metadata.artist;
  const track = { id: "", name, relativePath: name, metadata: { ...metadata, albumArtist } };
  const parts = pattern
    .split("/")
    .map((part) => safeName(/%\w+%/.test(part) ? tidyPart(fillPattern(part, track)) : part.trim()))
    .filter((part) => part.length > 0);
  const file = parts.pop();
  if (!file) return name;
  return [...parts, `${file}${extension}`].join("/");
}
