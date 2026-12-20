// "Add to my collection" (the owner, 2026-12-17: in someone's music shared with one, "Añadir a una
// lista…" failed, since one's lists hold one's own music's songs only, SH-D8): the songs join one's
// own music as the same stored files (the service's `library/adopt`, editors and up), and a word
// says how many. The engine offers it in place of the list's item (library/menus.rs, `adopt`).
// In a folder of a server's machine (the owner, 2026-12-20: "las canciones de las carpetas
// compartidas también deberían poder añadirse a la colección de cada uno"), beside it: each song
// copied by the server into one's own music there (`library/copy-in`), at the same place, its tags
// as the file holds them.

import { $toRaw } from "jq79";
import { t, tn } from "./i18n";
import { library } from "./library";
import { refreshRoot } from "./roots";
import { post } from "./sources/service";
import type { ImportReport } from "./sources/service";
import type { RootWorkspace } from "../types";

/** Adds songs of a root of someone's music shared with one to one's own music on that server. */
export async function adopt(rootId: string, trackIds: string[]): Promise<void> {
  const root = $toRaw(library).roots.find((one) => one.id === rootId);
  const source = root?.source;
  const served = source?.kind === "service" && source.serverRoot !== undefined;
  if (!root || !source?.server || !(served || (source.kind === "library" && source.shelf !== undefined))) return;
  const ids = new Set(trackIds);
  const paths = root.tracks.filter((track) => ids.has(track.id)).map((track) => track.relativePath);
  if (paths.length === 0) return;
  try {
    const report = served ? await copyIn(source.server, source.serverRoot ?? "", paths) : await source.server.json<ImportReport>("library/adopt", post({ shelf: source.shelf, paths }));
    library.errorMessage = null;
    library.infoMessage = report.added > 0 ? tn("adopt.added", report.added) : t("adopt.there");
    const own = $toRaw(library).roots.find((one) => one.source.kind === "library" && one.source.server === source.server && one.source.shelf === undefined);
    if (own && report.added > 0) void refreshRoot(own.id);
  } catch (error) {
    library.errorMessage = t("adopt.failed", { reason: error instanceof Error ? error.message : String(error) });
  }
}

/** Songs of a folder of a server's machine copied by the server into one's own music, one at a time. */
async function copyIn(server: NonNullable<RootWorkspace["source"]["server"]>, root: string, paths: string[]): Promise<ImportReport> {
  const report: ImportReport = { added: 0, existing: 0, suggested: 0, unreadable: [] };
  for (const path of paths) {
    const answer = await server.json<{ result: string; why?: string }>("library/copy-in", post({ root, path, to: path }));
    if (answer.result === "added" || answer.result === "suggested") report.added += 1;
    else if (answer.result === "existing") report.existing += 1;
    else report.unreadable.push([path, answer.why ?? ""]);
  }
  return report;
}
