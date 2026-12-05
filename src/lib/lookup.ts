// The rename tab's third way: the tags from a database (RECORD/2026-11-03.deck-design-system.WIP.md,
// 2026-11-25, "the album lookup", L2 to L5). The engine keeps it (crates/ui-engine/src/library/
// lookup.rs, P3's step 7): the album and artist to look for, the releases MusicBrainz and Discogs
// find (either or both), best fit first, each source's pace and retries; the one chosen, paired with
// the dialog's tracks, per file what would change, the fields ticked; and their writing, step 1's
// save. This page keeps where to look and Discogs' token (in this browser, sent to Discogs alone),
// and makes the requests the engine asks for: its `fetch`, and a cover scaled on a canvas. See
// RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md.

import { $reactive } from "jq79";
import type { LookupField, LookupSource } from "./ui-engine/library-wire";
import { act, job, lookup, onFetch } from "./ui-engine/library";
import { STORAGE_KEYS, readStored, removeStored, writeStored } from "./storage";

export { lookup };

export const SOURCES: readonly LookupSource[] = ["musicbrainz", "discogs"];

/** Discogs' personal token, optional (Preferences, Library): kept in this browser. */
export const discogs = $reactive({ token: readStored(STORAGE_KEYS.discogsToken) ?? "" });

const storedSources = (): LookupSource[] => (readStored(STORAGE_KEYS.lookupSources) ?? "").split(",").filter((one): one is LookupSource => SOURCES.includes(one as LookupSource));

const tellSettings = (sources: LookupSource[]): void => act({ type: "lookupSettings", sources, token: discogs.token });

// The engine looks where it was last told to.
tellSettings(storedSources());

/** Looks in a source or not; one at least stays. Kept for the next time. */
export function toggleSource(source: LookupSource, on: boolean): void {
  const next = SOURCES.filter((one) => (one === source ? on : lookup.sources.includes(one)));
  if (next.length === 0) return;
  writeStored(STORAGE_KEYS.lookupSources, next.join(","));
  act({ type: "toggleLookupSource", source, on });
}

/** Discogs' token: kept in this browser, or forgotten when emptied. */
export function setDiscogsToken(token: string): void {
  discogs.token = token.trim();
  if (discogs.token) writeStored(STORAGE_KEYS.discogsToken, discogs.token);
  else removeStored(STORAGE_KEYS.discogsToken);
  tellSettings([...lookup.sources]);
}

export const sourceName = (source: LookupSource): string => (source === "musicbrainz" ? "MusicBrainz" : "Discogs");

export const setAlbum = (album: string): void => act({ type: "lookupTerms", album });
export const setArtist = (artist: string): void => act({ type: "lookupTerms", artist });
export const searchReleases = (): void => act({ type: "searchReleases" });
export const chooseRelease = (source: LookupSource, id: string): void => act({ type: "chooseRelease", source, id });
export const leaveRelease = (): void => act({ type: "leaveRelease" });
export const toggleField = (field: LookupField, on: boolean): void => act({ type: "toggleLookupField", field, on });
export const toggleIds = (on: boolean): void => act({ type: "toggleLookupIds", on });
export const toggleCover = (on: boolean): void => act({ type: "toggleLookupCover", on });

/** The files the plan would change with the fields ticked. */
export const lookupCount = (): number => lookup.count;

/** Writes the fields ticked to the files they change: step 1's save. Resolves to whether it all went. */
export async function applyLookup(): Promise<boolean> {
  return (await job((id) => ({ type: "applyLookup", job: id }))).ok;
}

const TIMEOUT_MS = 20000;
const wait = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

/** A picture scaled down to `max` at most on its longer side, as a JPEG data URL. */
async function scaledDataUrl(blob: Blob, max: number): Promise<string> {
  const bitmap = await createImageBitmap(blob);
  const ratio = Math.min(1, max / Math.max(bitmap.width, bitmap.height, 1));
  const canvas = document.createElement("canvas");
  canvas.width = Math.max(1, Math.round(bitmap.width * ratio));
  canvas.height = Math.max(1, Math.round(bitmap.height * ratio));
  canvas.getContext("2d")?.drawImage(bitmap, 0, 0, canvas.width, canvas.height);
  bitmap.close();
  const scaled = await new Promise<Blob | null>((resolve) => canvas.toBlob(resolve, "image/jpeg", 0.9));
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(String(reader.result));
    reader.onerror = () => reject(reader.error);
    reader.readAsDataURL(scaled ?? blob);
  });
}

// The engine's requests: after the wait its pace asks for, straight from the page (both databases
// answer any origin).
onFetch(async (effect) => {
  if (effect.type === "fetch") {
    if (effect.delayMs > 0) await wait(effect.delayMs);
    const response = await fetch(effect.url, { headers: { Accept: "application/json", ...effect.headers }, signal: AbortSignal.timeout(TIMEOUT_MS) });
    return { type: "fetched", status: response.status, text: response.ok ? await response.text() : "" };
  }
  const response = await fetch(effect.url, { signal: AbortSignal.timeout(TIMEOUT_MS) });
  if (!response.ok) return { type: "failed", code: "source", message: String(response.status) };
  return { type: "picture", dataUrl: await scaledDataUrl(await response.blob(), effect.max) };
});
