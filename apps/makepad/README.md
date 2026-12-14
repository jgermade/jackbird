# jackbird drawn with Makepad

M2's app, on its way: the library of [the engine](../../crates/ui-engine) drawn with Makepad. A folder chosen with the
system's picker, read by `crates/ui-engine-host` on a thread of its own, its views, levels (on a phone) or open groups
(on a computer), Details and search; the folder opened again at the next start. On Android, M1's notification, whose
keys a thread of Rust's answers. A trial, beside the web, desktop and Flutter apps; the plan is in
[the roadmap](../../ROADMAP/2026-12-03/jackbird-rust-ui-engine.md).

```sh
cd apps/makepad
cargo run
JACKBIRD_FOLDER=/a/copy/of/fixtures/tags cargo run   # a folder read as it starts (it writes .meta/ in it)
JACKBIRD_PHONE=1 cargo run                           # a phone's layout, on a computer
cargo test
```

- `src/library.rs`: the engine's host on its own thread. Its sends come back in order (by `seq`), as patches the
  `Model` keeps; it answers `Keep` (`session.json`, in the app's data folder) and `Release`, and refuses the effects the
  app does not have yet.
- `src/shelf.rs`: the rows (a `PortalList`: the tree, or a phone's levels, or what search finds) and Details (the
  albums of what is chosen, with their songs).
- `src/measure.rs`: the times `scripts/measure-apps.mjs makepad` reads, with `JACKBIRD_MEASURE=1`; a folder of 20,000
  songs is made by `node scripts/make-measure-folder.mjs .tmp/measure-20k`.

On Linux, Makepad links Wayland's, ALSA's, PulseAudio's, Xcursor's and DRM's libraries (`libwayland-dev`,
`libxkbcommon-dev`, `libasound2-dev`, `libpulse-dev`, `libxcursor-dev`, `libdrm-dev` on Ubuntu).

It is a workspace of its own, so the repository's checks and `Cargo.lock` leave it out. Makepad comes from
[jackbird's fork](https://github.com/jgermade/makepad/tree/jackbird), by commit (`rev` in `Cargo.toml`): its `main` of
2026-12-02 and four pull requests it has open.

## Android

`cargo-makepad`, from the same commit of the fork, builds the APK; it installs Android's SDK, NDK and a JDK
(some 2.3 GB, in `~/.makepad/`) once:

```sh
cargo install --git https://github.com/jgermade/makepad --rev 91550f9669bf9bcd00b61af45cf5eb0ed9e9ab95 cargo-makepad --locked
cargo makepad android --abi=aarch64 install-toolchain
cd apps/makepad
cargo makepad android --abi=aarch64 build -p jackbird-makepad --release
# target/android/makepad-android-apk/jackbird_makepad/apk/jackbirdmakepad.apk
cargo makepad android --abi=aarch64 run -p jackbird-makepad --release   # built, installed and started on a phone
```

The APK is `es.germade.jackbird.makepad`, "jackbird Makepad" on the phone, so it installs beside the Flutter app. It is
signed with `cargo-makepad`'s debug key. CI builds it by hand, or for a push that says `[ci makepad]`
(`.github/workflows/makepad.yml`: the APK as `makepad-apk`, and a run in Android's emulator by
`scripts/makepad-check.mjs`).

- `resources/android/java/`: the app's own Java, which `cargo-makepad` compiles beside Makepad's. `Folders` reads
  and writes a folder of the phone (from the Flutter app's `Folders.kt`); `Playing` is the foreground service, its
  notification and its media session.
- `resources/android/AndroidManifest.xml.template`: `cargo-makepad`'s manifest, with that service and only the
  permissions the app uses.
- `src/android.rs`: Rust's side, through the activity and the JavaVM Makepad keeps (`robius-android-env`), with no
  unsafe code. Java never calls Rust: a thread of Rust's waits in `Playing.next()` for each key.
