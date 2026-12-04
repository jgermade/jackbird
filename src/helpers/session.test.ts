import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { knownView, parsePlaybackState, parseSessionTabs, parseViewState, sessionTabsOf } from "./session.ts";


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
