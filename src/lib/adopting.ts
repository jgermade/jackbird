// "Add to my collection" (the owner, 2026-12-17: in someone's music shared with one, "Añadir a una
// lista…" failed, since one's lists hold one's own music's songs only, SH-D8): the songs join one's
// own music as the same stored files (the service's `library/adopt`, editors and up), and a word
// says how many. The engine offers it in place of the list's item (library/menus.rs, `adopt`).

import { $toRaw } from "jq79";
import { t, tn } from "./i18n";
import { library } from "./library";
import { refreshRoot } from "./roots";
import { post } from "./sources/service";
import type { ImportReport } from "./sources/service";

/** Adds songs of a root of someone's music shared with one to one's own music on that server. */
export async function adopt(rootId: string, trackIds: string[]): Promise<void> {
  const root = $toRaw(library).roots.find((one) => one.id === rootId);
  const source = root?.source;
  if (!root || source?.kind !== "library" || source.shelf === undefined || !source.server) return;
  const ids = new Set(trackIds);
  const paths = root.tracks.filter((track) => ids.has(track.id)).map((track) => track.relativePath);
  if (paths.length === 0) return;
  try {
    const report = await source.server.json<ImportReport>("library/adopt", post({ shelf: source.shelf, paths }));
    library.errorMessage = null;
    library.infoMessage = report.added > 0 ? tn("adopt.added", report.added) : t("adopt.there");
    const own = $toRaw(library).roots.find((one) => one.source.kind === "library" && one.source.server === source.server && one.source.shelf === undefined);
    if (own && report.added > 0) void refreshRoot(own.id);
  } catch (error) {
    library.errorMessage = t("adopt.failed", { reason: error instanceof Error ? error.message : String(error) });
  }
}
