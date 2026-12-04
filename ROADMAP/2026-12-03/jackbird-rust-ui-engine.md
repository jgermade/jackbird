# The app's logic in Rust: one core for the web, Tauri and Flutter

The state and the rules of the interface move from TypeScript (`src/helpers/`, `src/lib/`) to a
sans-IO Rust core (`crates/app`), run natively by the desktop app, Tauri's phones and a Flutter app,
and as WebAssembly by the browser's page. Each UI keeps only drawing, layout, gestures and the
platform's own pickers and audio outputs.

- **The plan and its reasons.** [RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md](../../RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md).
- **Status (2026-12-04).** P0 done (the record's 22:45 UTC entry): the engine, its native and wasm hosts, the desktop app and a Flutter app over one slice, measured. P1 done (the record's
  2026-12-04 04:10 UTC entry): every pure helper, the iPod's included, has its Rust twin on shared fixtures, and the Flutter slice
  is drawn with the Deck. P2 started (2026-12-04 09:00 UTC): its eight steps in the record; steps 1–7 done (the library read, the tree and Details laid out, the search, the verifier and the session kept, by the engine; on the desktop app, a folder read and its `.meta/` written natively). The dates below are an estimate from the day of approval.

```mermaid
gantt
  title The app's logic in Rust
  dateFormat YYYY-MM-DD
  axisFormat %d %b
  section Contract
    P0 Core loop, types, FRB, one slice on three hosts :done, p0, 2026-12-03, 1d
  section Core
    P1 Pure helpers to crates/app                      :done, p1, 2026-12-04, 1d
    P2 Library (roots, tree, views, search, .meta)     :active, p2, 2026-12-04, 14d
    P3 Editing (editor, rename, playlists, drops)      :p3, after p2, 14d
    P4 Playback (queue, transitions, session)          :p4, after p3, 10d
    P5 The service's people                            :p5, after p4, 7d
  section Flutter
    F0 Empty app on FRB, phone and desktop (with P0)   :done, f0, 2026-12-03, 1d
    F1 Library and album sheet                         :f1, after p2, 14d
    F2 Editing dialogs                                 :f2, after p3, 14d
    F3 Deck, queue, Media3 shared with Tauri           :f3, after p4, 14d
    F4 iOS                                             :f4, after f3, 14d
```
