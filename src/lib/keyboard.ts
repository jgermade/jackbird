// How much of the page's bottom a phone's on-screen keyboard covers, in a browser: `--mm-keyboard`
// on the page's root (0 while it is down), and `--mm-viewport`, the height left above it. A sheet
// (theme/default/components/modal.html) rests on the keyboard and fits in what is left.
//
// Chrome on Android shrinks the page itself (`interactive-widget=resizes-content`, index.html): the
// keyboard covers none of it. Safari on iOS lays the keyboard over the page and shrinks the visual
// viewport only, which may also be scrolled down the page: what the keyboard covers is the layout
// viewport's height less the visual one's bottom. In the Android app the plugin says it
// (lib/safe-area.ts). See RECORD/2026-11-03.deck-design-system.WIP.md (2026-11-14).

//
// While it is up, `keyboard-up` on the root: a phone's footer (the deck's keys) goes under the
// keyboard rather than resting on it (the owner, 2026-12-15).

/** How much of the screen's height the keyboard takes, at least, to be told from a bar's change. */
const KEYBOARD_SHARE = 0.2;

/** Whether the keyboard is up, as a class on the page's root. */
export function setKeyboardUp(up: boolean): void {
  document.documentElement.classList.toggle("keyboard-up", up);
}

/** Follows the keyboard from now on. */
export function followKeyboard(): void {
  const view = window.visualViewport;
  if (!view) return;
  const root = document.documentElement.style;
  // Chrome shrinks the page itself: the keyboard is up when the page is much shorter than it was
  // at its tallest at this width (a turn of the phone starts again).
  let tallest = { width: window.innerWidth, height: window.innerHeight };
  const apply = () => {
    const covered = Math.max(0, Math.round(window.innerHeight - (view.height + view.offsetTop)));
    if (window.innerWidth !== tallest.width) tallest = { width: window.innerWidth, height: window.innerHeight };
    tallest.height = Math.max(tallest.height, window.innerHeight);
    const shrunk = tallest.height - window.innerHeight;
    root.setProperty("--mm-keyboard", `${covered}px`);
    root.setProperty("--mm-viewport", `${Math.round(view.height)}px`);
    setKeyboardUp(Math.max(covered, shrunk) > tallest.height * KEYBOARD_SHARE);
    document.dispatchEvent(new Event("mm-keyboard"));
  };
  view.addEventListener("resize", apply);
  view.addEventListener("scroll", apply);
  window.addEventListener("resize", apply);
  apply();
}
