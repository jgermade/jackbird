import type { IdField, TrackMetadata } from "../types.ts";

/** The fields the edit dialog shows: every one but the ids (which travel in the files). */
type FormField = Exclude<keyof TrackMetadata, IdField>;

/** A text field of the tags (every field but the cover and the ids). */
export type TextField = Exclude<FormField, "coverDataUrl">;

/** The text fields, the six the tags started with first. */
export const TEXT_FIELDS: readonly TextField[] = ["title", "artist", "album", "year", "genre", "trackNumber", "discNumber", "albumArtist", "compilation", "composer", "comment", "lyrics", "bpm"];

/**
 * The fields added after the first six: a library read before them (in `.meta/`, a service's
 * catalogue) does not have them, and their tags are read again (`readsEveryField`).
 */
export const LATER_FIELDS: readonly TextField[] = ["discNumber", "albumArtist", "compilation", "composer", "comment", "lyrics", "bpm"];

/** Metadata with every field empty and no cover. */
export function emptyMetadata(): TrackMetadata {
  return {
    title: "",
    artist: "",
    album: "",
    year: "",
    genre: "",
    trackNumber: "",
    discNumber: "",
    albumArtist: "",
    compilation: "",
    composer: "",
    comment: "",
    lyrics: "",
    bpm: "",
    coverDataUrl: null
  };
}

/** Whether metadata was read with every field there is now: kept before some came, it was not. */
export function readsEveryField(metadata: Partial<TrackMetadata>): boolean {
  return LATER_FIELDS.every((field) => typeof metadata[field] === "string");
}

/** Whether the tags mark a compilation: iTunes' and Vorbis' "1" (a "0" or anything else does not). */
export function isCompilation(metadata: Pick<TrackMetadata, "compilation">): boolean {
  return metadata.compilation.trim() === "1";
}
