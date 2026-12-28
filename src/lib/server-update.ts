// Updating the server spoken to now from the app (owners; Preferences, Server): its version, the
// latest release's, whether it can update itself, and the update, then waiting for it to answer
// with the new version. The service's side is crates/service/src/update.rs. See
// RECORD/2026-11-03.deck-design-system.WIP.md (2026-11-19, updating the server from the app).
// The engine's (P5, step 3: crates/ui-engine/src/library/server.rs), which asks the server's
// version again every two seconds, for three minutes at most since it last said it was at it.

import { $reactive } from "jq79";
import { account, can } from "./account";
import { t } from "./i18n";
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

/** How often a page left open asks again whether there is a newer release. */
const ASK_EVERY = 6 * 3600 * 1000;

const mayUpdate = (): boolean => account.active && !!account.me && can("owner");

// An owner is told of a newer release where the preferences are opened: asked as they come in, and
// now and then after (the server asks GitHub once an hour at most).
account.$effect(() => {
  if (mayUpdate()) loadServerUpdate();
});
if (typeof window !== "undefined") {
  window.setInterval(() => {
    if (mayUpdate() && !serverUpdate.busy) loadServerUpdate();
  }, ASK_EVERY);
}

/** Whether the server spoken to is behind the latest release, and the one here may see to it. */
export const serverBehind = (): boolean => mayUpdate() && serverUpdate.newer && !serverUpdate.busy;

/** What the preferences' key is called: with the news, when there is some. */
export function preferencesLabel(key: "preferences.open" | "preferences.title" = "preferences.title"): string {
  return serverBehind() ? `${t(key)}. ${t("server.updateNotice")}` : t(key);
}
