# The app's logic in Rust: one core for the web, Tauri and Flutter

The state and the rules of the interface move from TypeScript (`src/helpers/`, `src/lib/`) to a
sans-IO Rust core (`crates/ui-engine`, hosted natively by `crates/ui-engine-host` and as WebAssembly
by `crates/ui-engine-wasm`), run by the desktop app, Tauri's phones, a Flutter app and the browser's
page. Each UI keeps only drawing, layout, gestures and the platform's own pickers and audio outputs.

- **The plan and its reasons.** [RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md](../../RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md).
- **Status (2026-12-14 01:52 UTC).** P0 to P6 done and merged into `main` (https://github.com/jgermade/jackbird/pull/71):
  the engine holds the library, editing, playback, the service's people and the account; the web,
  the desktop app and a Flutter app (desktop and Android) draw it. P7 (what the Flutter app still
  lacks, common to both platforms) is under way: steps 1 and 2 (the preferences in the engine;
  playlists, likes and the queue in Flutter) merged into `main`
  (https://github.com/jgermade/jackbird/pull/72); step 3 (editing, the rest: a cover chosen by
  hand with a crop, the BPM measured natively, the scope's choice, an artist's picture, and the
  tree's pictures), step 4 (duplicates: the engine works them out, Flutter draws the page's
  dialog), step 5 (sources: "Open" with the folders closed lately, the welcome, "Add music"
  into a folder; no samples, as the desktop app) and step 6 (one's account and the server's
  details, the people panels, a server's folders, uploads and imports, a server's song played as
  it comes), step 7 (the iPod, a computer's: opened as a tab, its foot, its sheet and its eject,
  its Rockbox library, songs sent to it and taken off) and step 8 (what was left: the faceplate's
  locate key, the rows' density, the display's spectrum, the output's kind and device) merged into
  `main` (https://github.com/jgermade/jackbird/pull/73). Step 9 (the Flutter app as the Android
  APK, in place of Tauri's) merged into `main` (https://github.com/jgermade/jackbird/pull/74): 9a (its
  id, name, version, icons and release key) and 9b (the app's check, run in Android's emulator by
  CI, by hand: the server's folder, a folder of the phone written to, playing in the background)
  done; 9c (the phone's player's rest: the song's tags and cover on the notification, the
  display's spectrum, bit-perfect to a USB DAC in Preferences) done and passed in the emulator;
  9d (what Tauri's app kept) done: the owner chose to start anew, nothing carried over; 9e, for
  now: the release carries both APKs, Tauri's and the Flutter app's; since 2026-12-15 each has its
  own id (`dev.germade.jackbird.tauri`, `.flutter`, and Makepad's `.makepad`), so they install side
  by side. Then the phone beside the page (the owner's points of 2026-12-07, record's entries from
  21:56 UTC) on `claude/flutter-mobile-179668008015109`: the scroll and the spectrum smooth, the
  footer and the display, the views as keys, the search and the selection in the tabs' bar, a
  phone's levels, the numbers in their boxes, the fields out of the keyboard's way, all done; the
  rest seen beside the page (the album card, the trail's ‹ with Play all and Shuffle, the rows' ⋮,
  a phone's tabs, the heart and the clock) waits on the owner. Left for later: the display's DAC view, the mini player
  and the desktop's own (its title bar, mini mode, shortcuts). The record's entry of 2026-12-07
  12:10 UTC has step 9's plan. F4 (iOS) is an estimate.
- **The phones' audio, then Makepad (approved 2026-12-07 22:40 UTC).** M0, the USB DAC through
  `crates/audio` over AAudio (`crates/aaudio`, the one unsafe block) as the Flutter app's own
  player behind a switch in Preferences, is done and merged into `main`
  (https://github.com/jgermade/jackbird/pull/76, https://github.com/jgermade/jackbird/pull/77,
  https://github.com/jgermade/jackbird/pull/79). It plays bit-perfect at 24 bits and 192 kHz to four
  DACs on the owner's Pixel 10 (FiiO KA11, Shanling UA1 II, SNOWSKY MAGE, HiBy FC3), so way A holds.
  The KA11 passes the whole check (`scripts/dac-check.mjs`); the FC3, which hangs as the rate
  changes, is woken by the player, or said not to answer. Left for the owner to hear: a seek,
  another song chosen and a stop, and Biffy Clyro's "A Little Love". The media keys do nothing with
  the own player until M2's `MediaSession`. **M1 is under way**: most of Makepad's patch was found
  written, in four open pull requests, now in a fork (https://github.com/jgermade/makepad, branch
  `jackbird`), and a first small app (`apps/makepad/`) runs on macOS and Linux. **M1 is closed**
  (2026-12-14): on the Pixel 10 the app reads a folder of the phone through its own Java and
  `jackbird-core`, and a notification's keys reach a thread of Rust's; a 13.9 MB APK for arm64, built in
  a cloud session with Android's SDK there and by CI, which also checks it in Android's emulator
  (`makepad.yml`, `[ci makepad]`). M2 (an Android spike in `apps/makepad/`: the library, playing
  through `crates/audio` in the background, the edit dialog, measured against the Flutter APK) was
  approved on 2026-12-14 (the record's entries of 01:52 and 01:58). **Its step 1, the library, is
  written** (02:27): the engine's levels, Details and search drawn with Makepad, the first rows of
  20,000 songs in 1.3 s on Linux, and a 17.0 MB APK, which Android's emulator and the Pixel 10 have yet
  to run. After M2 the owner decides on Makepad. M2 is an estimate.

```mermaid
gantt
  title The app's logic in Rust
  dateFormat YYYY-MM-DD
  axisFormat %d %b
  section Contract
    P0 Core loop, types, FRB, one slice on three hosts :done, p0, 2026-12-03, 1d
  section Core
    P1 Pure helpers to crates/ui-engine                :done, p1, 2026-12-04, 1d
    P2 Library (roots, tree, views, search, .meta)     :done, p2, 2026-12-04, 1d
    P3 Editing (editor, rename, playlists, drops)      :done, p3, 2026-12-04, 1d
    P4 Playback (queue, transitions, session)          :done, p4, 2026-12-04, 1d
    P5 The service's people and the account            :done, p5, 2026-12-05, 1d
  section Flutter
    F0 Empty app on FRB, phone and desktop (with P0)   :done, f0, 2026-12-03, 1d
    P6 Library, playing, dialogs, account, Android     :done, p6, 2026-12-05, 1d
    P7.1 Preferences in the engine (page and Flutter)  :done, p71, 2026-12-06, 1d
    P7.2 Playlists, likes, the queue dragged           :done, p72, 2026-12-06, 1d
    P7.3 Editing, the rest (cover, BPM, scope, artist) :done, p73, 2026-12-06, 1d
    P7.4 Duplicates                                    :done, p74, 2026-12-06, 1d
    P7.5 Sources (Open, the welcome, Add music)        :done, p75, 2026-12-06, 1d
    P7.6 The account, the rest; a server's folders     :done, p76, 2026-12-06, 1d
    P7.7 The iPod                                      :done, p77, 2026-12-06, 1d
    P7.8 What was left (locate, rows, spectrum, output):done, p78, 2026-12-07, 1d
    P7.9 The Flutter app as the Android APK            :done, p79, 2026-12-07, 1d
    P7.10 The phone beside the page (owner's points)   :active, p710, 2026-12-07, 2d
    F4 iOS                                             :f4, after p710, 14d
  section Phones' audio and Makepad
    M0 The USB DAC through crates/audio (AAudio)       :done, m0, 2026-12-07, 7d
    M1 Makepad's fork, and a small app on Android      :done, m1, after m0, 1d
    M2 Android's spike in apps/makepad/                :active, m2, after m1, 6d
```
