// The metadata editor: the selection's dialog and its edit tab's form. Both are
// the engine's (crates/ui-engine/src/library/dialog.rs, P3 step 2 of
// RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md): this tells it what the
// person did, and `editor` is its mirror (lib/ui-engine/library.ts). The save
// is the engine's job too (library/save.rs, step 1); it was the former React
// view's `handleSave` (RECORD/2026-11-03.deck-design-system.WIP.md, steps 6
// and 7, and the verifier fix).

import { $toRaw } from "jq79";
import type { Track } from "../types";
import { can } from "./account";
import { computeBpms } from "./bpm";
import { tn } from "./i18n";
import { library } from "./library";
import type { SelectionTab } from "./ui";
import { act, editor, saveDialog, saveTags } from "./ui-engine/library";
import type { Scope } from "./ui-engine/library-wire";
import { activeRoot, dialogTracks } from "./workspace";

export { editor };

/** Whether the root in view is someone's music shared with one (SH-D6). */
export function inSharedMusic(): boolean {
  return activeRoot.value.data?.source.shelf !== undefined;
}

/**
 * Whether the files of the root in view can be changed: by an editor (S3), and not in a folder the
 * browser can only read (lib/sources/picked.ts).
 */
export function canChange(): boolean {
  return can("editor") && !activeRoot.value.data?.source.readOnly;
}

/**
 * Opens the selection's dialog on `tab`, the form filled with the values its tracks share.
 * Switching tabs afterwards keeps what was typed.
 */
export function openSelection(tab: SelectionTab = "edit"): void {
  act({ type: "openDialog", tab, editor: can("editor") });
}

/**
 * Opens the selection's dialog on `tab` from a track's menu: on the selection when the track is in
 * it, else on that track alone, the selection left as it is (the owner, 2026-11-25).
 */
export function openSelectionFor(trackId: string, tab: SelectionTab): void {
  act({ type: "openDialog", tab, track: trackId, editor: can("editor") });
}

export function closeSelection(): void {
  act({ type: "closeDialog" });
}

/** Another tab of the dialog. */
export function selectTab(tab: SelectionTab): void {
  act({ type: "dialogTab", tab });
}

/** A field of the form typed into: here at once, and to the engine. */
export function setField(field: string, value: string): void {
  if ((editor.form as Record<string, unknown>)[field] !== value) editor.form = { ...editor.form, [field]: value };
  act({ type: "editField", field, value });
}

/** The "Override" box of a varied field: ticked, its value goes to every track; unticked, the field empties. */
export function confirmField(field: string, on: boolean): void {
  act({ type: "confirmField", field, on });
}

/**
 * The "Compilation" box, in the album artist's field: ticked, every track is marked one ("1");
 * unticked, none is (the mark empties, on every track even where the selection varied).
 */
export function setCompilation(on: boolean): void {
  act({ type: "setCompilation", on });
}

/** The cover chosen, or removed on purpose (every track loses it, even where they had different ones). */
export function setCover(cover: string | null): void {
  act({ type: "setCover", cover });
}

/** Whose tags a save changes, in the family library. */
export function setScope(scope: Scope): void {
  act({ type: "setScope", scope });
}

/**
 * Writes `items` (each track with the tags it is to have) to the active root's files: a job of the
 * engine's (library/save.rs), which writes each file in turn (the progress at the dialog's foot,
 * lib/progress.ts), records each one into the library, writes `.meta/` once, and says what went
 * well or which file it stopped at and why. A song someone else saved meanwhile (the family
 * library's) is read again, and the form shows it as it is now. `library.saving` is set
 * throughout. Resolves to whether every track was written. The rename tab's "name → tags"
 * (lib/rename.ts) and lookup's apply write through it.
 */
export async function saveMetadata(items: readonly { track: Track; metadata: Track["metadata"] }[]): Promise<boolean> {
  const root = activeRoot.value.data;
  if (!root || items.length === 0 || library.saving) {
    return false;
  }
  library.saving = true;
  try {
    const end = await saveTags(
      root.id,
      items.map((item) => ({ track: item.track.id, metadata: item.metadata })),
      $toRaw(editor).scope
    );
    return end.ok;
  } finally {
    library.saving = false;
  }
}

/** Saves the edit dialog's form to its tracks (the engine merges it into each), which closes it when it all worked. */
export async function saveEdits(): Promise<void> {
  if (dialogTracks.value.data.length === 0 || library.saving) return;
  library.saving = true;
  try {
    await saveDialog();
  } finally {
    library.saving = false;
  }
}

/**
 * Works out the selection's BPM (lib/bpm.ts): one track's into the field; several tracks' kept, each
 * its own, for Save (the engine's). Says how many could not be told.
 */
export async function calculateBpm(): Promise<void> {
  const root = activeRoot.value.data;
  const tracks = dialogTracks.value.data;
  if (!root || tracks.length === 0) return;
  library.errorMessage = null;
  if (tracks.length > 1) act({ type: "clearBpms" });
  const failed = await computeBpms(root.source, tracks, (track, bpm) => {
    if (bpm) act({ type: "bpmFound", track: track.id, bpm });
  });
  if (failed > 0) library.errorMessage = tn("bpm.failed", failed);
}
