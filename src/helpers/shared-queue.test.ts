import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { DEFAULT_PERMISSIONS, isCreator, may, mayTouch, moveDownAfter, moveUpAfter, positionAt, type SharedQueue, type SharedSong } from "./shared-queue.ts";

const ANA = 1;
const LUIS = 2;

const song = (id: number, by: number, lengthMs = 60_000): SharedSong => ({ id, path: `@1/${id}.mp3`, title: `${id}`, artist: "", lengthMs, by, byName: null, added: 0 });

const queue = (songs: SharedSong[], change: Partial<SharedQueue> = {}): SharedQueue => ({
  creator: ANA,
  creatorName: "Ana",
  permissions: DEFAULT_PERMISSIONS,
  inARow: 3,
  songs,
  started: 1_000,
  paused: null,
  version: 1,
  ...change
});

describe("what one may do with the shared queue", () => {
  it("follows its creator's permissions", () => {
    const q = queue([song(1, ANA), song(2, LUIS)]);
    assert.equal(may(q, q.permissions.add, LUIS), true);
    assert.equal(may(q, q.permissions.skip, LUIS), false);
    assert.equal(may(q, q.permissions.skip, ANA), true);
    assert.equal(may(q, q.permissions.pause, ANA), false);
    assert.equal(may(q, "anyone", null), false);
    // One's own song: anyone's to move; another's: the creator's.
    assert.equal(mayTouch(q, q.songs[1], LUIS), true);
    assert.equal(mayTouch(q, q.songs[0], LUIS), false);
    assert.equal(mayTouch(q, q.songs[1], ANA), true);
    assert.equal(isCreator(q, ANA) && !isCreator(q, LUIS) && !isCreator(q, null), true);
  });
});

describe("positionAt", () => {
  it("is where the song playing is by this machine's clock, within the song", () => {
    const q = queue([song(1, ANA)]);
    assert.equal(positionAt(q, 0, 31_000), 30_000);
    // This machine's clock 2 s behind the service's.
    assert.equal(positionAt(q, 2_000, 31_000), 32_000);
    assert.equal(positionAt(q, 0, 500), 0);
    assert.equal(positionAt(q, 0, 99_000), 60_000);
    assert.equal(positionAt(queue([song(1, ANA)], { paused: 11_000 }), 0, 99_000), 10_000);
    assert.equal(positionAt(queue([]), 0, 5_000), 0);
  });
});

describe("moving a song by one place", () => {
  it("names the song it goes after, never before the one playing", () => {
    const q = queue([song(1, ANA), song(2, ANA), song(3, ANA), song(4, ANA)]);
    assert.equal(moveUpAfter(q, q.songs[0]), undefined);
    assert.equal(moveUpAfter(q, q.songs[1]), undefined);
    assert.equal(moveUpAfter(q, q.songs[2]), null);
    assert.equal(moveUpAfter(q, q.songs[3]), 2);
    assert.equal(moveDownAfter(q, q.songs[0]), undefined);
    assert.equal(moveDownAfter(q, q.songs[1]), 3);
    assert.equal(moveDownAfter(q, q.songs[3]), undefined);
  });
});
