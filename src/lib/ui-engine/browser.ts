// The browser's executor of the UI engine's effects (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md,
// D3): what only the page can do, done for the engine that runs in it as WebAssembly. A folder is
// chosen through the File System Access API and kept here by a number (the engine's `handle`); its
// files are listed through vfs-sync's walk, and their tags read from their head and tail by the tag
// engine (lib/tags), never their audio.

import { FSAAdapter, isFSAAvailable, walk } from "@cloudauthn/vfs-sync";
import { readBlobAll } from "../tags";
import { fileOf } from "../sources/browser";
import type { Effect, Outcome, ReadTrack, Unread } from "./wire";

const folders = new Map<string, FSAAdapter>();
let nextFolder = 1;

function failed(code: string, error: unknown): Outcome {
  return { type: "failed", code, message: error instanceof Error ? error.message : String(error) };
}

/** Runs one effect; its outcome, or null for one that has none to give. */
export async function runInBrowser(effect: Effect): Promise<Outcome> {
  switch (effect.type) {
    case "pickFolder": {
      if (!isFSAAvailable()) return { type: "failed", code: "no-fsa", message: "this browser cannot open folders" };
      try {
        const vfs = await FSAAdapter.pick();
        const handle = String(nextFolder++);
        folders.set(handle, vfs);
        return { type: "picked", handle, name: vfs.root.name };
      } catch (error) {
        // The picker closed with nothing chosen.
        if (error instanceof DOMException && error.name === "AbortError") return { type: "cancelled" };
        return failed("dialog", error);
      }
    }
    case "walk": {
      const vfs = folders.get(effect.handle);
      if (!vfs) return { type: "failed", code: "not-open", message: `${effect.handle} is not open` };
      try {
        const files = await walk(vfs);
        return { type: "walked", files: files.map((file) => ({ path: file.path, size: file.stat.size, modified: file.stat.mtime ?? 0 })) };
      } catch (error) {
        return failed("io", error);
      }
    }
    case "readTags": {
      const vfs = folders.get(effect.handle);
      if (!vfs) return { type: "failed", code: "not-open", message: `${effect.handle} is not open` };
      const tracks: ReadTrack[] = [];
      const unread: Unread[] = [];
      for (const path of effect.paths) {
        try {
          const { metadata, audio } = await readBlobAll(await fileOf(vfs.root, path));
          tracks.push({
            path,
            metadata: {
              title: metadata.title,
              artist: metadata.artist,
              album: metadata.album,
              albumArtist: metadata.albumArtist,
              year: metadata.year,
              genre: metadata.genre,
              trackNumber: metadata.trackNumber,
              discNumber: metadata.discNumber
            },
            audio: audio ? { durationMs: audio.durationMs, bitrate: audio.bitrate, sampleRate: audio.sampleRate, bits: audio.bits } : null
          });
        } catch (error) {
          unread.push({ path, message: error instanceof Error ? error.message : String(error) });
        }
      }
      return { type: "tags", tracks, unread };
    }
    case "release":
      folders.delete(effect.handle);
      return { type: "finished" };
  }
}
