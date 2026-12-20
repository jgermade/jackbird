// With whom each folder open on the server is shared, and how (the owner, 2026-12-20: "elegir con
// quién se comparte cada carpeta y con qué permiso"): for owners, a tab of the server's details
// (views/folder-shares.html). Everyone's access, and someone's own where it differs: none (not
// even seen), listen, or change. The service keeps it and decides (`/api/roots/shares`); a
// listener only listens whatever is chosen. See RECORD/2026-12-15.colibri-theme.WIP.md.

import { $reactive } from "jq79";
import { t } from "./i18n";
import { folderShares, shareFolder, type Access, type SharedFolder } from "./sources/service";

export type { Access, SharedFolder };

export const shares = $reactive({
  list: [] as SharedFolder[],
  loaded: false,
  error: ""
});

const reason = (error: unknown): string => (error instanceof Error ? error.message : String(error));

/** Reads every open folder with its share. */
export async function loadShares(): Promise<void> {
  try {
    shares.list = await folderShares();
    shares.error = "";
  } catch (error) {
    shares.error = t("folders.failed", { reason: reason(error) });
  }
  shares.loaded = true;
}

/** What someone may do in a folder: their own access, else everyone's. */
export const accessOf = (folder: SharedFolder, id: number): Access => folder.share.people[String(id)] ?? folder.share.everyone;

/**
 * Changes a folder's share: everyone's (`id` null) or someone's. Someone given what everyone has
 * keeps no entry of their own; everyone's changed, the others keep theirs.
 */
export async function setAccess(path: string, id: number | null, access: Access): Promise<void> {
  const folder = shares.list.find((one) => one.path === path);
  if (!folder) return;
  const everyone = id === null ? access : folder.share.everyone;
  const people = { ...folder.share.people };
  if (id !== null) people[String(id)] = access;
  for (const [who, theirs] of Object.entries(people)) if (theirs === everyone) delete people[who];
  try {
    await shareFolder(path, { everyone, people });
    shares.error = "";
  } catch (error) {
    shares.error = t("folders.failed", { reason: reason(error) });
  }
  await loadShares();
}
