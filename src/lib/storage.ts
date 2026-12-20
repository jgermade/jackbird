// Every localStorage key the app uses, in one place. Renaming the app changes
// these, and a rename has to carry the old values over (a migration), or
// everyone's saved choices reset. See RECORD/2026-11-03.deck-design-system.WIP.md.

export const STORAGE_KEYS = {
  theme: "mp3-manager.theme",
  language: "mp3-manager.language",
  renamePattern: "mp3-manager.renamePattern",
  renameDirection: "mp3-manager.renameDirection",
  dropPattern: "mp3-manager.dropPattern",
  dropReadPattern: "mp3-manager.dropReadPattern",
  dropCompilationPattern: "mp3-manager.dropCompilationPattern",
  output: "mp3-manager.output",
  outputDevice: "mp3-manager.outputDevice",
  /** An Android phone's "Bit-perfect to a USB DAC" (E6b-D10). */
  phoneBitPerfect: "jackbird.phoneBitPerfect",
  /** An Android phone's "jackbird's own player" (crates/audio through AAudio, in place of Media3's). */
  phoneOwnPlayer: "jackbird.phoneOwnPlayer",
  classifyOnlyCharging: "jackbird.classifyOnlyCharging",
  suggestShared: "jackbird.suggestShared",
  /** The library pane's width beside the album sheet, in rem (src/helpers/split.ts). */
  splitWidth: "jackbird.splitWidth",
  /** Colibrí's desktop asides' widths, in rem, as dragged by their edges: "sidebar,panel" (views/colibri/desktop.html). */
  asideWidths: "jackbird.asideWidths",
  /** Deck's queue panel's width, in rem, as dragged by its edge (views/queue-side.html). */
  queueWidth: "jackbird.queueWidth",
  /** The compact mode's state (src/helpers/compact.ts): whether it was on, its place, "on top". */
  compact: "jackbird.compact",
  /** Before 2026-11-23, whether the library's tree showed the songs, in every view: what the two below start from. */
  songsInTree: "jackbird.songsInTree",
  /** Whether the library shows the songs in Files ("on" when it does; off by default: crates/ui-engine's domain/folders.rs). */
  songsInFolders: "jackbird.songsInFolders",
  /** Whether the library shows the songs in its other views ("on" when it does; off by default). */
  songsInViews: "jackbird.songsInViews",
  /** Whether the artists' groups are named with "The" last, "Beatles, The" ("off" when not; on by default). */
  articlesLast: "jackbird.articlesLast",
  /** Whether the mini player opens by itself when the tab is left while playing ("off" when not; on by default: src/lib/compact.ts). */
  autoMini: "jackbird.autoMini",
  /** The library's views whose keys are shown, comma-separated (src/helpers/shown-views.ts). */
  shownViews: "jackbird.shownViews",
  /** How one song follows another: normal, gapless or crossfade (src/helpers/transition.ts). */
  transition: "jackbird.transition",
  /** The crossfade's length, in whole seconds from 1 to 12. */
  crossfadeSeconds: "jackbird.crossfadeSeconds",
  /** The look: Deck, or Colibrí (theme/colibri/). */
  look: "jackbird.look",
  /** How tall the lists' rows are: compact, comfortable or spacious (src/helpers/density.ts). */
  density: "jackbird.density",
  /** The display spectrum's look: segments or lines (src/helpers/spectrum.ts). */
  spectrumLook: "jackbird.spectrumLook",
  /** How the display spectrum's peaks fall: none, fast, slow or very-slow (src/helpers/spectrum.ts). */
  peakFall: "jackbird.peakFall",
  /** Each iPod's library last shown, Apple's or Rockbox's, by its name (W7, RECORD/2026-11-14.ipod-sync.WIP.md): a JSON object. */
  ipodLibraries: "jackbird.ipodLibraries",
  /** Where songs sent to Rockbox's library go: the root folders and patterns, everyone's and the compilations' (a JSON object: helpers/ipod.ts `RockboxLayout`). */
  rockboxLayout: "jackbird.rockboxLayout",
  /** Where the rename tab looks an album up: musicbrainz, discogs or both, comma-separated (lib/lookup.ts). */
  lookupSources: "jackbird.lookupSources",
  /** The smart lists (RECORD/2026-12-15.song-classification.WIP.md, 2d): searches kept by name, a JSON list of `{ name, query }`. */
  smartLists: "jackbird.smartLists",
  /** Discogs' personal token, optional (lib/lookup.ts): sent to api.discogs.com alone. */
  discogsToken: "jackbird.discogsToken",
  /** The last session's tabs (id and name, a JSON list), read at once on start (src/lib/session.ts). */
  sessionTabs: "jackbird.sessionTabs",
  /** Colibrí's albums of a whole catalogue as a grid of tiles ("on"), else as cards (src/views/colibri/albums.html). */
  colibriGrid: "jackbird.colibriGrid"
} as const;

/**
 * Every sessionStorage key: what belongs to this tab and should survive its
 * reload, not reach the next visit (the music playing, the view).
 */
export const SESSION_KEYS = {
  playback: "mp3-manager.playback",
  view: "mp3-manager.view",
  /** Colibrí's phone: its place and whether My music shows the open catalogue (views/colibri/phone.html). */
  colibriPhone: "jackbird.colibri.phone"
} as const;

/** The stored value, or null when there is none or storage is unavailable. */
export function readStored(key: string): string | null {
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
}

/** Stores a value; a failure (private browsing, a sandbox) only loses persistence. */
export function writeStored(key: string, value: string): void {
  try {
    localStorage.setItem(key, value);
  } catch {
    // The value still applies for this visit.
  }
}

/** Forgets a stored value; a failure only keeps it. */
export function removeStored(key: string): void {
  try {
    localStorage.removeItem(key);
  } catch {
    // Nothing to forget it from.
  }
}

/** A value kept for this tab, or null when there is none or session storage is unavailable. */
export function readSession(key: string): string | null {
  try {
    return sessionStorage.getItem(key);
  } catch {
    return null;
  }
}

/** Keeps a value for this tab; a failure only loses it across a reload. */
export function writeSession(key: string, value: string): void {
  try {
    sessionStorage.setItem(key, value);
  } catch {
    // Nothing to keep it in.
  }
}
