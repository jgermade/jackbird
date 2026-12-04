// The metadata editor: the form being typed into, opening it on the
// selection, and saving it to the files, the library and `.meta/`. The save is
// the engine's (crates/ui-engine/src/library/save.rs, P3 step 1 of
// RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md); it was the former React
// view's `handleSave` (RECORD/2026-11-03.deck-design-system.WIP.md, steps 6
// and 7, and the verifier fix).

import { $reactive, $toRaw } from "jq79";
import { computeCommonMetadata, emptyMetadata, getVariedFields, mergeDraft } from "../helpers/metadata";
import { menuDialogTargets } from "../helpers/selection";
import type { EditableMetadata, Track } from "../types";
import { can } from "./account";
import { computeBpms } from "./bpm";
import { tn } from "./i18n";
import { library } from "./library";
import { ui, type SelectionTab } from "./ui";
import { activeRoot, dialogTracks } from "./workspace";

/**
 * The form. Filled when the dialog opens and changed only by typing, so
 * nothing a background update writes to the roots resets what is being typed.
 * `confirmed` holds the varied fields whose "Override" box is ticked while empty:
 * those are cleared on every track (see mergeDraft).
 */
export const editor = $reactive({
  form: emptyMetadata() as EditableMetadata,
  confirmed: [] as string[],
  /** In the family library (F3): saved for everyone (editors and up) or only for oneself. */
  scope: "family" as "family" | "mine",
  /** The BPM worked out for each of several tracks, by ID: Save writes each its own, unless one is typed for them all. */
  bpms: {} as Record<string, string>
});

/** Whether the active root is the family library, where anyone edits their own version (F3). */
function inLibrary(): boolean {
  return activeRoot.value.data?.source.kind === "library";
}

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
 * Opens the selection's dialog on `tab`, the form filled with the values its
 * tracks share. Switching tabs afterwards keeps what was typed. `targets`: the
 * tracks of a track's menu, when not the selection (see openSelectionFor).
 */
export function openSelection(tab: SelectionTab = "edit", targets: string[] | null = null): void {
  ui.selectionTargets = targets;
  const tracks = dialogTracks.value.data;
  if (tracks.length === 0) {
    ui.selectionTargets = null;
    return;
  }
  editor.form = computeCommonMetadata(tracks);
  editor.confirmed = [];
  editor.bpms = {};
  library.errorMessage = null;
  // A listener sees the files' info only (S3); in the family library they edit their own version (F3).
  // In someone's music shared with one, one saves one's own version (SH-D4).
  editor.scope = can("editor") && !inSharedMusic() ? "family" : "mine";
  ui.selectionTab = canChange() || (inLibrary() && tab === "edit") ? tab : "info";
  ui.selectionOpen = true;
}

/**
 * Opens the selection's dialog on `tab` from a track's menu: on the
 * selection when the track is in it, else on that track alone, the selection
 * left as it is (the owner, 2026-11-25).
 */
export function openSelectionFor(trackId: string, tab: SelectionTab): void {
  openSelection(tab, menuDialogTargets(activeRoot.value.data?.selectedTrackIds ?? [], trackId));
}

export function closeSelection(): void {
  ui.selectionOpen = false;
}

/** The "Override" box of a varied field: ticked, its value goes to every track; unticked, the field empties. */
export function confirmField(field: string, on: boolean): void {
  const rest = editor.confirmed.filter((one) => one !== field);
  editor.confirmed = on ? [...rest, field] : rest;
  if (!on) {
    editor.form = { ...editor.form, [field]: "" };
  }
}

/**
 * The "Compilation" box, in the album artist's field: ticked, every track is marked one ("1");
 * unticked, none is (the mark empties, on every track even where the selection varied).
 */
export function setCompilation(on: boolean): void {
  const rest = editor.confirmed.filter((one) => one !== "compilation");
  editor.confirmed = on ? rest : [...rest, "compilation"];
  editor.form = { ...editor.form, compilation: on ? "1" : "" };
}

/**
 * Writes `items` (each track with the tags it is to have) to the active root's files: a job of the
 * engine's (library/save.rs), which writes each file in turn (the progress at the dialog's foot,
 * lib/progress.ts), records each one into the library, writes `.meta/` once, and says what went
 * well or which file it stopped at and why. A song someone else saved meanwhile (the family
 * library's) is read again, and the form shows it as it is now. `library.saving` is set
 * throughout. Resolves to whether every track was written. The edit dialog's save and the rename
 * tab's "name → tags" (lib/rename.ts) both write through it.
 */
export async function saveMetadata(items: readonly { track: Track; metadata: Track["metadata"] }[]): Promise<boolean> {
  const root = activeRoot.value.data;
  if (!root || items.length === 0 || library.saving) {
    return false;
  }
  library.saving = true;
  try {
    const { saveTags } = await import("./ui-engine/library");
    const end = await saveTags(
      root.id,
      items.map((item) => ({ track: item.track.id, metadata: item.metadata })),
      $toRaw(editor).scope
    );
    if (end.stale) {
      editor.form = computeCommonMetadata(dialogTracks.value.data);
      editor.confirmed = [];
    }
    return end.ok;
  } finally {
    library.saving = false;
  }
}

/** Saves the edit dialog's form to the selected tracks (saveMetadata), and closes it when it all worked. */
export async function saveEdits(): Promise<void> {
  const tracks = dialogTracks.value.data;
  if (tracks.length === 0 || library.saving) return;
  const draft: EditableMetadata = { ...$toRaw(editor).form };
  const confirmed = [...$toRaw(editor).confirmed];
  const varied = getVariedFields(tracks);
  // The BPM worked out for each, where none was typed for them all (nor the field emptied on purpose).
  const bpms = { ...$toRaw(editor).bpms };
  const ownBpm = !draft.bpm.trim() && !confirmed.includes("bpm");
  const metadataOf = (track: Track): Track["metadata"] => {
    const merged = mergeDraft(track.metadata, draft, varied, confirmed);
    return ownBpm && bpms[track.id] ? { ...merged, bpm: bpms[track.id] } : merged;
  };
  if (await saveMetadata(tracks.map((track) => ({ track, metadata: metadataOf(track) })))) {
    ui.selectionOpen = false;
  }
}

/**
 * Works out the selection's BPM (lib/bpm.ts): one track's into the field; several tracks' kept, each
 * its own, for Save. Says how many could not be told.
 */
export async function calculateBpm(): Promise<void> {
  const root = activeRoot.value.data;
  const tracks = dialogTracks.value.data;
  if (!root || tracks.length === 0) return;
  library.errorMessage = null;
  const single = tracks.length === 1;
  if (!single) editor.bpms = {};
  const failed = await computeBpms(root.source, tracks, (track, bpm) => {
    if (!bpm) return;
    if (single) editor.form = { ...editor.form, bpm };
    else editor.bpms = { ...editor.bpms, [track.id]: bpm };
  });
  if (failed > 0) library.errorMessage = tn("bpm.failed", failed);
}
