import type { GroupingMode, LibraryView } from "../types.ts";

/**
 * What the session keeps of one open root: enough to reopen it after a
 * reload, where it was: its open folders and its current row (what the
 * album sheet showed). A session saved before those were kept has neither.
 */
export type SessionRoot<Handle> = {
  id: string;
  label: string;
  handle: Handle;
  groupingMode: GroupingMode;
  expandedAlbums?: string[];
  activeRowKey?: string | null;
  /** How the library listed it; a session saved before views has none (Files). */
  view?: LibraryView;
};

const VIEWS: readonly LibraryView[] = ["files", "playlists", "albumsByArtist", "albums", "compilations"];

/**
 * A saved view as one there is: the Songs view, gone, is now the lists' "All songs"
 * (crates/ui-engine's domain/lists.rs), so it reads as Lists; anything else unknown, or none, as Files.
 */
export function knownView(view: unknown): LibraryView {
  if (view === "songs") return "playlists";
  // Artists, gone (the owner, 2026-12-17): Albums by artist.
  if (view === "artists") return "albumsByArtist";
  return VIEWS.includes(view as LibraryView) ? (view as LibraryView) : "files";
}

/** The open roots, in tab order, and the active one. */
export type Session<Handle> = {
  roots: SessionRoot<Handle>[];
  activeRootId: string | null;
};

const isRecord = (value: unknown): value is Record<string, unknown> => typeof value === "object" && value !== null;

/** What the tab keeps of the view across a reload (`sessionStorage`): the phone's panel and the panes' scroll. */
export type SavedView = {
  panel: "library" | "details";
  treeScroll: number;
  sheetScroll: number;
};

/** The view saved before a reload, from its text; anything missing or wrong reads as the start (the library, at the top). */
export function parseViewState(raw: string | null): SavedView {
  const start: SavedView = { panel: "library", treeScroll: 0, sheetScroll: 0 };
  if (!raw) {
    return start;
  }
  try {
    const parsed: unknown = JSON.parse(raw);
    if (!isRecord(parsed)) {
      return start;
    }
    const scroll = (value: unknown): number => (typeof value === "number" && Number.isFinite(value) && value > 0 ? value : 0);
    return {
      panel: parsed.panel === "details" ? "details" : "library",
      treeScroll: scroll(parsed.treeScroll),
      sheetScroll: scroll(parsed.sheetScroll)
    };
  } catch {
    return start;
  }
}

/**
 * A tab of the last session, as kept where it can be read at once on the next start (localStorage):
 * its id and name, so the app knows before the session is read (IndexedDB) that there is music
 * coming back, and which.
 */
export type SessionTab = { id: string; label: string };

/** The tabs a session holds, in order. */
export function sessionTabsOf(session: Session<unknown>): SessionTab[] {
  return session.roots.map((root) => ({ id: root.id, label: root.label }));
}

/** The tabs kept as text; none when there is nothing, or it cannot be read. */
export function parseSessionTabs(text: string | null): SessionTab[] {
  if (!text) return [];
  try {
    const parsed: unknown = JSON.parse(text);
    if (!Array.isArray(parsed)) return [];
    return parsed.flatMap((item: unknown) => {
      const tab = item as Partial<SessionTab> | null;
      return tab && typeof tab.id === "string" && typeof tab.label === "string" ? [{ id: tab.id, label: tab.label }] : [];
    });
  } catch {
    return [];
  }
}
