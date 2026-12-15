// Details' albums drawn a window at a time (RECORD/2026-11-03.deck-design-system.WIP.md, 2026-12-15
// 14:20 UTC): the albums near the view drawn, the others an empty box as tall as the album would be,
// so the pane scrolls as far. An album's songs are rows of one height (helpers/density.ts), so its
// height is mostly known from how many it has in each disc; its head (a title on one line or two, a
// year or not) is not, so an album drawn once is measured and kept by its height from then on.

/** What an album's height is made of, in pixels: its card with no disc, each disc's head, a song's row; and the least a card is (its cover's). */
export type CardSizes = { card: number; disc: number; row: number; least: number };

/** An album's height: as measured, else from its discs' song counts. */
export function albumHeight(discs: readonly number[], sizes: CardSizes, measured?: number): number {
  if (measured !== undefined) return measured;
  const own = discs.reduce((sum, songs) => sum + sizes.disc + songs * sizes.row, sizes.card);
  return Math.max(sizes.least, own);
}

/** Where each album's box starts, the first at 0: each one's height and the gap after it. */
export function albumTops(heights: readonly number[], gap: number): number[] {
  const tops: number[] = [];
  let at = 0;
  for (const height of heights) {
    tops.push(at);
    at += height + gap;
  }
  return tops;
}

/** The albums to draw, as [start, end): those with some part between `from` and `to` (pixels from the first one's top). */
export function albumsBetween(tops: readonly number[], heights: readonly number[], from: number, to: number): [number, number] {
  // The first whose bottom is past `from`, then the first whose top is past `to`.
  const first = (below: (at: number) => boolean): number => {
    let low = 0;
    let high = tops.length;
    while (low < high) {
      const mid = (low + high) >> 1;
      if (below(mid)) low = mid + 1;
      else high = mid;
    }
    return low;
  };
  const start = first((at) => tops[at] + heights[at] <= from);
  const end = first((at) => tops[at] < to);
  return [start, Math.max(start, end)];
}

/** A card measured: its height, and each of its discs' height with its songs. */
export type CardMeasure = { height: number; discs: { height: number; songs: number }[] };

const median = (values: number[]): number => {
  const sorted = [...values].sort((left, right) => left - right);
  return sorted[sorted.length >> 1];
};

/** The sizes the cards measured give (medians, a card or a disc unlike the rest weighs nothing), else `before`; the row's is `row`. */
export function sizesFrom(measures: readonly CardMeasure[], row: number, before: CardSizes): CardSizes {
  const discs = measures.flatMap((card) => card.discs);
  if (measures.length === 0 || discs.length === 0) return { ...before, row };
  return {
    card: median(measures.map((card) => card.height - card.discs.reduce((sum, disc) => sum + disc.height, 0))),
    disc: median(discs.map((disc) => disc.height - disc.songs * row)),
    row,
    least: Math.min(...measures.map((card) => card.height))
  };
}
