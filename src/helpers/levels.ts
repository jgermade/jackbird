/**
 * A phone's list of the library: no nesting. The folders (or a view's groups) that are open are
 * listed first, from the top one down, one per level, and under them only what the last of them
 * holds. Entering a folder opens it alone at its level; leaving an open one closes it and the ones
 * under it. The engine works them out (crates/ui-engine's `domain/levels.rs`); a phone draws each
 * level in a panel of its own (`levelPanels`) from the rows it sent. See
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

/** A panel of a phone's levels: the folder whose rows it lists (none for the top level), and those rows. */
export type LevelPanel = { parentKey: string | null; rows: WizardTreeRow[] };

/**
 * A phone's levels side by side, one panel per level from the top: the list's top level, then what
 * each open folder holds (the open folder among each panel's rows). N open levels make N + 1
 * panels; the last holds what `levelsOf` lists.
 */
export function levelPanels(rows: readonly WizardTreeRow[]): LevelPanel[] {
  const parents = [null, ...levelsOf(rows).open.map((row) => row.key)];
  return parents.map((parentKey) => ({ parentKey, rows: rows.filter((row) => row.parentKey === parentKey) }));
}
