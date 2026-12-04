/**
 * A folder's quarantine (the owner, 2026-11-25): a song deleted from a folder (of this device or of
 * a server) is moved into `.jackbird-trash/<day>/<its path>` inside that folder, out of the
 * library's sight, and deleted for good once it has been there 30 days (the next time the folder is
 * read after that). A family library's songs go to the server's own trash instead.
 */

/** The quarantine's folder, at the top of the folder the songs were deleted from. */
export const QUARANTINE_DIR = ".jackbird-trash";

const dayOf = (now: Date): string => now.toISOString().slice(0, 10);

/** Where a song deleted `now` goes: its path under that day's folder of the quarantine. */
export function quarantinePath(path: string, now: Date): string {
  return `${QUARANTINE_DIR}/${dayOf(now)}/${path.replace(/^\/+/, "")}`;
}

/** The folder a path is in ("" at the top). */
export function folderOf(path: string): string {
  const at = path.lastIndexOf("/");
  return at === -1 ? "" : path.slice(0, at);
}
