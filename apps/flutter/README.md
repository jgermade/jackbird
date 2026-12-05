# jackbird in Flutter

jackbird drawn by Flutter over the UI engine (`crates/ui-engine`), through flutter_rust_bridge and
the same native host as the desktop app (`crates/ui-engine-host`). P6 draws the library here, step
by step: the plan and its measures are in `RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md`. Its
ids are `es.germade.jackbird.flutter`, so it installs beside the Tauri app.

- `rust/`: the bridge's crate (`src/api/library.rs`, the library; `src/api/engine.rs`, P0's), a
  member of the root Cargo workspace; `src/frb_generated.rs` and `lib/src/rust/` are written by
  `flutter_rust_bridge_codegen generate`.
- `lib/engine/library.dart`: the library's view models as a `ChangeNotifier`; `lib/library/`: what
  draws them; `lib/main.dart`: the app; `lib/deck/`: the Deck.
- `lib/spike.dart` and `lib/engine/view.dart`: P0's slice over the old engine, until P6 ends.
- `rust_builder/`: cargokit, which builds the crate within `flutter build`.

Linux needs GTK 3's headers, clang, CMake and Ninja; Android its SDK and NDK.

```bash
flutter run -d linux
```

The session (the folders open, the one in front) is kept in the app's data folder, or in
`JACKBIRD_DATA_DIR`; `JACKBIRD_LIBRARY_FOLDER=<folder>` opens that folder at start when the
session holds none.

The tests: `flutter test` runs the model's and the Deck's; the library's drawing (its tests and
goldens, `test/goldens/library-*.png`) and the native ones need the built library (`cargo build
--release -p rust_lib_jackbird`):

```bash
JACKBIRD_RUST_LIB=../../target/release/librust_lib_jackbird.so JACKBIRD_LIBRARY_FOLDER=<songs> flutter test
```

The built app, driven (under `xvfb-run` without a display), on a copy of the tag fixtures'
`.mp3` and `.flac` files (some have covers, which it looks for); a second run on the same data,
with `JACKBIRD_CHECK_REOPENED=1`, finds the folder reopened from the session:

```bash
JACKBIRD_LIBRARY_FOLDER=<fixtures copy> JACKBIRD_DATA_DIR=<empty folder> flutter test integration_test -d linux
```

P0's slice: `flutter run -d linux -t lib/spike.dart`. `JACKBIRD_SPIKE_FOLDER=<folder>` opens that
folder at once, with no dialog; with `JACKBIRD_SPIKE_MEASURE=1` too, the app measures itself on it,
prints the times and quits.
