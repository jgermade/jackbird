// Searching the songs of the open tab (helpers/search.ts). On a phone, pulled down from the top of
// the library or of Details, a field under the tabs with its results over the panes
// (views/search-bar.html); on a computer, a dialog (views/search-dialog.html), opened with its key
// in the tabs' bar, Ctrl or ⌘ with F, or "/". A few artists and albums first (their name, or the
// album's and its artist's), then the songs, each read as a row of the queue: the cover, the
// title, "artist - album" under it, and the length in its codec's colour. Choosing a song shows it
// in Details, scrolled to it (lib/workspace.ts `revealTrack`); an artist or an album, its group in
// Artists or Albums (`goToGroup`). See
// RECORD/2026-11-03.deck-design-system.WIP.md (2026-11-20).

import { $computed, $reactive } from "jq79";
import { Opaque } from "./opaque";
import { ui } from "./ui";
import { act, shelf } from "./ui-engine/library";
import type {
  SearchGroup,
  SearchResult,
  SearchSuggestion,
} from "./ui-engine/library-wire";
import { library } from "./library";
import { goToGroup, revealTrack } from "./workspace";

export type { SearchGroup, SearchResult, SearchSuggestion };

/** As many results as are drawn: past them, the count says how many more (the engine's `SEARCH_LIMIT`). */
export const SEARCH_LIMIT = 200;

export const search = $reactive({
  open: false,
  query: "",
});

/** What was typed, given to the engine (crates/ui-engine/src/library/find.rs), which searches the active root. */
export function setQuery(query: string): void {
  search.query = query;
  act({ type: "search", query });
}

/** The search kept as a smart list (RECORD/2026-12-15.song-classification.WIP.md, 2d): the engine names it, keeps it with the preferences and says so. */
export function saveSmartList(): void {
  act({ type: "saveSmartList" });
}

type Found = {
  artists: SearchGroup[];
  albums: SearchGroup[];
  results: SearchResult[];
  total: number;
  suggestions: SearchSuggestion[];
  canSave: boolean;
};
const NOTHING: Found = {
  artists: [],
  albums: [],
  results: [],
  total: 0,
  suggestions: [],
  canSave: false,
};

/** What the query finds in the open tab: a few artists and albums, the first songs, and how many songs in all. */
export const searchResults = $computed((): Opaque<Found> => {
  const found = shelf.found.data;
  // What the engine found for another query (one typed since, on its way): nothing yet.
  return found.query === search.query && search.query.trim()
    ? shelf.found
    : new Opaque(NOTHING);
});

/** Opens the search, as it was left (its query kept, to go on from it). */
export function openSearch(): void {
  search.open = true;
}

export function closeSearch(): void {
  search.open = false;
}

// When an empty search last closed for losing the focus (`leaveSearch`): pressing the search's key
// takes the focus from the field before its click, so that click must not open it again.
let leftAt = 0;
const LEFT_JUST_NOW_MS = 300;

/** An empty search left (its field lost the focus): it closes. */
export function leaveSearch(): void {
  search.open = false;
  leftAt = Date.now();
}

/** The search's key: it opens the search, and closes it while open. */
export function toggleSearch(): void {
  const justLeft = Date.now() - leftAt < LEFT_JUST_NOW_MS;
  leftAt = 0;
  if (search.open) search.open = false;
  else if (!justLeft) search.open = true;
}

/** An artist or an album chosen: the search closes, and Details shows it (in Artists or Albums). */
export function chooseGroup(trackId: string, kind: "artist" | "album"): void {
  search.open = false;
  goToGroup(trackId, kind);
  ui.pane = "details";
}

/** A result chosen: the search closes, and Details shows the song. */
export function chooseResult(trackId: string): void {
  const id = library.activeRootId;
  search.open = false;
  if (id) revealTrack(id, trackId, true);
}
