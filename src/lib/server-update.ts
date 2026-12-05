// Updating the server spoken to now from the app (owners; Preferences, Server): its version, the
// latest release's, whether it can update itself, and the update, then waiting for it to answer
// with the new version. The service's side is crates/service/src/update.rs. See
// RECORD/2026-11-03.deck-design-system.WIP.md (2026-11-19, updating the server from the app).
// The engine's (P5, step 3: crates/ui-engine/src/library/server.rs), which asks the server's
// version again every two seconds, for three minutes at most.

import { $reactive } from "jq79";
import { followServerView, tellServer } from "./server-parts";
import type { UpdateWay } from "./ui-engine/library-wire";
import { say } from "./ui-engine/index";

export type { UpdateWay };

export const serverUpdate = $reactive({
  loaded: false,
  version: "",
  /** The latest release's version (empty while not known). */
  latest: "",
  newer: false,
  can: "" as UpdateWay | "",
  error: "",
  busy: false,
  /** The version it was just updated to. */
  done: ""
});

followServerView(({ update: view }) => {
  Object.assign(serverUpdate, view, { can: view.can ?? "", error: view.error ? say(view.error) : "" });
});

/** Asks the server what it runs and what it could run. */
export const loadServerUpdate = (): void => tellServer({ type: "loadUpdate" });

/** Updates the server, then waits for it to answer again with the new version. */
export const updateServer = (): void => tellServer({ type: "update" });
