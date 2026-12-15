// The compact mode: the deck alone (views/compact.html), the display and the transport keys, while
// the library is out of the way. Where it shows depends on the runtime:
//
// - the desktop app: the window itself turns compact (no title bar, small, on top if asked, moved
//   by its chassis), and back to the place and size it had (C2);
// - a browser with Document Picture-in-Picture (Chromium's desktop browsers): the page stays as it
//   is, and the compact view floats in a window of its own (C1b);
// - any other browser: the page itself turns compact, for a narrow window.
//
// The desktop app keeps the mode, its place and "on top" across restarts (C3), and Ctrl+Shift+M
// (Cmd+Shift+M on macOS) turns it both ways. See RECORD/2026-11-03.deck-design-system.WIP.md
// (2026-11-13 06:30).

import { $reactive } from "jq79";
import { compactHeightFor, compactSize, isCompactShortcut, parseCompactState, pipSize, type Bounds, type CompactState } from "../helpers/compact";
import { onSpace } from "./hotkeys";
import { preferences } from "./preferences";
import { isDesktop, isEmbed, isPhone } from "./platform";
import { readStored, STORAGE_KEYS, writeStored } from "./storage";

/** Where the compact view is: not shown, the window, a floating window, or the page. */
export type CompactMode = "full" | "window" | "pip" | "page";

/** Where the compact mode goes in this runtime. */
export type CompactPlace = "window" | "pip" | "page";

type PipWindow = Window & { document: Document };
type PipApi = { requestWindow(options: { width: number; height: number }): Promise<PipWindow>; window: PipWindow | null };

const pipApi = (): PipApi | null =>
  typeof window !== "undefined" && "documentPictureInPicture" in window ? ((window as unknown as { documentPictureInPicture: PipApi }).documentPictureInPicture ?? null) : null;

/** This runtime's place for the compact view. Phones have none: their screen is one deck already; nor the app embedded in the landing page, which draws it always. */
export const compactPlace: CompactPlace | null = isPhone || isEmbed ? null : isDesktop ? "window" : pipApi() ? "pip" : "page";

export const compact = $reactive({
  mode: "full" as CompactMode,
  /** On top of the others (and on every desktop) by default: a mini player is to be seen. */
  onTop: true,
  /** The queue's list shown under the card (the window grows for it). */
  list: false,
  /** A turn under way: the keys wait for it. */
  busy: false
});

let saved: CompactState = parseCompactState(readStored(STORAGE_KEYS.compact));

function save(): void {
  writeStored(STORAGE_KEYS.compact, JSON.stringify(saved));
}

const rootPx = (): number => parseFloat(getComputedStyle(document.documentElement).fontSize) || 16;
const isMac = (): boolean => typeof navigator !== "undefined" && /Mac|iPhone|iPad/.test(navigator.platform || navigator.userAgent);

/** The shortcut, as the keys' titles print it. */
export const compactKeys: string = isMac() ? "⌘⇧M" : "Ctrl+Shift+M";

// ── The desktop app's window (C2) ─────────────────────────────────────────────

/** The full window's least size, as the desktop app makes it (src-tauri/src/lib.rs). */
const FULL_MIN = { width: 360, height: 480 };

const loadWindowApi = async () => {
  const [{ getCurrentWindow }, dpi] = await Promise.all([import("@tauri-apps/api/window"), import("@tauri-apps/api/dpi")]);
  return { win: getCurrentWindow(), ...dpi };
};
let windowModule: ReturnType<typeof loadWindowApi> | null = null;
/** Tauri's window API, loaded once (at the start in the desktop app, so a drag starts at once). */
const windowApi = () => (windowModule ??= loadWindowApi());

/**
 * The whole window's size; where the system reports none (0 × 0: X with no window manager, as on
 * a CI runner, draws no frame), its inside, which is then the whole of it.
 */
async function wholeSize(): Promise<{ width: number; height: number }> {
  const { win } = await windowApi();
  const [inner, outer] = await Promise.all([win.innerSize(), win.outerSize()]);
  return outer.width > 0 && outer.height > 0 ? outer : inner;
}

async function boundsOf(): Promise<Bounds> {
  const { win } = await windowApi();
  // The whole window's size, title bar and all: the inside is not the same measure before and after
  // the title bar comes and goes (on macOS it grew by the bar, and past the screen).
  const [place, size] = await Promise.all([win.outerPosition(), wholeSize()]);
  return { x: place.x, y: place.y, width: size.width, height: size.height };
}

/** Turns the window compact; `keepFull` is false at a start, when the full window's place is the saved one. */
async function windowCompact(keepFull: boolean): Promise<void> {
  const { win, LogicalSize, PhysicalPosition } = await windowApi();
  if (keepFull) {
    const maximized = await win.isMaximized();
    saved.full = { ...(await boundsOf()), maximized };
  }
  if (await win.isMaximized()) await win.unmaximize();
  const size = compactSize(rootPx());
  await win.setDecorations(false);
  await win.setMinSize(new LogicalSize(size.minWidth, size.minHeight));
  if (saved.compact) {
    await placeAndSize(saved.compact, saved.compact.width, saved.compact.height);
  } else {
    await win.setSize(new LogicalSize(size.width, compact.list ? compactHeightFor(size.width, true) : size.height));
    // At the full window's top left (macOS sizes from the bottom: it would land where the bottom was).
    if (saved.full) await win.setPosition(new PhysicalPosition(saved.full.x, saved.full.y));
  }
  await keepOnTop(win, compact.onTop);
}

/**
 * On top of the other windows, and on every desktop (workspace, Space) with them, so it follows the
 * person from one to another; or neither. Where a system has no such thing, the second does nothing.
 */
async function keepOnTop(win: Awaited<ReturnType<typeof windowApi>>["win"], on: boolean): Promise<void> {
  await win.setAlwaysOnTop(on);
  await win.setVisibleOnAllWorkspaces(on).catch(() => undefined);
}

/**
 * Gives the window this whole size, title bar and all (in physical pixels), at `place`, and checks
 * it held. Tauri sizes a window by its inside, so the inside asked for is the whole size less what
 * the frame takes now; on macOS the title bar comes back asynchronously, so that is read again each
 * round. A window is sized from its bottom edge there: it is first moved down by what it will grow,
 * to grow up into place. Done when the whole size is right on two reads apart (up to four rounds,
 * each waiting longer), or when the same wrong size comes twice (the screen gives no more).
 */
async function placeAndSize(place: { x: number; y: number }, width: number, height: number): Promise<void> {
  const { win, PhysicalPosition, PhysicalSize } = await windowApi();
  const pause = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));
  const right = async () => {
    const whole = await wholeSize();
    return Math.abs(whole.width - width) <= 1 && Math.abs(whole.height - height) <= 1;
  };
  let last = "";
  for (const wait of [100, 300, 600, 1000]) {
    const [inner, outer] = await Promise.all([win.innerSize(), wholeSize()]);
    if (isMac()) await win.setPosition(new PhysicalPosition(place.x, place.y + Math.max(0, height - outer.height)));
    await win.setSize(new PhysicalSize(width - (outer.width - inner.width), height - (outer.height - inner.height)));
    await win.setPosition(new PhysicalPosition(place.x, place.y));
    await pause(wait);
    if (!(await right())) {
      const now = await wholeSize();
      const seen = `${now.width}x${now.height}`;
      if (seen === last) return;
      last = seen;
      continue;
    }
    await pause(300);
    if (await right()) return;
  }
}

async function windowFull(): Promise<void> {
  const { win, LogicalSize } = await windowApi();
  await keepOnTop(win, false);
  await win.setDecorations(true);
  // On macOS the title bar is see-through, the window's keys on the faceplate (src-tauri/src/lib.rs):
  // given back with the decorations, it is made so again.
  if (/Mac/.test(navigator.userAgent)) await win.setTitleBarStyle("overlay");
  await win.setMinSize(new LogicalSize(FULL_MIN.width, FULL_MIN.height));
  // The title bar comes asynchronously on macOS: give it a moment before sizing (placeAndSize checks after).
  await new Promise((resolve) => setTimeout(resolve, 200));
  const full = saved.full;
  if (full) {
    await placeAndSize(full, full.width, full.height);
    if (full.maximized) await win.maximize();
  } else {
    await win.setSize(new LogicalSize(1280, 800));
  }
}

/** While compact, the window's place and size are kept as the person moves and sizes it. */
async function followWindow(): Promise<void> {
  const { win } = await windowApi();
  let timer = 0;
  const keep = () => {
    window.clearTimeout(timer);
    timer = window.setTimeout(() => {
      if (compact.mode !== "window" || compact.busy) return;
      void boundsOf().then((bounds) => {
        saved.compact = bounds;
        save();
      });
    }, 400);
  };
  await win.onMoved(keep);
  await win.onResized(keep);
}

/** Starts moving the window, from a press on the compact deck's chassis (not on a key). */
export function dragWindow(event: PointerEvent): void {
  if (compact.mode !== "window" || event.button !== 0) return;
  const target = event.target as Element | null;
  if (target?.closest("button, a, input, select, textarea, [role='slider'], [role='meter'], [role='progressbar'], [data-no-drag]")) return;
  event.preventDefault();
  void windowApi().then(({ win }) => win.startDragging());
}

/** Keeps the compact window on top of the others, or not. */
export async function setOnTop(on: boolean): Promise<void> {
  compact.onTop = on;
  saved.onTop = on;
  save();
  if (compact.mode === "window") {
    const { win } = await windowApi();
    await keepOnTop(win, on);
  }
}

/** The root's size marker on a compact document: "list" while the list shows (tokens.css). */
export const compactMarker = (list: boolean): string => (list ? "list" : "")

/**
 * Shows the queue's list under the card, or hides it. The desktop window and the floating one grow
 * by the list's height and shrink back, at their width; the page has what it has.
 */
export async function setCompactList(on: boolean): Promise<void> {
  compact.list = on;
  // Embedded in the landing page, nothing is kept: the demo beside it has its own.
  if (isEmbed) return;
  saved.list = on;
  save();
  if (compact.mode === "window") {
    // It grows (and shrinks) downwards, its top left corner where it is: placeAndSize() keeps the
    // place, which a plain resize does not on macOS (it sizes a window from its bottom edge).
    const { win } = await windowApi();
    const [bounds, factor] = await Promise.all([boundsOf(), win.scaleFactor()]);
    const height = Math.round(compactHeightFor(bounds.width / factor, on) * factor);
    await placeAndSize(bounds, bounds.width, height);
  } else if (compact.mode === "pip" && floating) {
    const { pip } = floating;
    pip.document.documentElement.setAttribute("data-mm-compact", compactMarker(on));
    try {
      pip.resizeBy(0, compactHeightFor(pip.innerWidth, on) - pip.innerHeight);
    } catch {
      // Refused (no activation): the person sizes it.
    }
  }
}

// ── Picture-in-Picture (C1b) ──────────────────────────────────────────────────

/** The page element that holds the compact view while it floats (app.html's slot). */
const SLOT_ID = "compact-slot";

let floating: { pip: PipWindow; slot: HTMLElement; home: { parent: Node; next: Node | null }; stop: () => void } | null = null;

const waitFor = async (ready: () => boolean, tries = 40): Promise<boolean> => {
  for (let at = 0; at < tries && !ready(); at += 1) await new Promise((resolve) => setTimeout(resolve, 25));
  return ready();
};

/**
 * Copies the page's styles into the floating window, and keeps copying the ones that come later.
 * jq79 keeps its components' scoped styles in `document.adoptedStyleSheets`, constructed sheets
 * another document cannot adopt: their rules go over as text.
 */
function mirrorStyles(target: Document): () => void {
  const copied = new WeakSet<object>();
  const sync = () => {
    for (const node of Array.from(document.head.querySelectorAll("style, link[rel='stylesheet']"))) {
      if (copied.has(node)) continue;
      copied.add(node);
      target.head.append(node.cloneNode(true));
    }
    for (const sheet of document.adoptedStyleSheets ?? []) {
      if (copied.has(sheet)) continue;
      copied.add(sheet);
      const style = target.createElement("style");
      style.textContent = Array.from(sheet.cssRules, (rule) => rule.cssText).join("\n");
      target.head.append(style);
    }
    const root = document.documentElement;
    const theirs = target.documentElement;
    for (const name of ["data-theme", "data-look", "lang"]) {
      const value = root.getAttribute(name);
      if (value !== null && theirs.getAttribute(name) !== value) theirs.setAttribute(name, value);
    }
  };
  sync();
  const timer = window.setInterval(sync, 500);
  return () => window.clearInterval(timer);
}

async function floatOpen(): Promise<void> {
  const api = pipApi();
  if (!api) return;
  const size = pipSize(rootPx());
  const pip = await api.requestWindow(compact.list ? { width: size.width, height: compactHeightFor(size.width, true) } : size);
  compact.mode = "pip";
  const slot = document.getElementById(SLOT_ID);
  if (!slot || !(await waitFor(() => slot.childElementCount > 0))) {
    compact.mode = "full";
    pip.close();
    return;
  }
  const home = { parent: slot.parentNode as Node, next: slot.nextSibling };
  pip.document.title = document.title;
  const stopStyles = mirrorStyles(pip.document);
  // Its root's size follows its own size, as the compact window's does (tokens.css).
  pip.document.documentElement.setAttribute("data-mm-compact", compactMarker(compact.list));
  pip.document.body.style.margin = "0";
  pip.document.body.append(slot);
  slot.hidden = false;
  // The shortcut, and Space (play and pause), in the floating window too.
  const onKey = (event: KeyboardEvent) => {
    onShortcut(event);
    onSpace(event);
  };
  pip.document.addEventListener("keydown", onKey);
  floating = {
    pip,
    slot,
    home,
    stop: () => {
      stopStyles();
      pip.document.removeEventListener("keydown", onKey);
    }
  };
  pip.addEventListener("pagehide", () => floatClosed(), { once: true });
}

/** The floating window closed (by its own ×, or from the view's key): the view goes home. */
function floatClosed(): void {
  if (!floating) return;
  const { slot, home, stop } = floating;
  floating = null;
  stop();
  slot.hidden = true;
  home.parent.insertBefore(slot, home.next && home.next.parentNode === home.parent ? home.next : null);
  compact.mode = "full";
}

// ── Turning it ────────────────────────────────────────────────────────────────

const frame = () => new Promise<void>((resolve) => requestAnimationFrame(() => resolve()));

/**
 * The desktop window's turn, its content out of sight: hidden at once (the page's ground stays),
 * the layout and the window changed under it, and shown again once the window has its size and
 * has drawn at it. Otherwise the full layout shows squeezed into the shrinking window, and the
 * compact one (sized by the window: tokens.css) blown up as the window grows back in steps.
 */
async function unseen(work: () => Promise<void>): Promise<void> {
  const root = document.documentElement;
  root.setAttribute("data-mm-turning", "");
  // Drawn hidden before the window moves.
  await frame();
  await frame();
  try {
    await work();
  } finally {
    await frame();
    await frame();
    root.removeAttribute("data-mm-turning");
  }
}

async function turn(work: () => Promise<void>): Promise<void> {
  if (compact.busy) return;
  compact.busy = true;
  try {
    await work();
  } catch (error) {
    console.error("compact mode:", error);
  } finally {
    compact.busy = false;
  }
}

/** Turns the compact mode on, in this runtime's place. */
export function enterCompact(): Promise<void> {
  return turn(async () => {
    if (compact.mode !== "full" || !compactPlace) return;
    if (compactPlace === "window") {
      await unseen(async () => {
        await windowCompact(true);
        compact.mode = "window";
      });
      saved.on = true;
      save();
    } else if (compactPlace === "pip") {
      // Its first step asks for the window, still within the click's activation.
      await floatOpen();
    } else {
      compact.mode = "page";
    }
  });
}

/** Back to the full view. */
export function leaveCompact(): Promise<void> {
  return turn(async () => {
    if (compact.mode === "window") {
      saved.compact = await boundsOf();
      saved.on = false;
      save();
      // The full layout first, unseen, so the compact one is never drawn in the growing window.
      await unseen(async () => {
        compact.mode = "full";
        await windowFull();
      });
      return;
    } else if (compact.mode === "pip") {
      floating?.pip.close();
      floatClosed();
      return;
    }
    compact.mode = "full";
  });
}

export function toggleCompact(): Promise<void> {
  return compact.mode === "full" ? enterCompact() : leaveCompact();
}

function onShortcut(event: KeyboardEvent): void {
  if (!compactPlace || event.repeat || !isCompactShortcut(event, isMac())) return;
  event.preventDefault();
  void toggleCompact();
}

/**
 * The mini player opened by itself, where the floating window is (C1b): when the tab is left
 * (another tab, the window minimised) while music plays, as long as the preference is on. A page
 * may only ask for that window from a click, or from this media session action, which Chromium
 * gives a page playing audio as it is hidden (its automatic picture-in-picture); it closes the
 * window itself when the tab is back. No browser offers it when the window merely loses the focus
 * and stays in sight.
 */
function followAutoMini(): void {
  const session = typeof navigator !== "undefined" ? navigator.mediaSession : undefined;
  if (!session) return;
  const apply = () => {
    try {
      session.setActionHandler(
        "enterpictureinpicture" as MediaSessionAction,
        preferences.autoMini ? () => void turn(async () => {
          if (compact.mode === "full") await floatOpen();
        }) : null
      );
    } catch {
      // A browser that does not know the action.
    }
  };
  apply();
  preferences.$on("autoMini", apply);
}

/**
 * At the start: the shortcut, and in the desktop app the mode it was closed in (the window opens
 * at its full size and turns compact in its first frames), and the following of its place.
 */
export function startCompact(): void {
  if (!compactPlace) return;
  compact.onTop = saved.onTop;
  compact.list = saved.list;
  document.addEventListener("keydown", onShortcut);
  if (compactPlace === "pip") followAutoMini();
  if (compactPlace !== "window") return;
  void followWindow().catch(() => undefined);
  if (saved.on) {
    void turn(() =>
      unseen(async () => {
        await windowCompact(false);
        compact.mode = "window";
      })
    );
  }
}

