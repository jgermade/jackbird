// jackbird drawn by Flutter over the UI engine (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md,
// P6): the library's engine, read natively (`rust/src/api/library.rs`), drawn with the Deck
// (lib/deck/) in the system's tone. P0's slice, over the old engine, is `lib/spike.dart` until the
// end of P6.
//
// The session is kept in the app's data folder (`JACKBIRD_DATA_DIR` instead, for the checks), and
// `JACKBIRD_LIBRARY_FOLDER` opens a folder at start when the session does not hold one.

import 'dart:io' show Directory, Platform;

import 'package:file_selector/file_selector.dart';
import 'package:material_ui/material_ui.dart';
import 'package:path_provider/path_provider.dart';

import 'deck/deck.dart';
import 'engine/library.dart';
import 'library/frame.dart';
import 'src/rust/frb_generated.dart';

/// Where the app keeps what it keeps (the session).
Future<String> dataFolder() async =>
    Platform.environment['JACKBIRD_DATA_DIR'] ??
    (await getApplicationSupportDirectory()).path;

Future<void> main() async {
  await RustLib.init();
  final model = LibraryModel()..start();
  final data = dataFolder();
  final reopened = await model.restore('${await data}/session.json');
  final folder = Platform.environment['JACKBIRD_LIBRARY_FOLDER'];
  if (folder != null && reopened.isEmpty && Directory(folder).existsSync()) {
    await model.open(folder);
  }
  runApp(JackbirdApp(model: model));
}

/// "Open folder": the system's folder dialog, then the folder as a tab in front.
Future<void> openFolder(LibraryModel model) async {
  final path = await getDirectoryPath();
  if (path != null) await model.open(path);
}

class JackbirdApp extends StatelessWidget {
  const JackbirdApp({super.key, required this.model, this.onOpen});
  final LibraryModel model;

  /// "Open folder" (the tests give their own; the system's dialog otherwise).
  final VoidCallback? onOpen;

  @override
  Widget build(BuildContext context) => MaterialApp(
    title: 'jackbird',
    debugShowCheckedModeBanner: false,
    home: Builder(
      builder: (context) {
        // The system's tone, or `JACKBIRD_TONE` (silver, graphite: the Deck's screenshots).
        final dark = switch (Platform.environment['JACKBIRD_TONE']) {
          'graphite' => true,
          'silver' => false,
          _ => MediaQuery.platformBrightnessOf(context) == Brightness.dark,
        };
        final tone = dark ? DeckTone.graphite : DeckTone.silver;
        return LayoutBuilder(
          builder: (context, size) => Deck(
            tone: tone,
            root: rootFor(size.maxWidth),
            // A material under everything: the search field and the menus draw on it.
            child: Material(
              color: tone.bg,
              child: DefaultTextStyle(
                style: TextStyle(fontFamily: DeckType.fontSans, color: tone.fg),
                child: ListenableBuilder(
                  listenable: model,
                  builder: (context, _) => LibraryFrame(
                    model: model,
                    onOpen: onOpen ?? () => openFolder(model),
                  ),
                ),
              ),
            ),
          ),
        );
      },
    ),
  );
}
