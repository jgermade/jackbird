// What one's own music takes on the server spoken to now, and one's quota (owners and admins set
// it: uploads past it are refused); owners also see the disk's size and room. Shown at the foot of
// a server library, in every view (views/server-foot.html) and in Preferences, Server. The service's
// side is `GET /api/library/usage`. See RECORD/2026-11-03.deck-design-system.WIP.md (2026-11-19, B).
// Asked by the engine (P5, step 3: crates/ui-engine/src/library/server.rs).

import { $reactive } from "jq79";
import { followServerView, tellServer } from "./server-parts";
import type { ServiceClient } from "./sources/service";

export const usage = $reactive({
  loaded: false,
  songs: 0,
  bytes: 0,
  quota: null as number | null,
  disk: null as { total: number; free: number } | null
});

followServerView(({ usage: view }) => {
  Object.assign(usage, view);
});

/** Asks a server (the one spoken to now, unless another is given) what one's music takes. */
export function loadUsage(client?: ServiceClient): void {
  tellServer({ type: "loadUsage", server: client ? client.address : null });
}

/**
 * For what shows one root's usage (views/server-foot.html): asks its server when it shows, and
 * again only when the root or its number of songs changes (an upload, a deletion). Whatever else
 * changes the root (a group opened or closed, the current row) asks nothing: each did, as the foot
 * reads the root whole.
 */
export function usageAsker(): (on: boolean, client: ServiceClient | undefined, rootId: string, songs: number) => void {
  let asked: string | null = null;
  return (on, client, rootId, songs) => {
    const now = on ? JSON.stringify([client?.address ?? null, rootId, songs]) : null;
    if (now === asked) return;
    asked = now;
    if (on) loadUsage(client);
  };
}
