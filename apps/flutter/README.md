# jackbird in Flutter

jackbird drawn by Flutter over the UI engine (`crates/ui-engine`), through flutter_rust_bridge and
the same native host as the desktop app (`crates/ui-engine-host`). P0's slice: folders as tabs, the
tree of Files, a track's details. The plan and its measures are in
`RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md`. Its ids are `es.germade.jackbird.flutter`, so it
installs beside the Tauri app.

- `rust/`: the bridge's crate (`src/api/engine.rs`), a member of the root Cargo workspace;
  `src/frb_generated.rs` and `lib/src/rust/` are written by `flutter_rust_bridge_codegen generate`.
- `lib/engine/view.dart`: the engine's view models as a `ChangeNotifier`; `lib/main.dart`: the slice.
- `rust_builder/`: cargokit, which builds the crate within `flutter build`.

Linux needs GTK 3's headers, clang, CMake and Ninja; Android its SDK and NDK.

```bash
flutter run -d linux
```

`JACKBIRD_SPIKE_FOLDER=<folder>` opens that folder at once, with no dialog; with `JACKBIRD_SPIKE_MEASURE=1` too, the
app measures itself on it, prints the times and quits.
