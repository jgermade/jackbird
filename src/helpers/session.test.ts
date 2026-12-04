import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { knownView, parsePlaybackState, parseSessionTabs, parseViewState, sameSession, sessionOf, sessionTabsOf } from "./session.ts";

// Handles as a native host keeps them (a folder's path): a value, so that the shared fixture
// (fixtures/helpers/session.json) carries them. A browser's, an object, is compared as itself below.
const music = "/home/me/Music";
const podcasts = "/home/me/Podcasts";
const open = [
  { id: "1", label: "Music", source: { saved: music }, groupingMode: "wizard" as const, tracks: [], expandedAlbums: ["Jazz", "Jazz/Miles"], activeRowKey: "folder:Jazz/Miles", view: "files" as const },
  { id: "2", label: "Podcasts", source: { saved: podcasts }, groupingMode: "flat" as const, tracks: [], expandedAlbums: [], activeRowKey: null, view: "artists" as const }
];

describe("sessionOf", () => {
  it("keeps each root's id, label, handle, grouping, open folders and current row, in order, and the active id", () => {
    assert.deepEqual(sessionOf(open, "2"), {
      roots: [
        { id: "1", label: "Music", handle: music, groupingMode: "wizard", expandedAlbums: ["Jazz", "Jazz/Miles"], activeRowKey: "folder:Jazz/Miles", view: "files" },
        { id: "2", label: "Podcasts", handle: podcasts, groupingMode: "flat", expandedAlbums: [], activeRowKey: null, view: "artists" }
      ],
      activeRootId: "2"
    });
  });

  it("is empty with no roots open", () => {
    assert.deepEqual(sessionOf([], null), { roots: [], activeRootId: null });
  });
});

describe("sameSession", () => {
  const saved = sessionOf(open, "1");

  it("differs from nothing saved", () => {
    assert.equal(sameSession(null, saved), false);
  });

  it("is the same for the same roots, whatever else changed in them", () => {
    assert.equal(sameSession(saved, sessionOf(open.map((root) => ({ ...root, tracks: [] })), "1")), true);
  });

  it("differs when a root's view changes, and reads a session saved before views as Files", () => {
    assert.equal(sameSession(saved, sessionOf(open.map((root) => (root.id === "1" ? { ...root, view: "artists" as const } : root)), "1")), false);
    const before = { ...saved, roots: saved.roots.map(({ view: _view, ...root }) => root) };
    assert.equal(sameSession(before, sessionOf(open.map((root) => ({ ...root, view: "files" as const })), "1")), true);
  });

  it("differs when the active root changes", () => {
    assert.equal(sameSession(saved, sessionOf(open, "2")), false);
  });

  it("differs when a root opens or closes", () => {
    assert.equal(sameSession(saved, sessionOf(open.slice(0, 1), "1")), false);
  });

  it("differs when the order, a label, a handle or the grouping changes", () => {
    assert.equal(sameSession(saved, sessionOf([open[1], open[0]], "1")), false);
    assert.equal(sameSession(saved, sessionOf([{ ...open[0], label: "Música" }, open[1]], "1")), false);
    // Another handle to the same folder, as the browser gives one (a class's object: compared as
    // itself, which JSON cannot carry, so this case stays here).
    class Handle {
      name = "Music";
    }
    assert.equal(sameSession(saved, sessionOf([{ ...open[0], source: { saved: new Handle() as unknown as string } }, open[1]], "1")), false);
    assert.equal(sameSession(saved, sessionOf([open[0], { ...open[1], groupingMode: "wizard" as const }], "1")), false);
  });

  it("differs when a root's open folders or current row change", () => {
    assert.equal(sameSession(saved, sessionOf([{ ...open[0], expandedAlbums: ["Jazz"] }, open[1]], "1")), false);
    assert.equal(sameSession(saved, sessionOf([{ ...open[0], expandedAlbums: ["Jazz", "Rock"] }, open[1]], "1")), false);
    assert.equal(sameSession(saved, sessionOf([{ ...open[0], activeRowKey: "track:t1" }, open[1]], "1")), false);
  });

  it("reads a session saved before folders and rows were kept as having none", () => {
    const old = { roots: [{ id: "2", label: "Podcasts", handle: podcasts, groupingMode: "flat" as const }], activeRootId: "2" };
    assert.equal(sameSession(old, sessionOf([{ ...open[1], view: "files" as const }], "2")), true);
  });
});

describe("parsePlaybackState", () => {
  const queue = { items: [{ rootId: "1", trackId: "a.mp3" }, { rootId: "2", trackId: "b.mp3" }], sourceLabel: "Jazz" };
  const saved = { queue, index: 1, position: 12.5, playing: true };

  it("reads what was saved", () => {
    assert.deepEqual(parsePlaybackState(JSON.stringify(saved)), saved);
  });

  it("keeps which tracks were queued on purpose", () => {
    const marked = { ...saved, queue: { ...queue, items: [{ rootId: "1", trackId: "a.mp3", queued: true }, { rootId: "2", trackId: "b.mp3", queued: "yes" }] } };
    assert.deepEqual(parsePlaybackState(JSON.stringify(marked))?.queue.items, [{ rootId: "1", trackId: "a.mp3", queued: true }, { rootId: "2", trackId: "b.mp3" }]);
  });

  it("reads a queue saved before queues spanned roots, as that root's tracks", () => {
    const old = { queue: { rootId: "1", trackIds: ["a.mp3", "b.mp3"], sourceLabel: "Jazz" }, index: 1, position: 3, playing: false };
    assert.deepEqual(parsePlaybackState(JSON.stringify(old)), {
      queue: { items: [{ rootId: "1", trackId: "a.mp3" }, { rootId: "1", trackId: "b.mp3" }], sourceLabel: "Jazz" },
      index: 1,
      position: 3,
      playing: false
    });
  });

  it("is null for nothing, broken JSON, or something that is not a saved playback", () => {
    const old = { rootId: "1", trackIds: ["a.mp3"], sourceLabel: "Jazz" };
    assert.equal(parsePlaybackState(null), null);
    assert.equal(parsePlaybackState(""), null);
    assert.equal(parsePlaybackState("{"), null);
    assert.equal(parsePlaybackState("[]"), null);
    assert.equal(parsePlaybackState("3"), null);
    assert.equal(parsePlaybackState(JSON.stringify({ ...saved, queue: null })), null);
    assert.equal(parsePlaybackState(JSON.stringify({ ...saved, queue: { ...queue, sourceLabel: 1 } })), null);
    assert.equal(parsePlaybackState(JSON.stringify({ ...saved, queue: { ...queue, items: [] } })), null);
    assert.equal(parsePlaybackState(JSON.stringify({ ...saved, queue: { ...queue, items: [{ rootId: "1" }, { rootId: "2", trackId: "b" }] } })), null);
    assert.equal(parsePlaybackState(JSON.stringify({ ...saved, queue: { ...queue, items: ["a"] } })), null);
    assert.equal(parsePlaybackState(JSON.stringify({ ...saved, queue: { ...old, trackIds: [] } })), null);
    assert.equal(parsePlaybackState(JSON.stringify({ ...saved, queue: { ...old, trackIds: [1] } })), null);
    assert.equal(parsePlaybackState(JSON.stringify({ ...saved, queue: { ...old, rootId: 1 } })), null);
    assert.equal(parsePlaybackState(JSON.stringify({ ...saved, index: 2 })), null);
    assert.equal(parsePlaybackState(JSON.stringify({ ...saved, index: -1 })), null);
    assert.equal(parsePlaybackState(JSON.stringify({ ...saved, index: 0.5 })), null);
    assert.equal(parsePlaybackState(JSON.stringify({ ...saved, position: -1 })), null);
    assert.equal(parsePlaybackState(JSON.stringify({ ...saved, position: "12" })), null);
    assert.equal(parsePlaybackState(JSON.stringify({ ...saved, playing: "yes" })), null);
  });
});

describe("parseViewState", () => {
  it("reads the panel and the scroll positions", () => {
    assert.deepEqual(parseViewState(JSON.stringify({ panel: "details", treeScroll: 120, sheetScroll: 40.5 })), { panel: "details", treeScroll: 120, sheetScroll: 40.5 });
  });

  it("reads anything missing or wrong as the start", () => {
    const start = { panel: "library", treeScroll: 0, sheetScroll: 0 };
    assert.deepEqual(parseViewState(null), start);
    assert.deepEqual(parseViewState("{"), start);
    assert.deepEqual(parseViewState("7"), start);
    assert.deepEqual(parseViewState(JSON.stringify({ panel: "elsewhere", treeScroll: -5, sheetScroll: "x" })), start);
  });
});

describe("session tabs", () => {
  it("keeps each tab's id and name, in order", () => {
    const session = { roots: [{ id: "a", label: "Music", handle: "x", groupingMode: "wizard" as const }, { id: "b", label: "iPod", handle: "y", groupingMode: "wizard" as const }], activeRootId: "b" };
    const tabs = sessionTabsOf(session);
    assert.deepEqual(tabs, [{ id: "a", label: "Music" }, { id: "b", label: "iPod" }]);
    assert.deepEqual(parseSessionTabs(JSON.stringify(tabs)), tabs);
  });

  it("reads none from nothing, from what is not a list, and leaves out what is not a tab", () => {
    assert.deepEqual(parseSessionTabs(null), []);
    assert.deepEqual(parseSessionTabs(""), []);
    assert.deepEqual(parseSessionTabs("{"), []);
    assert.deepEqual(parseSessionTabs('{"id":"a"}'), []);
    assert.deepEqual(parseSessionTabs('[{"id":"a","label":"A"},{"id":1},null,"x"]'), [{ id: "a", label: "A" }]);
  });
});

describe("knownView", () => {
  it("reads a saved view as one there is: Songs, gone, as Lists; the unknown as Files", () => {
    assert.equal(knownView("artists"), "artists");
    assert.equal(knownView("playlists"), "playlists");
    assert.equal(knownView("songs"), "playlists");
    assert.equal(knownView("nope"), "files");
    assert.equal(knownView(undefined), "files");
  });
});
