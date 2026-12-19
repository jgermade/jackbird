import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { aheadAfter, insideLevel, NOTHING_AHEAD, type Ahead, type LevelPanel } from "./levels.ts";
import type { WizardTreeRow } from "../types.ts";

const row = (key: string) => ({ key }) as WizardTreeRow;
const panel = (parentKey: string | null): LevelPanel => ({ parentKey, rows: [] });
const keys = (ahead: Ahead) => ({ levels: ahead.levels.map((one) => one.key), panels: ahead.panels.map((one) => one.parentKey) });

// Artists › an artist › an album: three levels open, four panels.
const open = [row("artist"), row("album"), row("disc")];
const panels = [panel(null), panel("artist"), panel("album"), panel("disc")];

describe("aheadAfter", () => {
  it("keeps the levels left, from the shallowest, with the panels that listed what they hold", () => {
    const one = aheadAfter(open, panels, open.slice(0, 2), NOTHING_AHEAD, true);
    assert.deepEqual(keys(one), { levels: ["disc"], panels: ["disc"] });
    const two = aheadAfter(open.slice(0, 2), panels.slice(0, 3), open.slice(0, 1), one, true);
    assert.deepEqual(keys(two), { levels: ["album", "disc"], panels: ["album", "disc"] });
    assert.deepEqual(keys(aheadAfter(open, panels, [], NOTHING_AHEAD, true)), { levels: ["artist", "album", "disc"], panels: ["artist", "album", "disc"] });
  });

  it("takes the first one ahead entered again off it", () => {
    const ahead = aheadAfter(open, panels, open.slice(0, 1), NOTHING_AHEAD, true);
    const back = aheadAfter(open.slice(0, 1), panels.slice(0, 2), open.slice(0, 2), ahead, true);
    assert.deepEqual(keys(back), { levels: ["disc"], panels: ["disc"] });
  });

  it("leaves nothing ahead once another folder is entered, or the list is another", () => {
    const ahead = aheadAfter(open, panels, open.slice(0, 1), NOTHING_AHEAD, true);
    assert.equal(aheadAfter(open.slice(0, 1), panels.slice(0, 2), [row("artist"), row("other")], ahead, true), NOTHING_AHEAD);
    assert.equal(aheadAfter(open.slice(0, 1), panels.slice(0, 2), open.slice(0, 1), ahead, false), NOTHING_AHEAD);
    assert.equal(aheadAfter(open.slice(0, 1), panels.slice(0, 2), [row("elsewhere")], ahead, true), NOTHING_AHEAD);
  });

  it("is as it was while the levels open are", () => {
    const ahead = aheadAfter(open, panels, open.slice(0, 1), NOTHING_AHEAD, true);
    assert.equal(aheadAfter(open.slice(0, 1), panels.slice(0, 2), [row("artist")], ahead, true), ahead);
  });
});

describe("insideLevel", () => {
  it("keeps the row chosen under a level as it is left", () => {
    assert.deepEqual(insideLevel("band", ["rock", "band"], [null, "rock", "band", "first"]), { levels: [], current: "first" });
  });

  it("keeps the levels entered under it, and the row chosen in the last", () => {
    assert.deepEqual(insideLevel("rock", ["rock", "band", "first"], [null, "rock", "band", "first", "disc"]), { levels: ["band", "first"], current: "disc" });
    assert.deepEqual(insideLevel("rock", ["rock", "band"], [null, "rock", "band"]), { levels: ["band"], current: null });
  });

  it("keeps nothing when nothing was open inside it, or it was not in the trail", () => {
    assert.equal(insideLevel("band", ["rock", "band"], [null, "rock", "band"]), null);
    assert.equal(insideLevel("band", ["rock"], [null, "rock"]), null);
  });
});
