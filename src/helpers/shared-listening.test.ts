import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { caughtUp, songAhead, songsAfter, strayed, whenEnded, whenJoining, whenTold } from "./shared-listening.ts";
import { DEFAULT_PERMISSIONS, type SharedQueue, type SharedSong } from "./shared-queue.ts";

const song = (id: number, lengthMs = 180_000): SharedSong => ({ id, path: `@1/${id}.mp3`, title: `${id}`, artist: "", lengthMs, by: 1, byName: null, added: 0 });

const queue = (...ids: number[]): SharedQueue => ({
  creator: 1,
  creatorName: null,
  permissions: DEFAULT_PERMISSIONS,
  inARow: 3,
  songs: ids.map((id) => song(id)),
  started: 0,
  paused: null,
  version: 1
});

describe("whenTold", () => {
  it("joins at the second the song is at, or from its start when it has just begun", () => {
    assert.deepEqual(whenTold(queue(1, 2), null, 42_000), { kind: "play", song: song(1), at: 42_000 });
    assert.deepEqual(whenTold(queue(1, 2), null, 4_999), { kind: "play", song: song(1), at: 0 });
  });

  it("goes on with its own song when it is the one playing, or one after it (ahead)", () => {
    assert.deepEqual(whenTold(queue(1, 2), 1, 90_000), { kind: "keep" });
    assert.deepEqual(whenTold(queue(1, 2, 3), 3, 90_000), { kind: "keep" });
  });

  it("jumps to the new song when its own is skipped, removed or long over", () => {
    // Its own song (7) is no longer in the queue: told within 5 s, from the start.
    assert.deepEqual(whenTold(queue(2, 3), 7, 1_200), { kind: "play", song: song(2), at: 0 });
    // Told late (a device that lost the network): at the second it is at.
    assert.deepEqual(whenTold(queue(2, 3), 7, 30_000), { kind: "play", song: song(2), at: 30_000 });
  });

  it("is silent with no song, or told after the song ended", () => {
    assert.deepEqual(whenTold(null, 1, 0), { kind: "silent" });
    assert.deepEqual(whenTold(queue(), null, 0), { kind: "silent" });
    assert.deepEqual(whenTold(queue(1), null, 180_000), { kind: "silent" });
  });
});

describe("whenJoining", () => {
  it("starts at the second the song is at, even near its start", () => {
    assert.deepEqual(whenJoining(queue(1, 2), 3_000), { kind: "play", song: song(1), at: 3_000 });
    assert.deepEqual(whenJoining(queue(1), 180_000), { kind: "silent" });
    assert.deepEqual(whenJoining(null, 0), { kind: "silent" });
  });
});

describe("whenEnded", () => {
  it("goes on to the next it knows without waiting, from its start", () => {
    assert.deepEqual(whenEnded(queue(1, 2), 1, 179_000), { kind: "play", song: song(2), at: 0 });
    assert.deepEqual(whenEnded(queue(1), 1, 179_000), { kind: "silent" });
  });

  it("takes the queue as told when its song is gone from it", () => {
    assert.deepEqual(whenEnded(queue(4, 5), 1, 10_000), { kind: "play", song: song(4), at: 10_000 });
  });
});

describe("songAhead", () => {
  it("is the song after one's own", () => {
    assert.deepEqual(songAhead(queue(1, 2), 1), song(2));
    assert.equal(songAhead(queue(1), 1), null);
    assert.equal(songAhead(queue(1, 2), null), null);
    assert.equal(songAhead(null, 1), null);
  });
});

describe("caughtUp", () => {
  // Songs of 180 s, the first started at 0.
  it("drops the songs whose time is up, the next started when they ended", () => {
    const now = caughtUp(queue(1, 2, 3), 400_000);
    assert.deepEqual(now?.songs.map((one) => one.id), [3]);
    assert.equal(now?.started, 360_000);
    assert.deepEqual(caughtUp(queue(1, 2), 999_000)?.songs, []);
  });

  it("is the queue itself while its song plays, paused, or with none", () => {
    const playing = queue(1, 2);
    assert.equal(caughtUp(playing, 179_999), playing);
    const paused = { ...queue(1, 2), paused: 10_000 };
    assert.equal(caughtUp(paused, 999_000), paused);
    assert.equal(caughtUp(null, 0), null);
  });
});

describe("strayed", () => {
  it("is a song that starts long after the one playing", () => {
    assert.equal(strayed(queue(1, 2), 2, 60_000), true);
    assert.equal(strayed(queue(1, 2, 3), 3, 179_000), true);
  });

  it("is not one a little ahead, the one playing, or one not in the queue", () => {
    assert.equal(strayed(queue(1, 2), 2, 175_000), false);
    assert.equal(strayed(queue(1, 2), 1, 0), false);
    assert.equal(strayed(queue(1, 2), 9, 0), false);
    assert.equal(strayed(null, null, 0), false);
  });
});

describe("songsAfter", () => {
  it("is what follows one's own, up to a count", () => {
    assert.deepEqual(songsAfter(queue(1, 2, 3, 4), 1, 2), [song(2), song(3)]);
    assert.deepEqual(songsAfter(queue(1, 2), 2, 5), []);
    assert.deepEqual(songsAfter(queue(1, 2), 9, 5), []);
    assert.deepEqual(songsAfter(null, 1, 5), []);
  });
});
