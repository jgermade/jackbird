import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { DEFAULT_ROCKBOX_LAYOUT, IPOD_DATABASES, folded, isRockboxSendable, rockboxFolder, rockboxPlace, rockboxShown, sendableTo, formatDriveSize, inGroups, ipodModel, ipodUsage, libraryCounts, rockboxLibraryPaths, usageParts, ipodCoverName, ipodSongMetadata, isSendable, likelyDuplicates, songKey } from "./ipod.ts";
import { isAudioFile } from "./formats.ts";
import { emptyMetadata } from "./metadata.ts";

describe("sending to an iPod", () => {
  it("folds names: case, accents, spaces and punctuation aside", () => {
    assert.equal(folded("Don’t Stop Me Now"), "dontstopmenow");
    assert.equal(folded("Mañana"), "manana");
    assert.equal(folded("Électrique!"), "electrique");
    assert.equal(folded("東京"), "東京");
    assert.equal(folded(" - "), "");
    assert.equal(songKey({ title: "Blue Eyes", artist: "Elton John" }), songKey({ title: "blue eyes", artist: "ELTON JOHN" }));
  });

  it("finds the songs the iPod has already", () => {
    const existing = [
      { title: "Self Esteem", artist: "The Offspring" },
      { title: "Blue Eyes", artist: "Elton John" }
    ];
    const candidates = [
      { title: "self esteem", artist: "the offspring" },
      { title: "Bad Habit", artist: "The Offspring" },
      { title: "Blue Eyes", artist: "Someone Else" },
      { title: "Blue  Eyes!", artist: "Elton John" }
    ];
    assert.deepEqual(likelyDuplicates(candidates, existing), [0, 3]);
  });

  it("finds one file sent twice, and never a song without a title", () => {
    const twice = [
      { title: "One", artist: "A" },
      { title: "one", artist: "a" },
      { title: "", artist: "A" },
      { title: "", artist: "A" }
    ];
    assert.deepEqual(likelyDuplicates(twice, [{ title: "", artist: "A" }]), [1]);
    assert.deepEqual(likelyDuplicates([], []), []);
  });

  it("sends MP3s only", () => {
    assert.equal(isSendable("Rock/Song.mp3"), true);
    assert.equal(isSendable("Rock/Song.MP3"), true);
    assert.equal(isSendable("Rock/Song.flac"), false);
    assert.equal(isSendable("Rock/mp3"), false);
    assert.equal(isSendable("Rock/Song.m4a"), true);
    assert.equal(isSendable("Rock/Song.M4A", { bits: 0 }), true);
    assert.equal(isSendable("Rock/Lossless.m4a", { bits: 16 }), false);
    assert.equal(isSendable("Rock/Song.mp3", { bits: 16 }), true);
  });

  it("places a song in Rockbox's library by the owner's layout: its format's folder of Music, Artist - Album, then track and title", () => {
    const metadata = { ...emptyMetadata(), title: "Ties That Bind", artist: "Alter Bridge", album: "Blackbird", trackNumber: "1/13" };
    const place = rockboxPlace("x.flac", metadata);
    assert.deepEqual(place, { folder: "Music/%format%", path: "Alter Bridge - Blackbird/01 - Ties That Bind.flac" });
    assert.equal(rockboxShown(place), "Music/flac/Alter Bridge - Blackbird/01 - Ties That Bind.flac");
    // A compilation in its album's folder, each song with its artist; names made safe.
    const compilation = { ...metadata, album: "Hits: 2001", compilation: "1", artist: "AC/DC" };
    assert.equal(rockboxPlace("y.mp3", compilation).path, "Hits_ 2001/01 - AC_DC - Ties That Bind.mp3");
    // Empty fields leave no stray separators; a blank pattern leaves the file its name.
    assert.equal(rockboxPlace("z.m4a", { ...emptyMetadata(), title: "Alone" }).path, "Alone.m4a");
    assert.equal(rockboxPlace("z.m4a", metadata, { ...DEFAULT_ROCKBOX_LAYOUT, pattern: " " }).path, "z.m4a");
    assert.equal(isRockboxSendable("a/b.FLAC"), true);
    assert.equal(isRockboxSendable("a/b.m4a"), true);
    assert.equal(isRockboxSendable("a/b.wav"), false);
  });

  it("follows the person's root folders and patterns, the compilations' for a compilation", () => {
    const metadata = { ...emptyMetadata(), title: "Ties That Bind", artist: "Alter Bridge", album: "Blackbird", trackNumber: "1" };
    const layout = { root: " Música / %FORMAT% ", pattern: "%album%/%title%", compilationRoot: "Recopilaciones", compilationPattern: "%album%/%artist% - %title%" };
    assert.deepEqual(rockboxPlace("a.MP3", metadata, layout), { folder: "Música/%format%", path: "Blackbird/Ties That Bind.MP3" });
    assert.equal(rockboxShown(rockboxPlace("a.MP3", metadata, layout)), "Música/mp3/Blackbird/Ties That Bind.MP3");
    const compilation = { ...metadata, compilation: "1" };
    assert.deepEqual(rockboxPlace("a.mp3", compilation, layout), { folder: "Recopilaciones", path: "Blackbird/Alter Bridge - Ties That Bind.mp3" });
    // The compilations' pair, when blank, is everyone's.
    assert.deepEqual(rockboxPlace("a.mp3", compilation, { ...layout, compilationRoot: "", compilationPattern: "" }), { folder: "Música/%format%", path: "Blackbird/Ties That Bind.mp3" });
  });

  it("refuses a root folder that is none of Rockbox's: the drive's root, Apple's folder, a hidden one", () => {
    assert.equal(rockboxFolder("Music/%format%"), "Music/%format%");
    assert.equal(rockboxFolder("/Music//Rock: Live/"), "Music/Rock_ Live");
    for (const root of ["", " / ", "iPod_Control", "IPOD_CONTROL/Music", ".rockbox", "Music/../x", "Music/.x"]) {
      assert.equal(rockboxFolder(root), "", root);
    }
    assert.equal(isRockboxSendable("a/b.FLAC"), true);
    assert.equal(isRockboxSendable("a/b.m4a"), true);
    assert.equal(isRockboxSendable("a/b.wav"), false);
  });

  it("takes for each library what it can have", () => {
    const one = { root: "/m", name: "", metadata: emptyMetadata(), title: "", artist: "" };
    const candidates = [
      { ...one, path: "a.mp3", apple: true, rockbox: true },
      { ...one, path: "b.flac", apple: false, rockbox: true },
      { ...one, path: "c.wav", apple: false, rockbox: false }
    ];
    assert.deepEqual(sendableTo(candidates, "apple"), { files: [candidates[0]], skipped: 2 });
    assert.deepEqual(sendableTo(candidates, "rockbox"), { files: candidates.slice(0, 2), skipped: 1 });
  });
});

describe("an iPod in a browser", () => {
  it("looks for the compressed database first", () => {
    assert.deepEqual(IPOD_DATABASES, ["iPod_Control/iTunes/iTunesCDB", "iPod_Control/iTunes/iTunesDB"]);
  });

  it("names covers as the desktop app does", () => {
    // The names src-tauri/src/ipod.rs's cover_name gives (FNV-1a over the UTF-8, two seeds).
    assert.equal(ipodCoverName("/Volumes/NANO", 215), "d924c6d434529eaa-d7.png");
    assert.equal(ipodCoverName("NANO ñ", 215), "5882b531507a5007-d7.png");
    assert.notEqual(ipodCoverName("NANO", 1), ipodCoverName("NANO", 2));
  });

  it("gives a listed song's fields, its cover by reference", () => {
    const song = {
      title: "First song",
      artist: "The Fixtures",
      album: "Fixtures",
      albumArtist: "The Fixtures",
      genre: "Rock",
      year: "2024",
      trackNumber: "1/2",
      discNumber: "1/1",
      compilation: false
    };
    assert.deepEqual(ipodSongMetadata(song, "d924c6d434529eaa-64.png"), {
      title: "First song",
      artist: "The Fixtures",
      album: "Fixtures",
      year: "2024",
      genre: "Rock",
      trackNumber: "1/2",
      discNumber: "1/1",
      albumArtist: "The Fixtures",
      compilation: "",
      composer: "",
      comment: "",
      lyrics: "",
      bpm: "",
      coverDataUrl: "jackbird-cover:d924c6d434529eaa-64.png"
    });
    const other = ipodSongMetadata({ ...song, compilation: true }, null);
    assert.equal(other.compilation, "1");
    assert.equal(other.coverDataUrl, null);
  });

  it("splits a list into groups", () => {
    assert.deepEqual(inGroups([1, 2, 3, 4, 5], 2), [[1, 2], [3, 4], [5]]);
    assert.deepEqual(inGroups([], 10), []);
    assert.deepEqual(inGroups([1, 2], 0), [[1], [2]]);
  });
});

describe("an iPod's foot and sheet", () => {
  it("tells the model from the family or the checksum", () => {
    assert.equal(ipodModel({ familyId: "18", checksum: 3 }), "nano7");
    assert.equal(ipodModel({ familyId: null, checksum: 3 }), "nano67");
    assert.equal(ipodModel({ familyId: "99", checksum: 2 }), "nano5");
    assert.equal(ipodModel({ familyId: null, checksum: 1 }), "hash58");
    assert.equal(ipodModel({ familyId: null, checksum: 0 }), "older");
    assert.equal(ipodModel({ familyId: null, checksum: null }), "unknown");
  });

  it("works out the space used", () => {
    assert.deepEqual(ipodUsage(1000, 250, 600), { total: 1000, free: 250, used: 750, fraction: 0.75, music: 600 });
    assert.deepEqual(ipodUsage(null, null, 600), { total: null, free: null, used: null, fraction: null, music: 600 });
    assert.deepEqual(ipodUsage(0, 0, 1), { total: null, free: null, used: null, fraction: null, music: 1 });
    assert.equal(ipodUsage(100, 200, 0).used, 0);
  });

  it("splits the used space by content", () => {
    const used = ipodUsage(1000, 200, 500);
    assert.deepEqual(usageParts(used, { artwork: 50, photos: 0, rockbox: 100 }), [
      { kind: "music", bytes: 500 },
      { kind: "covers", bytes: 50 },
      { kind: "rockbox", bytes: 100 },
      { kind: "other", bytes: 150 }
    ]);
    // What is known can be more than the system counts as used: no negative "other".
    assert.deepEqual(usageParts(ipodUsage(1000, 600, 500), { artwork: null, photos: null, rockbox: null }), [{ kind: "music", bytes: 500 }]);
    assert.deepEqual(usageParts(ipodUsage(null, null, 500), { artwork: 1, photos: 1, rockbox: 1 }), []);
  });

  it("counts songs, albums and artists", () => {
    const song = (album: string, artist: string, albumArtist = "", size = 10) => ({ size, metadata: { album, artist, albumArtist } });
    assert.deepEqual(
      libraryCounts([song("Fixtures", "The Fixtures"), song("fixtures", "The Fixtures"), song("Other", "Guest", "The Fixtures"), song("", ""), song("Fixtures", "Someone else")]),
      { songs: 5, albums: 3, artists: 3, bytes: 50 }
    );
    assert.deepEqual(libraryCounts([]), { songs: 0, albums: 0, artists: 0, bytes: 0 });
  });

  it("formats a drive's sizes as its system does", () => {
    assert.equal(formatDriveSize(15_803_000_000, "en"), "15.8 GB");
    assert.equal(formatDriveSize(15_803_000_000, "es"), "15,8 GB");
    assert.equal(formatDriveSize(980_000_000, "en"), "980 MB");
    assert.equal(formatDriveSize(1_500, "en"), "1.5 KB");
  });
});

describe("an iPod's Rockbox library", () => {
  it("holds the drive's files as Rockbox's database does", () => {
    const drive = [
      "Music/A/01.mp3",
      "Music/A/._01.mp3",
      ".rockbox/rocks/viewers/x.rock",
      ".Trashes/501/old.mp3",
      "iPod_Control/Music/F00/ABCD.mp3",
      "IPOD_CONTROL/Music/F01/EFGH.m4a",
      "Podcasts/database.ignore",
      "Podcasts/show/1.mp3",
      "Podcasts/keep/database.unignore",
      "Podcasts/keep/2.mp3",
      "Podcasts/keep/deeper/3.mp3",
      "database.ignore.txt",
      "song.mp3"
    ];
    assert.deepEqual(rockboxLibraryPaths(drive), [
      "Music/A/01.mp3",
      "Podcasts/keep/database.unignore",
      "Podcasts/keep/2.mp3",
      "Podcasts/keep/deeper/3.mp3",
      "database.ignore.txt",
      "song.mp3"
    ]);
  });

  it("leaves out the whole drive when its root says so", () => {
    assert.deepEqual(rockboxLibraryPaths(["database.ignore", "Music/a.mp3"]), []);
  });

  it("has as songs the MP3, FLAC and M4A it holds, by the app's own rule", () => {
    // RECORD/2026-11-28.aac-m4a.WIP.md, A7: AAC and Apple Lossless, which Rockbox plays, too.
    const drive = ["Music/A/01.m4a", "Music/A/02.flac", "Music/A/03.mp3", "Music/A/cover.jpg", "Music/A/book.m4b", "iPod_Control/Music/F01/EFGH.m4a"];
    assert.deepEqual(rockboxLibraryPaths(drive).filter(isAudioFile), ["Music/A/01.m4a", "Music/A/02.flac", "Music/A/03.mp3"]);
  });
});
