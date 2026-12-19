// Which dialogs are open: the preferences, the queue's, the playlist dialog
// (and what for), and the selection's dialog with the tab it shows (see the
// files' info, edit their tags, rename them, or remove them from the
// library); and on phones, which panel is in view (the
// workspace scrolls to it, and sets it when a swipe ends).

import { $reactive } from "jq79";

export type SelectionTab = "info" | "edit" | "rename" | "danger";

/**
 * What the playlist dialog is doing: adding tracks of a root to one of its
 * playlists (or a new one), saving the queue as a playlist (`sub`: from the
 * queue's dialog, as a sheet of it), or asking before deleting one.
 */
export type PlaylistDialog =
  | { mode: "add"; rootId: string; trackIds: string[]; label: string }
  | { mode: "queue"; sub?: boolean }
  | { mode: "delete"; rootId: string; path: string; name: string }
  | { mode: "rename"; rootId: string; path: string; name: string };

/** The playlist dialog as it shows (the engine's, lib/ui-engine/library.ts): what it asks, of which root and playlist. */
export type ShownPlaylistDialog = { mode: PlaylistDialog["mode"]; rootId: string; path: string; name: string; label: string; sub: boolean };

export type Pane = "library" | "details";

export const ui = $reactive({
  preferencesOpen: false,
  /** The section open in the preferences (views/preferences-dialog.html); not saved. */
  preferencesSection: "general",
  queueOpen: false,
  /** A phone's queue panel being pulled up from the deck's footer (views/workspace.html): it starts out of sight, below. */
  queueLifting: false,
  selectionOpen: false,
  selectionTab: "edit" as SelectionTab,
  /**
   * The tracks the selection dialog works on when a track's menu opened it on a track not selected
   * (the engine's `menu_dialog_targets`, library/dialog.rs; this is its mirror): the selection is left as it is. Null: the selection.
   */
  selectionTargets: null as string[] | null,
  playlist: null as ShownPlaylistDialog | null,
  pane: "library" as Pane,
  /** Bumped when a track is shown in the library (lib/workspace.ts `revealTrack`): the list scrolls to its row. */
  revealed: 0,
  /** The track shown in Details from the search (lib/workspace.ts `revealTrack`), and a count bumped each time: Details scrolls to its row. */
  shownTrack: null as string | null,
  shown: 0,
  /** The active root's duplicates dialog (views/duplicates-dialog.html). */
  duplicatesOpen: false,
  /** The track of the active root whose own info dialog is open (views/track-info-dialog.html), from its length in Details. */
  trackInfo: null as string | null
});

/**
 * Closes a phone's queue panel (views/queue-panel.html) sliding down from where it is, as it came
 * up; at once with reduced motion, or when no panel shows (the queue beside, on wider screens).
 */
export const shutQueuePanel = (): void => {
  const panel = document.querySelector(".queue-panel") as HTMLElement | null
  const from = panel ? getComputedStyle(panel).transform : "none"
  const slide = panel && !matchMedia("(prefers-reduced-motion: reduce)").matches
    ? panel.animate?.([{ transform: from === "none" ? "translateY(0)" : from }, { transform: "translateY(100%)" }], { duration: 200, easing: "cubic-bezier(.4, 0, 1, 1)", fill: "forwards" })
    : null
  if (slide) slide.onfinish = () => {
    ui.queueOpen = false
  }
  else ui.queueOpen = false
}

/** Opens the queue, or closes it (sliding down, on a phone: `shutQueuePanel`). */
export const toggleQueuePanel = (): void => {
  if (ui.queueOpen) shutQueuePanel()
  else ui.queueOpen = true
}
