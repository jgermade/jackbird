// The library's frame (lib/library/frame.dart, P6 step 1) over a model fed with patches, as the
// bridge gives them: no engine runs, and what the frame sends is heard. Its words are the
// catalogues', said by the built library: run with its path in JACKBIRD_RUST_LIB; skipped without.

import 'dart:io';

import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart';
import 'package:flutter/widgets.dart' show Image, Offset, Size, ValueKey;
import 'package:jackbird/deck/key.dart' show DeckKey;
import 'package:material_ui/material_ui.dart' show EditableText, TextField;
import 'package:flutter_test/flutter_test.dart';
import 'package:jackbird/deck/list_row.dart' show ListRow, SelectBox;
import 'package:jackbird/main.dart';
import 'package:jackbird/src/rust/api/library.dart';
import 'package:jackbird/src/rust/api/library_wire.dart' hide TextField;
import 'package:jackbird/src/rust/api/wire.dart' as wire;
import 'package:jackbird/src/rust/frb_generated.dart';

import 'library_fixtures.dart';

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

  testWidgets('with nothing open, the welcome: a folder of this device chosen, or a server', (tester) async {
    var opened = 0;
    await draw(tester, onOpen: () => opened++);
    expect(find.text('Where is your music? A folder of this device, or a jackbird server.'), findsOneWidget);
    expect(find.byKey(const ValueKey('shelf-rows')), findsNothing);
    // No "Open" key over nothing: the welcome is "Open".
    expect(find.byKey(const ValueKey('open-sources')), findsNothing);
    await tester.tap(find.byKey(const ValueKey('open-folder')));
    expect(opened, 1);
    await tester.tap(find.text('Server'));
    await tester.pump();
    expect(find.byKey(const ValueKey('field:server-address')), findsOneWidget);
    expect(find.byKey(const ValueKey('open-folder')), findsNothing);
  }, skip: lib == null);

  testWidgets("a phone's keyboard: the frame laid out over what it leaves, the field in focus in view", (tester) async {
    final model = Heard();
    size(tester, const Size(400, 800));
    await tester.pumpWidget(JackbirdApp(model: model, onOpen: () {}));
    await tester.tap(find.text('Server'));
    await tester.pumpAndSettle();
    final field = find.byKey(const ValueKey('field:server-email'));
    await tester.tap(find.descendant(of: field, matching: find.byType(EditableText)));
    await tester.pumpAndSettle();
    // The keyboard comes up, half the window tall.
    tester.view.viewInsets = const FakeViewPadding(bottom: 400);
    addTearDown(tester.view.resetViewInsets);
    await tester.pumpAndSettle();
    expect(tester.getRect(field).bottom, lessThanOrEqualTo(400));
    expect(tester.getRect(field).top, greaterThanOrEqualTo(0));
  }, skip: lib == null);

  testWidgets('the roots as tabs, the notice, the tree; what the person does is sent', (tester) async {
    final model = await draw(
      tester,
      patches: [
        LibraryPatch.roots(
          roots: [
            root('a', active: true, selected: const ['a/1.mp3']),
            root('b', loading: true),
          ],
        ),
        const LibraryPatch.shelf(ShelfPatch(root: 'a', rows: rows)),
        const LibraryPatch.notice(
          Notice(
            info: wire.Text(key: 'landing.open', params: {}, texts: {}),
          ),
        ),
      ],
    );
    expect(find.text('A'), findsOneWidget);
    expect(find.text('B'), findsOneWidget);
    expect(find.text('3/9'), findsOneWidget, reason: 'a root being read shows how far');
    expect(find.text('Open folder'), findsOneWidget, reason: "the notice, in the catalogue's words");
    expect(find.text('Album A'), findsOneWidget);
    expect(find.text('First song'), findsOneWidget);
    expect(find.text('Someone'), findsOneWidget);
    expect(
      find.text('Select an album or a track'),
      findsOneWidget,
      reason: 'nothing in scope: Details says what it is for',
    );

    await tester.tap(find.text('First song'));
    await tester.tap(find.text('Album A'));
    await tester.tap(find.text('B'));
    await tester.pump();
    expect(model.sent, [
      const LibraryIntent.followRow(row: 'a/1.mp3'),
      const LibraryIntent.currentRow(row: 'a'),
      const LibraryIntent.toggleFolder(folder: 'a'),
      const LibraryIntent.selectRoot(root: 'b'),
    ]);
  }, skip: lib == null);

  testWidgets("the tree's pictures: a track's cover under its box, the room kept where one has none", (tester) async {
    // A pixel, as a data URL.
    const pixel =
        'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNkYAAAAAYAAjCB0C8AAAAASUVORK5CYII=';
    List<LibraryPatch> patches({List<String> selected = const []}) => [
      LibraryPatch.roots(roots: [root('a', active: true, view: LibraryView.albums, selected: selected)]),
      LibraryPatch.tracks(root: 'a', reset: true, put: [song('a/2.mp3', 'Second song', 1)], removed: const []),
      const LibraryPatch.shelf(
        ShelfPatch(
          root: 'a',
          rows: [
            TreeRow(key: '@all', kind: TreeRowKind.album, album: '@all', label: 'All songs', depth: 0, expanded: true, allSongs: true),
            TreeRow(
              key: 'a/2.mp3',
              kind: TreeRowKind.track,
              album: '@all',
              label: 'Second song',
              depth: 1,
              trackId: 'a/2.mp3',
              artist: 'Someone',
              format: 'MP3',
              cover: pixel,
              framed: true,
            ),
            TreeRow(
              key: '@album:b',
              kind: TreeRowKind.album,
              album: '@album:b',
              label: 'Album B',
              depth: 0,
              expanded: false,
              framed: true,
              inView: LibraryView.albums,
            ),
          ],
        ),
      ),
    ];
    final model = await draw(tester, patches: patches());
    await tester.pump();
    Finder inRow(String key, Type type) => find.descendant(of: find.byKey(ValueKey('row:$key')), matching: find.byType(type));
    expect(inRow('a/2.mp3', Image), findsOneWidget, reason: "the track's own cover in its glyph's place");
    expect(inRow('a/2.mp3', SelectBox), findsNothing, reason: 'on a pointer, its box only once pointed at or chosen');
    expect(inRow('@album:b', Image), findsNothing, reason: 'none: its frame alone');
    // Chosen: the box over the cover, and its press picks it.
    model.apply(patches(selected: const ['a/2.mp3']));
    await tester.pump();
    expect(inRow('a/2.mp3', Image), findsOneWidget);
    expect(inRow('a/2.mp3', SelectBox), findsOneWidget);
    await tester.tap(inRow('a/2.mp3', SelectBox));
    expect(model.sent.whereType<LibraryIntent_Pick>().single.track, 'a/2.mp3');
  }, skip: lib == null);

  testWidgets("the views as keys in the head: those shown in Preferences, the one in use down", (tester) async {
    final model = await draw(
      tester,
      patches: [
        LibraryPatch.roots(roots: [root('a', active: true, view: LibraryView.albums)]),
        const LibraryPatch.shelf(ShelfPatch(root: 'a', rows: rows)),
      ],
    );
    DeckKey key(String view) => tester.widget<DeckKey>(find.byKey(ValueKey('head-view:$view')));
    // Before the preferences come, all but Artists, as the engine's default.
    expect(find.byKey(const ValueKey('head-view:artists')), findsNothing);
    expect(key('albums').pressed, isTrue);
    expect(key('files').pressed, isFalse);
    await tester.tap(find.byKey(const ValueKey('head-view:albumsByArtist')));
    expect(model.sent, [const LibraryIntent.setView(view: LibraryView.albumsByArtist)]);
    // Files and Albums shown: the others go.
    model.sent.clear();
    model.apply([LibraryPatch.preferences(preferences: preferences(), saved: '{}')]);
    await tester.pump();
    expect(find.byKey(const ValueKey('head-view:albumsByArtist')), findsNothing);
    expect(find.byKey(const ValueKey('head-view:files')), findsOneWidget);
    // No view set: only the engine told its words, in the language the preferences hold.
    expect(model.sent, [isA<LibraryIntent_Settings>()]);
    model.sent.clear();
    // The view in use hidden: the root goes to the first one shown.
    model.apply([
      LibraryPatch.roots(roots: [root('a', active: true, view: LibraryView.compilations)]),
    ]);
    await tester.pump();
    await tester.pump();
    expect(model.sent, [const LibraryIntent.setView(view: LibraryView.files)]);
  }, skip: lib == null);

  testWidgets("Details: the scope's breadcrumb, its albums and their songs, played", (tester) async {
    final model = await draw(
      tester,
      patches: [
        LibraryPatch.roots(
          roots: [
            root('a', active: true, selected: const ['a/2.mp3']),
          ],
        ),
        LibraryPatch.tracks(
          root: 'a',
          reset: true,
          put: [song('a/1.mp3', 'First song', 1), song('a/2.mp3', 'Second song', 2)],
          removed: const [],
        ),
        const LibraryPatch.shelf(
          ShelfPatch(
            root: 'a',
            rows: rows,
            scope: ScopeView(label: 'Album A', trackIds: ['a/1.mp3', 'a/2.mp3'], ordered: false, whole: false),
            crumbs: [
              Crumb(label: 'Files'),
              Crumb(key: 'a', label: 'Album A'),
            ],
            albums: [
              AlbumView(
                key: 'someone|album a',
                title: 'Album A',
                artist: 'Someone',
                year: '2001',
                genre: 'Rock',
                discs: [
                  DiscView(number: 1, trackIds: ['a/1.mp3']),
                  DiscView(number: 2, trackIds: ['a/2.mp3']),
                ],
              ),
            ],
          ),
        ),
      ],
    );
    expect(find.text('Someone · 2001 · Rock'), findsOneWidget);
    expect(find.text('2 tracks'), findsOneWidget, reason: "the catalogue's counted words");
    expect(find.text('CD 2'), findsOneWidget, reason: 'two discs, each headed');
    expect(find.text('Second song'), findsOneWidget);
    expect(find.text('3:25'), findsNWidgets(2), reason: 'their lengths');

    await tester.tap(find.descendant(of: find.byKey(const ValueKey('crumbs')), matching: find.text('Files')));
    await tester.tap(find.text('Second song'));
    await tester.tap(find.byKey(const ValueKey('play-album:someone|album a')));
    await tester.pump();
    expect(model.sent, [
      const LibraryIntent.currentRow(),
      const LibraryIntent.play(track: 'a/2.mp3', how: How.play),
      const LibraryIntent.playTracks(
        root: 'a',
        tracks: ['a/1.mp3', 'a/2.mp3'],
        at: 0,
        label: 'Album A',
        toggle: false,
        shuffle: false,
      ),
    ]);
  }, skip: lib == null);

  testWidgets("the Playlists view's cards: each list's songs, one not in the library muted", (tester) async {
    await draw(
      tester,
      patches: [
        LibraryPatch.roots(roots: [root('a', active: true, view: LibraryView.playlists)]),
        const LibraryPatch.shelf(
          ShelfPatch(
            root: 'a',
            rows: [],
            lists: [
              ListCard(
                key: 'p',
                name: 'Road',
                kind: ListKind.playlist,
                trackIds: ['a/1.mp3'],
                durationMs: 125000,
                entries: [
                  ListEntry(
                    key: 'p:0',
                    index: 0,
                    trackId: 'a/1.mp3',
                    title: 'First song',
                    sub: 'Someone',
                    missing: false,
                  ),
                  ListEntry(key: 'p:1', index: 1, title: 'Lost song', sub: '', missing: true),
                ],
              ),
            ],
          ),
        ),
      ],
    );
    expect(find.text('Road'), findsOneWidget);
    expect(find.text('1 track · 2:05'), findsOneWidget);
    expect(find.text('Not in the library'), findsOneWidget);
  }, skip: lib == null);

  testWidgets("a playlist's entries moved by their grip and taken out; the list exported", (tester) async {
    final model = await draw(
      tester,
      patches: [
        LibraryPatch.roots(roots: [root('a', active: true, view: LibraryView.playlists)]),
        const LibraryPatch.shelf(
          ShelfPatch(
            root: 'a',
            rows: [],
            lists: [
              ListCard(
                key: 'p',
                name: 'Road',
                kind: ListKind.playlist,
                path: 'Road.m3u8',
                trackIds: ['a/1.mp3', 'a/2.mp3'],
                durationMs: 0,
                entries: [
                  ListEntry(key: 'p:0', index: 0, trackId: 'a/1.mp3', title: 'First song', sub: '', missing: false),
                  ListEntry(key: 'p:1', index: 1, trackId: 'a/2.mp3', title: 'Second song', sub: '', missing: false),
                ],
              ),
            ],
          ),
        ),
      ],
    );
    final exported = <(String, String)>[];
    model.onExport = (name, text) => exported.add((name, text));
    model.sent.clear();
    final from = tester.getCenter(find.byKey(const ValueKey('entry-grip:p:1')));
    final to = tester.getCenter(find.byKey(const ValueKey('entry:p:0')));
    await tester.timedDragFrom(from, to - from, const Duration(milliseconds: 400));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const ValueKey('entry-out:p:0')));
    await tester.tap(find.byKey(const ValueKey('export:p')));
    await tester.pump();
    expect(model.sent, [
      const LibraryIntent.movePlaylistEntry(root: 'a', path: 'Road.m3u8', from: 1, to: 0),
      const LibraryIntent.removePlaylistEntry(root: 'a', path: 'Road.m3u8', index: 0),
      const LibraryIntent.exportList(root: 'a', name: 'Road', tracks: ['a/1.mp3', 'a/2.mp3']),
    ]);
    // The engine's file, handed to the app to save.
    model.apply([const LibraryPatch.export_(name: 'Road.m3u8', text: '#EXTM3U\n')]);
    expect(exported, [('Road.m3u8', '#EXTM3U\n')]);
  }, skip: lib == null);

  /// What the search finds for "so": an artist and a song.
  const found = LibraryPatch.search(
    SearchView(
      query: 'so',
      artists: [
        SearchGroup(key: 'someone', kind: GroupKind.artist, title: 'Someone', sub: '', trackId: 'a/1.mp3', count: 2),
      ],
      albums: [],
      results: [
        SearchResult(
          id: 'a/1.mp3',
          title: 'First song',
          artist: 'Someone',
          album: 'Album A',
          duration: '1:40',
          codec: 'MP3',
        ),
      ],
      total: 1,
      suggestions: [],
      canSave: false,
    ),
  );

  testWidgets("the search's dialog: a choice goes to it and closes it, its query kept", (tester) async {
    final model = await draw(
      tester,
      patches: [
        LibraryPatch.roots(roots: [root('a', active: true)]),
        const LibraryPatch.shelf(ShelfPatch(root: 'a', rows: rows)),
        found,
      ],
    );
    // Not in Details: behind its key.
    expect(find.byKey(const ValueKey('found')), findsNothing);
    await tester.tap(find.byKey(const ValueKey('search-key')));
    await tester.pumpAndSettle();
    expect(find.byKey(const ValueKey('search-dialog')), findsOneWidget);
    expect(tester.widget<DeckKey>(find.byKey(const ValueKey('search-key'))).pressed, isTrue);
    expect(find.text('ARTISTS'), findsOneWidget);
    expect(find.text('Someone - Album A'), findsOneWidget);
    await tester.tap(find.byKey(const ValueKey('found:song:a/1.mp3')));
    await tester.pumpAndSettle();
    expect(find.byKey(const ValueKey('search-dialog')), findsNothing);
    expect(tester.widget<DeckKey>(find.byKey(const ValueKey('search-key'))).pressed, isFalse);
    // Open again: its query kept, a group chosen.
    await tester.tap(find.byKey(const ValueKey('search-key')));
    await tester.pumpAndSettle();
    expect(tester.widget<TextField>(find.byKey(const ValueKey('search'))).controller!.text, 'so');
    await tester.tap(find.byKey(const ValueKey('found:artist:someone')));
    await tester.pumpAndSettle();
    // Typed: the engine asked.
    await tester.tap(find.byKey(const ValueKey('search-key')));
    await tester.pumpAndSettle();
    await tester.enterText(find.byKey(const ValueKey('search')), 'som');
    expect(model.sent, [
      const LibraryIntent.showTrack(root: 'a', track: 'a/1.mp3', details: true),
      const LibraryIntent.goToGroup(track: 'a/1.mp3', group: Group.artist),
      const LibraryIntent.search(query: 'som'),
    ]);
  }, skip: lib == null);

  testWidgets("on a phone the search over the panes: a choice closes it and brings Details", (tester) async {
    final model = Heard()
      ..apply([
        LibraryPatch.roots(roots: [root('a', active: true)]),
        const LibraryPatch.shelf(ShelfPatch(root: 'a', rows: rows)),
        found,
      ]);
    size(tester, const Size(400, 800));
    await tester.pumpWidget(JackbirdApp(model: model, onOpen: () {}));
    await tester.tap(find.byKey(const ValueKey('search-key')));
    await tester.pumpAndSettle();
    expect(find.byKey(const ValueKey('search-layer')), findsOneWidget);
    expect(find.byKey(const ValueKey('search-dialog')), findsNothing);
    // Its key closes it.
    await tester.tap(find.byKey(const ValueKey('search-key')));
    await tester.pumpAndSettle();
    expect(find.byKey(const ValueKey('search-layer')), findsNothing);
    await tester.tap(find.byKey(const ValueKey('search-key')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const ValueKey('found:song:a/1.mp3')));
    await tester.pumpAndSettle();
    expect(find.byKey(const ValueKey('search-layer')), findsNothing);
    expect(model.sent, [const LibraryIntent.showTrack(root: 'a', track: 'a/1.mp3', details: true)]);
    expect(find.text('Select an album or a track'), findsOneWidget, reason: 'Details slid in');
  }, skip: lib == null);

  testWidgets("songs chosen: the selection's key, its dialog on Edit, its × clearing them", (tester) async {
    final model = await draw(
      tester,
      patches: [
        LibraryPatch.roots(roots: [root('a', active: true)]),
        const LibraryPatch.shelf(ShelfPatch(root: 'a', rows: rows)),
      ],
    );
    expect(find.byKey(const ValueKey('selection-key')), findsNothing);
    model.apply([
      LibraryPatch.roots(
        roots: [
          root('a', active: true, selected: const ['a/1.mp3', 'a/2.mp3']),
        ],
      ),
    ]);
    await tester.pump();
    expect(find.text('2 TRACKS SELECTED'), findsOneWidget);
    await tester.tap(find.byKey(const ValueKey('selection-key')));
    await tester.tap(find.byKey(const ValueKey('selection-clear')));
    expect(model.sent, [const LibraryIntent.openDialog(tab: DialogTab.edit), const LibraryIntent.clearSelection()]);
    // On a phone, its count alone.
    size(tester, const Size(400, 800));
    await tester.pump();
    expect(find.descendant(of: find.byKey(const ValueKey('selection-key')), matching: find.text('2')), findsOneWidget);
  }, skip: lib == null);

  testWidgets("on a phone: the tabs' drop-down, the levels, and Details a swipe away", (tester) async {
    final model = Heard()
      ..apply([
        LibraryPatch.roots(roots: [root('a', active: true), root('b')]),
        LibraryPatch.shelf(
          ShelfPatch(
            root: 'a',
            rows: rows,
            levels: Levels(open: [rows[0]], rows: [rows[1]]),
          ),
        ),
      ]);
    size(tester, const Size(400, 800));
    await tester.pumpWidget(JackbirdApp(model: model, onOpen: () {}));
    expect(find.byKey(const ValueKey('shelf-levels')), findsOneWidget);
    expect(find.text('First song'), findsOneWidget);
    await tester.tap(find.text('A'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('B').last);
    await tester.pumpAndSettle();
    // The open level: its ‹ leaves it, the rest of it shows it in Details; under it, not indented.
    expect(find.byKey(const ValueKey('levels')), findsOneWidget);
    expect(tester.widget<ListRow>(find.byKey(const ValueKey('row:a/1.mp3'))).depth, 0);
    await tester.tap(find.byKey(const ValueKey('leave:a')));
    await tester.tap(find.text('First song'));
    await tester.pumpAndSettle();
    expect(model.sent, [
      const LibraryIntent.selectRoot(root: 'b'),
      const LibraryIntent.leaveLevel(row: 'a'),
      const LibraryIntent.currentRow(row: 'a/1.mp3'),
    ]);
    expect(find.text('Select an album or a track'), findsOneWidget, reason: 'Details slid in');
    await tester.fling(find.byKey(const ValueKey('panes')), const Offset(400, 0), 1000);
    await tester.pumpAndSettle();
    model.sent.clear();
    await tester.tap(find.text('Album A'));
    await tester.pumpAndSettle();
    expect(model.sent, [const LibraryIntent.currentRow(row: 'a')]);
    expect(find.text('Select an album or a track'), findsOneWidget, reason: 'Details slid in again');
  }, skip: lib == null);
}
