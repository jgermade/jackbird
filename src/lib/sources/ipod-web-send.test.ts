// A send from the web (./ipod-web-send.ts) with the built send module (src/lib/ipod-db/send.wasm,
// scripts/build-wasm.mjs, which `npm test` runs first), on a drive in memory holding the iPod video
// 5G fixture (fixtures/ipod/web-5g/, made by crates/ipod-wasm's own writers) or the nano's
// (fixtures/ipod/web-nano/, made by the desktop's): what is written, in what order, read back; and a
// failure undone. RECORD/2026-12-23.ipod-web-writing.WIP.md, B3 and B4.
import assert from "node:assert/strict";
import { readdirSync, readFileSync, statSync } from "node:fs";
import { describe, it } from "node:test";
import { fileURLToPath } from "node:url";
import { instantiate as listing } from "../ipod-db/wasm.ts";
import { loadLibrarySqlite } from "../ipod-db/library.ts";
import { instantiate } from "../ipod-db/send.ts";
import { appleDoubleOf, backupOf, claimBackups, removeFromWebIpod, sendToWebIpod, webWriting, type DriveEntry, type SongFile, type WritableDrive } from "./ipod-web-send.ts";

const here = (path: string) => fileURLToPath(new URL(path, import.meta.url));
const send = await instantiate(readFileSync(here("../ipod-db/send.wasm")));
const db = await listing(readFileSync(here("../ipod-db/ipod.wasm")));

/** A drive in memory: its files by path, its folders, and the log of what was written. */
class MemoryDrive implements WritableDrive {
  readonly name = "TEST 5G";
  files = new Map<string, Uint8Array>();
  folders = new Set<string>([""]);
  log: string[] = [];
  /** A write to this path fails. */
  failOn: string | null = null;

  /** A drive holding the files under a fixture's folder. */
  static of(root: string): MemoryDrive {
    const drive = new MemoryDrive();
    const walk = (dir: string, under: string): void => {
      for (const name of readdirSync(dir)) {
        const path = under ? `${under}/${name}` : name;
        if (statSync(`${dir}/${name}`).isDirectory()) {
          drive.folders.add(path);
          walk(`${dir}/${name}`, path);
        } else drive.files.set(path, new Uint8Array(readFileSync(`${dir}/${name}`)));
      }
    };
    walk(root, "");
    return drive;
  }

  private parentsOf(path: string): void {
    const parts = path.split("/");
    for (let n = 1; n < parts.length; n++) this.folders.add(parts.slice(0, n).join("/"));
  }

  async file(path: string) {
    const bytes = this.files.get(path);
    return bytes ? new Blob([bytes as Uint8Array<ArrayBuffer>]) : null;
  }

  async entries(path: string): Promise<DriveEntry[]> {
    if (!this.folders.has(path)) return [];
    const under = path ? `${path}/` : "";
    const direct = (name: string) => name.startsWith(under) && !name.slice(under.length).includes("/") && name !== path;
    return [
      ...[...this.folders].filter(direct).map((name) => ({ name: name.slice(under.length), folder: true, size: 0 })),
      ...[...this.files].filter(([name]) => direct(name)).map(([name, bytes]) => ({ name: name.slice(under.length), folder: false, size: bytes.length }))
    ];
  }

  async makeFolder(path: string) {
    if (this.folders.has(path)) return false;
    this.parentsOf(`${path}/x`);
    return true;
  }

  async write(path: string, data: Blob | Uint8Array) {
    if (path === this.failOn) throw new DOMException("the drive is full", "QuotaExceededError");
    this.log.push(`write ${path}`);
    this.parentsOf(path);
    this.files.set(path, data instanceof Uint8Array ? data : new Uint8Array(await data.arrayBuffer()));
  }

  async append(path: string, bytes: Uint8Array) {
    this.log.push(`append ${path}`);
    this.files.set(path, new Uint8Array([...(this.files.get(path) ?? []), ...bytes]));
  }

  async truncate(path: string, size: number) {
    this.log.push(`truncate ${path} ${size}`);
    this.files.set(path, this.files.get(path)!.slice(0, size));
  }

  async remove(path: string) {
    if (this.files.delete(path)) this.log.push(`remove ${path}`);
    else if (this.folders.delete(path)) this.log.push(`remove ${path}/`);
  }
}

/** The video 5G fixture, with a file for each of its songs (the fixture keeps only its databases). */
const video5g = (): MemoryDrive => {
  const drive = MemoryDrive.of(here("../../../fixtures/ipod/web-5g"));
  for (const one of db.list(drive.files.get("iPod_Control/iTunes/iTunesDB")!).songs) void drive.write(one.path, new Uint8Array([1]));
  drive.log = [];
  return drive;
};
const song = (name: string): SongFile => ({ file: new Blob([readFileSync(here(`../../../fixtures/tags/${name}`))]), name, lastModified: 1_700_000_000_000 });
const random = (bytes: Uint8Array) => bytes.map((_, i) => (i * 37 + 11) & 255);
/** For an iPod with no library: SQLite is not loaded. */
const noSqlite = async () => assert.fail("SQLite is loaded only for a nano");
const NOW = 1_798_000_000_000;

describe("sending from the web to an iPod with an iTunesDB", () => {
  it("writes the songs, the covers, then the databases, and keeps the old ones", async () => {
    const drive = video5g();
    const before = new Map(drive.files);
    const { sent, backups } = await sendToWebIpod(drive, send, [song("m4a-faststart-padded.m4a"), song("mp3-v23-padded.mp3")], noSqlite, { now: NOW, random });

    assert.equal(backups, "iPod_Control/iTunes/.jackbird-backups/1798000000");
    assert.deepEqual(
      sent.map((one) => [one.name, one.cover]),
      [
        ["m4a-faststart-padded.m4a", true],
        ["mp3-v23-padded.mp3", true]
      ]
    );
    // The order of the desktop's commit: songs, covers, then each database after its backup.
    assert.deepEqual(drive.log, [
      `write iPod_Control/Music/${sent[0].to}`,
      `write iPod_Control/Music/${sent[1].to}`,
      "append iPod_Control/Artwork/F1010_1.ithmb",
      "write iPod_Control/iTunes/.jackbird-backups/1798000000/Artwork/ArtworkDB",
      "write iPod_Control/Artwork/ArtworkDB",
      "write iPod_Control/iTunes/.jackbird-backups/1798000000/iTunesDB",
      "write iPod_Control/iTunes/iTunesDB"
    ]);
    assert.deepEqual(drive.files.get(`iPod_Control/Music/${sent[1].to}`), new Uint8Array(readFileSync(here("../../../fixtures/tags/mp3-v23-padded.mp3"))));
    assert.deepEqual(drive.files.get(`${backups}/iTunesDB`), before.get("iPod_Control/iTunes/iTunesDB"));
    assert.deepEqual(drive.files.get(`${backups}/Artwork/ArtworkDB`), before.get("iPod_Control/Artwork/ArtworkDB"));
    assert.equal(drive.files.get("iPod_Control/Artwork/F1010_1.ithmb")!.length, 288 + 240);

    // The listing module reads the new database: the fixture's three songs and the two sent.
    const songs = db.list(drive.files.get("iPod_Control/iTunes/iTunesDB")!).songs;
    assert.equal(songs.length, 5);
    const sentSong = songs.find((one) => one.path === `iPod_Control/Music/${sent[0].to}`)!;
    assert.equal(sentSong.title, "Before");
    assert.equal(sentSong.artwork, sent[0].added.artwork);
    assert.ok(db.images(drive.files.get("iPod_Control/Artwork/ArtworkDB")!).some((image) => image.id === sent[0].added.artwork));
    assert.equal(send.broken, false);
  });

  it("undoes everything when a write fails, and keeps no backups", async () => {
    const drive = video5g();
    const before = new Map(drive.files);
    drive.failOn = "iPod_Control/iTunes/iTunesDB";
    await assert.rejects(sendToWebIpod(drive, send, [song("m4a-faststart-padded.m4a")], noSqlite, { now: NOW, random }), /the drive is full/);
    assert.deepEqual(new Map(drive.files), before);
    assert.equal(drive.folders.has("iPod_Control/iTunes/.jackbird-backups/1798000000"), false);
    assert.ok(drive.log.includes("truncate iPod_Control/Artwork/F1010_1.ithmb 288"), drive.log.join("\n"));
  });

  it("tells where it is: each song prepared, then copied, then the databases", async () => {
    const told: string[] = [];
    const tell = ({ step, at, total, done }: { step: string; at: number; total: number; done: number }) => {
      assert.ok(done >= 0 && done < 1);
      told.push(`${step} ${at}/${total}`);
    };
    await sendToWebIpod(video5g(), send, [song("m4a-faststart-padded.m4a"), song("mp3-v23-padded.mp3")], noSqlite, { now: NOW, random, tell });
    assert.deepEqual(told, ["prepare 1/2", "prepare 2/2", "copy 1/2", "copy 2/2", "finish 0/0"]);
  });

  it("stops before writing anything when a song cannot be added", async () => {
    const drive = video5g();
    const broken: SongFile = { file: new Blob(["not a song"]), name: "x.mp3", lastModified: 0 };
    await assert.rejects(sendToWebIpod(drive, send, [song("mp3-v23-padded.mp3"), broken], noSqlite, { now: NOW, random }));
    assert.deepEqual(drive.log, []);
    assert.equal(send.broken, false);
  });
});

const ITLP = "iPod_Control/iTunes/iTunes Library.itlp";
const nano = (): MemoryDrive => {
  const drive = MemoryDrive.of(here("../../../fixtures/ipod/web-nano"));
  for (const place of ["F00/AAAA.mp3", "F01/BBBB.mp3", "F01/CCCC.m4a"]) void drive.write(`iPod_Control/Music/${place}`, new Uint8Array([1]));
  drive.log = [];
  return drive;
};
/** A column of a table of the library on a drive. */
const column = async (drive: MemoryDrive, file: string, table: string, name: string) => {
  const [read] = (await loadLibrarySqlite()).read([{ name: file, bytes: drive.files.get(`${ITLP}/${file}`)! }]);
  const one = read.tables.find((t) => t.name === table)!;
  return one.rows.map((row) => row[one.columns.indexOf(name)]);
};

describe("sending from the web to a nano, with its library", () => {
  it("writes the songs, the covers, the library and its book, then the databases", async () => {
    const drive = nano();
    const before = new Map(drive.files);
    const { sent, backups } = await sendToWebIpod(drive, send, [song("m4a-faststart-padded.m4a"), song("mp3-v23-padded.mp3")], loadLibrarySqlite, { now: NOW, random, playlist: "Mine" });
    const library = ["Library.itdb", "Locations.itdb", "Dynamic.itdb", "Extras.itdb", "Genius.itdb", "Locations.itdb.cbk"];
    // The order of the desktop's commit; it had no ArtworkDB nor its image file.
    assert.deepEqual(drive.log, [
      ...sent.map((one) => `write iPod_Control/Music/${one.to}`),
      "append iPod_Control/Artwork/F1010_1.ithmb",
      ...library.flatMap((name) => [`write ${backups}/iTunes Library.itlp/${name}`, `write ${ITLP}/${name}`]),
      "write iPod_Control/Artwork/ArtworkDB",
      `write ${backups}/iTunesCDB`,
      "write iPod_Control/iTunes/iTunesCDB"
    ]);
    for (const name of library) assert.deepEqual(drive.files.get(`${backups}/iTunes Library.itlp/${name}`), before.get(`${ITLP}/${name}`));

    // Both of its databases have the songs, under the same pids; the post-process ran.
    const pids = await column(drive, "Library.itdb", "item", "pid");
    assert.equal(pids.length, 5);
    // Rows come by pid: each song's place is found by its own.
    const places = await column(drive, "Locations.itdb", "location", "location");
    const placed = await column(drive, "Locations.itdb", "location", "item_pid");
    for (const one of sent) {
      assert.ok(pids.includes(BigInt(one.added.pid)));
      assert.equal(places[placed.indexOf(BigInt(one.added.pid))], one.to);
    }
    assert.equal((await column(drive, "Library.itdb", "artist", "is_unknown")).filter((one) => one === 1n).length, 1);
    const songs = db.list(drive.files.get("iPod_Control/iTunes/iTunesCDB")!).songs;
    assert.equal(songs.length, 5);

    // What it wrote is an iPod it can write again.
    assert.equal(await webWriting(drive, async () => send), "yes");
    await sendToWebIpod(drive, send, [song("mp3-v23-padded.mp3")], loadLibrarySqlite, { now: NOW, random: (bytes) => bytes.map((_, i) => (i * 91 + 5) & 255) });
    assert.equal((await column(drive, "Library.itdb", "item", "pid")).length, 6);
  });

  it("undoes everything when any of its files cannot be written", async () => {
    for (const path of [`${ITLP}/Library.itdb`, `${ITLP}/Locations.itdb.cbk`, "iPod_Control/Artwork/ArtworkDB", "iPod_Control/iTunes/iTunesCDB"]) {
      const drive = nano();
      const before = new Map(drive.files);
      drive.failOn = path;
      await assert.rejects(sendToWebIpod(drive, send, [song("mp3-v23-padded.mp3")], loadLibrarySqlite, { now: NOW, random }), /the drive is full/);
      assert.deepEqual(new Map(drive.files), before, path);
      assert.equal(drive.folders.has("iPod_Control/iTunes/.jackbird-backups/1798000000"), false, path);
    }
  });

  it("leaves alone a library lacking a file, half written, or whose post-process fails", async () => {
    const refused = async (change: (drive: MemoryDrive) => void, why: RegExp) => {
      const drive = nano();
      change(drive);
      await assert.rejects(sendToWebIpod(drive, send, [song("mp3-v23-padded.mp3")], loadLibrarySqlite, { now: NOW, random }), why);
      assert.deepEqual(drive.log, []);
      assert.equal(send.broken, false);
    };
    await refused((drive) => drive.files.delete(`${ITLP}/Genius.itdb`), /lacks some of its files/);
    await refused((drive) => drive.files.set(`${ITLP}/Library.itdb-journal`, new Uint8Array([0xd9, 0xd5, 0x05, 0xf9, 0x20, 0xa1, 0x63, 0xd7, 0])), /half written/);
    await refused((drive) => {
      const path = "iPod_Control/Device/SysInfoExtended";
      const text = new TextDecoder().decode(drive.files.get(path)!);
      drive.files.set(path, new TextEncoder().encode(text.replace("ON item (genre_id)", "ON missing (genre_id)")));
    }, /post-process failed at CreateItemGenreIdIndex/);
    // A journal emptied after its write is nothing to play back.
    const drive = nano();
    drive.files.set(`${ITLP}/Library.itdb-journal`, new Uint8Array(512));
    await sendToWebIpod(drive, send, [song("mp3-v23-padded.mp3")], loadLibrarySqlite, { now: NOW, random });
  });
});

describe("taking songs off from the web", () => {
  const options = { now: NOW, random };
  const pidsOf = (drive: MemoryDrive, database: string) => db.list(drive.files.get(`iPod_Control/iTunes/${database}`)!).songs.map((one) => ({ pid: one.pid, path: one.path, title: one.title }));

  it("off an iPod with an iTunesDB: the databases first, then the files", async () => {
    const drive = video5g();
    const [first, second, third] = pidsOf(drive, "iTunesDB");
    const { removed, backups } = await removeFromWebIpod(drive, send, [first.pid, third.pid], noSqlite, options);
    assert.deepEqual(removed.map((one) => `iPod_Control/Music/${one.path}`), [first.path, third.path]);
    assert.deepEqual(pidsOf(drive, "iTunesDB"), [second]);
    assert.deepEqual(drive.log, [
      `write ${backups}/Artwork/ArtworkDB`,
      "write iPod_Control/Artwork/ArtworkDB",
      `write ${backups}/iTunesDB`,
      "write iPod_Control/iTunes/iTunesDB",
      `remove ${first.path}`,
      `remove ${third.path}`
    ]);
    // The cover the second song shares with the first is still there.
    assert.equal(db.images(drive.files.get("iPod_Control/Artwork/ArtworkDB")!).length, 1);
  });

  it("off a nano: out of both its databases, and what only it used", async () => {
    const drive = nano();
    const third = pidsOf(drive, "iTunesCDB").find((one) => one.path.endsWith("CCCC.m4a"))!;
    await removeFromWebIpod(drive, send, [third.pid], loadLibrarySqlite, options);
    assert.equal(drive.files.has(third.path), false);
    assert.equal(pidsOf(drive, "iTunesCDB").length, 2);
    assert.deepEqual((await column(drive, "Library.itdb", "item", "title")).sort(), ["First song", "Second song"]);
    assert.deepEqual(await column(drive, "Library.itdb", "album", "name"), ["Fixtures"]);
    assert.equal((await column(drive, "Locations.itdb", "location", "item_pid")).includes(BigInt(third.pid)), false);
    // The rest too: an iPod with no song is still one to send to.
    await removeFromWebIpod(drive, send, pidsOf(drive, "iTunesCDB").map((one) => one.pid), loadLibrarySqlite, options);
    assert.deepEqual(await column(drive, "Library.itdb", "item", "pid"), []);
    await sendToWebIpod(drive, send, [song("mp3-v23-padded.mp3")], loadLibrarySqlite, options);
    assert.equal(pidsOf(drive, "iTunesCDB").length, 1);
  });

  it("all or nothing: a song no longer there, or a write that fails, leaves every file", async () => {
    for (const [drive, database] of [[video5g(), "iTunesDB"], [nano(), "iTunesCDB"]] as const) {
      const before = new Map(drive.files);
      const [first] = pidsOf(drive, database);
      await assert.rejects(removeFromWebIpod(drive, send, [first.pid, "12345"], loadLibrarySqlite, options), /12345/);
      assert.deepEqual(drive.log, []);
      drive.failOn = `iPod_Control/iTunes/${database}`;
      await assert.rejects(removeFromWebIpod(drive, send, [first.pid], loadLibrarySqlite, options), /the drive is full/);
      assert.deepEqual(new Map(drive.files), before);
    }
  });
});

describe("whether an iPod can be written from the web", () => {
  const load = async () => send;
  const never = async () => assert.fail("the send module is not loaded for it");

  it("one with an iTunesDB, as the module says", async () => {
    assert.equal(await webWriting(video5g(), load), "yes");
  });

  it("a nano with a library, once its SysInfoExtended is on it", async () => {
    assert.equal(await webWriting(nano(), load), "yes");
    assert.equal(await webWriting(MemoryDrive.of(here("../../../fixtures/ipod/web")), load), "sysinfo");
  });

  it("not a drive with no database: without the module", async () => {
    assert.equal(await webWriting(new MemoryDrive(), never), "no");
  });

  it("one signed for a GUID its drive does not name is to be opened in the desktop app first; a scheme unknown, no", async () => {
    const drive = video5g();
    const path = "iPod_Control/iTunes/iTunesDB";
    const scheme = (n: number) => {
      const bytes = drive.files.get(path)!.slice();
      new DataView(bytes.buffer).setUint16(0x30, n, true);
      drive.files.set(path, bytes);
    };
    scheme(1);
    assert.equal(await webWriting(drive, load), "sysinfo");
    scheme(9);
    assert.equal(await webWriting(drive, load), "no");
  });
});

describe("the backups of a web send", () => {
  it("each write has a folder of its own, by the second", async () => {
    const drive = new MemoryDrive();
    assert.equal(await claimBackups(drive, 5), "iPod_Control/iTunes/.jackbird-backups/5");
    assert.equal(await claimBackups(drive, 5), "iPod_Control/iTunes/.jackbird-backups/5-2");
    assert.equal(await claimBackups(drive, 5), "iPod_Control/iTunes/.jackbird-backups/5-3");
  });

  it("keeps a file where the desktop app keeps it", () => {
    assert.equal(backupOf("B", "iPod_Control/iTunes/iTunesDB"), "B/iTunesDB");
    assert.equal(backupOf("B", "iPod_Control/Artwork/ArtworkDB"), "B/Artwork/ArtworkDB");
    assert.equal(backupOf("B", "other"), "B/other");
    assert.equal(appleDoubleOf("iPod_Control/Artwork"), "iPod_Control/._Artwork");
    assert.equal(appleDoubleOf("top"), "._top");
  });
});
