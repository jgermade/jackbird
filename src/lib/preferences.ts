// The user's preferences: theme and language. Each starts from what was
// saved, else from the system (colour scheme, browser languages), is saved
// once chosen, and is applied to <html> (data-theme, lang; the look as data-look). The theme follows
// the system until one is chosen. And whether the library's tree shows the
// songs (crates/ui-engine's domain/folders.rs), in Files and in the other views apart, off until turned on. And how tall the lists' rows
// are (helpers/density.ts), applied to <html> as data-density. And the display spectrum's look
// and how its peaks fall (helpers/spectrum.ts). And how one song follows another, and the
// crossfade's length (helpers/transition.ts). A jq79 store, so views can bind to it.
//
// The engine holds them (crates/ui-engine's library/preferences.rs, P7 step 1, RECORD/2026-12-03.
// jackbird-rust-ui-engine.WIP.md): this store starts at once from what this browser kept (the first
// paint needs the tone), hands it over (`restorePreferences`, with the rename tab's, the drop's,
// the lookup's and the output's), and from then on follows what the engine sends and keeps it
// (`followPreferences`); each setter changes the store at once and tells the engine (`prefer`).
// Embedded in the landing page, nothing is kept.

import { $reactive } from "jq79";
import { densityOf } from "../helpers/density";
import { pickLanguage } from "../helpers/i18n";
import { peakFallOf, spectrumLookOf } from "../helpers/spectrum";
import { crossfadeSecondsOf, transitionOf } from "../helpers/transition";
import { shownViewsOf, toggledView } from "../helpers/shown-views";
import type { Density, Language, Look, LibraryView, PeakFall, SpectrumLook, Theme, Transition } from "../types";
import type { Preferences, PreferencesChange } from "./ui-engine/library-wire";
import { isEmbed } from "./platform";
import { STORAGE_KEYS, readStored, removeStored, writeStored } from "./storage";

export const LANGUAGES: readonly Language[] = ["en", "es"];

const DARK_QUERY = "(prefers-color-scheme: dark)";

function storedTheme(): Theme | null {
  const value = readStored(STORAGE_KEYS.theme);
  return value === "light" || value === "dark" ? value : null;
}

/** The look kept: Colibrí, else Deck's. */
function lookOf(value: unknown): Look {
  return value === "colibri" ? "colibri" : "deck";
}

function systemTheme(): Theme {
  return typeof matchMedia === "function" && matchMedia(DARK_QUERY).matches ? "dark" : "light";
}

function storedLanguage(): Language | null {
  const value = readStored(STORAGE_KEYS.language);
  return LANGUAGES.find((language) => language === value) ?? null;
}

function browserLanguage(): Language {
  const preferred = typeof navigator === "undefined" ? [] : navigator.languages?.length ? navigator.languages : [navigator.language];
  return pickLanguage(preferred, LANGUAGES, "en");
}

/** Embedded in the landing page (`?embed`): its tone (`&tone=`) and its language (`&lang=`), not this browser's saved ones. */
const embedded = isEmbed ? new URLSearchParams(location.search) : null;
const embeddedTheme = (): Theme | null => {
  const tone = embedded?.get("tone");
  return tone === "light" || tone === "dark" ? tone : null;
};
const embeddedLanguage = (): Language | null => LANGUAGES.find((language) => language === embedded?.get("lang")) ?? null;

/**
 * Whether the songs are shown where `key` says: off until turned on (the owner, 2026-11-23), from
 * the one switch there was before when not saved; always in the landing page's demo.
 */
function songsShown(key: string): boolean {
  // The landing page's demo (`?embed`) lists its songs: its phone follows the row playing.
  if (isEmbed) return true;
  return (readStored(key) ?? readStored(STORAGE_KEYS.songsInTree)) === "on";
}

/** The tone chosen: one of the two, or "auto", following the system's. */
export type ThemeChoice = Theme | "auto";

export const preferences = $reactive({
  /** Deck's or Colibrí's; the landing page's demo shows its own (`&look=`), Deck's unless told. */
  look: isEmbed ? lookOf(embedded?.get("look")) : lookOf(readStored(STORAGE_KEYS.look)),
  theme: embeddedTheme() ?? storedTheme() ?? systemTheme(),
  themeChoice: (storedTheme() ?? "auto") as ThemeChoice,
  language: embeddedLanguage() ?? storedLanguage() ?? browserLanguage(),
  songsInFolders: songsShown(STORAGE_KEYS.songsInFolders),
  songsInViews: songsShown(STORAGE_KEYS.songsInViews),
  /** The artists' groups named with "The" last ("Beatles, The"); no tag changes. */
  articlesLast: readStored(STORAGE_KEYS.articlesLast) !== "off",
  /** The library's views whose keys are in its head (helpers/shown-views.ts). */
  shownViews: shownViewsOf(readStored(STORAGE_KEYS.shownViews)),
  density: densityOf(readStored(STORAGE_KEYS.density)),
  spectrumLook: spectrumLookOf(readStored(STORAGE_KEYS.spectrumLook)),
  peakFall: peakFallOf(readStored(STORAGE_KEYS.peakFall)),
  transition: transitionOf(readStored(STORAGE_KEYS.transition)),
  crossfadeSeconds: crossfadeSecondsOf(readStored(STORAGE_KEYS.crossfadeSeconds)),
  /** The mini player opened by itself when the tab is left while playing (lib/compact.ts): on until turned off. */
  autoMini: readStored(STORAGE_KEYS.autoMini) !== "off",
  /** A phone classifies its folders' songs only while it charges (lib/charging.ts): on until turned off. */
  classifyOnlyCharging: readStored(STORAGE_KEYS.classifyOnlyCharging) !== "off",
  /** A radio of a server's music chooses from that server's other music open too: on until turned off. */
  suggestShared: readStored(STORAGE_KEYS.suggestShared) !== "off"
});

function apply(): void {
  document.documentElement.dataset.theme = preferences.theme;
  document.documentElement.dataset.look = preferences.look;
  document.documentElement.lang = preferences.language;
  document.documentElement.dataset.density = preferences.density;
}
apply();
preferences.$onAny(apply);

// The landing page turns its tone and its look, and the embedded app's with them (saved nowhere):
// what plays goes on playing.
if (isEmbed) {
  window.addEventListener("message", (event) => {
    const data = event.data as { type?: string; tone?: string; look?: string } | null;
    if (event.origin !== location.origin) return;
    if (data?.type === "jackbird:tone" && (data.tone === "light" || data.tone === "dark")) preferences.theme = data.tone;
    if (data?.type === "jackbird:look" && (data.look === "deck" || data.look === "colibri")) preferences.look = data.look;
  });
}

if (typeof matchMedia === "function") {
  matchMedia(DARK_QUERY).addEventListener("change", (event) => {
    if (!isEmbed && preferences.themeChoice === "auto") {
      preferences.theme = event.matches ? "dark" : "light";
    }
  });
}

/** Tells the engine (lib/workspace.ts sets it, once the engine is there). */
let prefer: (change: PreferencesChange) => void = () => undefined;

export function preferWith(send: (change: PreferencesChange) => void): void {
  prefer = send;
}

/** Tells the engine of a preference another module keeps in its own store (the output's). */
export function tellPreference(change: PreferencesChange): void {
  prefer(change);
}

/** What this browser kept, as the engine reads it (`restorePreferences`; leniently: a value missing or not understood takes its default). */
export function preferencesKept(): Record<string, unknown> {
  return {
    look: lookOf(readStored(STORAGE_KEYS.look)),
    tone: storedTheme() ?? "auto",
    language: storedLanguage() ?? "",
    density: readStored(STORAGE_KEYS.density),
    shownViews: readStored(STORAGE_KEYS.shownViews),
    songsInFolders: songsShown(STORAGE_KEYS.songsInFolders),
    songsInViews: songsShown(STORAGE_KEYS.songsInViews),
    articlesLast: readStored(STORAGE_KEYS.articlesLast) !== "off",
    spectrumLook: readStored(STORAGE_KEYS.spectrumLook),
    peakFall: readStored(STORAGE_KEYS.peakFall),
    autoMini: readStored(STORAGE_KEYS.autoMini) !== "off",
    transition: readStored(STORAGE_KEYS.transition),
    crossfadeSeconds: readStored(STORAGE_KEYS.crossfadeSeconds),
    output: readStored(STORAGE_KEYS.output),
    outputDevice: readStored(STORAGE_KEYS.outputDevice) ?? "",
    bitPerfect: readStored(STORAGE_KEYS.phoneBitPerfect) === "on",
    ownPlayer: readStored(STORAGE_KEYS.phoneOwnPlayer) === "on",
    classifyOnlyCharging: readStored(STORAGE_KEYS.classifyOnlyCharging) !== "off",
    suggestShared: readStored(STORAGE_KEYS.suggestShared) !== "off",
    renamePattern: readStored(STORAGE_KEYS.renamePattern),
    renameDirection: readStored(STORAGE_KEYS.renameDirection),
    dropPattern: readStored(STORAGE_KEYS.dropPattern),
    dropReadPattern: readStored(STORAGE_KEYS.dropReadPattern),
    dropCompilationPattern: readStored(STORAGE_KEYS.dropCompilationPattern),
    lookupSources: readStored(STORAGE_KEYS.lookupSources),
    smartLists: storedJson(STORAGE_KEYS.smartLists)
  };
}

/** A JSON value kept under `key`; none when there is none, or it is not JSON (the engine reads it leniently). */
function storedJson(key: string): unknown {
  const text = readStored(key);
  if (!text) return undefined;
  try {
    return JSON.parse(text);
  } catch {
    return undefined;
  }
}

/** Keeps `value` under `key` ("" forgets it), unless it is kept already. */
function keep(key: string, value: string): void {
  if (readStored(key) === (value || null)) return;
  if (value) writeStored(key, value);
  else removeStored(key);
}

/** The preferences the engine sent: this store follows them, and this browser keeps them. */
export function followPreferences(sent: Preferences): void {
  if (!isEmbed) preferences.look = lookOf(sent.look);
  preferences.themeChoice = sent.tone;
  if (!isEmbed) preferences.theme = sent.tone === "auto" ? systemTheme() : sent.tone;
  preferences.language = embeddedLanguage() ?? LANGUAGES.find((language) => language === sent.language) ?? browserLanguage();
  preferences.density = sent.density;
  preferences.shownViews = sent.shownViews;
  preferences.songsInFolders = sent.songsInFolders;
  preferences.songsInViews = sent.songsInViews;
  preferences.articlesLast = sent.articlesLast;
  preferences.spectrumLook = sent.spectrumLook;
  preferences.peakFall = sent.peakFall;
  preferences.autoMini = sent.autoMini;
  preferences.classifyOnlyCharging = sent.classifyOnlyCharging;
  preferences.suggestShared = sent.suggestShared;
  preferences.transition = sent.transition;
  preferences.crossfadeSeconds = sent.crossfadeSeconds;
  if (isEmbed) return;
  const onOff = (on: boolean): string => (on ? "on" : "off");
  keep(STORAGE_KEYS.look, sent.look === "colibri" ? "colibri" : "");
  keep(STORAGE_KEYS.theme, sent.tone === "auto" ? "" : sent.tone);
  keep(STORAGE_KEYS.language, sent.language);
  keep(STORAGE_KEYS.density, sent.density);
  keep(STORAGE_KEYS.shownViews, sent.shownViews.join(","));
  keep(STORAGE_KEYS.songsInFolders, onOff(sent.songsInFolders));
  keep(STORAGE_KEYS.songsInViews, onOff(sent.songsInViews));
  keep(STORAGE_KEYS.articlesLast, onOff(sent.articlesLast));
  keep(STORAGE_KEYS.spectrumLook, sent.spectrumLook);
  keep(STORAGE_KEYS.peakFall, sent.peakFall);
  keep(STORAGE_KEYS.autoMini, onOff(sent.autoMini));
  keep(STORAGE_KEYS.transition, sent.transition);
  keep(STORAGE_KEYS.crossfadeSeconds, String(sent.crossfadeSeconds));
  keep(STORAGE_KEYS.output, sent.output);
  keep(STORAGE_KEYS.outputDevice, sent.outputDevice);
  keep(STORAGE_KEYS.phoneBitPerfect, sent.bitPerfect ? "on" : "");
  keep(STORAGE_KEYS.phoneOwnPlayer, sent.ownPlayer ? "on" : "");
  keep(STORAGE_KEYS.classifyOnlyCharging, sent.classifyOnlyCharging ? "" : "off");
  keep(STORAGE_KEYS.suggestShared, sent.suggestShared ? "" : "off");
  keep(STORAGE_KEYS.renamePattern, sent.renamePattern);
  keep(STORAGE_KEYS.renameDirection, sent.renameDirection);
  keep(STORAGE_KEYS.dropPattern, sent.dropPattern);
  keep(STORAGE_KEYS.dropReadPattern, sent.dropReadPattern);
  keep(STORAGE_KEYS.dropCompilationPattern, sent.dropCompilationPattern);
  keep(STORAGE_KEYS.lookupSources, sent.lookupSources.join(","));
  keep(STORAGE_KEYS.smartLists, sent.smartLists?.length ? JSON.stringify(sent.smartLists) : "");
}

/** Deck's look, or Colibrí's. */
export function setLook(look: Look): void {
  preferences.look = look;
  prefer({ look });
}

export function setTheme(theme: Theme): void {
  preferences.theme = theme;
  preferences.themeChoice = theme;
  prefer({ tone: theme });
}

/** The tone chosen in Settings: "auto" forgets the saved one and follows the system's. */
export function setThemeChoice(choice: ThemeChoice): void {
  if (choice !== "auto") return setTheme(choice);
  preferences.themeChoice = "auto";
  if (!isEmbed) preferences.theme = systemTheme();
  prefer({ tone: "auto" });
}

export function toggleTheme(): void {
  setTheme(preferences.theme === "dark" ? "light" : "dark");
}

/** Shows the songs in Files, or only its folders (a song reached through Details). */
export function setSongsInFolders(on: boolean): void {
  preferences.songsInFolders = on;
  prefer({ songsInFolders: on });
}

/** Shows the songs in the library's other views, or only their groups (a song reached through Details). */
export function setSongsInViews(on: boolean): void {
  preferences.songsInViews = on;
  prefer({ songsInViews: on });
}

/** Names the artists' groups with "The" last ("Beatles, The"), or as tagged. */
export function setArticlesLast(on: boolean): void {
  preferences.articlesLast = on;
  prefer({ articlesLast: on });
}

/** Whether the mini player opens by itself when the tab is left while playing. */
export function setAutoMini(on: boolean): void {
  preferences.autoMini = on;
  prefer({ autoMini: on });
}

/** Whether a phone classifies its folders' songs only while it charges. */
export function setClassifyOnlyCharging(on: boolean): void {
  preferences.classifyOnlyCharging = on;
  prefer({ classifyOnlyCharging: on });
}

export function setSuggestShared(on: boolean): void {
  preferences.suggestShared = on;
  prefer({ suggestShared: on });
}

/** Shows a view's key in the library's head, or hides it; the last one shown stays. */
export function showView(view: LibraryView, on: boolean): void {
  preferences.shownViews = toggledView(preferences.shownViews, view, on);
  prefer({ showView: { view, on } });
}

/** How tall the lists' rows are. */
export function setDensity(density: Density): void {
  preferences.density = density;
  prefer({ density });
}

/** How the display's spectrum draws its columns. */
export function setSpectrumLook(look: SpectrumLook): void {
  preferences.spectrumLook = look;
  prefer({ spectrumLook: look });
}

/** How one song follows another (the engine tells each player: lib/player.ts). */
export function setTransition(transition: Transition): void {
  preferences.transition = transition;
  prefer({ transition });
}

/** The crossfade's length, in whole seconds from 1 to 12. */
export function setCrossfadeSeconds(seconds: number): void {
  preferences.crossfadeSeconds = crossfadeSecondsOf(seconds);
  prefer({ crossfadeSeconds: preferences.crossfadeSeconds });
}

/** How the display spectrum's peaks fall, or none. */
export function setPeakFall(fall: PeakFall): void {
  preferences.peakFall = fall;
  prefer({ peakFall: fall });
}

export function setLanguage(language: Language): void {
  preferences.language = language;
  prefer({ language });
}
