// The built app, driven (P6 step 1): run on the desktop (`flutter test integration_test -d linux`,
// under Xvfb here) with a folder of songs in JACKBIRD_LIBRARY_FOLDER and an empty folder for its
// data in JACKBIRD_DATA_DIR. The first run opens the folder (the session holds none), sees it read
// and kept; a second run on the same data (JACKBIRD_CHECK_REOPENED=1) finds it reopened from the
// session, without being asked.

import 'dart:convert';
import 'dart:io';

import 'package:flutter/widgets.dart' show ValueKey;
import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';
import 'package:jackbird/main.dart' as app;

void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();
  final folder = Platform.environment['JACKBIRD_LIBRARY_FOLDER']!;
  final data = Platform.environment['JACKBIRD_DATA_DIR']!;
  final again = Platform.environment['JACKBIRD_CHECK_REOPENED'] == '1';

  testWidgets(again ? 'the folder is reopened from the session' : 'a folder opened is read, drawn and kept', (tester) async {
    final file = File('$data/session.json');
    // A second run: the root kept before, to find again under its id (a folder opened anew has another).
    final before = again ? (jsonDecode(file.readAsStringSync()) as Map)['activeRootId'] : null;
    await app.main();
    final name = folder.split('/').where((part) => part.isNotEmpty).last;
    final songs = Directory(folder)
        .listSync()
        .whereType<File>()
        .where((file) => file.path.endsWith('.mp3') || file.path.endsWith('.flac'))
        .length;
    // Read: its tab shows every song, and its rows are drawn.
    for (var wait = 0; wait < 300 && find.text('$songs').evaluate().isEmpty; wait++) {
      await tester.pump(const Duration(milliseconds: 100));
    }
    expect(find.text(name), findsOneWidget, reason: "the folder's tab");
    expect(find.text('$songs'), findsOneWidget, reason: 'every song read');
    expect(find.byKey(const ValueKey('shelf-rows')), findsOneWidget);
    expect(find.byKey(const ValueKey('open-folder')), findsOneWidget);

    // Kept: the session names the folder.
    for (var wait = 0; wait < 100 && !file.existsSync(); wait++) {
      await tester.pump(const Duration(milliseconds: 100));
    }
    final kept = jsonDecode(file.readAsStringSync()) as Map<String, dynamic>;
    expect((kept['roots'] as List).map((root) => (root as Map)['path']), [folder]);
    expect(kept['activeRootId'], isNotNull, reason: 'the folder in front');
    if (again) expect(kept['activeRootId'], before, reason: 'reopened from the session, not opened anew');
  });
}
