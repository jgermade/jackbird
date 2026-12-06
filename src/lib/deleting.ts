// Deleting songs, from the selection dialog's Delete tab (the owner, 2026-11-25). The engine deletes
// them (crates/ui-engine/src/library/delete.rs, P3's step 5): in a family library to the server's
// trash, in a folder into its quarantine, in a folder only read or an iPod's only out of the list;
// one file at a time, a failure stopping it and saying which file and why. The tab reads how
// (`editor.way`); the queue follows the tracks deleted (lib/workspace.ts, until P4). See
// RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md.

import { library } from "./library";
import { deleteTracks, editor } from "./ui-engine/library";
import type { DeleteWay } from "./ui-engine/library-wire";

export type { DeleteWay };

/** How the dialog's tracks would go, for its text and its key (the active root's way). */
export function deleteWay(): DeleteWay {
  return editor.way;
}

/** Deletes the dialog's tracks as their root does. Resolves to whether it all went. */
export async function deleteDialogTracks(): Promise<boolean> {
  if (library.saving) return false;
  return (await deleteTracks()).ok;
}
