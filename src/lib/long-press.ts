// A long press on a row of the library or of Details opens the row's menu, as its ⋮ key does (the
// owner, 2026-12-19: "en biblioteca y detalles, permitir pulsación larga para abrir el menú
// contextual"); with a mouse, so does a right click. The row is the nearest box around the press
// that holds one menu key in view: a track's, a folder's; or, beside an album's title, its head's. The queue (whose long
// press drags), the player, the deck's keys, dialogs and menus are left alone, as is a press on a
// key itself. The click that ends a long press is not a click: it would play the row.

const HOLD = 500;
const SLOP = 10;
const AWAY = ".queue-panel, .queue-side, .panel, .phone-player, .footbar, .deck-keys, .faceplate, dialog, [popover], input, textarea";
const MENU_KEY = 'button[aria-haspopup="menu"]';

/** The menu key of the row around `target`, if a long press there should open it. */
export function rowMenuKey(target: Element | null): HTMLButtonElement | null {
  if (!target || target.closest(AWAY) || target.closest("button, a")) return null;
  const keysIn = (box: Element) => [...box.querySelectorAll<HTMLButtonElement>(MENU_KEY)].filter((key) => key.offsetParent !== null);
  const usable = (key: HTMLButtonElement | undefined) => (key && !key.disabled && !key.closest(AWAY) ? key : null);
  let from: Element | null = null;
  for (let box: Element | null = target; box && box !== document.body; from = box, box = box.parentElement) {
    const keys = keysIn(box);
    if (keys.length === 1) return usable(keys[0]);
    if (keys.length === 0) continue;
    // Several: the press came up from where there is none (an album's title). Its menu key is the
    // one beside it, alone in a box of keys only (no words: the head's keys, not a song's row).
    const beside = [...box.children].filter((child) => child !== from && keysIn(child).length === 1 && !(child as HTMLElement).innerText.trim());
    return beside.length === 1 ? usable(keysIn(beside[0]!)[0]) : null;
  }
  return null;
}

/** Opens rows' menus on a long press, or a right click, from now on. */
export function followLongPress(): void {
  let press: { x: number; y: number; id: number; timer: number; target: Node } | null = null;
  let openedAt = -Infinity;

  const open = (key: HTMLButtonElement) => {
    // Android's own long press (a `contextmenu`) and the timer may both come: one opening.
    if (performance.now() - openedAt < 800) return;
    openedAt = performance.now();
    navigator.vibrate?.(10);
    key.click();
    swallowClick();
  };
  const swallowClick = () => {
    const stop = (event: Event) => {
      if ((event.target as Element | null)?.closest?.("[popover]")) return;
      event.stopPropagation();
      event.preventDefault();
      off();
    };
    const off = () => removeEventListener("click", stop, true);
    addEventListener("click", stop, true);
    window.setTimeout(off, 700);
  };
  const cancel = () => {
    if (press) clearTimeout(press.timer);
    press = null;
  };

  addEventListener("pointerdown", (event) => {
    cancel();
    if (event.pointerType === "mouse" || !event.isPrimary) return;
    const key = rowMenuKey(event.target as Element | null);
    if (!key) return;
    const timer = window.setTimeout(() => {
      press = null;
      open(key);
    }, HOLD);
    press = { x: event.clientX, y: event.clientY, id: event.pointerId, timer, target: event.target as Node };
  }, true);
  addEventListener("pointermove", (event) => {
    if (press && event.pointerId === press.id && Math.hypot(event.clientX - press.x, event.clientY - press.y) > SLOP) cancel();
  }, true);
  addEventListener("pointerup", cancel, true);
  addEventListener("pointercancel", cancel, true);
  // A scroll of what holds the row (not of something else on the screen: the display's ticker).
  addEventListener("scroll", (event) => {
    const box = event.target as Node | null;
    if (press && (box === document || box?.contains(press.target))) cancel();
  }, true);
  addEventListener("contextmenu", (event) => {
    const key = rowMenuKey(event.target as Element | null);
    if (!key) return;
    event.preventDefault();
    cancel();
    open(key);
  });
}
