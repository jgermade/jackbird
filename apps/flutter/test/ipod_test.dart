// The iPod's tab (lib/library/ipod.dart, P7 step 7): its foot at the bottom of the library's pane,
// a key to its sheet in Details, and the eject key, over a model fed with patches; what the bridge
// says of the iPod (`ipod_shown`) given in place of it, and what the frame sends heard. Its words
// are the catalogues', said by the built library: run with its path in JACKBIRD_RUST_LIB; skipped
// without.

import 'dart:io';

import 'package:flutter/widgets.dart' show Size, ValueKey;
import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:jackbird/main.dart';
import 'package:jackbird/src/rust/api/ipod.dart' show IpodPart, IpodShown, IpodSpace;
import 'package:jackbird/src/rust/api/library.dart';
import 'package:jackbird/src/rust/api/library_wire.dart';
import 'package:jackbird/src/rust/frb_generated.dart';

import 'library_fixtures.dart';

/// An iPod nano that says what it is, its drive's space split by content.
const nano = IpodShown(
  drive: '/media/jo/NANO',
  model: 'nano7',
  songs: 1234,
  albums: 98,
  artists: 45,
  music: 5.2e9,
  space: IpodSpace(
    total: 15.8e9,
    used: 6.1e9,
    free: 9.7e9,
    parts: [
      IpodPart(kind: 'music', bytes: 5.2e9),
      IpodPart(kind: 'covers', bytes: 3e8),
      IpodPart(kind: 'other', bytes: 6e8),
    ],
  ),
  firmware: '1.1.2',
  serial: 'CCQK1234ABCD',
  modelNumber: 'MD480',
  writing: 'ipod.sheet.writable',
);

/// An iPod's tab in front, its songs read; its sheet shown when `row` is the iPod's.
List<LibraryPatch> ipodTab({String? row, bool rockbox = false}) => [
  LibraryPatch.roots(
    roots: [root('nano', active: true, ipod: true, rockbox: rockbox, row: row)],
  ),
  LibraryPatch.tracks(root: 'nano', reset: true, put: [song('a/1.mp3', 'First song', 1)], removed: const []),
  const LibraryPatch.shelf(ShelfPatch(root: 'nano', rows: rows)),
];

void main() {
  final lib = Platform.environment['JACKBIRD_RUST_LIB'];
  setUpAll(() async {
    if (lib != null) await RustLib.init(externalLibrary: ExternalLibrary.open(lib));
  });

  Future<Heard> draw(
    WidgetTester tester,
    Size size, {
    String? row,
    IpodShown? shown = nano,
    bool rockbox = false,
  }) async {
    tester.view.physicalSize = size;
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    final model = Heard()
      ..reachesIpods = true
      ..shownIpod = shown
      ..apply(ipodTab(row: row, rockbox: rockbox));
    await tester.pumpWidget(JackbirdApp(model: model, onOpen: () {}));
    await tester.pumpAndSettle();
    return model;
  }

  testWidgets("an iPod's foot: its name, how full it is and its songs, a key to its sheet", (tester) async {
    final model = await draw(tester, const Size(1280, 800));
    expect(find.byKey(const ValueKey('ipod-foot')), findsOneWidget);
    expect(find.text('NANO'), findsWidgets);
    expect(find.text('6.1 GB of 15.8 GB · 1234 tracks'), findsOneWidget);
    expect(model.askedIpod, 1, reason: 'asked once, not again while its songs stay as they are');
    await tester.tap(find.byKey(const ValueKey('ipod-foot-open')));
    expect(model.sent, [const LibraryIntent.currentRow(row: '@ipod')]);
    // More songs read: asked again.
    model.apply([
      LibraryPatch.tracks(root: 'nano', reset: false, put: [song('a/2.mp3', 'Second song', 1)], removed: const []),
    ]);
    await tester.pumpAndSettle();
    expect(model.askedIpod, 2);
  }, skip: lib == null);

  testWidgets("a foot without its drive's size says its music's; none on an ordinary tab", (tester) async {
    final model = await draw(
      tester,
      const Size(1280, 800),
      shown: const IpodShown(
        drive: '/media/jo/NANO',
        model: 'unknown',
        songs: 3,
        albums: 1,
        artists: 1,
        music: 1.5e7,
        writing: 'sources.ipodReadOnly',
      ),
    );
    expect(find.text('Music: 15 MB · 3 tracks'), findsOneWidget);
    model.apply([
      LibraryPatch.roots(roots: [root('a', active: true)]),
    ]);
    await tester.pumpAndSettle();
    expect(find.byKey(const ValueKey('ipod-foot')), findsNothing);
  }, skip: lib == null);

  testWidgets("an iPod's sheet: its model, its space and its legend, what it holds and says, back", (tester) async {
    final model = await draw(tester, const Size(1280, 800), row: '@ipod');
    expect(find.byKey(const ValueKey('ipod-sheet')), findsOneWidget);
    expect(find.text('IPOD NANO (7TH GENERATION)'), findsOneWidget);
    for (final said in [
      'Capacity',
      '15.8 GB',
      'Used',
      '6.1 GB',
      'Songs',
      '1,234',
      'Albums',
      '98',
      'Artists',
      '45',
      'Firmware',
      '1.1.2',
      'Serial number',
      'CCQK1234ABCD',
      'MD480',
      'Music',
      '5.2 GB',
      'Covers',
      '300 MB',
      'Other',
      'Free',
      '9.7 GB',
      'jackbird can send songs to this iPod.',
    ]) {
      expect(find.text(said), findsWidgets, reason: said);
    }
    expect(find.text('Rockbox'), findsNothing, reason: 'none on its drive');
    await tester.tap(find.byKey(const ValueKey('ipod-sheet-back')));
    expect(model.sent, [const LibraryIntent.currentRow()]);
  }, skip: lib == null);

  testWidgets('the sheet reads the iPod until it answers; Rockbox shown when installed', (tester) async {
    final model = await draw(tester, const Size(1280, 800), row: '@ipod', shown: null);
    expect(find.text('Reading the iPod…'), findsOneWidget);
    model.shownIpod = const IpodShown(
      drive: '/media/jo/IPOD',
      model: 'hash58',
      songs: 3,
      albums: 1,
      artists: 1,
      music: 1.5e7,
      rockbox: '',
      writing: 'sources.ipodReadOnly',
    );
    model.watchIpod('nano', again: true);
    await tester.pumpAndSettle();
    expect(find.text('Reading the iPod…'), findsNothing);
    expect(find.text('Rockbox'), findsOneWidget);
    expect(find.text('Installed'), findsOneWidget);
    expect(find.text('15 MB'), findsOneWidget, reason: "its music's size, the drive's unknown");
    expect(find.textContaining('jackbird can show this iPod but not send songs to it'), findsOneWidget);
  }, skip: lib == null);

  testWidgets('ejected from its foot or its sheet: said, and the iPods looked for again', (tester) async {
    final model = await draw(tester, const Size(1280, 800), row: '@ipod');
    await tester.tap(find.byKey(const ValueKey('ipod-eject')));
    await tester.pump();
    expect(model.ejected, ['nano']);
    expect(find.text('NANO is ejected: it can be unplugged.'), findsOneWidget);
    expect(model.lookedFor, 1);
    model.ejectRefused = 'the drive is busy';
    await tester.tap(find.byKey(const ValueKey('ipod-sheet-eject')));
    await tester.pump();
    expect(find.text('NANO could not be ejected: the drive is busy'), findsOneWidget);
    await tester.pumpAndSettle(const Duration(seconds: 4));
  }, skip: lib == null);

  testWidgets('on a phone: the foot under the levels shows the sheet in Details', (tester) async {
    final model = await draw(tester, const Size(400, 800));
    expect(find.byKey(const ValueKey('ipod-foot')), findsOneWidget);
    await tester.tap(find.byKey(const ValueKey('ipod-foot-open')));
    model.apply(ipodTab(row: '@ipod'));
    await tester.pumpAndSettle();
    expect(model.sent, [const LibraryIntent.currentRow(row: '@ipod')]);
    expect(find.byKey(const ValueKey('ipod-sheet')), findsOneWidget);
    expect(find.text('IPOD NANO (7TH GENERATION)'), findsOneWidget, reason: 'Details slid in');
  }, skip: lib == null);

  testWidgets("where Rockbox is on its drive, the foot's switch shows its other library", (tester) async {
    const withRockbox = IpodShown(
      drive: '/media/jo/IPOD',
      model: 'hash58',
      songs: 3,
      albums: 1,
      artists: 1,
      music: 1.5e7,
      rockbox: '3.15',
      writing: 'sources.ipodReadOnly',
    );
    final model = await draw(tester, const Size(1280, 800), shown: withRockbox);
    expect(find.byKey(const ValueKey('ipod-library')), findsOneWidget);
    expect(find.text('Apple'), findsOneWidget, reason: "its Apple library shown");
    // The pane is narrow: the switch and the eject key go under the key to the sheet.
    final key = tester.getRect(find.byKey(const ValueKey('ipod-foot-open')));
    expect(tester.getRect(find.byKey(const ValueKey('ipod-library'))).top, greaterThanOrEqualTo(key.bottom));
    expect(tester.getRect(find.byKey(const ValueKey('ipod-eject'))).top, greaterThanOrEqualTo(key.bottom));
    await tester.tap(find.byKey(const ValueKey('ipod-library')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const ValueKey('ipod-library:rockbox')));
    await tester.pumpAndSettle();
    expect(model.librariesShown, [('nano', true)]);
    // Its Rockbox library shown: Apple's chosen back; the one shown chosen again, nothing asked.
    model.apply(ipodTab(rockbox: true));
    await tester.pumpAndSettle();
    expect(find.text('Rockbox'), findsWidgets);
    await tester.tap(find.byKey(const ValueKey('ipod-library')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const ValueKey('ipod-library:rockbox')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const ValueKey('ipod-library')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const ValueKey('ipod-library:apple')));
    await tester.pumpAndSettle();
    expect(model.librariesShown, [('nano', true), ('nano', false)]);
  }, skip: lib == null);

  testWidgets('no switch where Rockbox is not on the drive; the foot on one line', (tester) async {
    await draw(tester, const Size(1280, 800));
    expect(find.byKey(const ValueKey('ipod-library')), findsNothing);
    final key = tester.getRect(find.byKey(const ValueKey('ipod-foot-open')));
    expect(tester.getRect(find.byKey(const ValueKey('ipod-eject'))).center.dy, closeTo(key.center.dy, 1));
  }, skip: lib == null);

  testWidgets('a computer that reaches no iPod has no eject key', (tester) async {
    tester.view.physicalSize = const Size(1280, 800);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    final model = Heard()
      ..shownIpod = nano
      ..apply(ipodTab(row: '@ipod'));
    await tester.pumpWidget(JackbirdApp(model: model, onOpen: () {}));
    await tester.pumpAndSettle();
    expect(find.byKey(const ValueKey('ipod-foot')), findsOneWidget);
    expect(find.byKey(const ValueKey('ipod-eject')), findsNothing);
    expect(find.byKey(const ValueKey('ipod-sheet-eject')), findsNothing);
  }, skip: lib == null);
}
