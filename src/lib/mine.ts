// Each person's own in the family library (F3): their favourites, the songs
// they play (a play counts once half the song, or four minutes, has played),
// what a song's tags are made of (theirs, the family's, the suggestions) with
// "back to the family's" and, for editors, "apply to everyone", clearing their
// history, and their settings (theme, language, which version) kept with them
// on the service. Their playlists are the library's "My playlists" folder,
// which the playlists' own code reads and writes. See
// RECORD/2026-08-11.musikmatch-rust-migration.WIP.md (2026-11-09, 14:39).
//
// P5, step 4 (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md): it is the engine's
// (crates/ui-engine/src/library/mine.rs). One's favourites are read from each root's own
// "My playlists/Favourites.m3u" (the menu's item is the engine's), a play is counted by the engine
// on the root's server, and the rest is asked through the `service` effect lib/account.ts runs.
// What stays here is the theme and the language: applied once the engine reads them, and saved as
// the preferences change.

import { $reactive } from "jq79";
import { preferences, setLanguage, setTheme } from "./preferences";
import { act, job, onMine } from "./ui-engine/library";
import type { MineAct, MySettings, SongLayers } from "./ui-engine/library-wire";
import { say } from "./ui-engine/index";

export type { MySettings, SongLayers };

export const mine = $reactive({
  /** Whether the person sees their own version (else the family's). */
  ownVersion: true,
  /** What the song open in Info is made of. */
  layersPath: "",
  layers: null as SongLayers | null,
  error: ""
});

/** Whether the settings kept with the person were applied (once). */
let applied = false;

onMine((view) => {
  mine.ownVersion = view.ownVersion;
  mine.layersPath = view.layersPath;
  mine.layers = view.layers;
  mine.error = view.error ? say(view.error) : "";
  if (view.settings && !applied) {
    applied = true;
    followSettings(view.settings);
  }
});

const tell = (what: MineAct): void => act({ type: "mine", act: what });
/** An act whose request is waited for: whether it went through. */
const settle = async (what: MineAct): Promise<boolean> => (await job((id) => ({ type: "mine", act: what, job: id }))).ok;

/** Loads what a song (of the music in view) is made of, for Info (or forgets it, given null). */
export const loadLayers = (path: string | null): void => tell({ type: "loadLayers", path });

/** Back to the family's version of a song. */
export const backToFamily = (path: string): Promise<boolean> => settle({ type: "backToFamily", path });

/** Applies a suggestion to the family's version (editors). */
export const applySuggestion = (path: string, id: number): Promise<boolean> => settle({ type: "applySuggestion", path, id });

/** Clears one's history. */
export const clearHistory = (): Promise<boolean> => settle({ type: "clearHistory" });

/** Sees one's own version, or the family's; the page starts again if the library is open. */
export const showOwnVersion = (on: boolean): Promise<boolean> => settle({ type: "showOwnVersion", on });

/** Applies the settings kept with the person, then keeps them as they change. */
function followSettings(settings: MySettings): void {
  if (settings.theme) setTheme(settings.theme);
  if (settings.language) setLanguage(settings.language as typeof preferences.language);
  let first = true;
  preferences.$effect(() => {
    const change = { theme: preferences.theme, language: preferences.language };
    if (first) {
      first = false;
      return;
    }
    // Kept only with someone in: the engine knows.
    tell({ type: "saveSettings", ...change });
  });
}

/** Once someone is in: their settings read (with no service, or no one in, nothing). */
export function startMine(): void {
  tell({ type: "start" });
}
