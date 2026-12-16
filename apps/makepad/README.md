# jackbird drawn with Makepad

M2's app, on its way: the library of [the engine](../../crates/ui-engine) drawn with Makepad. A folder chosen with the
system's picker, read by `crates/ui-engine-host` on a thread of its own, its views, levels (on a phone) or open groups
(on a computer), Details and search; the folder opened again at the next start. A song of Details plays: the player
(`crates/playing`, the Flutter app's) follows the engine's queue, with its faceplate; on Android jackbird's own player
(AAudio, bit-perfect to a USB DAC) and its session in the notification, which go on with no Activity once the task
is removed from the recent apps. A song's tags are edited on a page of their own: a long press on it in Details (a
secondary click on a computer). They are written into its file, a phone's too. The texts are in Spanish when the
system is (or the preferences choose it), else in English. A trial, beside the web, desktop and Flutter apps; the
plan is in
[the roadmap](../../ROADMAP/2026-12-03/jackbird-rust-ui-engine.md).

```sh
cd apps/makepad
cargo run
JACKBIRD_FOLDER=/a/copy/of/fixtures/tags cargo run   # a folder read as it starts (it writes .meta/ in it)
JACKBIRD_PHONE=1 cargo run                           # a phone's layout, on a computer
JACKBIRD_AUDIO=capture cargo run                     # played to a capture, on a machine with no sound
LANG=es_ES.UTF-8 cargo run                           # the texts in Spanish
cargo test
```

- `src/library.rs`: the engine's host on its own thread. Its sends come back in order (by `seq`) to a thread that
  has the player follow them (the queue, its acts, the preferences) before the interface draws them, whether it
  draws or not; it answers `Keep` (`session.json`, in the app's data folder) and `Release`, keeps `preferences.json`
  and `playback.json` beside it, and refuses the effects the app does not have yet.
- `src/player.rs`: the player with this platform's sound (a computer's devices; on Android `src/own.rs`), what the
  session's keys and the faceplate's do, and when the session is told the player changed.
- `src/shelf.rs`: the rows (a `PortalList`: the tree, or a phone's levels, or what search finds) and Details (the
  albums of what is chosen, with their songs).
- `src/texts.rs`: the catalogues (`locales/en.json`, `locales/es.json`), and the language they are read in.
- `src/main.rs`: the screen, its keys and the edit page. The edit page fills its fields from the engine's form, and
  sends what is typed (`EditField`) and the save (`SaveDialog`).
- `src/measure.rs`: the times `scripts/measure-apps.mjs makepad` reads, with `JACKBIRD_MEASURE=1`; a folder of 20,000
  songs is made by `node scripts/make-measure-folder.mjs .tmp/measure-20k`. On a phone, the measure
  `scripts/makepad-measure.mjs` asks for in the launch intent (`JACKBIRD_PHONE_MEASURE=1` on a computer): the folder
  the session opens again, timed in the log (`JACKBIRD-MEASURE drawn`, `firstRows`, `read …`, `walked …` from
  `Folders.walk`, and the engine's scan: `tagged`, `covered`, `summed`), and the app left running. With
  `"scan": "once"` in the intent (`JACKBIRD_SCAN=once`), the engine reads each file's tags and cover in one pass.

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

The APK is `dev.germade.jackbird.makepad`, "jackbird Makepad" on the phone, so it installs beside the Tauri and Flutter apps. It is
signed with `cargo-makepad`'s debug key. CI builds it by hand, or for a push that says `[ci makepad]`
(`.github/workflows/makepad.yml`: the APK as `makepad-apk`, and a run in Android's emulator by
`scripts/makepad-check.mjs`).

Both apps measured on a phone, beside each other, on the same folder: their sizes, a cold start, the first rows and the
whole read, the memory and a scroll's frames (`--help` says the rest):

```sh
node scripts/makepad-measure.mjs                     # the newest APKs of this branch, on 20,000 songs pushed once
node scripts/makepad-measure.mjs --folder Library    # on a folder of the phone's Music already there
node scripts/makepad-measure.mjs --apps makepad --scan once   # its engine reading tags and covers in one pass
node scripts/makepad-measure.mjs --bench             # Android's document provider timed, one way against another
```

- `resources/android/java/`: the app's own Java, which `cargo-makepad` compiles beside Makepad's. `Folders` reads
  and writes a folder of the phone (from the Flutter app's `Folders.kt`; its walk lists eight folders at once);
  `Playing` is the foreground service, its
  notification and its media session (the song, its cover, where it is); `BitPerfect` asks Android for the USB
  DAC's mixer before each song, and `Volume` follows the phone's volume while a song goes bit-perfect.
  `FolderBench` times the document provider for `--bench`: listing folders one at a time or eight at once, through
  the resolver or one client held; opening files in their sorted order or interleaved across their folders.
- `resources/android/AndroidManifest.xml.template`: `cargo-makepad`'s manifest, with that service and only the
  permissions the app uses.
- `src/android.rs`: Rust's side, through the JavaVM Makepad keeps (`robius-android-env`) and the application's
  context (taken from the first activity, so it outlives them all), with no unsafe code. Java never calls Rust: a
  thread of Rust's waits in `Playing.next()` for each key, and another keeps the session as the player is.
- `src/own.rs`: jackbird's own player, `crates/audio`'s phone output through AAudio, as the Flutter app's.

When Android destroys the Activity for good (the task swiped away from the recent apps) Makepad asks the app to quit
(`Event::QuitRequested`). While the music plays the app holds that request and runs on with no Activity (the
session's foreground service keeps the process); the next Activity takes it up again. With none, it ends once the
music has been paused ten minutes, or nothing is loaded.

`cargo-makepad` builds against Android 13's SDK (API 33): `BitPerfect` reaches Android 14's mixer calls
(`AudioMixerAttributes`) by reflection.
