/**
 * Renaming tracks from their tags: a pattern of `%field%`s (mp3tag's,
 * foobar2000's and MusicBrainz Picard's syntax), the name it gives a track,
 * made safe for any file system, and the tags a name gives back; what a drop,
 * the iPod and the playlists still use. The rename tab's plans are the
 * engine's (crates/ui-engine/src/domain/rename.rs, library/rename.rs). See RECORD/2026-11-04.github-actions-workflows.WIP.md (22:00,
 * 22:12 and W5's plan).
 */

import type { Track } from "../types.ts";
import { inferDiscNumber } from "./tracks.ts";

/** The fields a pattern can use. */
export const RENAME_FIELDS = ["title", "artist", "album", "album_artist", "year", "genre", "track", "disc", "composer", "comment", "filename"] as const;

/** Ready-made patterns; the first is the default. */
export const RENAME_PRESETS = ["%track% - %title%", "%artist% - %title%", "%track%. %artist% - %title%", "%disc%-%track% %title%"] as const;

type Named = Pick<Track, "id" | "name" | "relativePath" | "metadata">;

/** A name's extension, with its dot (".mp3"); "" without one. */
function extensionOf(name: string): string {
  const dot = name.lastIndexOf(".");
  return dot > 0 ? name.slice(dot) : "";
}

/** The number in a track field ("3/12" gives 3), or null. */
function trackNumber(value: string): number | null {
  const match = value.match(/\d+/);
  return match ? Number(match[0]) : null;
}

/** The first of a genre text's genres, several joined by `;`; the text as it is when it has one. */
function firstGenre(genre: string): string {
  return genre.includes(";") ? (genre.split(";").find((value) => value.trim() !== "") ?? "").trim() : genre;
}

/** A track's name by `pattern`, before it is made safe; an unknown `%word%` stays as typed. */
export function fillPattern(pattern: string, track: Named, width = 2): string {
  const number = trackNumber(track.metadata.trackNumber);
  const values: Record<string, string> = {
    title: track.metadata.title,
    artist: track.metadata.artist,
    album: track.metadata.album,
    album_artist: track.metadata.albumArtist,
    year: track.metadata.year,
    // The first of several genres ("Trip Hop; Downtempo"): one name for a folder.
    genre: firstGenre(track.metadata.genre),
    track: number === null ? "" : String(number).padStart(width, "0"),
    disc: String(inferDiscNumber(track as Track)),
    composer: track.metadata.composer,
    comment: track.metadata.comment,
    filename: track.name.slice(0, track.name.length - extensionOf(track.name).length)
  };
  return pattern.replace(/%(\w+)%/g, (whole, field: string) => (field.toLowerCase() in values ? values[field.toLowerCase()] : whole));
}

/**
 * A name any file system takes: `\ / : * ? " < > |` and control characters
 * become `_`, the spaces around it go, and so do trailing dots (Windows
 * drops them).
 */
export function safeName(name: string): string {
  // eslint-disable-next-line no-control-regex
  return name.replace(/[\\/:*?"<>|\u0000-\u001f\u007f]/g, "_").trim().replace(/[.\s]+$/, "");
}

// ---- the other way: tags from a file's name (and its folders) -------------------------------

/** The tags a pattern's fields set, read from a name. */
export type ReadTags = Partial<Record<"title" | "artist" | "album" | "albumArtist" | "year" | "genre" | "trackNumber" | "discNumber" | "composer" | "comment", string>>;

const DIGITS = new Set(["track", "disc", "year"]);
const TAG_OF: Record<string, keyof ReadTags | null> = {
  title: "title",
  artist: "artist",
  album: "album",
  album_artist: "albumArtist",
  year: "year",
  genre: "genre",
  track: "trackNumber",
  disc: "discNumber",
  composer: "composer",
  comment: "comment",
  filename: null
};

const escapeRegExp = (text: string): string => text.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");

/** A pattern as a regular expression over a path's tail, and the field each group reads; null for an empty pattern. */
export function patternReader(pattern: string): { regex: RegExp; fields: string[]; depth: number } | null {
  const trimmed = pattern.trim().replace(/^\/+|\/+$/g, "");
  if (!trimmed) return null;
  const fields: string[] = [];
  let source = "";
  let last = 0;
  for (const match of trimmed.matchAll(/%(\w+)%/g)) {
    source += escapeRegExp(trimmed.slice(last, match.index)).replace(/\//g, "\\/");
    const field = match[1].toLowerCase();
    if (field in TAG_OF) {
      fields.push(field);
      source += DIGITS.has(field) ? "\\s*(\\d+)\\s*" : "([^/]+?)";
    } else {
      // An unknown %word%: anything there, read as nothing.
      source += "[^/]+?";
    }
    last = (match.index ?? 0) + match[0].length;
  }
  source += escapeRegExp(trimmed.slice(last)).replace(/\//g, "\\/");
  return { regex: new RegExp(`^${source}$`, "u"), fields, depth: trimmed.split("/").length };
}

/** A number field as read ("03" gives "3"), keeping the total the track had ("3/12"). */
function withTotal(read: string, had: string): string {
  const number = String(Number(read));
  const total = had.match(/\/\s*(\d+)/);
  return total ? `${number}/${total[1]}` : number;
}

/** The path's tail a pattern `depth` segments deep reads: its last folders and the file's name, without its extension; null when it has not as many. */
export function readSubject(relativePath: string, depth: number): string | null {
  const parts = relativePath.split("/");
  if (parts.length < depth) return null;
  const tail = parts.slice(-depth);
  const name = tail[tail.length - 1];
  tail[tail.length - 1] = name.slice(0, name.length - extensionOf(name).length);
  return tail.join("/");
}

/** The tags a track's name gives by `pattern`; null when it does not match. */
export function readTags(pattern: string, track: Pick<Named, "relativePath" | "metadata">): ReadTags | null {
  const reader = patternReader(pattern);
  if (!reader) return null;
  const subject = readSubject(track.relativePath, reader.depth);
  if (subject === null) return null;
  const match = subject.match(reader.regex);
  if (!match) return null;
  const tags: ReadTags = {};
  reader.fields.forEach((field, index) => {
    const key = TAG_OF[field];
    const value = match[index + 1]?.trim() ?? "";
    // A field the pattern names twice: its first reading.
    if (!key || !value || key in tags) return;
    if (key === "trackNumber") tags.trackNumber = withTotal(value, track.metadata.trackNumber);
    else if (key === "discNumber") tags.discNumber = withTotal(value, track.metadata.discNumber);
    else tags[key] = value;
  });
  return tags;
}

// ---- typing a pattern: the fields offered after a % -------------------------------------------

/**
 * Whether the caret is in a field being typed: after a `%` that opens one (the `%`s before it, from
 * the start, are an even number: the pairs closed), with only a word's letters since. Its place and
 * what is typed of its name; null otherwise.
 */
export function fieldQuery(value: string, caret: number): { start: number; query: string } | null {
  const before = value.slice(0, caret);
  const start = before.lastIndexOf("%");
  if (start < 0) return null;
  const query = before.slice(start + 1);
  if (!/^\w*$/.test(query)) return null;
  const opened = (before.slice(0, start).match(/%/g)?.length ?? 0) % 2 === 0;
  return opened ? { start, query } : null;
}

/** The fields a typed beginning (`query`) can complete, in the fields' order. */
export function fieldsFor(query: string): string[] {
  const lower = query.toLowerCase();
  return RENAME_FIELDS.filter((field) => field.startsWith(lower));
}

/**
 * The value with the field being typed at `caret` completed as `%field%` (a closing `%` and a name's
 * rest after the caret replaced too), and where the caret goes: after it.
 */
export function completeField(value: string, caret: number, field: string): { value: string; caret: number } {
  const at = fieldQuery(value, caret);
  if (!at) return { value, caret };
  const rest = value.slice(caret).match(/^\w*%?/)?.[0] ?? "";
  const token = `%${field}%`;
  return { value: value.slice(0, at.start) + token + value.slice(caret + rest.length), caret: at.start + token.length };
}
