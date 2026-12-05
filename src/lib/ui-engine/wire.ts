// Generated from crates/ui-engine/src/wire.rs: do not edit. Made again with
// `UPDATE_WIRE=1 cargo test -p jackbird-ui-engine`; a test fails while it is stale.

export type WalkedFile = { 
/**
 * Its path in the folder, with `/`.
 */
path: string, 
/**
 * Its size in bytes.
 */
size: number, 
/**
 * When it was last changed, in milliseconds since the epoch.
 */
modified: number, };

export type Metadata = { 
/**
 * The title.
 */
title: string, 
/**
 * The artist.
 */
artist: string, 
/**
 * The album.
 */
album: string, 
/**
 * The album's artist.
 */
albumArtist: string, 
/**
 * The year.
 */
year: string, 
/**
 * The genre.
 */
genre: string, 
/**
 * The track, `n` or `n/total`.
 */
trackNumber: string, 
/**
 * The disc, `n` or `n/total`.
 */
discNumber: string, };

export type Audio = { 
/**
 * Its length.
 */
durationMs: number, 
/**
 * kbit/s.
 */
bitrate: number, 
/**
 * Hz; 0 when not known.
 */
sampleRate: number, 
/**
 * Bits per sample; 0 for a lossy codec.
 */
bits: number, };

export type Text = { 
/**
 * The key (`locales/en.json`); a counted text's without its `.one` or `.other`.
 */
key: string, 
/**
 * The count, for a counted text (its `.one` and `.other` forms).
 */
n: number | null, 
/**
 * The `{placeholders}`.
 */
params: { [key in string]: string }, 
/**
 * The `{placeholders}` filled with texts of their own, said first (a reason inside a
 * sentence).
 */
texts: { [key in string]: Text }, };
