// A touch held still on a row, to pick it up (the owner, 2026-12-19: "en la cola, pulsación larga
// para arrastrar"): after HOLD ms within SLOP px, `held` gets the press (the pointerdown) and the
// element it was on, and starts the drag; a press that moves, lifts or is taken by a scroll first
// does nothing. A mouse or a pen drags by the grip, as before. Once held, the page does not scroll
// under the finger, and the click that ends the press is not a click (it would play the row).

const HOLD = 450;
const SLOP = 6;

/** Starts `held` once the touch that pressed (`event`, a pointerdown) is held still. */
export function holdToDrag(event: PointerEvent, held: (press: PointerEvent, element: HTMLElement) => void): void {
  if (event.pointerType !== "touch" || event.button !== 0 || !event.isPrimary) return;
  const element = event.currentTarget as HTMLElement | null;
  if (!element) return;
  const x = event.clientX;
  const y = event.clientY;
  const off = () => {
    clearTimeout(timer);
    removeEventListener("pointermove", moved, true);
    removeEventListener("pointerup", off, true);
    removeEventListener("pointercancel", off, true);
  };
  const moved = (move: PointerEvent) => {
    if (move.pointerId === event.pointerId && Math.hypot(move.clientX - x, move.clientY - y) > SLOP) off();
  };
  const timer = window.setTimeout(() => {
    off();
    keepStill(event.pointerId);
    swallowClick();
    navigator.vibrate?.(10);
    held(event, element);
  }, HOLD);
  addEventListener("pointermove", moved, true);
  addEventListener("pointerup", off, true);
  addEventListener("pointercancel", off, true);
}

// The page does not scroll while the held finger drags (a row whose touch the browser could pan).
function keepStill(pointerId: number): void {
  const stop = (event: TouchEvent) => event.cancelable && event.preventDefault();
  const done = (event: PointerEvent) => {
    if (event.pointerId !== pointerId) return;
    removeEventListener("touchmove", stop);
    removeEventListener("pointerup", done, true);
    removeEventListener("pointercancel", done, true);
  };
  addEventListener("touchmove", stop, { passive: false });
  addEventListener("pointerup", done, true);
  addEventListener("pointercancel", done, true);
}

function swallowClick(): void {
  const stop = (event: Event) => {
    event.stopPropagation();
    event.preventDefault();
    off();
  };
  const off = () => removeEventListener("click", stop, true);
  const later = () => {
    removeEventListener("pointerup", later, true);
    window.setTimeout(off, 400);
  };
  addEventListener("click", stop, true);
  addEventListener("pointerup", later, true);
}
