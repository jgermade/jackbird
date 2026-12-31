// The rows' menus (the ⋮ key): a track's, a folder's (or a view's group's), a playlist's, a
// playlist entry's, an album's and a list's card in Details, and Details' own. The engine makes
// their items and does the one chosen (crates/ui-engine/src/library/menus.rs, P3's step 8); this
// page gives each its glyph and row, tells the engine what only it knows (whether an iPod can take
// the songs; whether the family's shared queue takes them; one's role is the engine's account),
// and does what the engine asks of it (`menuAct`): a pane in view, the iPod's dialogs, the picture
// dialog, songs added to the shared queue.
// See RECORD/2026-11-04.github-actions-workflows.WIP.md (22:00 and 23:32, W4) and
// RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md.

import { $toRaw } from "jq79";
import { adopt } from "./adopting";
import { editArtistPicture } from "./artists";
import { tellIpods } from "./dropping";
import { chosenIpod } from "./copying";
import { askRemove, askSend, canRemoveInBrowser, sendTargets } from "./ipod";
import { library } from "./library";
import { Opaque } from "./opaque";
import { addToShared, mayAddToShared } from "./shared-queue";
import { ui } from "./ui";
import { say } from "./ui-engine";
import { act, menu, onMenuAct } from "./ui-engine/library";
import type { MenuAct, MenuFor } from "./ui-engine/library-wire";
import { activeRoot } from "./workspace";

export type { MenuFor };

/** An item of a menu, as the theme's `Menu` takes it: its glyph, and the row it shares (`group`). */
export type MenuItem = { id: string; label: string; danger?: boolean; rule?: boolean; icon?: string; group?: string; disabled?: boolean };

/** The items' glyphs: SVG paths in a 16-unit box, drawn as strokes by the theme's `Menu`. */
const ICONS: Record<string, string> = {
  play: "M5 3v10l8-5z",
  next: "M2.5 4h7M2.5 8h7M2.5 12h4M10.5 9.5l3.5 2.25-3.5 2.25z",
  queue: "M2.5 4h11M2.5 8h11M2.5 12h6M12.25 10v4.5M10 12.25h4.5",
  playlist: "M6 12.5V3.5l6-1.5v3M4.5 14a1.5 1.5 0 1 0 0-3 1.5 1.5 0 0 0 0 3M12.5 9v5M10 11.5h5",
  album: "M8 1.75a6.25 6.25 0 1 0 0 12.5 6.25 6.25 0 0 0 0-12.5zM8 7a1 1 0 1 0 0 2 1 1 0 0 0 0-2z",
  artist: "M8 2.75a2.5 2.5 0 1 0 0 5 2.5 2.5 0 0 0 0-5zM3 14c.6-2.6 2.6-4 5-4s4.4 1.4 5 4",
  /** "Start radio" (2c): a mast and its waves. */
  radio: "M8 8v6M8 8a.75.75 0 1 0 0-.01M5.5 5.5a3.5 3.5 0 0 0 0 5M10.5 5.5a3.5 3.5 0 0 1 0 5M3.25 3.25a6.5 6.5 0 0 0 0 9.5M12.75 3.25a6.5 6.5 0 0 1 0 9.5",
  /** "More like this" (RECORD/2026-12-15.song-classification.WIP.md, 2b): ≈, alike. */
  alike: "M2.5 6.25c1.75-1.75 3.75-1.75 5.5 0s3.75 1.75 5.5 0M2.5 10.25c1.75-1.75 3.75-1.75 5.5 0s3.75 1.75 5.5 0",
  show: "M1.75 4.25v8.5h12.5v-7H7.5L6 4.25z",
  favourite: "M8 2l1.8 3.8 4.2.5-3.1 2.9.8 4.1L8 11.3l-3.7 2 .8-4.1L2 6.3l4.2-.5z",
  edit: "M9.6 2.9 13.1 6.4 5.85 13.65H2.35v-3.5L9.6 2.9zM8.35 4.15l3.5 3.5",
  info: "M8 1.75a6.25 6.25 0 1 0 0 12.5 6.25 6.25 0 0 0 0-12.5zM8 7.25v4M8 4.75v.01",
  rename: "M2.5 5.5h7v5h-7zM12 3v10M10.5 3h3M10.5 13h3",
  renameList: "M2.5 5.5h7v5h-7zM12 3v10M10.5 3h3M10.5 13h3",
  export: "M8 2v8M5 7l3 3 3-3M2.75 10.5v3h10.5v-3",
  remove: "M2.5 4.5h11M6 4.5V2.75h4V4.5M4 4.5l.75 9h6.5l.75-9",
  details: "M3.5 1.75h9v12.5h-9zM5.75 5.25h4.5M5.75 8h4.5M5.75 10.75h3",
  delete: "M2.5 4.5h11M6 4.5V2.75h4V4.5M4 4.5l.75 9h6.5l.75-9",
  deleteSmart: "M2.5 4.5h11M6 4.5V2.75h4V4.5M4 4.5l.75 9h6.5l.75-9",
  up: "M8 13V3M4 7l4-4 4 4",
  down: "M8 3v10M4 9l4 4 4-4",
  out: "M2.5 4h11M2.5 8h11M2.5 12h5M10 12.25h4.5",
  copyTo: "M5.5 5.5h8v8h-8zM10.5 5.5v-3h-8v8h3",
  adopt: "M2.75 3.5h4l1.5 1.5h5v7.5H2.75zM8 7v4M6 9h4",
  removeFromIpod: "M2.5 4.5h11M6 4.5V2.75h4V4.5M4 4.5l.75 9h6.5l.75-9",
  /** "Add to the shared queue" (ROADMAP/2026-12-24/shared-queue.md): the queue's lines, and two people. */
  sharedQueue: "M2.5 4h7M2.5 8h5M2.5 12h4M11.5 9.5a1.25 1.25 0 1 0 0-.01M9 14c.3-1.5 1.2-2.25 2.5-2.25S13.7 12.5 14 14"
};

/** Pairs that share a row, side by side. */
const GROUPS: Record<string, string> = { next: "queue", queue: "queue", album: "go", artist: "go", info: "file", edit: "file", rename: "change", remove: "change", up: "move", down: "move" };

/**
 * A menu opened (the theme's `Menu` says so before it draws its items): the engine makes them for
 * `target` (a family song's favourite is the engine's: its root's own playlists).
 */
export function openMenu(target: MenuFor): void {
  // Nothing of the menu before shows meanwhile (the desktop app's engine answers a moment later).
  menu.items = new Opaque([]);
  act({ type: "openMenu", target, facts: { sendToIpod: sendTargets(activeRoot.value.data).length > 0, removeFromIpod: canRemoveInBrowser(activeRoot.value.data), sharedQueue: mayAddToShared() } });
}

/** The items of the menu open, with their glyphs and rows. */
export function menuItems(): MenuItem[] {
  return menu.items.data.map((item) => ({
    id: item.id,
    label: say(item.label),
    danger: item.danger,
    rule: item.rule,
    disabled: item.disabled,
    icon: ICONS[item.id],
    group: GROUPS[item.id]
  }));
}

/** An item chosen: the engine does it, or asks this page to (below). */
export function chooseMenu(id: string): void {
  act({ type: "chooseMenu", id });
}

/** What a menu's item asks of the interface. */
function onAct(asked: MenuAct): void {
  switch (asked.type) {
    case "pane":
      ui.pane = asked.pane;
      break;
    case "revealed":
      // The engine opened the rows above it: the library comes into view and scrolls to it.
      ui.pane = "library";
      ui.revealed += 1;
      break;
    case "copyAsked":
      // Whether an iPod can be written is known once it is looked for.
      void tellIpods();
      break;
    case "adopt":
      void adopt(asked.root, asked.tracks);
      break;
    case "sendToIpod": {
      // "Copy to…" answered with an iPod.
      const to = chosenIpod();
      if (to) void askSend(asked.root, asked.tracks, to);
      break;
    }
    case "removeFromIpod":
      askRemove(asked.root, asked.tracks);
      break;
    case "sharedQueue":
      void addToShared(asked.root, asked.tracks);
      break;
    case "artistPicture": {
      const root = $toRaw(library).activeRootId;
      if (root) void editArtistPicture(root, asked.artist);
      break;
    }
  }
}

onMenuAct(onAct);
