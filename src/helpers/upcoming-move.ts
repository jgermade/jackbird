/**
 * Where a song of the queue's upcoming part goes when moved (dragged, or nudged with Alt and an
 * arrow): the songs queued on purpose come first, then the suggested ones. The owner, 2026-12-20:
 * "haría que las sugeridas no se puedan reordenar, pero sí permitiría que se muevan a siguientes;
 * si se arrastra y termina en sugeridas, se cancela la inclusión". A queued song goes where it is
 * taken; a suggested one only up among the queued ones (up to right after the last of them), then
 * queued itself; left among the suggested, nothing changes (`null`). Places are indices in the
 * upcoming list, `to` where it is once moved.
 */

export interface UpcomingMove {
  to: number;
  queued?: true;
}

const suggested = (entry: { state: string } | undefined): boolean => entry?.state === "suggested";

/** How many come before the first suggested song: the queued ones. */
const queuedCount = (list: readonly { state: string }[]): number => {
  const at = list.findIndex(suggested);
  return at < 0 ? list.length : at;
};

export function upcomingMove(list: readonly { state: string }[], from: number, to: number): UpcomingMove | null {
  if (from < 0 || from >= list.length || to < 0 || to >= list.length) return null;
  if (!suggested(list[from])) return to === from ? null : { to };
  return to <= queuedCount(list) ? { to, queued: true } : null;
}

/** Alt with Up (`by` -1) or Down (1): a queued song a place up or down; a suggested one up only, to right after the queued ones. */
export function upcomingNudge(list: readonly { state: string }[], at: number, by: -1 | 1): UpcomingMove | null {
  if (!suggested(list[at])) return upcomingMove(list, at, at + by);
  return by < 0 ? upcomingMove(list, at, queuedCount(list)) : null;
}
