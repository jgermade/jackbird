import type { Track } from "../types.ts";
import { compareText } from "./compare.ts";

/**
 * The disc a track sits on: its disc tag's number (`2` or `2/3`), else a `CD2`,
 * `disc 2` or `Disc_2` folder in its path; disc 1 when there is neither. A
 * number, not a label: the view words it.
 */
export function inferDiscNumber(track: Track): number {
  const byTag = Number((track.metadata.discNumber ?? "").match(/\d+/)?.[0]);
  if (byTag > 0) return byTag;
  const byPath = track.relativePath.match(/(?:^|\/)(?:cd|disc)[ _-]?(\d+)(?:\/|$)/i);
  return byPath ? Number(byPath[1]) : 1;
}

/** The first number in a track number (`"03/12"` is 3); tracks without one sort last. */
export function trackNumberOrder(track: Track): number {
  const match = track.metadata.trackNumber.match(/\d+/);
  return match ? Number(match[0]) : Number.POSITIVE_INFINITY;
}

/** The album a track is grouped under: its tag, or the first folder of its path. */
function albumKey(track: Track): string {
  return track.metadata.album || track.relativePath.split("/")[0];
}

/** Tracks in playing order: by album, then disc, then track number, then file name. */
export function orderDetailPlaylist(tracks: Track[]): Track[] {
  return [...tracks].sort(
    (left, right) =>
      compareText(albumKey(left), albumKey(right), "es") ||
      inferDiscNumber(left) - inferDiscNumber(right) ||
      trackNumberOrder(left) - trackNumberOrder(right) ||
      compareText(left.name, right.name, "es")
  );
}

/** Every folder that holds a track, at any depth, each once: `a`, `a/b`, `a/b/c`. */
export function collectFolderPaths(tracks: Track[]): string[] {
  const paths = new Set<string>();
  for (const track of tracks) {
    let current = "";
    for (const folder of track.relativePath.split("/").slice(0, -1)) {
      current = current ? `${current}/${folder}` : folder;
      paths.add(current);
    }
  }
  return [...paths];
}
