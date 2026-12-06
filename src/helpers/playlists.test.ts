import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { LIKED_PATH, decodePlaylist, isLiked, isLikedPath, likedOf } from "./playlists.ts";

describe("files", () => {
  it("reads .m3u8 as UTF-8, and .m3u as UTF-8 or else Windows-1252", () => {
    const utf8 = new TextEncoder().encode("Café.mp3\n");
    assert.equal(decodePlaylist(utf8, "x.m3u8"), "Café.mp3\n");
    assert.equal(decodePlaylist(utf8, "x.m3u"), "Café.mp3\n");
    assert.equal(decodePlaylist(new Uint8Array([0x43, 0x61, 0x66, 0xe9]), "x.m3u"), "Café");
  });
});

describe("liked", () => {
  const entry = { path: "Jazz/So What.mp3", raw: "Jazz/So What.mp3" };
  const other = { path: "Playlists/Road.m3u8", name: "Road", entries: [entry] };
  const liked = { path: LIKED_PATH, name: "Liked", entries: [entry] };

  it("knows the liked list by its path, whatever its case", () => {
    assert.equal(isLikedPath(LIKED_PATH), true);
    assert.equal(isLikedPath("LIKED.M3U8"), true);
    assert.equal(isLikedPath("Playlists/Liked.m3u8"), false);
    assert.equal(likedOf([other]), null);
  });

  it("says whether a track is in it", () => {
    assert.equal(isLiked([other, liked], entry.path), true);
    assert.equal(isLiked([other], entry.path), false);
  });
});
