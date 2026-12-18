import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { knownView, parseSessionTabs, parseViewState, sessionTabsOf } from "./session.ts";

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
    assert.equal(knownView("artists"), "albumsByArtist");
    assert.equal(knownView("playlists"), "playlists");
    assert.equal(knownView("songs"), "playlists");
    assert.equal(knownView("nope"), "files");
    assert.equal(knownView(undefined), "files");
  });
});
