// Whom one shares one's own music with, on the server in front (SH-D3, RECORD/2026-08-11.
// musikmatch-rust-migration.WIP.md, 2026-11-13 03:33): everyone (newcomers included), or the people
// one picks. Each change is saved at once, and put back if refused: the engine's (P5, step 3,
// crates/ui-engine/src/library/server.rs). The view is the "Share my music" part of
// views/preferences-dialog.html.

import { $reactive } from "jq79";
import { followServerView, tellServer } from "./server-parts";
import { say } from "./ui-engine/index";

export const sharing = $reactive({
  loaded: false,
  everyone: false,
  /** The people chosen, when not everyone. */
  people: [] as number[],
  /** Everyone else on the server, to choose from. */
  candidates: [] as { id: number; name: string }[],
  busy: false,
  error: ""
});

followServerView(({ sharing: view }) => {
  Object.assign(sharing, view, { error: view.error ? say(view.error) : "" });
});

/** Reads whom one's music is shared with. */
export const loadSharing = (): void => tellServer({ type: "loadSharing" });

/** Shares with everyone, or (off) with the people chosen. */
export const shareWithEveryone = (on: boolean): void => tellServer({ type: "shareWithEveryone", on });

/** Shares with one person more, or one less. */
export const shareWith = (person: number, on: boolean): void => tellServer({ type: "shareWith", person, on });
