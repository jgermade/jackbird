# AAC and Apple Lossless (`.m4a`)

An `.m4a` becomes a track like an MP3 or FLAC: its tags read and written by jackbird's own engine
with its audio untouched, in folders, the library, drops and "Copy to…", Rockbox's library, and
the desktop app's native output (gapless, shared or exclusive). Asked for on 2026-11-28: five of
six songs on the owner's nano 7G are AAC and could not be copied to My music.

- **The plan and its reasons.** [RECORD/2026-11-28.aac-m4a.WIP.md](../../RECORD/2026-11-28.aac-m4a.WIP.md).
- **The hard part.** The tags live in `moov`, which may sit before or after the audio, and whose
  sample tables point into the audio by absolute offsets: a save uses the `free` padding when it
  can, and shifts the offsets when it cannot, never touching the audio's bytes.
- **Not in it.** `.m4p`, video, converting, sending AAC to an iPod (after, with
  ROADMAP/2026-11-14/ipod-sync.md).

**Status (2026-11-28, end of the session).** A0–A7 done on `feat/aac-m4a` (pushed, no pull request
yet), each checked by its tests: the fixtures, and the owner's nano 7G (its 1468 AAC songs read and
saved in memory; ten saved copies played by `afinfo` and `ffmpeg`; twenty decoded to `afinfo`'s
exact lengths). The branch starts from `fix/copy-to-library-server`, which goes to `main` first.
What is left, and what comes after, is in the record's handoff entry (2026-11-28) and in the table
"After" below.

```mermaid
gantt
  title AAC and Apple Lossless
  dateFormat YYYY-MM-DD
  axisFormat %d %b
  section Tags
    A0 Fixtures                      :done, a0, 2026-11-28, 1d
    A1 Read (crates/mp4)             :done, a1, 2026-11-28, 1d
    A2 Write (free, offsets, check)  :done, a2, 2026-11-28, 1d
    A3 Engine (wasm, core)           :done, a3, 2026-11-28, 1d
  section The app
    A4 Folders, drops, Copy to       :done, a4, 2026-11-28, 1d
    A5 The family library            :done, a5, 2026-11-28, 1d
  section Rockbox, then optional
    A7 Rockbox's library             :done, a7, 2026-11-28, 1d
    A6 Native output (optional)      :done, a6, 2026-11-28, 1d
  section Next
    V Checks by hand on the Mac       :active, v, 2026-11-29, 1d
    R Pull requests                   :done, r, 2026-11-28, 1d
    N Tags after the audio (NeedTail) :done, n, 2026-11-28, 1d
    S Sending AAC to an iPod          :active, s, 2026-11-28, 1d
    G Gapless data on an iPod (AAC, MP3) :done, g, 2026-11-29, 1d
    Small ones (codec mark, landing, gapless converted) :done, small, 2026-11-29, 1d
```

| Step | Done when |
| --- | --- |
| A0 Fixtures | `.m4a` fixtures built from the specification, with their expectations |
| A1 Read | every fixture and the nano's 1468 AAC files read |
| A2 Write | saves keep the audio's bytes (checked), and Music and `afinfo` still play them |
| A3 Engine | the web's and the desktop's engines on the fixtures |
| A4 The app | "Copy to…" My music takes the nano's AAC songs |
| A5 The library | the nano's 1759 songs in My music |
| A7 Rockbox | the classic's Rockbox library lists its `.m4a` |
| A6 Native output (optional) | AAC and ALAC fixtures decoded bit for bit; exclusive output and gapless for them |

**After.**

| Step | What | Done when |
| --- | --- | --- |
| V | By hand on the owner's Mac: "Copy to…" My music from the nano (AAC and MP3) against a service built from the branch; a saved copy playing in Music; the native output after a real sleep, and with headphones plugged in during a pause. | each passes, or is fixed |
| R | Pull requests: `fix/copy-to-library-server`, then `feat/aac-m4a`. | merged |
| N | `layout` asks for a range at a file's end (`NeedRange`), so an `.m4a` with `moov` after its audio is read and saved without holding it whole (`crates/tags`, `crates/core`'s and the web's loops, the wire). | an `ffmpeg`-made `.m4a` saved with only its `moov` read |
| S | Sending AAC to an iPod: its database entries for an `.m4a` (file type, codec), with ROADMAP/2026-11-14/ipod-sync.md. | an AAC song sent from jackbird plays on the nano |
| G (done in code, 2026-11-29; heard on the owner's nano 7G, 2026-12-03: no gap) | Gapless data for the songs jackbird sends, as Music writes the file's own: an AAC's delay and drain from `iTunSMPB` or the edit list, its resync 0 (the nano's are their source MP3s'); an MP3's from iTunes' `iTunSMPB` comment, else its LAME header, the resync the bytes to its eighth frame from the end. Checked against every song Music wrote so on the nano (1468 AAC, 33 MP3). | an album sent from jackbird plays without gaps on the nano |
| Small | The codec mark from the engine (AAC or ALAC) rather than by bit rate for a folder's `.m4a`; the landing page's "MP3 · FLAC"; a gapless run of songs converted for a shared device (each reopens today). | each done |
