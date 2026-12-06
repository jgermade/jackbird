// The library as Flutter draws it (P6 step 2), at a computer's size and a phone's, in both tones:
// test/goldens/ holds what it drew, to put beside the web's and to catch a change. The words are
// the catalogues', said by the built library: run with its path in JACKBIRD_RUST_LIB; skipped
// without. `flutter test --update-goldens` redraws them.

import 'dart:io';

import 'package:flutter/widgets.dart';
import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:jackbird/engine/player.dart';
import 'package:jackbird/main.dart';
import 'package:jackbird/src/rust/api/library.dart';
import 'package:jackbird/src/rust/api/library_wire.dart';
import 'package:jackbird/src/rust/api/player.dart';
import 'package:jackbird/src/rust/api/wire.dart' as wire;
import 'package:jackbird/src/rust/frb_generated.dart';

import 'faces.dart';
import 'library_fixtures.dart';

/// A root read: its tree with an album open, Details on that album, its two songs.
List<LibraryPatch> library({SearchView? found}) => [
  LibraryPatch.roots(roots: [root('a', active: true, selected: const ['a/2.mp3']), root('b', loading: true)]),
  LibraryPatch.tracks(
    root: 'a',
    reset: true,
    put: [song('a/1.mp3', 'First song', 1), song('a/2.mp3', 'Second song', 1)],
    removed: const [],
  ),
  LibraryPatch.shelf(
    ShelfPatch(
      root: 'a',
      rows: [
        ...rows,
        const TreeRow(
          key: 'a/2.mp3',
          kind: TreeRowKind.track,
          album: 'a',
          label: 'Second song',
          depth: 1,
          trackId: 'a/2.mp3',
          trackNumber: '2',
          artist: 'Someone',
          format: 'FLAC',
        ),
        const TreeRow(key: 'b', kind: TreeRowKind.album, album: 'b', label: 'Album B', depth: 0, expanded: false),
      ],
      levels: Levels(open: [rows[0]], rows: [rows[1]]),
      scope: const ScopeView(label: 'Album A', trackIds: ['a/1.mp3', 'a/2.mp3'], ordered: false, whole: false),
      crumbs: const [Crumb(label: 'Files'), Crumb(key: 'a', label: 'Album A')],
      albums: const [
        AlbumView(
          key: 'someone|album a',
          title: 'Album A',
          artist: 'Someone',
          year: '2001',
          genre: 'Rock',
          discs: [
            DiscView(number: 1, trackIds: ['a/1.mp3', 'a/2.mp3']),
          ],
        ),
      ],
    ),
  ),
  if (found != null) LibraryPatch.search(found),
];

void main() {
  final lib = Platform.environment['JACKBIRD_RUST_LIB'];
  setUpAll(() async {
    await loadFaces();
    if (lib != null) await RustLib.init(externalLibrary: ExternalLibrary.open(lib));
  });

  Future<void> shot(
    WidgetTester tester,
    String name,
    Size size,
    Brightness tone,
    List<LibraryPatch> patches, {
    PlayerModel? player,
    bool queue = false,
  }) async {
    tester.view.physicalSize = size;
    tester.view.devicePixelRatio = 1;
    tester.platformDispatcher.platformBrightnessTestValue = tone;
    addTearDown(tester.view.reset);
    addTearDown(tester.platformDispatcher.clearPlatformBrightnessTestValue);
    await tester.pumpWidget(JackbirdApp(model: Heard()..apply(patches), player: player, onOpen: () {}));
    if (queue) {
      await tester.tap(find.byKey(const ValueKey('queue-key')));
      await tester.pumpAndSettle();
    }
    // The marks' pictures load from the bundle.
    await tester.runAsync(() => Future<void>.delayed(const Duration(milliseconds: 100)));
    await tester.pumpAndSettle();
    await expectLater(find.byType(JackbirdApp), matchesGoldenFile('goldens/$name.png'));
  }

  const sizes = {'1280x800': Size(1280, 800), '400x800': Size(400, 800)};
  const tones = {'silver': Brightness.light, 'graphite': Brightness.dark};
  for (final MapEntry(key: size, value: at) in sizes.entries) {
    for (final MapEntry(key: name, value: tone) in tones.entries) {
      testWidgets('the library at $size, $name', (tester) async {
        await shot(tester, 'library-$size-$name', at, tone, library());
      }, skip: lib == null);
    }
  }

  // The second song playing, the queue named after its album.
  final queued = [
    ...library(),
    LibraryPatch.queue(
      QueueView(
        queue: const PlaybackQueue(
          items: [
            QueueItem(rootId: 'a', trackId: 'a/1.mp3'),
            QueueItem(rootId: 'a', trackId: 'a/2.mp3'),
          ],
          sourceLabel: '',
        ),
        label: const wire.Text(key: '{text}', params: {'text': 'Album A'}, texts: {}),
        index: 1,
        repeat: Repeat.all,
        upcoming: Uint32List.fromList([0]),
        hasNext: true,
        hasPrevious: true,
        asking: false,
        sound: const Sound(transition: Transition.gapless, crossfadeSeconds: 6),
      ),
    ),
  ];
  PlayerModel sounding() => PlayerModel(
    read: () => const PlayerStatus(
      key: 'a:a/2.mp3',
      playing: true,
      position: 65,
      duration: 205,
      codec: 'FLAC',
      rate: 96000,
      bits: 24,
    ),
    toggle: () async {},
    seek: (_) async {},
  )..refresh();
  for (final MapEntry(key: size, value: at) in sizes.entries) {
    for (final MapEntry(key: name, value: tone) in tones.entries) {
      testWidgets('playing, the queue open, at $size, $name', (tester) async {
        await shot(tester, 'playing-$size-$name', at, tone, queued, player: sounding(), queue: true);
      }, skip: lib == null);
    }
  }

  testWidgets('what the search finds, at 1280x800, silver', (tester) async {
    await shot(
      tester,
      'library-search-1280x800-silver',
      const Size(1280, 800),
      Brightness.light,
      library(
        found: const SearchView(
          query: 'so',
          artists: [
            SearchGroup(key: 'someone', kind: GroupKind.artist, title: 'Someone', sub: '', trackId: 'a/1.mp3', count: 2),
          ],
          albums: [
            SearchGroup(key: 'album a', kind: GroupKind.album, title: 'Album A', sub: 'Someone', trackId: 'a/1.mp3', count: 2),
          ],
          results: [
            SearchResult(id: 'a/1.mp3', title: 'First song', artist: 'Someone', album: 'Album A', duration: '3:25', codec: 'MP3'),
            SearchResult(id: 'a/2.mp3', title: 'Second song', artist: 'Someone', album: 'Album A', duration: '3:25', codec: 'FLAC'),
          ],
          total: 2,
        ),
      ),
    );
  }, skip: lib == null);
}
