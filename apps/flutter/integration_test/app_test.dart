// The built app, driven (P6 steps 1 to 4): run on the desktop (`flutter test integration_test -d
// linux`, under Xvfb here) with a folder of songs in JACKBIRD_LIBRARY_FOLDER and an empty folder for
// its data in JACKBIRD_DATA_DIR, the player on no device (JACKBIRD_AUDIO=capture, at a device's
// pace). The first run opens the folder (the session holds none), sees it read and kept, goes
// through the dialogs on it (a title saved and read back from the file, the file renamed, put in a
// playlist and deleted into the quarantine, a song dropped from the system), then opens
// JACKBIRD_PLAYER_FOLDER (`1-silence.flac`, twenty seconds; `2-short.flac` and `3-short.mp3`, a
// quarter of a second each) and plays it: a skip, the rest played through to the end, a track
// repeated, and a second kept. A second run on the same data (JACKBIRD_CHECK_REOPENED=1) finds both
// folders reopened from the session, without being asked, and the music back at the same second,
// playing.

import 'dart:convert';
import 'dart:io';

import 'package:flutter/widgets.dart' show Image, Navigator, ResizeImage, ValueKey;
import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';
import 'package:jackbird/deck/deck.dart' show Tabs;
import 'package:jackbird/library/sheet.dart' show AlbumCard;
import 'package:jackbird/main.dart' as app;
import 'package:jackbird/src/rust/api/library.dart' show LibraryIntent, libraryDrop, libraryIntent, openLibraryFolder;
import 'package:jackbird/src/rust/api/library_wire.dart' show DialogTab, PlaylistMode;
import 'package:jackbird/src/rust/api/player.dart';

void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();
  final folder = Platform.environment['JACKBIRD_LIBRARY_FOLDER']!;
  final data = Platform.environment['JACKBIRD_DATA_DIR']!;
  final again = Platform.environment['JACKBIRD_CHECK_REOPENED'] == '1';
  final player = Platform.environment['JACKBIRD_PLAYER_FOLDER']!;

  testWidgets(again ? 'the folder is reopened from the session' : 'a folder opened is read, drawn and kept', (tester) async {
    final file = File('$data/session.json');
    // A second run: the root kept before, to find again under its id (a folder opened anew has another).
    final before = again ? (jsonDecode(file.readAsStringSync()) as Map)['activeRootId'] : null;
    // And the music the first run kept last, as the app finds it at start.
    final playback = File('$data/playback.json');
    final music = again ? jsonDecode(playback.readAsStringSync()) as Map : null;
    await app.main();
    final name = folder.split('/').where((part) => part.isNotEmpty).last;
    final songs = Directory(folder)
        .listSync(recursive: true)
        .whereType<File>()
        // Not what the app keeps out of sight: the quarantine of the first run's deletion.
        .where((file) => RegExp(r'\.(mp3|flac)$').hasMatch(file.path) && !file.path.contains('/.'))
        .length;
    // Read: its tab shows every song, and its rows are drawn.
    for (var wait = 0; wait < 300 && find.text('$songs').evaluate().isEmpty; wait++) {
      await tester.pump(const Duration(milliseconds: 100));
    }
    expect(find.descendant(of: find.byType(Tabs), matching: find.text(name)), findsOneWidget, reason: "the folder's tab");
    expect(find.text('$songs'), findsOneWidget, reason: 'every song read');
    expect(find.byKey(const ValueKey('shelf-rows')), findsOneWidget);
    expect(find.byKey(const ValueKey('open-folder')), findsOneWidget);

    // Details shows the whole root's albums (nothing current yet), their covers drawn from the
    // folder's files (the tag fixtures have some).
    expect(find.byKey(const ValueKey('sheet')), findsOneWidget);
    expect(find.byType(AlbumCard), findsWidgets);
    if (!again) {
      expect(
        find.byWidgetPredicate((widget) => widget is Image && widget.image is ResizeImage),
        findsWidgets,
        reason: 'a cover drawn',
      );
    }

    // A search: what it finds takes Details, and goes when the words do.
    await tester.enterText(find.byKey(const ValueKey('search')), 'a');
    for (var wait = 0; wait < 50 && find.byKey(const ValueKey('found')).evaluate().isEmpty; wait++) {
      await tester.pump(const Duration(milliseconds: 100));
    }
    expect(find.byKey(const ValueKey('found')), findsOneWidget);
    expect(find.text('SONGS'), findsOneWidget);
    await tester.enterText(find.byKey(const ValueKey('search')), '');
    for (var wait = 0; wait < 50 && find.byKey(const ValueKey('found')).evaluate().isNotEmpty; wait++) {
      await tester.pump(const Duration(milliseconds: 100));
    }
    expect(find.byKey(const ValueKey('sheet')), findsOneWidget);

    // Kept: the session names the folder.
    for (var wait = 0; wait < 100 && !file.existsSync(); wait++) {
      await tester.pump(const Duration(milliseconds: 100));
    }
    final kept = jsonDecode(file.readAsStringSync()) as Map<String, dynamic>;
    // The second run reopens the player's folder too, in front as it was.
    expect((kept['roots'] as List).map((root) => (root as Map)['path']), again ? [folder, player] : [folder]);
    expect(kept['activeRootId'], isNotNull, reason: 'the folder in front');
    if (again) expect(kept['activeRootId'], before, reason: 'reopened from the session, not opened anew');

    PlayerStatus now() => playerStatus()!;
    /// Pumps until `ready` (or `seconds` pass).
    Future<void> until(bool Function() ready, {int seconds = 10}) async {
      for (var wait = 0; wait < seconds * 10 && !ready(); wait++) {
        await tester.pump(const Duration(milliseconds: 100));
      }
    }

    if (again) {
      String song(String name) => '${kept['activeRootId']}:$name';
      // The music kept: the same track, at the same second, playing again.
      await until(() => now().playing && now().position > 0);
      expect(now().key, song('1-silence.flac'));
      expect(now().playing, isTrue, reason: 'it played when the app closed');
      final at = (music!['position'] as num).toDouble();
      expect(now().position, inInclusiveRange(at, at + 3), reason: 'from the second it was at');
      return;
    }

    // The dialogs (P6 step 4), on a FLAC of the folder (its tags are text a reader finds in it).
    final root = kept['activeRootId'] as String;
    Future<void> shown(String key, {bool gone = false, int seconds = 10}) =>
        until(() => find.byKey(ValueKey(key)).evaluate().isEmpty == gone, seconds: seconds);
    Future<void> pick(String track, DialogTab tab) async {
      await libraryIntent(intent: const LibraryIntent.clearSelection());
      await libraryIntent(intent: LibraryIntent.pick(track: track, range: false));
      await libraryIntent(intent: LibraryIntent.openDialog(tab: tab));
      await shown('selection-dialog');
      await tester.pumpAndSettle();
    }

    // A title typed and saved: the dialog closes, and the file holds it.
    await pick('flac-full.flac', DialogTab.edit);
    await tester.enterText(find.byKey(const ValueKey('field:title')), 'Edited in Flutter');
    await tester.tap(find.byKey(const ValueKey('dialog-save')));
    await shown('selection-dialog', gone: true);
    expect(find.byKey(const ValueKey('selection-dialog')), findsNothing, reason: 'saved, it closes');
    final edited = File('$folder/flac-full.flac').readAsBytesSync();
    expect(latin1.decode(edited).contains('TITLE=Edited in Flutter'), isTrue, reason: 'the file holds the title');

    // Renamed into a folder the pattern names.
    await pick('flac-full.flac', DialogTab.rename);
    await tester.tap(find.byKey(const ValueKey('direction:toName')));
    await tester.enterText(find.byKey(const ValueKey('field:rename-pattern')), 'Renamed/%filename% (flutter)');
    const renamed = 'Renamed/flac-full (flutter).flac';
    await until(() => find.text('Renamed/flac-full (flutter).flac').evaluate().isNotEmpty);
    await tester.tap(find.byKey(const ValueKey('dialog-rename')));
    await shown('selection-dialog', gone: true);
    expect(File('$folder/$renamed').existsSync(), isTrue, reason: 'renamed');
    expect(File('$folder/flac-full.flac').existsSync(), isFalse);

    // A playlist made of it, named in the playlist dialog.
    await libraryIntent(
      intent: LibraryIntent.openPlaylistDialog(mode: PlaylistMode.add, root: root, tracks: const [renamed], name: '', label: 'flac-full', sub: false),
    );
    await shown('playlist-dialog');
    await tester.enterText(find.byKey(const ValueKey('field:playlist-name')), 'Flutter');
    await tester.pump(const Duration(milliseconds: 300));
    await tester.tap(find.byKey(const ValueKey('playlist-submit')));
    await shown('playlist-dialog', gone: true);
    final list = File('$folder/Playlists/Flutter.m3u8');
    await until(list.existsSync);
    expect(list.readAsStringSync(), contains(renamed), reason: 'the playlist holds it');

    // Deleted: into the folder's quarantine.
    await pick(renamed, DialogTab.danger);
    await tester.tap(find.byKey(const ValueKey('dialog-delete')));
    await shown('selection-dialog', gone: true);
    expect(File('$folder/$renamed').existsSync(), isFalse, reason: 'gone from its place');
    final quarantined = Directory('$folder/.jackbird-trash')
        .listSync(recursive: true)
        .any((entry) => entry.path.endsWith(renamed));
    expect(quarantined, isTrue, reason: "in the folder's quarantine");

    // A file dropped from the system: the drop's dialog, then the song landed where its pattern says.
    final dropped = Directory.systemTemp.createTempSync('jackbird-drop-');
    File('$folder/mp3-odd-years.mp3').copySync('${dropped.path}/dropped.mp3');
    await libraryDrop(paths: [dropped.path]);
    await shown('drop-dialog');
    await until(() => find.byKey(const ValueKey('field:drop-pattern')).evaluate().isNotEmpty);
    await tester.enterText(find.byKey(const ValueKey('field:drop-pattern')), 'Dropped/%title%');
    await tester.pump(const Duration(milliseconds: 300));
    final anyway = find.byKey(const ValueKey('drop-anyway'));
    await tester.tap(anyway.evaluate().isNotEmpty ? anyway : find.byKey(const ValueKey('drop-add')));
    await shown('drop-report');
    expect(find.byKey(const ValueKey('drop-report')), findsOneWidget);
    final landed = Directory('$folder/Dropped').existsSync()
        ? Directory('$folder/Dropped').listSync().whereType<File>().toList()
        : <File>[];
    expect(landed, hasLength(1), reason: 'the song landed');
    expect(landed.single.lengthSync(), greaterThan(0));
    await tester.tap(find.byKey(const ValueKey('drop-close')));
    await shown('drop-dialog', gone: true);
    // Taken out again, so the second run finds the folder as it was counted (less the deleted one).
    landed.single.deleteSync();
    dropped.deleteSync(recursive: true);

    // The player's folder, opened as a tab of its own: in front, its one album in Details, played
    // from its first song.
    final playing = await openLibraryFolder(path: player);
    final playAlbum = find.byWidgetPredicate((widget) => '${widget.key}'.contains('play-album:'));
    await until(() => playAlbum.evaluate().length == 1 && find.text('3').evaluate().isNotEmpty);
    await tester.pumpAndSettle();
    expect(playAlbum, findsOneWidget, reason: "the folder's album");
    String song(String name) => '$playing:$name';
    await tester.tap(playAlbum);
    await until(() => now().playing && now().position >= 1);
    expect(now().key, song('1-silence.flac'));
    expect(now().codec, 'FLAC');
    expect(find.byKey(const ValueKey('display-clock')), findsOneWidget);

    // Skipped: the next one plays, and the last follows it by itself; at its end the music stops.
    await tester.tap(find.byKey(const ValueKey('next')));
    await until(() => now().key == song('3-short.mp3') && !now().playing);
    expect(now().key, song('3-short.mp3'), reason: 'the queue played through');
    expect(now().playing, isFalse, reason: 'it stops at the end');

    // Repeating this track, the first again from the queue's dialog, near its end: it plays again from its start.
    await tester.tap(find.byKey(const ValueKey('repeat')));
    await tester.tap(find.byKey(const ValueKey('repeat')));
    await tester.pump();
    expect(find.bySemanticsLabel('Repeat: this track'), findsOneWidget);
    await tester.tap(find.byKey(const ValueKey('queue-key')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const ValueKey('queue:0')));
    await tester.pump();
    Navigator.of(tester.element(find.byKey(const ValueKey('queue')))).pop();
    await until(() => now().key == song('1-silence.flac') && now().playing && now().position > 0);
    Future<void> seekTo(double fraction) async {
      // The display drawn with what the player says now (it asks a few times a second).
      await tester.pump(const Duration(milliseconds: 400));
      final meter = tester.getRect(find.byKey(const ValueKey('meter')));
      await tester.tapAt(meter.centerLeft.translate(meter.width * fraction, 0));
      await tester.pump();
    }

    await seekTo(.95);
    await until(() => now().position >= 18.5, seconds: 3);
    expect(now().position, greaterThanOrEqualTo(18.5), reason: 'moved near its end');
    await until(() => now().position < 3 && now().playing, seconds: 6);
    expect(now().key, song('1-silence.flac'), reason: 'repeated');
    expect(now().position, lessThan(3));

    // A second kept: the app is closed playing, past the middle.
    await seekTo(.5);
    await until(() => now().position >= 10.5, seconds: 3);
    await tester.pump(const Duration(milliseconds: 1500));
    await until(() {
      if (!playback.existsSync()) return false;
      final saved = jsonDecode(playback.readAsStringSync()) as Map;
      return (saved['position'] as num) >= 10.5;
    }, seconds: 3);
    final saved = jsonDecode(playback.readAsStringSync()) as Map;
    expect(saved['playing'], isTrue);
    expect(saved['index'], 0);
  });
}
