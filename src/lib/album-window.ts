// Details' albums drawn a window at a time, for any look's sheet (Deck's album-sheet.html,
// Colibrí's albums.html): those within a screen of the view, the others an empty box as tall as
// they would be, so the pane scrolls as far. A whole root is thousands of albums, each card dozens
// of elements: drawing them all, and taking them all down when Details shows something else, took
// seconds on a phone (2026-12-15). The arithmetic is helpers/album-window.ts's; this measures the
// cards drawn, follows the pane's scroll and keeps the album at the view's top where it is.
// See RECORD/2026-11-03.deck-design-system.WIP.md (2026-12-15 14:20 UTC) and
// RECORD/2026-12-15.colibri-theme.WIP.md (T3).

import { $batch, $reactive } from "jq79";
import { albumHeight, albumTops, albumsBetween, sizesFrom } from "../helpers/album-window";
import type { CardMeasure, CardSizes } from "../helpers/album-window";

/** An album as the window reads it: its key, and its discs' songs. */
export type WindowAlbum = { key: string; discs: { tracks: unknown[] }[] };

export type AlbumWindowOptions = {
  /** The albums' box: its slots (`slots`, each `data-album` its album's key) hold the cards. */
  list: () => HTMLElement | null;
  /** The slots' selector, from the list. */
  slots: string;
  /** A disc's selector, inside a card. */
  disc: string;
  /** The albums, in order. */
  albums: () => WindowAlbum[];
  /** A song's row, in pixels. */
  rowPx: () => number;
  /** The root's font size, in pixels. */
  rootPx: () => number;
  /** What the albums are of (the scope): another one is a new list, its view not held to the last one's albums. */
  scope?: () => string;
};

export type AlbumWindow = {
  /** The albums drawn, [from, to), and the sizes a card is made of: read them in the view. */
  state: { from: number; to: number; sizes: CardSizes };
  /** Whether the album at `at` is drawn. */
  near: (at: number) => boolean;
  /** An album's box height, in pixels (as measured, else as its songs give). */
  boxHeight: (album: WindowAlbum) => number;
  /** The window worked out again on the next frame. */
  schedule: () => void;
  /** The window for a new list, before the frame is painted. */
  soon: () => void;
  /** An album brought into view and drawn, at its top (a track shown from the search). */
  show: (at: number) => void;
  /** Stops following the pane: the view's `$destroyed`. */
  stop: () => void;
};

const songCounts = (album: WindowAlbum): number[] => album.discs.map((disc) => disc.tracks.length);
const same = (left: CardSizes, right: CardSizes) =>
  Math.abs(left.card - right.card) < 1 && Math.abs(left.disc - right.disc) < 1 && left.row === right.row && Math.abs(left.least - right.least) < 1;

/** A sheet's albums drawn a window at a time, in the pane (`.pane`) the list scrolls in. */
export function albumWindow(options: AlbumWindowOptions): AlbumWindow {
  const em = options.rootPx();
  // The first albums until the view is measured; a card's sizes in rem until cards are drawn.
  const state = $reactive({ from: 0, to: 8, sizes: { card: 7 * em, disc: 2.5 * em, row: options.rowPx(), least: 8 * em } as CardSizes });

  // Each album drawn, as it measured, at the sheet's width (another width lays them out anew): its
  // height, and the sizes all the cards measured give (`sizesFrom`), worked out again only when one
  // more is, so they settle as the person scrolls instead of following the few drawn.
  const byKey = new Map<string, CardMeasure>();
  let width = 0;
  let learned: CardSizes | null = null;
  const measured = (key: string): number | undefined => byKey.get(key)?.height;
  const keep = (key: string, card: CardMeasure) => {
    const was = byKey.get(key);
    if (was && Math.abs(was.height - card.height) < 0.5) return;
    byKey.set(key, card);
    learned = null;
  };
  const widthIs = (now: number) => {
    if (now !== width) {
      byKey.clear();
      learned = null;
    }
    width = now;
  };

  let scroller: HTMLElement | null = null;
  let frame = 0;
  const slots = (): HTMLElement[] => [...(options.list()?.querySelectorAll<HTMLElement>(options.slots) ?? [])];
  const schedule = () => {
    if (!frame) frame = requestAnimationFrame(update);
  };
  // The album at the view's top and where it is, kept there as the albums around it change: those
  // drawn or taken down by the window, and a card whose parts come a moment later (Colibrí's are
  // components, drawn after their own setup). Taken again on each scroll, which is the person's;
  // held on each change of the list's size, which comes after layout and before the frame is
  // painted (ResizeObserver: on the list and on each album's box), so the view does not jump. Not
  // held at once after the window changes: a card's parts may not be drawn yet, and a correction
  // made then would be wrong by the time they are.
  let pin: { slot: HTMLElement; top: number; scope: string } | null = null;
  const scopeNow = (): string => options.scope?.() ?? "";
  const pinTop = () => {
    if (!scroller) return;
    // At the list's top, the top is what is held: what grows over the albums (a head drawn a moment
    // later) pushes them down, as a page's would.
    if (scroller.scrollTop < 1) {
      pin = null;
      return;
    }
    // The first album that starts in the view: one cut by its top may still be growing (its parts
    // drawn a moment later), and pinned, it would push all under it down as it grows. Else the
    // album the view is in.
    const viewTop = scroller.getBoundingClientRect().top;
    const all = slots();
    const slot = all.find((one) => one.getBoundingClientRect().top >= viewTop) ?? all.find((one) => one.getBoundingClientRect().bottom > viewTop);
    pin = slot ? { slot, top: slot.getBoundingClientRect().top, scope: scopeNow() } : null;
  };
  const hold = () => {
    if (!scroller || !pin?.slot.isConnected) return;
    // Another scope: its albums are another list (an album of the same key may be in both).
    if (pin.scope !== scopeNow()) {
      pinTop();
      return;
    }
    const moved = pin.slot.getBoundingClientRect().top - pin.top;
    if (Math.abs(moved) >= 0.5) scroller.scrollTop += moved;
  };
  const scrolled = () => {
    pinTop();
    schedule();
  };
  const resized = typeof ResizeObserver === "undefined" ? null : new ResizeObserver(() => {
    hold();
    schedule();
  });
  // The scroller the sheet is in: its pane.
  const connect = (box: HTMLElement): HTMLElement | null => {
    const pane = box.closest(".pane") as HTMLElement | null;
    if (pane && pane !== scroller) {
      scroller?.removeEventListener("scroll", scrolled);
      resized?.disconnect();
      scroller = pane;
      pane.addEventListener("scroll", scrolled, { passive: true });
      resized?.observe(box);
      pinTop();
    }
    return scroller;
  };
  // The cards drawn, measured; the sizes they give.
  const measure = (box: HTMLElement, all: WindowAlbum[]): CardSizes => {
    widthIs(box.clientWidth);
    const albums = new Map(all.map((album) => [album.key, album]));
    for (const slot of slots()) {
      const card = slot.firstElementChild as HTMLElement | null;
      const album = albums.get(slot.dataset.album ?? "");
      if (!card || !album) continue;
      const discs = [...card.querySelectorAll<HTMLElement>(options.disc)].map((disc, at) => ({
        height: disc.getBoundingClientRect().height + (parseFloat(getComputedStyle(disc).marginTop) || 0),
        songs: album.discs[at]?.tracks.length ?? 0
      }));
      keep(album.key, { height: slot.getBoundingClientRect().height, discs });
    }
    return (learned ??= sizesFrom([...byKey.values()], options.rowPx(), state.sizes));
  };
  // Where the albums are, by their heights: the first one's top in the scroller's content, and each one's from it.
  const layout = (box: HTMLElement, all: WindowAlbum[], sizes: CardSizes) => {
    const first = slots()[0];
    const view = scroller!.getBoundingClientRect();
    const heights = all.map((album) => albumHeight(songCounts(album), sizes, measured(album.key)));
    const gap = parseFloat(getComputedStyle(box).rowGap) || 0;
    const top = first ? first.getBoundingClientRect().top - view.top + scroller!.scrollTop : 0;
    return { heights, tops: albumTops(heights, gap), top };
  };
  // The window to the view, a screen over and under it; the album at the view's top kept where it
  // is when those around it are drawn or taken down (their heights as measured, not as guessed).
  const update = () => {
    frame = 0;
    const box = options.list();
    if (!box || !connect(box)) return;
    const all = options.albums();
    const next = measure(box, all);
    // The boxes as they are laid out now: the sizes learned move them only below.
    const { heights, tops, top } = layout(box, all, state.sizes);
    const screen = scroller!.clientHeight || window.innerHeight;
    const from = scroller!.scrollTop - top - screen;
    const [start, end] = albumsBetween(tops, heights, from, from + 3 * screen);
    if (start === state.from && end === state.to && same(next, state.sizes)) return;
    pinTop();
    $batch(() => {
      if (!same(next, state.sizes)) state.sizes = next;
      state.from = start;
      state.to = end;
    });
    for (const slot of slots()) resized?.observe(slot);
    // The cards just drawn are measured on the next frame, and the window drawn again.
    schedule();
  };
  const near = (at: number): boolean => at >= state.from && at < state.to;

  return {
    state,
    near,
    boxHeight: (album) => albumHeight(songCounts(album), state.sizes, measured(album.key)),
    schedule,
    soon: () => queueMicrotask(update),
    show: (at) => {
      const box = options.list();
      if (!box || !connect(box) || near(at)) return;
      const all = options.albums();
      const { tops, top } = layout(box, all, state.sizes);
      scroller!.scrollTop = top + (tops[at] ?? 0);
      pinTop();
      update();
    },
    stop: () => {
      scroller?.removeEventListener("scroll", scrolled);
      resized?.disconnect();
      if (frame) cancelAnimationFrame(frame);
    }
  };
}
