// Renaming the selected tracks from their tags (the selection dialog's Rename tab). The engine plans
// it and renames (crates/ui-engine/src/library/rename.rs, P3's step 3): this keeps the pattern and
// the way it is used for the next time, tells the engine, starts its jobs, and has the queue, the
// player and the root's playlists follow the files renamed (P4 and step 4 move them). See
// RECORD/2026-11-04.github-actions-workflows.WIP.md (22:00, 22:12, W5's plan) and
// RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md.

import { $reactive } from "jq79";
import { RENAME_PRESETS } from "../helpers/rename";
import { library } from "./library";
import { followRename } from "./player";
import { followRenameInPlaylists } from "./playlists";
import { STORAGE_KEYS, readStored, writeStored } from "./storage";
import { act, dispatch, onRenamed, readNames, renameTracks, renaming } from "./ui-engine/library";
import type { Direction } from "./ui-engine/library-wire";

export { renaming };

/**
 * Which way the rename tab works: the tags give the file's name, the name (and its folders) gives
 * the tags, or a database gives them (lib/lookup.ts).
 */
export type RenameDirection = Direction;

/** The pattern being typed, as last used (or the first preset), and the way it is used, as last chosen. */
export const renamer = $reactive({
  pattern: readStored(STORAGE_KEYS.renamePattern) || RENAME_PRESETS[0],
  direction: (["fromName", "lookup"].includes(readStored(STORAGE_KEYS.renameDirection) ?? "") ? readStored(STORAGE_KEYS.renameDirection) : "toName") as RenameDirection
});

// The engine works with what was kept.
void dispatch({ type: "renamePattern", pattern: renamer.pattern });
void dispatch({ type: "renameDirection", direction: renamer.direction });

/** Sets the way the rename tab works, and keeps it for the next time. */
export function setRenameDirection(direction: RenameDirection): void {
  renamer.direction = direction;
  writeStored(STORAGE_KEYS.renameDirection, direction);
  act({ type: "renameDirection", direction });
}

/** Sets the pattern, and keeps it for the next time. */
export function setRenamePattern(pattern: string): void {
  renamer.pattern = pattern;
  writeStored(STORAGE_KEYS.renamePattern, pattern);
  act({ type: "renamePattern", pattern });
}

// The files the engine renamed: the queue and the player keep them (in the same batch as the
// library's new ids), and the root's playlists follow once the store has them.
onRenamed((root, renames) => {
  followRename(root, renames);
  queueMicrotask(() => followRenameInPlaylists(root, renames));
});

/**
 * Renames the dialog's tracks by the pattern, one file at a time (the engine's job): refused while
 * a name clashes or is empty, or the root is still being read; a failure stops it and says which
 * file and why, the ones done staying done. The dialog closes when it all went. Resolves to whether
 * it all went.
 */
export async function renameSelected(): Promise<boolean> {
  if (library.saving || !renaming.runnable) return false;
  library.saving = true;
  try {
    return (await renameTracks()).ok;
  } finally {
    library.saving = false;
  }
}

/**
 * Writes the tags the dialog's tracks' names give, those that change something (a save of the
 * engine's): only the pattern's fields change. Resolves to whether it all went.
 */
export async function readSelected(): Promise<boolean> {
  if (library.saving || renaming.readCount === 0) return false;
  library.saving = true;
  try {
    return (await readNames()).ok;
  } finally {
    library.saving = false;
  }
}
