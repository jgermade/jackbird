// "Copy to…" in the rows' menus (the owner, 2026-11-20): songs of the open tab copied to another.
// A small dialog offers the other tabs (views/copy-dialog.html), those that cannot take songs shown
// off with why, as a drop on them would say it. The one chosen, the drop's dialog opens with the
// songs, as if dropped there: their new paths by the drop's pattern, the tags each lacks, the
// progress and the report. Each song's bytes are read from its tab only as it lands, one at a time.
// The engine keeps the dialog and the songs (crates/ui-engine/src/library/drops.rs, P3's step 6).
// See RECORD/2026-11-03.deck-design-system.WIP.md (2026-11-20) and
// RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md.

import { tellIpods } from "./dropping";
import { library } from "./library";
import { act, copying } from "./ui-engine/library";

export { copying };

/** Whether a tab's songs have anywhere else to go (the menus offer "Copy to…" then). */
export const canCopyFrom = (rootId: string | undefined): boolean => !!rootId && library.roots.some((root) => root.id !== rootId);

/** Asks where to copy songs of a tab. */
export function askCopy(rootId: string, trackIds: readonly string[], label: string): void {
  if (trackIds.length === 0) return;
  // Whether an iPod can be written is known once it is looked for.
  void tellIpods();
  act({ type: "askCopy", root: rootId, tracks: [...trackIds], label });
}

export function closeCopy(): void {
  act({ type: "closeCopy" });
}

/** The tab chosen: the drop's dialog opens on it with the songs. */
export function copyTo(toRootId: string): void {
  act({ type: "copyTo", root: toRootId });
}
