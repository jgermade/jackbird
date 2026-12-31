// The iPod dialog (lib/library/ipod_dialog.dart, P7 step 7d): songs of a folder sent to an iPod,
// and taken off one, asked from the menu's acts, over a model fed with patches; what the bridge
// works out and does (`ipod_send_plan`, `send_to_ipod`, `remove_from_ipod`) given in place of it.
// Its words are the catalogues', said by the built library: run with its path in
// JACKBIRD_RUST_LIB; skipped without.

import 'dart:io';

import 'package:flutter/widgets.dart' show Size, ValueKey;
import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:jackbird/main.dart';
import 'package:jackbird/src/rust/api/ipod.dart';
import 'package:jackbird/src/rust/api/library.dart';
import 'package:jackbird/src/rust/api/library_wire.dart';
import 'package:jackbird/src/rust/api/wire.dart' as wire;
import 'package:jackbird/src/rust/frb_generated.dart';

import 'library_fixtures.dart';

/// An iPod plugged in, its library the one songs go to.
IpodFound plugged(String path, String name, {String sendsTo = 'apple'}) => IpodFound(
  path: path,
  name: name,
  writable: sendsTo == 'apple',
  needsSysinfo: false,
  rockbox: sendsTo == 'rockbox',
  sendsTo: sendsTo,
);

IpodSong sending(
  String track,
  String title, {
  bool duplicate = false,
  bool compilation = false,
  String place = '',
  bool refused = false,
}) => IpodSong(
  track: track,
  path: track,
  title: title,
  duplicate: duplicate,
  compilation: compilation,
  place: place,
  refused: refused,
);

/// A send to Apple's library: three songs, the second one it seems to have, one track left out.
final applePlan = IpodSendPlan(
  rockbox: false,
  songs: [
    sending('a/1.mp3', 'First song'),
    sending('a/2.mp3', 'Second song', duplicate: true),
    sending('a/3.mp3', 'Third song'),
  ],
  skipped: 1,
);

/// The same to Rockbox's library, where its layout puts them (none, its root refused).
IpodSendPlan rockboxPlan(IpodLayout layout) {
  final refused = layout.root.startsWith('iPod_Control');
  String place(String path) => refused ? '' : '${layout.root.replaceAll('%format%', 'mp3')}/Someone - Album A/$path';
  return IpodSendPlan(
    rockbox: true,
    songs: [
      sending('a/1.mp3', 'First song', place: place('01 - First song.mp3'), refused: refused),
      sending('a/2.mp3', 'Second song', place: place('02 - Second song.mp3'), refused: refused, compilation: true),
    ],
    skipped: 0,
  );
}

/// A folder's tab in front, its songs read.
List<LibraryPatch> folderTab() => [
  LibraryPatch.roots(roots: [root('a', active: true)]),
  LibraryPatch.tracks(
    root: 'a',
    reset: true,
    put: [song('a/1.mp3', 'First song', 1), song('a/2.mp3', 'Second song', 1), song('a/3.mp3', 'Third song', 1)],
    removed: const [],
  ),
  const LibraryPatch.shelf(ShelfPatch(root: 'a', rows: rows)),
];

const _nothing = wire.Text(key: 'common.none', params: {}, texts: {});

void main() {
  final lib = Platform.environment['JACKBIRD_RUST_LIB'];
  setUpAll(() async {
    if (lib != null) await RustLib.init(externalLibrary: ExternalLibrary.open(lib));
  });

  Future<Heard> draw(WidgetTester tester, {List<IpodFound>? ipods, List<LibraryPatch>? patches}) async {
    tester.view.physicalSize = const Size(1280, 800);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    final model = Heard()
      ..reachesIpods = true
      ..plugged = ipods ?? [plugged('/media/jo/NANO', 'NANO')]
      ..planned = ((target, layout) => target == '/media/jo/IPOD' ? rockboxPlan(layout) : applePlan)
      ..apply(patches ?? folderTab());
    await tester.pumpWidget(JackbirdApp(model: model, onOpen: () {}));
    await tester.pumpAndSettle();
    return model;
  }

  Future<void> ask(WidgetTester tester, Heard model, MenuAct act) async {
    model.onMenuAct!(act);
    await tester.pumpAndSettle();
  }

  testWidgets("the menu offers to send to an iPod where one takes songs and the tab is a folder's", (tester) async {
    final model = await draw(tester);
    Future<bool> offered() async {
      model.sent.clear();
      final opened = model.openMenu(const MenuFor.row(key: 'a/1.mp3'));
      await tester.pump(const Duration(seconds: 3));
      await opened;
      final asked = model.sent.single as LibraryIntent_OpenMenu;
      return asked.facts.sendToIpod;
    }

    expect(await offered(), isFalse, reason: 'no iPod looked for yet');
    await model.lookForIpods();
    expect(await offered(), isTrue);
    model.sendsFrom = false;
    expect(await offered(), isFalse, reason: "an iPod's tab, a server's");
    model
      ..sendsFrom = true
      ..plugged = [plugged('/media/jo/OLD', 'OLD', sendsTo: '')];
    await model.lookForIpods();
    expect(await offered(), isFalse, reason: 'none that jackbird can write');
  }, skip: lib == null);

  testWidgets("sent to Apple's library: the Mac's warning, the duplicates left out unless kept, said", (tester) async {
    final model = await draw(tester);
    await ask(tester, model, const MenuAct.sendToIpod(root: 'a', tracks: ['a/1.mp3', 'a/2.mp3', 'a/3.mp3']));
    expect(find.byKey(const ValueKey('ipod-send-dialog')), findsOneWidget);
    expect(model.lookedFor, 1, reason: 'the iPods looked for first');
    expect(find.text('Send 3 songs to the iPod'), findsOneWidget);
    expect(find.byKey(const ValueKey('ipod-mac-warning')), findsOneWidget);
    expect(find.text('TO'), findsNothing, reason: 'one iPod: nothing to choose');
    expect(find.text('1 song looks like one the iPod has already:'), findsOneWidget);
    expect(find.text('• Second song'), findsOneWidget);
    expect(
      find.text('1 track is not an MP3 or AAC and stays out: only MP3 and AAC go to an iPod for now.'),
      findsOneWidget,
    );
    expect(find.byKey(const ValueKey('field:rockbox-root')), findsNothing);
    model.ipodSentAs = const IpodSent(count: 2, covers: 1, rockbox: false);
    await tester.tap(find.byKey(const ValueKey('ipod-send')));
    await tester.pumpAndSettle();
    expect(model.sentToIpod.single.$1, ['a/1.mp3', 'a/3.mp3']);
    expect(model.sentToIpod.single.$2, '/media/jo/NANO');
    expect(find.byKey(const ValueKey('ipod-send-dialog')), findsNothing);
    expect(find.text('2 songs sent to the iPod (1 with their cover).'), findsOneWidget);
    await tester.pumpAndSettle(const Duration(seconds: 4));
  }, skip: lib == null);

  testWidgets('the duplicates kept go too; a refusal is said in the dialog, which stays', (tester) async {
    final model = await draw(tester);
    await ask(tester, model, const MenuAct.sendToIpod(root: 'a', tracks: ['a/1.mp3', 'a/2.mp3', 'a/3.mp3']));
    await tester.tap(find.byKey(const ValueKey('ipod-keep-duplicates')));
    await tester.pump();
    model.sendRefused = 'the iPod is full';
    await tester.tap(find.byKey(const ValueKey('ipod-send')));
    await tester.pumpAndSettle();
    expect(find.byKey(const ValueKey('ipod-problem')), findsOneWidget);
    expect(find.text('the iPod is full'), findsOneWidget);
    model.sendRefused = null;
    await tester.tap(find.byKey(const ValueKey('ipod-send')));
    await tester.pumpAndSettle();
    expect(model.sentToIpod.single.$1, ['a/1.mp3', 'a/2.mp3', 'a/3.mp3']);
    await tester.pumpAndSettle(const Duration(seconds: 4));
  }, skip: lib == null);

  testWidgets("to Rockbox's library: its layout, where each goes, a root refused; the iPod chosen", (tester) async {
    final model = await draw(
      tester,
      ipods: [
        plugged('/media/jo/NANO', 'NANO'),
        plugged('/media/jo/IPOD', 'IPOD', sendsTo: 'rockbox'),
      ],
    );
    await ask(tester, model, const MenuAct.sendToIpod(root: 'a', tracks: ['a/1.mp3', 'a/2.mp3']));
    expect(find.text('TO'), findsOneWidget);
    await tester.tap(find.byKey(const ValueKey('ipod-target:/media/jo/IPOD')));
    await tester.pumpAndSettle();
    expect(model.plansAsked.last.$1, '/media/jo/IPOD');
    expect(find.byKey(const ValueKey('ipod-mac-warning')), findsNothing);
    expect(find.textContaining('To Rockbox’s library'), findsOneWidget);
    expect(find.text('Send 2 songs to the iPod'), findsOneWidget);
    expect(find.text('Music/mp3/Someone - Album A/01 - First song.mp3'), findsOneWidget);
    expect(find.byKey(const ValueKey('field:rockbox-compilation-root')), findsOneWidget, reason: 'a compilation sent');
    // A root folder none of Rockbox's: said, and nothing sent.
    await tester.enterText(find.byKey(const ValueKey('field:rockbox-root')), 'iPod_Control');
    await tester.pumpAndSettle();
    expect(model.plansAsked.last.$2.root, 'iPod_Control');
    expect(find.byKey(const ValueKey('ipod-root-refused')), findsOneWidget);
    await tester.tap(find.byKey(const ValueKey('ipod-send')));
    await tester.pumpAndSettle();
    expect(model.sentToIpod, isEmpty);
    await tester.enterText(find.byKey(const ValueKey('field:rockbox-root')), 'Music');
    await tester.pumpAndSettle();
    expect(find.byKey(const ValueKey('ipod-root-refused')), findsNothing);
    model.ipodSentAs = const IpodSent(count: 2, covers: 0, rockbox: true);
    await tester.tap(find.byKey(const ValueKey('ipod-send')));
    await tester.pumpAndSettle();
    expect(model.sentToIpod.single.$1, ['a/1.mp3', 'a/2.mp3']);
    expect(model.sentToIpod.single.$2, '/media/jo/IPOD');
    expect(find.text('2 songs copied into Rockbox’s library.'), findsOneWidget);
    await tester.pumpAndSettle(const Duration(seconds: 4));
  }, skip: lib == null);

  testWidgets('no iPod that takes songs: nothing opens', (tester) async {
    final model = await draw(tester, ipods: [plugged('/media/jo/OLD', 'OLD', sendsTo: '')]);
    await ask(tester, model, const MenuAct.sendToIpod(root: 'a', tracks: ['a/1.mp3']));
    expect(find.byKey(const ValueKey('ipod-send-dialog')), findsNothing);
  }, skip: lib == null);

  testWidgets("taken off an iPod: asked first by the song's title, said once done", (tester) async {
    final model = await draw(
      tester,
      patches: [
        LibraryPatch.roots(roots: [root('nano', active: true, ipod: true)]),
        LibraryPatch.tracks(
          root: 'nano',
          reset: true,
          put: [song('a/1.mp3', 'First song', 1), song('a/2.mp3', 'Second song', 1)],
          removed: const [],
        ),
        const LibraryPatch.shelf(ShelfPatch(root: 'nano', rows: rows)),
      ],
    );
    await ask(tester, model, const MenuAct.removeFromIpod(root: 'nano', tracks: ['a/1.mp3']));
    expect(find.text('Take “First song” off the iPod?'), findsOneWidget);
    expect(find.textContaining('your folders keep theirs'), findsOneWidget);
    model.removeRefused = 'the database is locked';
    await tester.tap(find.byKey(const ValueKey('ipod-remove')));
    await tester.pumpAndSettle();
    expect(find.text('the database is locked'), findsOneWidget);
    model.removeRefused = null;
    await tester.tap(find.byKey(const ValueKey('ipod-remove')));
    await tester.pumpAndSettle();
    expect(model.removedFromIpod.single.$1, 'nano');
    expect(model.removedFromIpod.single.$2, ['a/1.mp3']);
    expect(find.byKey(const ValueKey('ipod-remove-dialog')), findsNothing);
    expect(find.text('1 song taken off the iPod.'), findsOneWidget);
    await tester.pumpAndSettle(const Duration(seconds: 4));
    // Two: counted.
    await ask(tester, model, const MenuAct.removeFromIpod(root: 'nano', tracks: ['a/1.mp3', 'a/2.mp3']));
    expect(find.text('Take “2 tracks” off the iPod?'), findsOneWidget);
    await tester.tap(find.byKey(const ValueKey('ipod-remove-cancel')));
    await tester.pumpAndSettle();
    expect(model.removedFromIpod, hasLength(1));
  }, skip: lib == null);

  testWidgets('"Copy to…" lists the iPods plugged in, and the one chosen is sent the songs', (tester) async {
    final model = await draw(tester, ipods: [plugged('/media/jo/NANO', 'NANO'), plugged('/media/jo/OTHER', 'OTHER')]);
    await model.lookForIpods();
    model.apply([
      LibraryPatch.copy(
        CopyView(
          open: true,
          label: _nothing,
          tabs: const [
            CopyTab(id: 'b', label: 'B', kind: TargetKind.folder),
            CopyTab(id: 'nano', label: 'NANO', kind: TargetKind.ipod),
          ],
        ),
      ),
    ]);
    await tester.pumpAndSettle();
    expect(find.byKey(const ValueKey('copy-to:b')), findsOneWidget);
    expect(find.byKey(const ValueKey('copy-to:nano')), findsNothing, reason: 'its tab is the iPod below');
    expect(find.byKey(const ValueKey('copy-to:ipod:/media/jo/NANO')), findsOneWidget);
    await tester.tap(find.byKey(const ValueKey('copy-to:ipod:/media/jo/OTHER')));
    expect(model.sent.whereType<LibraryIntent_CopyTo>().single.root, 'ipod:/media/jo/OTHER');
    // The engine closes it and hands the songs back.
    model.apply([LibraryPatch.copy(CopyView(open: false, label: _nothing, tabs: const []))]);
    await tester.pumpAndSettle();
    await ask(tester, model, const MenuAct.sendToIpod(root: 'a', tracks: ['a/1.mp3']));
    expect(find.text('TO'), findsNothing, reason: 'the one chosen alone');
    await tester.tap(find.byKey(const ValueKey('ipod-send')));
    await tester.pumpAndSettle();
    expect(model.sentToIpod.single.$2, '/media/jo/OTHER');
  }, skip: lib == null);

  testWidgets("copying asked: the iPods looked for, so an iPod's tab can be offered", (tester) async {
    final model = await draw(tester);
    await ask(tester, model, const MenuAct.copyAsked());
    expect(model.lookedFor, 1);
  }, skip: lib == null);
}
