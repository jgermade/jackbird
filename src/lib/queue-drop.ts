/**
 * Songs dragged to the queue (the owner, 2026-12-17: "haz que se puedan arrastrar pistas desde
 * biblioteca/detalles"): a row of the library, a track or an album of Details is picked up with
 * what it stands for (a menu's target), and dropped on the queue it goes to its end, as its menu's
 * "Add to queue" would (a selected track: the selection; the engine's `dropOnQueue`).
 *
 * What is dragged stays here, not in the drag's data (a page cannot read that until the drop);
 * the data carries only a type of ours, so the queue knows a drop is for it and files dropped
 * from outside are not.
 */

import { act } from "./ui-engine/library";
import type { MenuFor } from "./ui-engine/library-wire";

const TYPE = "application/x-jackbird-songs";

let dragged: MenuFor | null = null;

/** A drag starts on something that stands for songs. */
export function dragSongs(event: DragEvent, target: MenuFor): void {
  if (!event.dataTransfer) return;
  dragged = target;
  event.dataTransfer.effectAllowed = "copy";
  event.dataTransfer.setData(TYPE, "1");
  window.addEventListener("dragend", () => (dragged = null), { once: true });
}

/** Whether what is dragged over is songs of ours (then the drop is taken). */
export function carriesSongs(event: DragEvent): boolean {
  return !!dragged && !!event.dataTransfer?.types.includes(TYPE);
}

/** Dropped on the queue: the songs go to its end. Whether it took them. */
export function dropSongs(event: DragEvent): boolean {
  if (!carriesSongs(event) || !dragged) return false;
  event.preventDefault();
  act({ type: "dropOnQueue", target: dragged });
  dragged = null;
  return true;
}
