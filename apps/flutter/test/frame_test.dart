// The library's frame (lib/library/frame.dart, P6 step 1) over a model fed with patches, as the
// bridge gives them: no engine runs, and what the frame sends is heard. Its words are the
// catalogues', said by the built library: run with its path in JACKBIRD_RUST_LIB; skipped without.

import 'dart:io';

import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart';
import 'package:flutter/widgets.dart' show Size, ValueKey;
import 'package:flutter_test/flutter_test.dart';
import 'package:jackbird/engine/library.dart';
import 'package:jackbird/main.dart';
import 'package:jackbird/src/rust/api/library.dart';
import 'package:jackbird/src/rust/api/library_wire.dart';
import 'package:jackbird/src/rust/api/wire.dart' as wire;
import 'package:jackbird/src/rust/frb_generated.dart';

/// A model whose intents are heard instead of sent.
class Heard extends LibraryModel {
  final sent = <LibraryIntent>[];

  @override
  Future<void> send(LibraryIntent intent) async => sent.add(intent);
}

RootView root(String id, {bool active = false, bool loading = false, List<String> selected = const []}) => RootView(
  id: id,
  label: id.toUpperCase(),
  active: active,
  caps: const Caps(
    bulk: true,
    listed: false,
    readOnly: false,
    sums: true,
    ipod: false,
    ipodApple: false,
    allTracks: false,
    family: false,
    shared: false,
  ),
  loading: loading,
  loaded: 3,
  total: 9,
  view: LibraryView.files,
  expandedAlbums: const [],
  activeRowKey: 'a/1.mp3',
  selected: selected,
);

const rows = [
  TreeRow(key: 'a', kind: TreeRowKind.album, album: 'a', label: 'Album A', depth: 0, expanded: true),
  TreeRow(
    key: 'a/1.mp3',
    kind: TreeRowKind.track,
    album: 'a',
    label: 'First song',
    depth: 1,
    trackId: 'a/1.mp3',
    trackNumber: '1',
    artist: 'Someone',
    format: 'MP3',
  ),
];

void main() {
  final lib = Platform.environment['JACKBIRD_RUST_LIB'];
  setUpAll(() async {
    if (lib != null) await RustLib.init(externalLibrary: ExternalLibrary.open(lib));
  });

  /// The window's size, as MediaQuery reports it.
  void size(WidgetTester tester, Size size) {
    tester.view.physicalSize = size;
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
  }

  Future<Heard> draw(WidgetTester tester, {List<LibraryPatch> patches = const [], void Function()? onOpen}) async {
    final model = Heard()..apply(patches);
    size(tester, const Size(1280, 800));
    await tester.pumpWidget(JackbirdApp(model: model, onOpen: onOpen ?? () {}));
    return model;
  }

  testWidgets('with nothing open, it says what it is for and opens a folder', (tester) async {
    var opened = 0;
    await draw(tester, onOpen: () => opened++);
    expect(find.text('Open a music folder to browse its albums, review their metadata and edit covers without uploading your files anywhere.'), findsOneWidget);
    expect(find.byKey(const ValueKey('shelf-rows')), findsNothing);
    await tester.tap(find.byKey(const ValueKey('open-folder')).last);
    expect(opened, 1);
  }, skip: lib == null);

  testWidgets('the roots as tabs, the notice, the rows; what the person does is sent', (tester) async {
    final model = await draw(
      tester,
      patches: [
        LibraryPatch.roots(roots: [root('a', active: true, selected: const ['a/1.mp3']), root('b', loading: true)]),
        const LibraryPatch.shelf(ShelfPatch(root: 'a', rows: rows)),
        const LibraryPatch.notice(Notice(info: wire.Text(key: 'landing.open', params: {}, texts: {}))),
      ],
    );
    expect(find.text('A'), findsOneWidget);
    expect(find.text('B'), findsOneWidget);
    expect(find.text('3/9'), findsOneWidget, reason: 'a root being read shows how far');
    expect(find.text('Open folder'), findsOneWidget, reason: "the notice, in the catalogue's words");
    expect(find.text('Album A'), findsOneWidget);
    expect(find.text('First song'), findsOneWidget);
    expect(find.text('Someone'), findsOneWidget);

    await tester.tap(find.text('First song'));
    await tester.tap(find.text('Album A'));
    await tester.tap(find.text('B'));
    await tester.pump();
    expect(model.sent, [
      const LibraryIntent.currentRow(row: 'a/1.mp3'),
      const LibraryIntent.pick(track: 'a/1.mp3', range: false),
      const LibraryIntent.currentRow(row: 'a'),
      const LibraryIntent.toggleFolder(folder: 'a'),
      const LibraryIntent.selectRoot(root: 'b'),
    ]);
  }, skip: lib == null);

  testWidgets('on a phone, the tabs are one with a drop-down', (tester) async {
    final model = Heard()
      ..apply([
        LibraryPatch.roots(roots: [root('a', active: true), root('b')]),
        const LibraryPatch.shelf(ShelfPatch(root: 'a', rows: rows)),
      ]);
    size(tester, const Size(400, 800));
    await tester.pumpWidget(JackbirdApp(model: model, onOpen: () {}));
    expect(find.text('First song'), findsOneWidget);
    await tester.tap(find.text('A'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('B').last);
    await tester.pumpAndSettle();
    expect(model.sent, [const LibraryIntent.selectRoot(root: 'b')]);
  }, skip: lib == null);
}
