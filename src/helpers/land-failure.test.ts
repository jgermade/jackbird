import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { failuresByWhy, isNoSpace, withoutPath } from "./land-failure.ts";

describe("isNoSpace", () => {
  it("knows a full disk in each system's words", () => {
    assert.ok(isNoSpace("Blur/09 Tender.mp3: No space left on device (os error 28)"));
    assert.ok(isNoSpace("There is not enough space on the disk. (os error 112)"));
    assert.ok(isNoSpace("ENOSPC: no space left on device, write"));
    assert.ok(isNoSpace("QuotaExceededError: the quota has been exceeded"));
  });

  it("and nothing else", () => {
    assert.ok(!isNoSpace("Permission denied (os error 13)"));
    assert.ok(!isNoSpace("os error 280"));
    assert.ok(!isNoSpace(""));
  });
});

describe("withoutPath", () => {
  it("takes the song's own path off the front", () => {
    assert.equal(withoutPath("Blur/09 Tender.mp3: Permission denied (os error 13)", "Blur/09 Tender.mp3"), "Permission denied (os error 13)");
    assert.equal(withoutPath("/tmp/stage/Blur/09 Tender.mp3: Read-only file system", "Blur/09 Tender.mp3"), "Read-only file system");
  });

  it("leaves a message that does not start with it", () => {
    assert.equal(withoutPath("full: Blur/09 Tender.mp3: gone", "Blur/09 Tender.mp3"), "full: Blur/09 Tender.mp3: gone");
    assert.equal(withoutPath(" the server said no ", "a.mp3"), "the server said no");
    assert.equal(withoutPath("a.mp3: x", ""), "a.mp3: x");
  });
});

describe("failuresByWhy", () => {
  it("groups the songs by reason, in the order the reasons came", () => {
    const groups = failuresByWhy([
      { from: "a.mp3", why: "full" },
      { from: "b.mp3", why: "denied" },
      { from: "c.mp3", why: "full " },
      { from: "d.mp3", why: "" }
    ]);
    assert.deepEqual(groups, [
      { why: "full", from: ["a.mp3", "c.mp3"] },
      { why: "denied", from: ["b.mp3"] },
      { why: "", from: ["d.mp3"] }
    ]);
    assert.deepEqual(failuresByWhy([]), []);
  });
});
