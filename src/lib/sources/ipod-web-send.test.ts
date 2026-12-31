// A send from the web (./ipod-web-send.ts) with the built send module (src/lib/ipod-db/send.wasm,
// scripts/build-wasm.mjs, which `npm test` runs first), on a drive in memory holding the iPod video
// 5G fixture (fixtures/ipod/web-5g/, made by crates/ipod-wasm's own writers): what is written, in
// what order, read back with the listing module; and a failure undone. RECORD/2026-12-23.ipod-web-writing.WIP.md, B3.
import assert from "node:assert/strict";
import { readdirSync, readFileSync, statSync } from "node:fs";
import { describe, it } from "node:test";
import { fileURLToPath } from "node:url";
import { instantiate as listing } from "../ipod-db/wasm.ts";
import { instantiate } from "../ipod-db/send.ts";
import { appleDoubleOf, backupOf, claimBackups, sendToWebIpod, webWriting, type DriveEntry, type SongFile, type WritableDrive } from "./ipod-web-send.ts";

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
const NOW = 1_798_000_000_000;

describe("sending from the web to an iPod with an iTunesDB", () => {
  it("writes the songs, the covers, then the databases, and keeps the old ones", async () => {
    const drive = video5g();
    const before = new Map(drive.files);
    const { sent, backups } = await sendToWebIpod(drive, send, [song("m4a-faststart-padded.m4a"), song("mp3-v23-padded.mp3")], { now: NOW, random });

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
    await assert.rejects(sendToWebIpod(drive, send, [song("m4a-faststart-padded.m4a")], { now: NOW, random }), /the drive is full/);
    assert.deepEqual(new Map(drive.files), before);
    assert.equal(drive.folders.has("iPod_Control/iTunes/.jackbird-backups/1798000000"), false);
    assert.ok(drive.log.includes("truncate iPod_Control/Artwork/F1010_1.ithmb 288"), drive.log.join("\n"));
  });

  it("stops before writing anything when a song cannot be added", async () => {
    const drive = video5g();
    const broken: SongFile = { file: new Blob(["not a song"]), name: "x.mp3", lastModified: 0 };
    await assert.rejects(sendToWebIpod(drive, send, [song("mp3-v23-padded.mp3"), broken], { now: NOW, random }));
    assert.deepEqual(drive.log, []);
    assert.equal(send.broken, false);
  });

  it("refuses a nano for now, and an iPod that cannot be written says why", async () => {
    const nano = MemoryDrive.of(here("../../../fixtures/ipod/web"));
    await assert.rejects(sendToWebIpod(nano, send, [song("mp3-v23-padded.mp3")], { now: NOW, random }), (error: Error) => error.message.length > 0);
    assert.deepEqual(nano.log, []);
  });
});

describe("whether an iPod can be written from the web", () => {
  const load = async () => send;
  const never = async () => assert.fail("the send module is not loaded for it");

  it("one with an iTunesDB, as the module says", async () => {
    assert.equal(await webWriting(video5g(), load), "yes");
  });

  it("not a nano with a library of its own, nor a drive with no database: without the module", async () => {
    assert.equal(await webWriting(MemoryDrive.of(here("../../../fixtures/ipod/web")), never), "nano");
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
