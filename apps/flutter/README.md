# jackbird in Flutter

jackbird drawn by Flutter over the UI engine (`crates/ui-engine`), through flutter_rust_bridge and
the same native host as the desktop app (`crates/ui-engine-host`): the library, its dialogs, the
queue and the player, a server's music, and on Android the phone's player and folders (P6; the plan
and its measures are in `RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md`). What it draws beside
the other interfaces is in `docs/architecture.md` ("The interfaces"); the web's iPod and samples
are not here yet. Its
ids are `es.germade.jackbird.flutter` (macOS, iOS) and `dev.germade.jackbird.flutter` (Android), so it
installs beside the Tauri app.

- `rust/`: the bridge's crate (`src/api/library.rs`, the library; `src/api/player.rs` and
  `crates/playing`, shared with the Makepad app, the player; `src/phone.rs` and `src/api/phone.rs`, the phone's player; `src/tree.rs`, a phone's folder; `src/landing.rs`, songs dropped or copied landing in a folder), a member of the root Cargo workspace; `src/frb_generated.rs` and `lib/src/rust/` are written by
  `flutter_rust_bridge_codegen generate`.
- `lib/engine/library.dart`: the library's view models as a `ChangeNotifier`; `lib/engine/player.dart`:
  where the player is; `lib/library/`: what draws them (the faceplate, the queue, the menus, the
  toasts and the dialogs: `dialogs.dart`, `selection.dart`, `lookup.dart`, the server's `account.dart`,
  their parts in `form.dart`);
  `lib/main.dart`: the app (and the media keys); `lib/deck/`: the Deck; `lib/measure.dart`: the
  app timed on a large folder (and on a phone, the folder its session opens again, timed in the
  log for `scripts/makepad-measure.mjs`).
- `rust_builder/`: cargokit, which builds the crate within `flutter build`.
- `android/`: the Android app; `app/src/main/kotlin/…/PlayerChannel.kt`, the plugin over the
  phone's player (`crates/player/android/core`, which Tauri's plugin drives too), included as the
  Gradle module `:jackbird-player`.

Linux needs GTK 3's headers, clang, CMake and Ninja; Android its SDK (platform 36), its NDK
(the one Flutter names, 28.2) and Rust's Android targets.

```bash
flutter run -d linux
```

```bash
flutter build apk --debug --target-platform android-arm64
```

The session (the folders open, the one in front) and the music (the queue, the track, its second,
whether it played: `playback.json`) are kept in the app's data folder, or in `JACKBIRD_DATA_DIR`,
and come back at start; `JACKBIRD_LIBRARY_FOLDER=<folder>` opens that folder at start when the
session holds none.

The music plays natively, through `crates/audio` (the desktop app's player) to the system's default
output; the bridge's player follows the engine's queue by itself and tells it where it is.
`JACKBIRD_AUDIO=capture` plays to no device, at a device's pace (the checks, on machines without
sound). On Android the music plays in the phone's own player instead, as the Tauri app's does:
Media3 in a media session's service (the notification's and the lock screen's controls, a USB DAC
bit-perfect), which `lib/engine/phone.dart` hands the bridge's calls and whose events it hands back.
A phone draws the narrow layout (720px and less). "Open folder" there is Android's folder picker:
the folder chosen is kept (across restarts) and read through the plugin's `Folders.kt`
(`rust/src/tree.rs`: a `content://` tree as a `jackbird_core::Root`, each call answered through
Dart), its files' tags and checksums read from the descriptors Android opens
(`crates/phone-fd`), and its songs played at their `content://` addresses.

Preferences' "jackbird's own player" (M0, RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md,
2026-12-07 22:40; off until turned on, Android 8 and later) plays through `crates/audio` instead of
Media3, as the desktop does: its phone output writes to AAudio (`crates/aaudio`), bit-perfect to a
USB DAC when "Bit-perfect to a USB DAC" is on and Android's mixer takes the song's format
(`BitPerfect.mixerFor`, asked through Dart as a folder is: `rust/src/own.rs`), with the phone's
volume applied in Rust then. `crates/playing`'s `Switched` moves the song between the two
players where it was. It is a test of the way to a DAC: while it plays there are no controls in the
notification, and with the app out of sight Android may stop it.

Its checks with a real DAC run from a computer: `node scripts/dac-check.mjs` (RECORD, 2026-12-08
18:57) installs the newest `phone-release` APK on a phone reached by `adb` over wireless debugging
(the DAC takes its USB port), serves it tones in several formats from `jackbird-service` through
`adb reverse`, and starts the app with the check in its launch intent (taken only with the key the
script leaves in a system property, which `adb` may write and an app may not). The app plays them
through its own player, bit-perfect asked, while the script reads what Android opened for each
(`dumpsys media.audio_flinger`), the stream's openings and underruns from logcat (`jackbird-audio:
…`, `crates/audio`'s phone output), and works the volume;
then it says what did not reach the DAC as it should.

A row's menu opens with a right click, or a long press on a phone; the dialogs it leads to (the
selection's Info, Edit, Rename and Delete, the album lookup, playlists, "Copy to…") are the
engine's, shown while it holds them open. Files dropped on the window from the system land in the
folder in front through the drop's dialog (`desktop_drop`). The lookup's requests go out natively,
from the shared host.

The "Server" key connects to a jackbird server (its address kept in `server.json` in the data
folder, with the sessions its answers gave): signing in there by a code sent by email, or picking
one's profile on an open instance (passkeys stay the browser's for now); then one's music there and
the music shared with one open as tabs, and the dialog shows whom one's music is shared with, what
it takes, one's own version or the family's, and (owners and admins) the people. A server's music is
asked natively by the shared host (`crates/ui-engine-host/src/server_root.rs`: every song listed at
once, its covers fetched into the data folder's `covers/`) and a song of it is downloaded into
`songs/` (emptied at each start) before it plays.

The tests: `flutter test` runs the model's and the Deck's; the library's drawing (its tests and
goldens, `test/goldens/library-*.png`) and the native ones need the built library (`cargo build
--release -p rust_lib_jackbird`):

```bash
JACKBIRD_RUST_LIB=../../target/release/librust_lib_jackbird.so JACKBIRD_LIBRARY_FOLDER=<songs> flutter test
```

CI runs them so on every pull request, after `flutter analyze` (`.github/workflows/flutter.yml`).

With `JACKBIRD_SERVICE_ADDRESS=<a fresh release service>` (one person, sign-in off: they are in at
once) and `JACKBIRD_AUDIO=capture`, the native tests also sign in there, open its music and play a
song of it; the service's library needs songs first (uploaded to `api/library/upload?path=…`).

The built app, driven (under `xvfb-run` without a display), on a copy of the tag fixtures'
`.mp3` and `.flac` files (some have covers, which it looks for), then a folder it plays: copies of
`fixtures/audio/`'s `silence-20s.flac`, `flac-16-44.flac` and `mp3-44.mp3` named `1-silence.flac`,
`2-short.flac` and `3-short.mp3`. On the fixtures it goes through the dialogs: a title edited and
read back from its file, the file renamed, a playlist made of it, the file deleted into the
folder's quarantine, a song dropped. Then it plays: it skips, plays to the end, repeats a track and
keeps a second. A second run on the same data, with `JACKBIRD_CHECK_REOPENED=1`, finds both folders
reopened from the session and the music back at that second:

```bash
JACKBIRD_AUDIO=capture JACKBIRD_LIBRARY_FOLDER=<fixtures copy> JACKBIRD_PLAYER_FOLDER=<the three> JACKBIRD_DATA_DIR=<empty folder> flutter test integration_test -d linux
```

The player's own tests (over the capture output) are the crate's: `cargo test -p rust_lib_jackbird`.

The app timed on a large folder, as the desktop app is (the start, the first rows, every tag read,
a folder opened, a scroll, a search; the folder fresh, then from its `.meta/`), from the
repository's root, on the release build:

```bash
xvfb-run -a node scripts/measure-apps.mjs flutter apps/flutter/build/linux/x64/release/bundle/jackbird <folder>
```

On a phone, beside the Makepad app, on the same folder (the APKs of this branch's newest runs;
`--help` says the rest):

```bash
node scripts/makepad-measure.mjs
```
