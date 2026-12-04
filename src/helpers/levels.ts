/**
 * A phone's list of the library: no nesting. The folders (or a view's groups) that are open are
 * listed first, from the top one down, one per level, and under them only what the last of them
 * holds. Entering a folder opens it alone at its level; leaving an open one closes it and the ones
 * under it. The engine works them out (crates/ui-engine's `domain/levels.rs`); a phone's swipe
 * back shows the level above (`levelAbove`) from the rows it sent. See
 * RECORD/2026-11-03.deck-design-system.WIP.md (2026-11-12 19:00 UTC).
 */

import type { WizardTreeRow } from "../types.ts";

export type Levels = {
  /** The open folders, from the top one down: one per level. */
  open: WizardTreeRow[];
  /** What the last of them holds; with none open, the list's top level. */
  rows: WizardTreeRow[];
};

const isFolder = (row: WizardTreeRow): boolean => row.kind === "album";

/** The levels of the tree's visible `rows`: at each level the first open folder is the one followed. */
export function levelsOf(rows: readonly WizardTreeRow[]): Levels {
  const open: WizardTreeRow[] = [];
  let parent: string | null = null;
  for (;;) {
    const next = rows.find((row) => row.parentKey === parent && isFolder(row) && row.expanded);
    if (!next) break;
    open.push(next);
    parent = next.key;
  }
  return { open, rows: rows.filter((row) => row.parentKey === parent) };
}

/**
 * What the list would hold once the last open level is left: the rows of the level above it, the
 * folder left among them, closed. Shown while a phone's swipe back is under way, coming in from the
 * left. With no level open, none.
 */
export function levelAbove(rows: readonly WizardTreeRow[]): WizardTreeRow[] {
  const { open } = levelsOf(rows);
  const last = open[open.length - 1];
  if (!last) return [];
  return rows
    .filter((row) => row.parentKey === last.parentKey)
    .map((row) => (row.key === last.key ? { ...row, expanded: false } : row));
}
