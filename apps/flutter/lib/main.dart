// jackbird drawn by Flutter over the UI engine (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md,
// P6): the library's engine, read natively (`rust/src/api/library.rs`), drawn with the Deck
// (lib/deck/) in the system's tone.
//
// The preferences (`preferences.json`, the engine's: library/preferences.rs) and the session are
// kept in the app's data folder (`JACKBIRD_DATA_DIR` instead, for the checks), and
// `JACKBIRD_LIBRARY_FOLDER` opens a folder at start when the session does not hold one; with
// `JACKBIRD_MEASURE=1` too, the app times itself on it and quits (lib/measure.dart). A build made
// with `--dart-define=JACKBIRD_PHONE_CHECK=…` checks itself on a phone (lib/phone_check.dart).

import 'dart:async' show unawaited;
import 'dart:convert' show jsonDecode, jsonEncode;
import 'dart:io' show Directory, File, Platform;
import 'dart:math' show Random;

import 'package:file_selector/file_selector.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';
import 'package:path_provider/path_provider.dart';

import 'deck/deck.dart';
import 'engine/library.dart';
import 'engine/phone.dart';
import 'engine/player.dart';
import 'library/faceplate.dart' show idleLine;
import 'library/frame.dart';
import 'library/preferences.dart' show rowsFor, toneFor;
import 'measure.dart';
import 'phone_check.dart';
import 'src/rust/api/library.dart' as engine;
import 'src/rust/frb_generated.dart';

/// Where the app keeps what it keeps (the session).
Future<String> dataFolder() async =>
    Platform.environment['JACKBIRD_DATA_DIR'] ?? (await getApplicationSupportDirectory()).path;

Future<void> main() async {
  // Before any platform channel (the phone's player, the app's data folder on Android): they need
  // the binding, which `runApp` would make only later.
  WidgetsFlutterBinding.ensureInitialized();
  await RustLib.init();
  startPhone();
  final model = LibraryModel()..start();
  await model.started;
  final player = PlayerModel()..start();
  idleLine = 1 + Random().nextInt(12);
  final data = dataFolder();
  // The preferences kept, the folders kept, then the music kept: the same track, at the same second.
  await model.restorePreferences(File('${await data}/preferences.json'));
  final reopened = await model.restore('${await data}/session.json');
  final folder = Platform.environment['JACKBIRD_LIBRARY_FOLDER'];
  final measuring = Platform.environment['JACKBIRD_MEASURE'] == '1';
  if (folder != null && reopened.isEmpty && Directory(folder).existsSync() && !measuring) {
    await model.open(folder);
  }
  await keepServer(model, File('${await data}/server.json'));
  model.onExport = (name, text) => exportFile(name, text);
  runApp(JackbirdApp(model: model, player: player));
  // Only in a build made for the phone's check (mobile.yml): nothing otherwise.
  unawaited(runPhoneCheckIfBuilt(model, player));
  if (measuring && folder != null) {
    await measure(model, folder, Platform.environment['JACKBIRD_CHECK_REPORT']);
  }
}

/// The server the person connected to and the sessions its answers gave, kept in `file` across a
/// restart (as the web keeps them in its storage): the account speaks to it again at start. Signed
/// out, the account starts again there.
Future<void> keepServer(LibraryModel model, File file) async {
  Map<String, dynamic> kept = {};
  try {
    kept = jsonDecode(await file.readAsString()) as Map<String, dynamic>;
  } catch (_) {
    // None kept yet, or unreadable: none.
  }
  final sessions = {
    for (final MapEntry(:key, :value) in ((kept['sessions'] as Map<String, dynamic>?) ?? {}).entries)
      if (value is String) key: value,
  };
  void write() {
    file.parent.createSync(recursive: true);
    file.writeAsStringSync(jsonEncode({'home': model.home, 'sessions': model.sessions}));
  }

  model.onSessionToken = (_, _) {
    write();
  };
  model.onHome = (_) {
    write();
  };
  model.onReload = () {
    if (model.home case final home?) model.startAccount(home);
  };
  if (kept['home'] case final String home) {
    model.home = home;
    await model.startAccount(home, kept: sessions);
  }
}

/// A list exported (`name`, an `.m3u8` file's): saved where the person says, through the system's
/// dialog (none chosen: not saved).
Future<void> exportFile(String name, String text) async {
  final place = await getSaveLocation(suggestedName: name);
  if (place != null) await File(place.path).writeAsString(text);
}

/// "Open folder": the system's folder dialog (on Android, its folder picker: a folder kept for good),
/// then the folder as a tab in front.
Future<void> openFolder(LibraryModel model) async {
  final path = Platform.isAndroid ? await pickPhoneFolder() : await getDirectoryPath();
  if (path != null) await model.open(path);
}

class JackbirdApp extends StatelessWidget {
  JackbirdApp({super.key, required this.model, PlayerModel? player, this.onOpen})
    : player = player ?? PlayerModel(read: () => null, toggle: () async {}, seek: (_) async {});
  final LibraryModel model;

  /// The native player (the tests give one of their own, or one that plays nothing).
  final PlayerModel player;

  /// "Open folder" (the tests give their own; the system's dialog otherwise).
  final VoidCallback? onOpen;

  @override
  Widget build(BuildContext context) => MaterialApp(
    title: 'jackbird',
    debugShowCheckedModeBanner: false,
    home: ListenableBuilder(
      listenable: model,
      builder: (context, _) {
        // The tone chosen in Preferences, else the system's (`JACKBIRD_TONE` first).
        final tone = toneFor(model, context);
        return LayoutBuilder(
          builder: (context, size) => Deck(
            tone: tone,
            root: rootFor(size.maxWidth),
            rows: rowsFor(model),
            // A material under everything: the search field and the menus draw on it.
            child: Material(
              color: tone.bg,
              child: DefaultTextStyle(
                style: TextStyle(fontFamily: DeckType.fontSans, color: tone.fg),
                // Drawn again as the library changes (this builder's); what shows the player's
                // state listens to it alone (the display, the transport, the queue).
                child: MediaKeys(
                  model: model,
                  player: player,
                  child: LibraryFrame(model: model, player: player, onOpen: onOpen ?? () => openFolder(model)),
                ),
              ),
            ),
          ),
        );
      },
    ),
  );
}

/// The keyboard's media keys, wherever the focus is: play or pause, the next track, the previous one.
class MediaKeys extends StatefulWidget {
  const MediaKeys({super.key, required this.model, required this.player, required this.child});
  final LibraryModel model;
  final PlayerModel player;
  final Widget child;

  @override
  State<MediaKeys> createState() => _MediaKeysState();
}

class _MediaKeysState extends State<MediaKeys> {
  bool heard(KeyEvent event) {
    if (event is! KeyDownEvent) return false;
    final model = widget.model;
    final key = event.logicalKey;
    if (key == LogicalKeyboardKey.mediaPlayPause ||
        (key == LogicalKeyboardKey.mediaPlay && !widget.player.playing) ||
        (key == LogicalKeyboardKey.mediaPause && widget.player.playing)) {
      widget.player.toggle();
    } else if (key == LogicalKeyboardKey.mediaTrackNext) {
      model.send(const engine.LibraryIntent.queueNext());
    } else if (key == LogicalKeyboardKey.mediaTrackPrevious) {
      model.send(const engine.LibraryIntent.queuePrevious());
    } else {
      return false;
    }
    return true;
  }

  @override
  void initState() {
    super.initState();
    HardwareKeyboard.instance.addHandler(heard);
  }

  @override
  void dispose() {
    HardwareKeyboard.instance.removeHandler(heard);
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => widget.child;
}
