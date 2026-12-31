// "Copy to…" in every menu (the owner, 2026-11-20; the one way to an iPod too since 2026-12-31):
// songs of the open tab copied somewhere else. A small dialog asks where (views/copy-dialog.html):
// the other tabs, and the iPods that take songs, open or only plugged in; those that cannot are
// shown off with why. A tab chosen, the drop's dialog opens with the songs, as if dropped there:
// their new paths by the drop's pattern, the tags each lacks, the progress and the report. An iPod
// chosen, its own dialog does (lib/ipod.ts).
// The engine keeps the dialog and the songs (crates/ui-engine/src/library/drops.rs, P3's step 6);
// an iPod is named to it by `ipod:` and its path, and it hands the songs back (`sendToIpod`).
// See RECORD/2026-11-03.deck-design-system.WIP.md (2026-11-20) and
// RECORD/2026-12-23.ipod-web-writing.WIP.md (2026-12-31).

import { $toRaw } from "jq79";
import { putAway } from "./background";
import { t } from "./i18n";
import { sendTargets, webIpodRefusal } from "./ipod";
import { library } from "./library";
import { act, copying, drops } from "./ui-engine/library";
import type { TargetKind } from "./ui-engine/library-wire";
import { activeRoot } from "./workspace";

export { copying };

/** A place "Copy to…" offers: what it is, or (no `kind`) why it cannot take songs. */
export type CopyPlace = { id: string; label: string; kind: TargetKind | null; why: string };

const IPOD = "ipod:";

/** The places songs of the tab in front can be copied to. */
export function copyPlaces(): CopyPlace[] {
  const from = activeRoot.value.data;
  const targets = sendTargets(from);
  const asIpod = (one: { path: string; name: string }): CopyPlace => ({ id: IPOD + one.path, label: one.name, kind: "ipod", why: "" });
  const roots = library.roots;
  const shown = new Set<string>();
  const places = copying.tabs.data.map((tab): CopyPlace => {
    const root = roots.find((one) => one.id === tab.id);
    // A browser's iPod goes by its root's id; the desktop app's by its drive's path.
    const target = targets.find((one) => one.path === (root?.source.ipod?.web ? root.id : root?.source.ipod?.path));
    if (target) {
      shown.add(target.path);
      return asIpod(target);
    }
    return root?.source.ipod?.web ? { ...tab, kind: null, why: webIpodRefusal($toRaw(root), from) } : tab;
  });
  return [...places, ...targets.filter((one) => !shown.has(one.path)).map(asIpod)];
}

export function closeCopy(): void {
  act({ type: "closeCopy" });
}

/** The iPod chosen last, for the songs the engine hands back. */
let chosen: string | null = null;

/** The iPod the songs handed back go to, taken once. */
export function chosenIpod(): string | null {
  const target = chosen;
  chosen = null;
  return target;
}

/** The place chosen: its dialog opens with the songs. */
export function copyTo(id: string): void {
  if (id.startsWith(IPOD)) chosen = id.slice(IPOD.length);
  else if (drops.busy) {
    // One copy to a tab at a time: the one going is shown.
    closeCopy();
    putAway.drop = false;
    return;
  }
  act({ type: "copyTo", root: id });
}

/** What a place is, or why it cannot take songs. */
export const placeSaid = (place: CopyPlace): string => (place.kind ? t(`copy.kind.${place.kind}` as "copy.kind.folder") : place.why);
