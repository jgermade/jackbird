# iPod sync: the iPod nano and the iPod classic

This roadmap covers sending music from jackbird to an iPod that mounts as a disk, on the owner's
own devices.

- **Order.** The nano 7G comes first, at the owner's ask (2026-11-14). Then come the nano 6G, the
  iPod video 5G, the classic 7G and the nano 5G.
- **The owner's devices** (2026-11-29): the nano 4G, 5G, 6G and 7G, the iPod video 5G and the
  classic 7G. The nano 1G–3G share the classic's format and work in the code, but no device here
  tests them.
- **History.** The owner asked for it on 2026-11-04, and it started as a spike on 2026-11-14 with
  the owner's focus on the nano and the classic.
- **The record.** The reasoning, the models, the catches and every step's walkthrough are in
  [RECORD/2026-11-14.ipod-sync.WIP.md](../../RECORD/2026-11-14.ipod-sync.WIP.md).

**2026-11-28.** The nano's AAC songs (1468 of its 1759, re-encoded by Music on sync, their tags
only in its database) are copied with their tags and covers to My music and to folders, and play in
the desktop app's native output: ROADMAP/2026-11-28/aac-m4a.md. Sending AAC to an iPod is still to
come (step S there), done the same day: AAC songs go to the nano 6G and 7G as Apple writes its own. The classic's writing (`hash58`), sending to Rockbox's library, the classic's
FamilyID and the web's writing are as below.

**Progress (2026-11-15, end of the cloud session).**

- **The desktop app on the nano 7G** (N0–N5, artwork, removal, the panel). Done and checked on
  the owner's nano: jackbird's songs play with their covers, Music opens the nano without a
  restore, and songs can be taken off again.
- **The web and the desktop app** (W0–W7). Coded and checked in Chromium (Playwright) on a
  fixture iPod:
  - the iPod opened and listed in a browser;
  - its foot and sheet;
  - a space bar split by content;
  - ejecting;
  - Apple's and Rockbox's libraries.
- **What waits for the owner's Mac (V1).** This session could not compile the desktop app (no
  WebKitGTK), so the desktop app's new commands, and every check that needs a real iPod, wait
  for it.

**Branch.** The work of 2026-11-15 (W0–W7 and the fixes after) is on
`ccr-89c94572-kxlm56`, not merged. The next session continues on a new branch, on the owner's
Mac with Claude Code's CLI. See the record's handoff entry of 2026-11-15 19:00 UTC.

```mermaid
gantt
  title iPod sync
  dateFormat YYYY-MM-DD
  axisFormat %d %b
  section nano 7G, desktop app
    N0 The nano 7G                     :done, n0, 2026-11-14, 1d
    N1 Read it (iTunesCDB, GUID)       :done, n1, 2026-11-14, 1d
    N2 hashAB, checked on the nano     :done, n2, 2026-11-14, 1d
    N3 Write the databases             :done, n3, 2026-11-14, 1d
    N4 Copy tracks, write              :done, n4, 2026-11-14, 1d
    N5 On the nano 7G                  :done, n5, 2026-11-15, 1d
    R Take songs off (ipod-remove)     :done, r, 2026-11-15, 1d
    M1 Music leaves them alone         :done, m1, 2026-11-15, 1d
    A Artwork (A1-A4)                  :done, a, 2026-11-15, 1d
    P The iPod panel (P1-P4)           :done, p, 2026-11-15, 1d
  section The web, the foot, Rockbox
    W0 Watch only while shown          :done, w0, 2026-11-15, 1d
    W1 ipod.wasm (songs, covers)       :done, w1, 2026-11-15, 1d
    W3-W4 Open and list it in the web  :done, w3, 2026-11-15, 1d
    W5 Foot, sheet, space by content   :done, w5, 2026-11-15, 1d
    W6 Eject (desktop)                 :done, w6, 2026-11-15, 1d
    W7 Apple and Rockbox libraries     :done, w7, 2026-11-15, 1d
  section On the owner's Mac
    V1 Check W0-W7 in the desktop app  :active, v1, 2026-11-16, 1d
  section Next
    Web writing (SysInfoExtended, SQLite in wasm) :x1, after v1, 5d
    classic 7G and nano 4G (hash58)    :done, x2, 2026-11-29, 2d
    Sending to Rockbox's library       :done, x3, 2026-11-28, 1d
    nano 6G                            :b1, after x2, 2d
    iPod video 5G (the owner's classic) :active, b2, 2026-11-28, 2d
    nano 5G (hash72)                   :b4, after b2, 5d
```

| Step | Scope | Done when |
| --- | --- | --- |
| N0–N5 (done) | The nano 7G read (`iTunesCDB`, `SysInfoExtended`, GUID); `hashAB`; both databases written; MP3s copied; checked on the device. | the songs play, and Music opens the nano without a restore |
| R, M1, A (done) | `ipod-remove`; Music with manual management leaves jackbird's songs alone; covers written to the `ArtworkDB`. | each checked on the owner's nano |
| P (done) | The iPod as a source in the desktop app: listed, opened, played, songs sent and taken off. | checked on the owner's nano |
| W0 (done) | The iPods looked for only while the sources panel shows. | coded; the desktop check is V1 |
| W1 (done) | `crates/ipod-wasm`: the songs, the images, a cover as a PNG (`png` in the module, its speed profile: 2.75 ms a cover). | its Rust and Node tests pass on the fixture |
| W3–W4 (done) | An iPod's drive opened in the browser (Chrome's picker, or Safari's and Firefox's folder input), listed from its database, covers in batches, played from the drive; only read. | checked in Chromium |
| W5 (done) | The iPod's foot in the library (name, space, songs) and its sheet in Details (model, space, counts, firmware, serial, Rockbox, writing); a continuous bar split by content (music, covers, photos, Rockbox, other, free). | checked in Chromium; the desktop's real sizes are V1 |
| W6 (done) | Eject from the desktop app (`diskutil`, `udisksctl`, the shell's verb), from the foot and the sheet; the web says to eject from the system. | coded; the eject itself is V1 |
| W7 (done) | Apple's library or Rockbox's (the drive as Rockbox's database lists it), switched from the foot, remembered per iPod; nothing written to the drive. | checked in Chromium; the desktop and a real classic are V1 |
| V1 | The owner's checks on the Mac, listed in the record's handoff entry (2026-11-15 19:00 UTC). | each passes, or is fixed |
| Web writing | Sending from the web: `SysInfoExtended` from its copy on the iPod (or WebUSB, an experiment), the SQL run with SQLite compiled to WebAssembly. | a song sent from Chrome plays on the nano |
| classic 7G (`hash58` done in code, 2026-11-29; checked 2026-11-30 on the owner's classic 7G and nano 4G: songs sent appear and play, with their covers, in Albums and Cover Flow too) | `hash58` (keyed on the FireWire GUID), the classic's `iTunesDB`, written from the desktop app; the same for the nano 4G. Written only when the database's present signature verifies for the GUID. | a song sent plays on the owner's classic in Apple's firmware |
| Rockbox sending (done, 2026-11-28; its layout the person's, 2026-11-29) | With Rockbox's library shown, songs copied into a root folder by a pattern (`Music/%format%`, `Artist - Album/Track - Title` by default; a pair for compilations), no database. | Rockbox lists them after its database update |
| Then | The nano 6G (same `hashAB` and SQLite), the iPod video 5G (no checksum), the nano 5G (`hash72`). | each plays on the owner's device |

**How it writes.** Writing to a nano 6G or 7G needs `SysInfoExtended` and SQLite:

- **The desktop app** reads `SysInfoExtended` with a USB vendor request (`nusb`) and runs the SQL
  with `rusqlite`.
- **The web** will read the copy that the desktop app or `ipod-info --save-sysinfo` leaves on the
  iPod (WebUSB is an experiment), and run the same SQL with SQLite compiled to WebAssembly.
- **Rockbox.** It answers no vendor request, so `SysInfoExtended` is read with the iPod in Apple's
  firmware, once.
- **`hash58`** (the classic 6G/7G, the nano 3G/4G) needs the GUID on the disk. When `SysInfo` names
  none (both of the owner's had it empty), the desktop app reads `SysInfoExtended` over USB as it
  does for the nano (since 2026-11-30, #68).

**2026-11-28, the owner's classic (an iPod video 5G with Rockbox).** Rockbox's library timed on it
(C1); songs sent to Rockbox's library (C2: copied into `Music/<format>/<Artist> - <Album>/`, no
database); Apple's `iTunesDB` of the 5G (C3: no checksum) under way, on copies. See the record's
entries of 2026-11-28 21:40 and after. Since 2026-11-29 where songs go in Rockbox's library is the
person's: a root folder and a pattern, and a pair for the compilations, set in the send dialog
(`Music/%format%` and the owner's patterns by default). `hash58` (the classic 7G and the nano 4G)
is done in code the same day, and checked on both on 2026-11-30: songs sent appear and play in
Apple's firmware, with their covers in Albums and Cover Flow too. `hash72` (the nano 5G) waits for
that nano.

**Checks on the owner's iPods (listed 2026-11-30, updated 2026-12-03).** Since 2026-11-30, writing
to a FAT32 iPod leaves no macOS `._` files beside what jackbird writes (#69), checked on the classic
7G and the nano 4G on 2026-12-02. The classic 7G, the nano 4G and the nano 7G have no check left;
the iPod video 5G, the nano 6G and the nano 5G do. The next session starts here: see the record's
handoff entry of 2026-12-03.

| iPod | Check | Waits for |
| --- | --- | --- |
| iPod video 5G (Rockbox) | Songs sent to Apple's library from the desktop app play in Apple's firmware (C3, on copies only so far). | the owner's yes to write its Apple library |
| iPod video 5G (Rockbox) | The send dialog's root folder and pattern (#65) in the desktop app; Rockbox lists the songs after its database update. | the classic at hand |
| iPod video 5G (Rockbox) | V1 step 7: a song sent with Rockbox's library shown appears in Apple's after switching back. | the first check |
| classic 7G, nano 4G (done, 2026-12-02) | A send from the desktop app itself, with covers; no `._` files left. An album sent to each (*Progress*, *Random Access Memories*): it shows with its cover, the signature verifies, no `._` file. | — |
| classic 7G (done, 2026-12-03) | The app reads `SysInfoExtended` over USB for a `hash58` iPod without one (#68): its copy set aside, the one read back is the same, byte for byte. | — |
| nano 6G | Read, sent on a copy, then sent (MP3 and AAC), as the nano 7G. Never connected yet. | the nano at hand |
| nano 7G (done, 2026-12-03) | Gapless by ear: an album sent from jackbird plays without gaps (ROADMAP/2026-11-28/aac-m4a.md, G). *Smash* (The Offspring, LAME MP3s) played in order: no gap heard. | — |
| nano 7G (done, 2026-12-03) | V1 step 5's leftover: eject while Music holds it. Music lets it go: the eject succeeds, so no refusal to see. | — |
| nano 5G | `hash72`, from a database Music signed on that nano. | the nano at hand |

**Noted, not planned** (2026-12-03):

- Removing a song leaves its cover's slots in the `.ithmb` files (about 240 KB a cover on the
  classic 7G); nothing reclaims them yet.
- Whether a song sent without a cover takes its album's: Apple's firmware shows an album's cover
  from its first song by title, and Music gives none. The owner's call.
- `ipod-add --playlist` only adds to a playlist that is there; jackbird does not make one.
- The `._` files earlier writes left on the owner's iPods (the classic 7G's `._.jackbird-backups`
  and two in its backup `1796027309`), which may be removed by hand.

**Not in it.** Play counts shown in jackbird, podcasts, writing ALAC, FLAC conversion, the
shuffle, the iPod touch and the iPhone. AAC (`.m4a`) is read, listed in both libraries, and sent
to the nano 6G and 7G since 2026-11-28 (ROADMAP/2026-11-28/aac-m4a.md, S). Since 2026-11-29 the
AAC and MP3 songs jackbird sends carry their gapless data when their files give it (G there).
