/**
 * The queue's menu: a new queue, save it as a playlist, clear what comes next or what was played.
 * In the phones' footer while the queue is open (views/deck-keys.html) and in the head of the
 * queue's panel on a computer (views/queue-side.html).
 */

import { t } from "./i18n";
import { clearPlayed, clearQueue, clearUpcoming, queueEntries } from "./player";
import { openPlaylistDialog } from "./playlists";

// The menu's glyphs: a blank sheet; the list with a +; the list's last lines crossed out; its first ones.
const ICONS = {
  new: "M4 1.75h5.5L12.5 4.75v9.5H4zM9.5 1.75v3h3M8.25 7.5v4.5M6 9.75h4.5",
  save: "M2 4h8M2 7.5h8M2 11h5M12 9.5v5M9.5 12h5",
  upcoming: "M2.5 4h11M2.5 8h6M2.5 12h4.5M10 10.5l3.5 3.5M13.5 10.5 10 14",
  played: "M2.5 12h11M2.5 8h6M2.5 4h4.5M10 2l3.5 3.5M13.5 2 10 5.5"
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

/** The menu's items, as they stand now. */
export function queueMenu() {
  const empty = queueEntries.value.data.length === 0;
  return [
    // A new queue and saving this one, side by side.
    { id: "new", label: t("queue.new"), disabled: empty, group: "queue", icon: ICONS.new },
    { id: "save", label: t("queue.saveAsPlaylist"), disabled: empty, group: "queue", icon: ICONS.save },
    { id: "upcoming", label: t("queue.clearUpcoming"), disabled: nothingAfter(), rule: true, icon: ICONS.upcoming },
    { id: "played", label: t("queue.clearPlayed"), disabled: nothingBefore(), icon: ICONS.played }
  ];
}

/** An item of it chosen. */
export function onQueueMenu(id: string): void {
  if (id === "save") openPlaylistDialog({ mode: "queue" });
  else if (id === "upcoming") clearUpcoming();
  else if (id === "played") clearPlayed();
  else if (id === "new") clearQueue();
}
