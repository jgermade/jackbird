// Dragging a row of a list to another place by its grip, as Colibrí's queue does (QueueRow's
// `grab`): the row lifts and follows the pointer, the rows it passes make room for it (they slide
// by its height), the list scrolls near its edges, and on release the order is the owner's to
// change, once (`moved(from, to)`, indices among the list's rows). Deck's queue marks a line where
// the row lands instead; here the others move, as a phone's lists do.
//
//   <QueueRow … @grab="dragRow($event.detail, (from, to) => (songs = moveItem(songs, from, to)))" />
//
// The rows are the `.queue-row`s beside the grabbed one in its list (each maybe in an element of
// its own, as jq79 draws a component). With `away` (the owner, 2026-12-19: "si se arrastra una
// canción de la cola fuera de la cola, la quite"), the row follows the pointer out of `away.area`
// (the queue's panel) too, dimmed, the others back in their places, and let go out there it is the
// owner's to remove, once (`away.removed(at)`). With `land(from, to)`, the place the row would land
// (indices in the whole list) is the caller's to narrow: another place, or `null` for none (the
// others stay, and let go there nothing changes), as the queue's suggested songs, which only go up
// among the queued ones (the owner, 2026-12-20). Nothing moves
// under reduced motion but the lifted row. See RECORD/2026-12-15.colibri-theme.WIP.md.

const EDGE = 40
const STEP = 8

const scrollParent = (element: HTMLElement): HTMLElement | null => {
  for (let node = element.parentElement; node; node = node.parentElement) {
    const overflow = getComputedStyle(node).overflowY
    if ((overflow === "auto" || overflow === "scroll") && node.scrollHeight > node.clientHeight) return node
  }
  return null
}

export function moveItem<T>(items: readonly T[], from: number, to: number): T[] {
  const next = [...items]
  const [item] = next.splice(from, 1)
  next.splice(to, 0, item)
  return next
}

// `clamp`: out of the area, the row stays at the edge of the list's scroller, dimmed (a phone's
// list clips it: the row would be lost from sight).
export type DragAway = { area: Element; removed: (at: number) => void; clamp?: boolean }

export type DragLand = (from: number, to: number) => number | null

export function dragRow(event: PointerEvent, moved: (from: number, to: number) => void, away?: DragAway, land?: DragLand): void {
  if (event.button !== 0) return
  const target = event.target as Element | null
  const row = target?.closest<HTMLElement>(".queue-row")
  if (!row) return
  // A component's root may sit in an element of its own (jq79's <c79-queue-row>): the list's items
  // are the outermost elements that hold a row alone; the rows, what moves, are inside them.
  let item: HTMLElement = row
  while (item.parentElement && item.parentElement.children.length === 1) item = item.parentElement
  const list = item.parentElement
  if (!list) return
  const rowOf = (one: Element): HTMLElement | null => (one.matches(".queue-row") ? (one as HTMLElement) : one.querySelector<HTMLElement>(".queue-row"))
  const rows = [...list.children].map(rowOf).filter((one): one is HTMLElement => one !== null)
  const from = rows.indexOf(row)
  if (from < 0) return
  // A list drawn a window at a time (jq79's `:window`) stands a spacer for the rows above it not
  // drawn: they count, so `moved` names places in the whole list.
  const first = list.firstElementChild as HTMLElement | null
  event.preventDefault()
  const still = matchMedia("(prefers-reduced-motion: reduce)").matches
  const boxes = rows.map((one) => one.getBoundingClientRect())
  // How far the others slide to make room: the lifted row's place, its height and the gap after.
  const room = rows.length > 1 ? Math.abs(boxes[from === 0 ? 1 : from].top - boxes[from === 0 ? 0 : from - 1].top) : boxes[from].height
  const skipped = first && !rowOf(first) && first.getAttribute("aria-hidden") === "true" && room > 0 ? Math.round(first.offsetHeight / room) : 0
  const scroller = scrollParent(list)
  const startScroll = scroller?.scrollTop ?? 0
  const startY = event.clientY
  const startX = event.clientX
  let lastY = startY
  let lastX = startX
  let out = false
  let to = from
  let frame = 0

  row.classList.add("lifted")
  row.style.position = "relative"
  row.style.zIndex = "2"
  row.style.transition = "none"
  row.style.boxShadow = "var(--mm-shadow-md)"
  row.style.background = "var(--mm-surface)"
  row.style.borderRadius = "var(--mm-radius-md)"
  for (const one of rows) if (one !== row && !still) one.style.transition = "transform 150ms cubic-bezier(.2, .8, .2, 1)"

  const update = () => {
    const by = lastY - startY + (scroller ? scroller.scrollTop - startScroll : 0)
    if (away) {
      const box = away.area.getBoundingClientRect()
      out = lastX < box.left || lastX > box.right || lastY < box.top || lastY > box.bottom
    }
    if (out && away?.clamp && scroller) {
      const edge = scroller.getBoundingClientRect()
      const scrolled = scroller.scrollTop - startScroll
      // Where the row's top would be with `y`, kept between the scroller's edges.
      const top = boxes[from].top - scrolled
      const y = Math.min(edge.bottom - boxes[from].height - top, Math.max(edge.top - top, by - scrolled))
      row.style.transform = `translateY(${y + scrolled}px)`
    } else row.style.transform = out ? `translate(${lastX - startX}px, ${by}px)` : `translateY(${by}px)`
    row.style.opacity = out ? ".5" : ""
    if (out) {
      to = from
      for (const one of rows) if (one !== row) one.style.transform = ""
      return
    }
    // Where its middle is now, among the others' middles (where they were).
    const middle = boxes[from].top + boxes[from].height / 2 + by
    to = from
    for (let at = 0; at < rows.length; at++) {
      if (at === from) continue
      const theirs = boxes[at].top + boxes[at].height / 2
      if (at < from && middle < theirs) to = Math.min(to, at)
      if (at > from && middle > theirs) to = Math.max(to, at)
    }
    if (land && to !== from) {
      const there = land(from + skipped, to + skipped)
      to = there === null ? from : Math.min(rows.length - 1, Math.max(0, there - skipped))
    }
    rows.forEach((one, at) => {
      if (one === row) return
      const shift = from < at && at <= to ? -room : to <= at && at < from ? room : 0
      one.style.transform = shift ? `translateY(${shift}px)` : ""
    })
  }
  // Near the list's top or bottom edge, it scrolls.
  const tick = () => {
    if (scroller) {
      const box = scroller.getBoundingClientRect()
      const step = out ? 0 : lastY < box.top + EDGE ? -STEP : lastY > box.bottom - EDGE ? STEP : 0
      if (step) {
        scroller.scrollTop += step
        update()
      }
    }
    frame = requestAnimationFrame(tick)
  }
  const move = (moving: PointerEvent) => {
    lastY = moving.clientY
    lastX = moving.clientX
    update()
  }
  const end = (drop: boolean) => {
    removeEventListener("pointermove", move)
    removeEventListener("pointerup", up)
    removeEventListener("pointercancel", cancel)
    cancelAnimationFrame(frame)
    for (const one of rows) {
      one.style.transition = ""
      one.style.transform = ""
    }
    row.classList.remove("lifted")
    for (const name of ["position", "zIndex", "boxShadow", "background", "borderRadius", "opacity"] as const) row.style[name] = ""
    if (drop && out && away) away.removed(from + skipped)
    else if (drop && to !== from) moved(from + skipped, to + skipped)
  }
  const up = () => end(true)
  const cancel = () => end(false)
  addEventListener("pointermove", move)
  addEventListener("pointerup", up)
  addEventListener("pointercancel", cancel)
  frame = requestAnimationFrame(tick)
}
