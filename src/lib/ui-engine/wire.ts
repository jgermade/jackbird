// Generated from crates/ui-engine/src/wire.rs: do not edit. Made again with
// `UPDATE_WIRE=1 cargo test -p jackbird-ui-engine`; a test fails while it is stale.

export type Input = { "intent": Intent } | { "done": Done };

export type Intent = { "type": "openFolder" } | { "type": "selectRoot", 
/**
 * The tab's root (`Tab::id`).
 */
root: string, } | { "type": "closeRoot", 
/**
 * The tab's root (`Tab::id`).
 */
root: string, } | { "type": "toggleFolder", 
/**
 * The folder's path in the root (`Row::folder`).
 */
path: string, } | { "type": "showRows", 
/**
 * The first row shown.
 */
start: number, 
/**
 * How many rows fit.
 */
count: number, } | { "type": "pickTrack", 
/**
 * The track (`Row::track`).
 */
track: string, };

export type Request = { 
/**
 * The id the outcome is given back with (`Done::id`).
 */
id: number, 
/**
 * What to do.
 */
effect: Effect, };

export type Effect = { "type": "pickFolder" } | { "type": "walk", 
/**
 * The folder, as its host named it (`Outcome::Picked`).
 */
handle: string, } | { "type": "readTags", 
/**
 * The folder, as its host named it.
 */
handle: string, 
/**
 * The files, by their paths in it.
 */
paths: Array<string>, } | { "type": "release", 
/**
 * The folder, as its host named it.
 */
handle: string, };

export type Done = { 
/**
 * The request's id.
 */
id: number, 
/**
 * How it went.
 */
outcome: Outcome, };

export type Outcome = { "type": "picked", 
/**
 * The host's name for it (a path, or a handle's number in the page).
 */
handle: string, 
/**
 * Its name.
 */
name: string, } | { "type": "cancelled" } | { "type": "walked", 
/**
 * Each file.
 */
files: Array<WalkedFile>, } | { "type": "tags", 
/**
 * The files read.
 */
tracks: Array<ReadTrack>, 
/**
 * The files that could not be.
 */
unread: Array<Unread>, } | { "type": "failed", 
/**
 * A stable code (`jackbird-core`'s, or the host's).
 */
code: string, 
/**
 * What happened, in English.
 */
message: string, } | { "type": "finished" };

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

export type ReadTrack = { 
/**
 * Its path in the folder.
 */
path: string, 
/**
 * Its tags.
 */
metadata: Metadata, 
/**
 * Its audio, when it can be told.
 */
audio: Audio | null, };

export type Unread = { 
/**
 * Its path in the folder.
 */
path: string, 
/**
 * Why, in English.
 */
message: string, };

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

export type Output = { 
/**
 * Effects for the host.
 */
requests: Array<Request>, 
/**
 * View models that changed, each whole.
 */
patches: Array<Patch>, };

export type Patch = { "part": "tabs", "value": Array<Tab> } | { "part": "rows", "value": RowsView } | { "part": "details", "value": Details | null } | { "part": "notice", "value": Text | null };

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

export type Tab = { 
/**
 * The engine's id for it.
 */
id: string, 
/**
 * Its name.
 */
label: string, 
/**
 * The tab in front.
 */
active: boolean, 
/**
 * Its tags still being read.
 */
loading: boolean, 
/**
 * Tracks read.
 */
loaded: number, 
/**
 * Tracks found.
 */
total: number, };

export type RowsView = { 
/**
 * How many rows the tree has (the list's height).
 */
count: number, 
/**
 * The first row given.
 */
start: number, 
/**
 * The rows from `start`.
 */
rows: Array<Row>, };

export type RowKind = "folder" | "track";

export type Row = { 
/**
 * Unique in the tree.
 */
key: string, 
/**
 * A folder or a track.
 */
kind: RowKind, 
/**
 * How deep it is.
 */
depth: number, 
/**
 * Its name.
 */
label: string, 
/**
 * A folder's path (what `ToggleFolder` takes).
 */
folder: string | null, 
/**
 * A folder open.
 */
expanded: boolean, 
/**
 * A track's id (what `PickTrack` takes).
 */
track: string | null, 
/**
 * A track's number.
 */
trackNumber: string, 
/**
 * A track's artist.
 */
artist: string, 
/**
 * A track's codec ("MP3", "FLAC", "AAC", "ALAC").
 */
format: string, 
/**
 * A track whose tags are not read yet.
 */
pending: boolean, 
/**
 * The track picked.
 */
picked: boolean, };

export type Details = { 
/**
 * Its id.
 */
track: string, 
/**
 * Its path in the folder.
 */
path: string, 
/**
 * Its codec.
 */
format: string, 
/**
 * Its size in bytes.
 */
size: number, 
/**
 * Its tags; none while not read.
 */
metadata: Metadata | null, 
/**
 * Its audio, when known.
 */
audio: Audio | null, };
