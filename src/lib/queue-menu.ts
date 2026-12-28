/**
 * The queue's menu: a new queue, save it as a playlist, clear what comes next or what was played,
 * and the family's shared queue in its place (ROADMAP/2026-12-24/shared-queue.md), from which it
 * goes back to one's own. In the phones' footer while the queue is open (views/deck-keys.html), in
 * the head of the queue's panel on a computer (views/queue-side.html), and in Colibrí's layouts
 * (views/colibri/queue-menu.html).
 */

import { t } from "./i18n";
import { clearPlayed, clearQueue, clearUpcoming, queueEntries } from "./player";
import { openPlaylistDialog } from "./playlists";
import { sharedQueue } from "./shared-queue";

// The menu's glyphs: a blank sheet; the list with a +; the list's last lines crossed out; its first ones;
// the list with two people (as in a song's menu, lib/menus.ts); an arrow back.
const ICONS = {
  new: "M4 1.75h5.5L12.5 4.75v9.5H4zM9.5 1.75v3h3M8.25 7.5v4.5M6 9.75h4.5",
  save: "M2 4h8M2 7.5h8M2 11h5M12 9.5v5M9.5 12h5",
  upcoming: "M2.5 4h11M2.5 8h6M2.5 12h4.5M10 10.5l3.5 3.5M13.5 10.5 10 14",
  played: "M2.5 12h11M2.5 8h6M2.5 4h4.5M10 2l3.5 3.5M13.5 2 10 5.5",
  shared: "M2.5 4h7M2.5 8h5M2.5 12h4M11.5 9.5a1.25 1.25 0 1 0 0-.01M9 14c.3-1.5 1.2-2.25 2.5-2.25S13.7 12.5 14 14",
  mine: "M13 8H3M7 4 3 8l4 4"
};

/** Nothing after the track playing (or nothing playing). */
export function nothingAfter(): boolean {
  const entries = queueEntries.value.data;
  const current = entries.findIndex((entry) => entry.state === "current");
  return current < 0 || current >= entries.length - 1;
}

/** Nothing before the track playing. */
export function nothingBefore(): boolean {
  return queueEntries.value.data.findIndex((entry) => entry.state === "current") <= 0;
}

/**
 * The menu's items, as they stand now. `shares`: the panel it is in can show the shared queue
 * (offered where the page works through a server); showing it, the way back is all there is.
 */
export function queueMenu(shares = true) {
  if (shares && sharedQueue.here && sharedQueue.tab === "shared") return [{ id: "mine", label: t("sharedQueue.backToMine"), icon: ICONS.mine }];
  const empty = queueEntries.value.data.length === 0;
  return [
    // A new queue and saving this one, side by side.
    { id: "new", label: t("queue.new"), disabled: empty, group: "queue", icon: ICONS.new },
    { id: "save", label: t("queue.saveAsPlaylist"), disabled: empty, group: "queue", icon: ICONS.save },
    { id: "upcoming", label: t("queue.clearUpcoming"), disabled: nothingAfter(), rule: true, icon: ICONS.upcoming },
    { id: "played", label: t("queue.clearPlayed"), disabled: nothingBefore(), icon: ICONS.played },
    ...(shares && sharedQueue.here ? [{ id: "shared", label: t("sharedQueue.title"), rule: true, icon: ICONS.shared }] : [])
  ];
}

/** An item of it chosen. */
export function onQueueMenu(id: string): void {
  if (id === "save") openPlaylistDialog({ mode: "queue" });
  else if (id === "upcoming") clearUpcoming();
  else if (id === "played") clearPlayed();
  else if (id === "new") clearQueue();
  else if (id === "shared" || id === "mine") sharedQueue.tab = id;
}
