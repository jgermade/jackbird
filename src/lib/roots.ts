// Actions on the open folders ("roots"): open, restore and resync one
// (hydrateRoot), choose one, close one, and show a track in it. Since P2
// (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, step 2) the engine reads
// and keeps the roots (lib/ui-engine/library.ts): these are its intents, said
// as the views and modules have always called them, and the `library` store is
// its mirror.

import { $toRaw } from "jq79";
import type { SampleList } from "../helpers/samples";
import { collectFolderPaths } from "../helpers/tracks";
import type { GroupingMode, LibraryView, RootSource, RootWorkspace, Track } from "../types";
import { withCovers } from "./covers";
import { t } from "./i18n";
import { library } from "./library";
import { dropFromQueue } from "./player";
import { forgetRecent, rememberClosed } from "./recent";
import { pickSource } from "./sources";
import type { ServiceClient } from "./sources/service";
import { activate, addRoot, beforeChange, dispatch, recordChanges } from "./ui-engine/library";

/**
 * Replaces the roots with `update(current)`, as a setState updater would; what it changed in their
 * tracks, records and playlists is told to the engine, which keeps them (P2).
 */
export function updateRoots(update: (roots: RootWorkspace[]) => RootWorkspace[]): void {
  beforeChange();
  const before = $toRaw(library).roots;
  const after = update(before);
  library.roots = after;
  recordChanges(before, after);
}

/**
 * What an iPod's root keeps on its shelf when `next` replaces its source: the tracks it showed when
 * `next` is its other library, else the shelf it had.
 */
function shelvedOn(root: RootWorkspace, next: RootSource): Track[] | undefined {
  const was = root.source.ipod?.library;
  return was && next.ipod && next.ipod.library !== was ? root.tracks : root.shelved;
}

/**
 * Opens a folder in the library, or reads one already open again from its (new) source: what
 * `.meta/` remembers is shown when this resolves; the folder is walked and its new and changed
 * files read in the background, by the engine.
 */
export async function hydrateRoot(
  given: RootSource,
  options: {
    rootId?: string;
    rootLabel?: string;
    groupingMode?: GroupingMode;
    setActive?: boolean;
    /** Where a reopened root was: its open folders and its current row. */
    expandedAlbums?: string[];
    activeRowKey?: string | null;
    view?: LibraryView;
  }
): Promise<void> {
  // Open again: no longer offered among the folders closed lately.
  forgetRecent(given.saved);
  // Its tags with their covers by reference, each picture kept once (lib/covers.ts).
  const source = withCovers(given);
  const roots = $toRaw(library).roots;
  const rootId = options.rootId ?? `${Date.now()}-${Math.random().toString(36).slice(2, 10)}`;
  const open = roots.find((root) => root.id === rootId);
  const label = options.rootLabel ?? (source.vfs.name || t("roots.fallbackName", { number: roots.length + 1 }));
  if (open) {
    // An iPod's other library now shown: the tracks of the one left kept on the shelf (W7).
    const shelved = shelvedOn(open, source);
    library.roots = roots.map((root) => (root.id === rootId ? { ...root, shelved } : root));
  }
  if (options.setActive !== false) library.activeRootId = rootId;
  await addRoot(rootId, source, {
    label,
    groupingMode: options.groupingMode ?? open?.groupingMode ?? "wizard",
    view: options.view,
    expandedAlbums: options.expandedAlbums,
    activeRowKey: options.activeRowKey,
    activate: options.setActive !== false
  });
}

/** Asks for a folder and opens it: one of this device, or of `server`'s machine (E6b-D11). */
export async function openFolder(server?: ServiceClient, options: { ipod?: boolean; device?: boolean } = {}): Promise<void> {
  library.loading = true;
  library.errorMessage = null;
  library.infoMessage = null;

  try {
    const source = await pickSource(server, options);
    if (source?.ipod) {
      // An iPod in a browser (lib/sources/ipod-web.ts): by album, as the desktop app opens one.
      // On the library last shown for it (W7).
      const { preferredLibrary } = await import("./ipod-info");
      await hydrateRoot(await preferredLibrary(source), { groupingMode: "wizard" });
      library.infoMessage = t("ipod.openedWeb");
    } else if (source) {
      await hydrateRoot(source, {});
      // A folder the browser can only read (lib/sources/picked.ts): said once it is open.
      if (source.readOnly) library.infoMessage = t("message.readOnlyOpened");
    }
  } catch (error) {
    // The dialog closed with no folder chosen (the browser's picker rejects with AbortError): nothing to say.
    if (error instanceof DOMException && error.name === "AbortError") return;
    library.errorMessage = error instanceof Error ? error.message : t("message.scanFailed");
  } finally {
    library.loading = false;
  }
}

/** Opens the demo's sample music (lib/sources/samples.ts) as a folder. */
export async function openSamples(list: SampleList): Promise<void> {
  library.loading = true;
  library.errorMessage = null;
  library.infoMessage = null;
  try {
    const { openSampleSource } = await import("./sources/samples");
    // One id wherever it is opened: the landing page's two frames name its tracks alike (lib/mirror.ts).
    // On Folders, as the landing page's demo shows them (its phone follows the playing row), not the
    // "Albums by artist" new sources open on: four songs in one folder (2026-11-19).
    await hydrateRoot(await openSampleSource(list), { rootId: "samples", view: "files" });
  } catch (error) {
    library.errorMessage = error instanceof Error ? error.message : t("message.scanFailed");
  } finally {
    library.loading = false;
  }
}

/** Makes a root the active one, and reads it again if its files changed on disk. */
export function selectRoot(rootId: string): void {
  library.activeRootId = rootId;
  library.infoMessage = null;
  library.errorMessage = null;
  void dispatch({ type: "selectRoot", root: rootId });
}

/** Reads a root again if its files changed (songs added to the library, say). */
export function refreshRoot(rootId: string): Promise<void> {
  return dispatch({ type: "refreshRoot", root: rootId });
}

/**
 * Scans a root again, whatever changed: walks its folder and reads the tags of new and changed
 * files (the library's rescan key). Nothing while it is still being read.
 */
export async function rescanRoot(rootId: string): Promise<void> {
  const root = $toRaw(library).roots.find((item) => item.id === rootId);
  if (!root || root.loadingMetadata) return;
  library.errorMessage = null;
  library.infoMessage = null;
  await dispatch({ type: "rescanRoot", root: rootId });
}

/**
 * Closes a root, and its neighbour becomes active. Its tracks leave the
 * queue; if the one playing was one of them, the next one left plays.
 */
export function closeRoot(rootId: string): void {
  const { roots, activeRootId } = $toRaw(library);
  const index = roots.findIndex((root) => root.id === rootId);
  if (index === -1) {
    return;
  }

  dropFromQueue((item) => item.rootId === rootId);
  // Offered again in "Open"'s Folder tab; not a folder read only, which cannot be reopened.
  if (!roots[index].source.readOnly) rememberClosed({ label: roots[index].label, saved: roots[index].source.saved });

  // The engine closes it (its source released) and brings the same neighbour forward; the store
  // shows it at once.
  activate(activeRootId);
  void dispatch({ type: "closeRoot", root: rootId });
  const nextRoots = roots.filter((root) => root.id !== rootId);
  library.roots = nextRoots;
  if (activeRootId === rootId) {
    library.activeRootId = (nextRoots[index] ?? nextRoots[index - 1] ?? null)?.id ?? null;
  }
}

/**
 * Opens a track's root at that track: its folders open in the tree and it
 * becomes the current row, so the album sheet shows its folder. The
 * selection stays as it is.
 */
export function showInLibrary(rootId: string, trackId: string): void {
  library.activeRootId = rootId;
  activate(rootId);
  updateRoots((roots) =>
    roots.map((root) => {
      const track = root.id === rootId ? root.tracks.find((item) => item.id === trackId) : undefined;
      if (!track) {
        return root;
      }
      return {
        ...root,
        expandedAlbums: [...new Set([...root.expandedAlbums, ...collectFolderPaths([track])])],
        activeRowKey: `track:${track.id}`
      };
    })
  );
}
