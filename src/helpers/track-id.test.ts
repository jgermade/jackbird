// What takes a random source or a maker; the rest is in fixtures/helpers/track-id.json.
import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { newTrackId, withTrackId } from "./track-id.ts";

describe("a track id", () => {
  it("is new each time, a UUID v4", () => {
    assert.match(newTrackId(), /^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/);
    assert.notEqual(newTrackId(), newTrackId());
    assert.equal(newTrackId((bytes) => bytes.fill(0xab)), "abababab-abab-4bab-abab-abababababab");
  });

  it("is made when neither the tags nor the file have one", () => {
    const make = () => "new";
    const none: { title: string; jackbirdTrackId?: string } = { title: "a" };
    const emptied: { title: string; jackbirdTrackId?: string } = { title: "a", jackbirdTrackId: "" };
    assert.equal(withTrackId(none, {}, make).jackbirdTrackId, "new");
    assert.equal(withTrackId(emptied, { jackbirdTrackId: "" }, make).jackbirdTrackId, "new");
  });
});
