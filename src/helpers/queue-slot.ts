/**
 * Where songs dropped on the queue land (the owner, 2026-12-19: "sí, haz lo de elegir dónde va en
 * la cola"): among the ones queued on purpose, the gap nearest the pointer. The queued rows are
 * `count` rows of `rowHeight` from `top` (pixels, as the pointer's `y`); the slot is how many of them
 * go before the dropped songs: 0, before the first (right after the one playing), to `count`, after
 * the last (before the suggested ones, which the songs never go among). `line` is where it shows.
 */

export interface QueueSlot {
  slot: number;
  line: number;
}

export function queueSlot(y: number, top: number, rowHeight: number, count: number): QueueSlot {
  const rows = Math.max(0, Math.floor(count));
  const slot = rowHeight > 0 ? Math.min(rows, Math.max(0, Math.round((y - top) / rowHeight))) : rows;
  return { slot, line: top + slot * Math.max(0, rowHeight) };
}
