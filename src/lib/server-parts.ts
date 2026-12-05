// The server's own parts, as the engine keeps them (P5, step 3: crates/ui-engine/src/library/
// server.rs): whom one shares one's music with (lib/sharing.ts), what it takes there
// (lib/usage.ts) and the server's update (lib/server-update.ts). Each store is filled from the
// engine's `server` patches; the three modules' functions are its acts.

import { act, onServer } from "./ui-engine/library";
import type { ServerAct, ServerView } from "./ui-engine/library-wire";

const followers: ((view: ServerView) => void)[] = [];

onServer((view) => {
  for (const follow of followers) follow(view);
});

/** Copies the engine's view into a store, whenever it is sent. */
export function followServerView(follow: (view: ServerView) => void): void {
  followers.push(follow);
}

export const tellServer = (what: ServerAct): void => act({ type: "server", act: what });
