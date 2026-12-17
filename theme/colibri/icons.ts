// Colibrí's icons: SVG paths on a 16 × 16 grid, drawn for jackbird, stroked in the text's colour at
// 1.5 (those marked filled are filled: play, pause, next, previous). An icon key, a tab or a row
// draws one with `<path :d="ICONS.heart" />`. See RECORD/2026-12-15.colibri-theme.WIP.md.

export const ICONS = {
  // The transport; filled.
  play: "M5 3.2v9.6c0 .5.5.8.9.5l7.2-4.8a.6.6 0 0 0 0-1L5.9 2.7c-.4-.3-.9 0-.9.5z",
  pause: "M4.5 3h2.25v10H4.5zM9.25 3h2.25v10H9.25z",
  next: "M3.5 3.6v8.8c0 .4.5.7.8.4l5.9-4.4a.5.5 0 0 0 0-.8L4.3 3.2c-.3-.3-.8 0-.8.4zM11 3h1.75v10H11z",
  previous: "M12.5 3.6v8.8c0 .4-.5.7-.8.4L5.8 8.4a.5.5 0 0 1 0-.8l5.9-4.4c.3-.3.8 0 .8.4zM3.25 3H5v10H3.25z",
  // Stroked.
  shuffle: "M2 4.5h2.5c3.5 0 3.5 7 7 7H14M2 11.5h2.5c1.3 0 2.1-.9 2.8-2M9 6.5c.6-1.1 1.4-2 2.5-2H14M12.25 2.75 14 4.5l-1.75 1.75M12.25 9.75 14 11.5l-1.75 1.75",
  repeat: "M3 7V6a2 2 0 0 1 2-2h8M11 2l2 2-2 2M13 9v1a2 2 0 0 1-2 2H3M5 14l-2-2 2-2",
  heart: "M8 13.5S2.25 10 2.25 6.1A2.85 2.85 0 0 1 8 4.6a2.85 2.85 0 0 1 5.75 1.5C13.75 10 8 13.5 8 13.5z",
  more: "M8 3.25v.01M8 8v.01M8 12.75v.01",
  back: "M10 3.5 5.5 8l4.5 4.5",
  forward: "M6 3.5 10.5 8 6 12.5",
  up: "M3.5 10 8 5.5l4.5 4.5",
  down: "M3.5 6 8 10.5 12.5 6",
  search: "M7 2.75a4.25 4.25 0 1 0 0 8.5a4.25 4.25 0 1 0 0-8.5M10.1 10.1l3.4 3.4",
  close: "M4 4l8 8M12 4l-8 8",
  queue: "M2 4h9M2 8h9M2 12h6M13 10v4M11 12h4",
  lyrics: "M2.5 3.5h11v7h-6l-3 2.5v-2.5h-2z",
  fullscreen: "M2.5 6V2.5H6M10 2.5h3.5V6M13.5 10v3.5H10M6 13.5H2.5V10",
  volume: "M2 6h2.5L8 3v10L4.5 10H2zM10.5 5.5a3.5 3.5 0 0 1 0 5M12.5 3.5a6.25 6.25 0 0 1 0 9",
  grid: "M2.5 2.5h4.5v4.5H2.5zM9 2.5h4.5v4.5H9zM2.5 9h4.5v4.5H2.5zM9 9h4.5v4.5H9z",
  list: "M2.5 4h11M2.5 8h11M2.5 12h11",
  refresh: "M13 8a5 5 0 1 1-1.5-3.55M13 2.5v3h-3",
  // Two sheets, one over the other: the same song twice (the duplicates).
  copies: "M2.5 2.5h7v7h-7zM6.5 6.5h7v7h-7z",
  // A drive ejected: the triangle over its bar.
  eject: "M8 3.25 12.75 9h-9.5zM3.25 12.25h9.5",
  plus: "M8 3v10M3 8h10",
  // The mini player's mode: back to the full view (out of the small window), and always on top (a pin).
  expand: "M9 2.5h4.5V7M13.5 2.5 8 8M7 3.5H3.5a1 1 0 0 0-1 1v8a1 1 0 0 0 1 1h8a1 1 0 0 0 1-1V9",
  pin: "M5.5 2.5h5l-.75 4 2.25 2.25H4L6.25 6.5zM8 8.75v4.75",
  // Into the mini player: a screen with the small window in its bottom right corner.
  mini: "M2 3h12v10H2zM8.25 8.5h3.5v2.25h-3.5z",
  // The tracks chosen, edited (a pencil); the song playing, found in the library (a crosshair); music
  // added to a catalogue (a note and +).
  edit: "M9.6 2.9 13.1 6.4 5.85 13.65H2.35v-3.5L9.6 2.9zM8.35 4.15l3.5 3.5",
  locate: "M8 1.75v2.5M8 11.75v2.5M1.75 8h2.5M11.75 8h2.5M8 5.25a2.75 2.75 0 1 0 0 5.5 2.75 2.75 0 0 0 0-5.5z",
  addSongs: "M5.5 12.25V3.75l6-1.5v3.5M5.5 12.25a1.75 1.75 0 1 1-3.5 0 1.75 1.75 0 0 1 3.5 0zM12 9v5M9.5 11.5h5",
  // What a row or a card is.
  folder: "M1.75 4.25v8.5h12.5v-7H7.5L6 4.25z",
  folderOpen: "M1.75 12.75v-8.5H6l1.5 1.5h5.25v1.75M1.75 12.75l2-5.25h10.5l-2 5.25z",
  song: "M6 12.25V3.5l7-1.5v8.5M6 12.25a1.75 1.75 0 1 1-3.5 0a1.75 1.75 0 1 1 3.5 0M13 10.5a1.75 1.75 0 1 1-3.5 0a1.75 1.75 0 1 1 3.5 0",
  album: "M8 2a6 6 0 1 0 0 12A6 6 0 1 0 8 2M8 6.5a1.5 1.5 0 1 0 0 3a1.5 1.5 0 1 0 0-3",
  // A compilation: a disc before the edges of two more (Deck's glyph, in Colibrí's stroke).
  compilation: "M6 3.5a4.5 4.5 0 1 0 0 9a4.5 4.5 0 1 0 0-9M6 7a1 1 0 1 0 0 2a1 1 0 1 0 0-2M10 4a4.5 4.5 0 0 1 0 8M12.75 4a4.5 4.5 0 0 1 0 8",
  artist: "M8 2.25a2.75 2.75 0 1 0 0 5.5a2.75 2.75 0 1 0 0-5.5M2.5 13.75c.75-2.75 3-4 5.5-4s4.75 1.25 5.5 4",
  library: "M2.5 2.5v11M5.5 2.5v11M8.5 3l3.25 10.25M11.5 2.5l2.5.5",
  server: "M3 2.25h10v5.5H3zM8 7.75v3.5M2.5 13.25h11M5.5 5h.01",
  device: "M4.5 1.75h7v12.5h-7zM8 5.5a2.25 2.25 0 1 0 0 4.5a2.25 2.25 0 1 0 0-4.5M7 12h2",
  lists: "M2 4h8M2 7.5h8M2 11h5M12.25 12.5V5.5l2-.75M12.25 12.5a1.25 1.25 0 1 1-2.5 0a1.25 1.25 0 1 1 2.5 0",
  explore: "M8 2a6 6 0 1 0 0 12A6 6 0 1 0 8 2M10.5 5.5 9 9 5.5 10.5 7 7z",
  settings: "M2 4h7M12 4h2M2 8h2M7 8h7M2 12h9M10.5 2.5a1.5 1.5 0 1 0 0 3a1.5 1.5 0 1 0 0-3M5.5 6.5a1.5 1.5 0 1 0 0 3a1.5 1.5 0 1 0 0-3M12.5 10.5a1.5 1.5 0 1 0 0 3a1.5 1.5 0 1 0 0-3"
} as const;

export type IconName = keyof typeof ICONS;

/** The icons drawn filled, not stroked. */
export const FILLED: readonly IconName[] = ["play", "pause", "next", "previous"];
