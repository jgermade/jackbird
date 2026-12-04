// The session: the open roots (with their open folders and current row) and
// the active one, kept in IndexedDB (rootSessionStore.ts) so that a reload
// reopens them where they were. What to keep, and when, is the engine's
// (library/session.rs, RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, P2,
// step 6); reading it back and reopening each folder is this page's.

import { $toRaw } from "jq79";
import { knownView, parseSessionTabs, sessionTabsOf, type SessionTab } from "../helpers/session";
import { account, followServer } from "./account";
import { importing } from "./importing";
import { library } from "./library";
import { loadRootSession, saveRootSession } from "./rootSessionStore";
import { hydrateRoot } from "./roots";
import { restoreSource } from "./sources";
import { currentServer } from "./sources/service";
import { dispatch, flushNow, onKeep } from "./ui-engine/library";
import { STORAGE_KEYS, readStored, writeStored } from "./storage";

/**
 * The tabs the last session left open, known at once on start (the session itself is read from
 * IndexedDB, and each folder asked again, which takes a while): while they come back, the stage
 * says so (views/workspace.html), not that there is no music; with none, the welcome shows at once.
 */
export const lastTabs: readonly SessionTab[] = parseSessionTabs(readStored(STORAGE_KEYS.sessionTabs));

/**
 * Reopens the roots saved last time that still have permission, in their
 * order, then makes the saved active one active again (else the first
 * reopened), and, through the service, the folders it has open that the
 * session did not keep. A session that cannot be read leaves a clean start.
 * Restoring is over when it returns.
 */
export async function restoreSession(): Promise<void> {
  let activeSaved: string | null = null;
  try {
    const session = await loadRootSession();
    const paths = new Set<string>();

    for (const saved of session.roots) {
      const source = await restoreSource(saved.handle).catch(() => null);
      if (!source) {
        continue;
      }
      await hydrateRoot(source, {
        rootId: saved.id,
        // One's own music on a server is named as it is now ("My music"), not as it was kept.
        rootLabel: source.kind === "library" && source.shelf === undefined ? undefined : saved.label,
        groupingMode: saved.groupingMode,
        setActive: false,
        expandedAlbums: saved.expandedAlbums ?? [],
        activeRowKey: saved.activeRowKey ?? null,
        view: knownView(saved.view)
      });
      if (typeof saved.handle === "string") paths.add(saved.handle);
    }

    // With the service's people (S3), the folders it has open that this session did not keep: an
    // owner opened them for everyone.
    if (account.active) {
      const { serviceRoots } = await import("./sources/service");
      for (const source of await serviceRoots().catch(() => [])) {
        if (typeof source.saved === "string" && !paths.has(source.saved)) {
          await hydrateRoot(source, { setActive: false });
        }
      }
    }

    importing.available = $toRaw(library).roots.some((root) => root.source.kind === "library" && root.source.server === currentServer());
    // The music shared with one (SH-D6), offered among what can be added.
    if (account.active) void (await import("./adding")).loadShared();

    // The root saved in front comes back there, else the first with songs (library/session.rs).
    activeSaved = session.activeRootId;
  } catch {
    // Nothing to reopen: start clean.
  } finally {
    // From now on the engine says what to keep (`keepSessionSaved`).
    await dispatch({ type: "restored", active: activeSaved });
    flushNow();
    library.restoring = false;
  }
}

/**
 * Keeps the account on the server of the root in front (E6b-D11): when another root comes to the
 * front, the account, people and the family library's features follow its server, and the
 * favourites are read there. Start it once the session is restored.
 */
export function followActiveRoot(): void {
  const follow = (): void => {
    const root = $toRaw(library).roots.find((one) => one.id === $toRaw(library).activeRootId);
    if (!root) return;
    const before = currentServer();
    void followServer(root.source.server).then(async () => {
      if (currentServer() === before) return;
      importing.available = $toRaw(library).roots.some((one) => one.source.kind === "library" && one.source.server === currentServer());
      await (await import("./mine")).loadFavourites();
    });
  };
  library.$on("activeRootId", follow);
  // The root restored in front was made active before this listened: on a phone (no home server)
  // the account would stay on none, and the server's features (its foot in Folders) unasked.
  follow();
}

/**
 * Saves the session the engine says to keep (library/session.rs: once restored, whenever the open
 * roots, their view, open folders or current row, or the active one change; a folder read only is
 * not kept), with each root's handle: in IndexedDB, and its tabs where the next start reads them at
 * once.
 */
export function keepSessionSaved(): void {
  onKeep((session) => {
    writeStored(STORAGE_KEYS.sessionTabs, JSON.stringify(sessionTabsOf(session)));
    saveRootSession(session).catch(() => undefined);
  });
}
