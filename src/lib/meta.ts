// The `.meta/mp3-manager.json` file in an opened folder: what the library
// knows about each track, so a reopened folder renders at once. The JSON
// half is in helpers/snapshot.ts; this is the reading and writing.

import type { VFSAdapter } from "@cloudauthn/vfs-sync";
import { emptySnapshot, parseMetaSnapshot, serializeMetaSnapshot } from "../helpers/snapshot";
import type { MetaSnapshot } from "../types";
import { can } from "./account";
import { withDataUrls, writeCovers } from "./covers";

/** Renaming it needs a migration: it sits in every folder a user has opened. */
export const META_FILE_PATH = ".meta/mp3-manager.json";

export async function readMetaSnapshot(vfs: VFSAdapter): Promise<MetaSnapshot> {
  if (!(await vfs.stat(META_FILE_PATH))) {
    return emptySnapshot();
  }
  return parseMetaSnapshot(new TextDecoder().decode(await vfs.read(META_FILE_PATH)));
}

export async function writeMetaSnapshot(vfs: VFSAdapter, snapshot: MetaSnapshot): Promise<void> {
  // A listener may not write the folder (S3): the snapshot is not kept, and the folder is read again next time.
  if (!can("editor")) return;
  // The covers first (lib/covers.ts): the snapshot names them, so they are there before it. One
  // that could not be written stays in the snapshot as the picture itself.
  const failed = await writeCovers(vfs, snapshot);
  const kept = await withDataUrls(snapshot, failed);
  await vfs.write(META_FILE_PATH, new TextEncoder().encode(serializeMetaSnapshot(kept)));
}

/**
 * Writes an open root's snapshot to its `.meta/`, as the library holds it
 * when the write starts, after any write already under way for that root.
 * So two writes never overlap, and the last one written is the latest state:
 * a caller changes the library first, then flushes. Nothing is written for a
 * root that is no longer open. Rejects when this write fails; a failed write
 * does not stop the next one. The engine keeps the queue (P2: lib/ui-engine/library.ts).
 */
export function flushMeta(rootId: string): Promise<void> {
  return import("./ui-engine/library").then((engine) => engine.flushMeta(rootId));
}
