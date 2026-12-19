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

/**
 * A phone's levels left behind and still to come back to, as a browser's forward: each level left
 * (from the shallowest down) and the panel that listed what it holds, as it was. Swiped back, they
 * stay at the right of the page in view; swiped to, they are entered again. See
 * RECORD/2026-11-03.deck-design-system.WIP.md (2026-12-15 16:30 UTC).
 */
export type Ahead = { levels: WizardTreeRow[]; panels: LevelPanel[] };

export const NOTHING_AHEAD: Ahead = { levels: [], panels: [] };

/**
 * The levels ahead once the open ones went from `before` (with its `panels`) to `now`: those left
 * come before the ones already ahead; the first one ahead entered again is no longer ahead. Any
 * other change (another folder entered, another list) leaves nothing ahead, and so does a list the
 * same as before but for `sameList` false (another tab, another view).
 */
export function aheadAfter(before: readonly WizardTreeRow[], panels: readonly LevelPanel[], now: readonly WizardTreeRow[], ahead: Ahead, sameList: boolean): Ahead {
  if (!sameList) return NOTHING_AHEAD;
  const prefix = (short: readonly WizardTreeRow[], long: readonly WizardTreeRow[]): boolean => short.every((row, at) => long[at]?.key === row.key);
  if (now.length === before.length && prefix(now, before)) return ahead;
  if (now.length < before.length && prefix(now, before)) {
    return { levels: [...before.slice(now.length), ...ahead.levels], panels: [...panels.slice(now.length + 1, before.length + 1), ...ahead.panels] };
  }
  if (now.length === before.length + 1 && prefix(before, now) && ahead.levels[0]?.key === now[now.length - 1]?.key) {
    return { levels: ahead.levels.slice(1), panels: ahead.panels.slice(1) };
  }
  return NOTHING_AHEAD;
}

/** What was open inside a level when it was left: the levels entered under it, and the row chosen deepest. */
export type Inside = { levels: string[]; current: string | null };

/**
 * What lies inside `level` as it is left (the owner, 2026-12-19: going up and back, "no se mantiene
 * seleccionado ... y la carpeta se cierra al volver"): the open levels under it (`open`, the keys
 * from the top one down) and the deepest step of the sheet's trail under it (`trail`, its keys), if
 * that is not the last level itself. Null when nothing was open inside it.
 */
export function insideLevel(level: string, open: readonly string[], trail: readonly (string | null)[]): Inside | null {
  const at = open.indexOf(level);
  const levels = at < 0 ? [] : open.slice(at + 1);
  const steps = trail.filter((key): key is string => !!key);
  const from = steps.indexOf(level);
  const deepest = from < 0 ? null : (steps.slice(from + 1).at(-1) ?? null);
  const current = deepest !== null && deepest !== levels.at(-1) ? deepest : null;
  return levels.length || current ? { levels, current } : null;
}
