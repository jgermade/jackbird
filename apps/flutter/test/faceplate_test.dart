// The faceplate and the queue (lib/library/faceplate.dart and queue.dart, P6 step 3) over a model
// fed with patches and a player whose status the test sets: no engine runs, and what they send is
// heard. Their words are the catalogues', said by the built library: run with its path in
// JACKBIRD_RUST_LIB; skipped without.

import 'dart:io';

import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart' show Size, ValueKey;
import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:jackbird/engine/player.dart';
import 'package:jackbird/main.dart';
import 'package:jackbird/src/rust/api/library.dart';
import 'package:jackbird/src/rust/api/library_wire.dart';
import 'package:jackbird/src/rust/api/player.dart';
import 'package:jackbird/src/rust/api/wire.dart' as wire;
import 'package:jackbird/src/rust/frb_generated.dart';

import 'library_fixtures.dart';

/// A queue of the root's three songs, at `index`, named after their album.
QueueView queueOf({int index = 1, Repeat repeat = Repeat.off}) => QueueView(
  queue: const PlaybackQueue(
    items: [
      QueueItem(rootId: 'a', trackId: 'a/1.mp3'),
      QueueItem(rootId: 'a', trackId: 'a/2.mp3'),
      QueueItem(rootId: 'a', trackId: 'a/3.mp3', queued: true),
    ],
    sourceLabel: '',
  ),
  label: const wire.Text(key: '{text}', params: {'text': 'Album A'}, texts: {}),
  index: index,
  repeat: repeat,
  upcoming: Uint32List.fromList([for (var at = index + 1; at < 3; at++) at]),
  hasNext: index < 2,
  hasPrevious: true,
  asking: false,
  sound: const Sound(transition: Transition.gapless, crossfadeSeconds: 6),
);

/// The three songs of root `a`, and its queue.
List<LibraryPatch> playing({QueueView? queue}) => [
  LibraryPatch.roots(roots: [root('a', active: true)]),
  LibraryPatch.tracks(
    root: 'a',
    reset: true,
    put: [song('a/1.mp3', 'First song', 1), song('a/2.mp3', 'Second song', 1), song('a/3.mp3', 'Third song', 1)],
    removed: const [],
  ),
  const LibraryPatch.shelf(ShelfPatch(root: 'a', rows: rows)),
  LibraryPatch.queue(queue ?? queueOf()),
];

/// A player as the test says it is, its keys heard.
class Told {
  PlayerStatus? status;
  var toggled = 0;
  final sought = <double>[];

  /// Its spectrum, if it gives one (set before `model` is first read).
  List<double>? Function(int bands)? spectrum;

  late final model = PlayerModel(
    read: () => status,
    toggle: () async => toggled++,
    seek: (seconds) async => sought.add(seconds),
    spectrum: spectrum,
  );
}

void main() {
  final lib = Platform.environment['JACKBIRD_RUST_LIB'];
  setUpAll(() async {
    if (lib != null) await RustLib.init(externalLibrary: ExternalLibrary.open(lib));
  });

  Future<(Heard, Told)> draw(
    WidgetTester tester, {
    Size size = const Size(1280, 800),
    QueueView? queue,
    List<double>? Function(int bands)? spectrum,
  }) async {
    tester.view.physicalSize = size;
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    final model = Heard()..apply(playing(queue: queue));
    final told = Told()
      ..spectrum = spectrum
      ..status = const PlayerStatus(
        key: 'a:a/2.mp3',
        playing: true,
        position: 65.4,
        duration: 205,
        codec: 'FLAC',
        rate: 96000,
        bits: 24,
      );
    told.model.refresh();
    await tester.pumpWidget(JackbirdApp(model: model, player: told.model, onOpen: () {}));
    // A spectrum playing draws on every frame, as the page's: it never settles.
    if (spectrum != null) {
      await tester.pump(const Duration(milliseconds: 500));
    } else {
      await tester.pumpAndSettle();
    }
    return (model, told);
  }

  testWidgets('a DAC that does not answer is said, until it does', (tester) async {
    final (model, told) = await draw(tester);
    final silent = find.byKey(const ValueKey('output-silent'));
    OutputNow reaching(String fidelity) =>
        OutputNow(format: 'FLAC 24 bit · 96 kHz', device: 'FC3', rate: '96 kHz', fidelity: fidelity, dac: true);
    Future<void> at(double position) async {
      told.status = PlayerStatus(
        key: 'a:a/2.mp3',
        playing: true,
        position: position,
        duration: 205,
        codec: 'FLAC',
        rate: 96000,
        bits: 24,
      );
      told.model.refresh();
      await tester.pump();
    }

    model.sounding = reaching('bit-perfect');
    await at(66);
    expect(silent, findsNothing);
    model.sounding = reaching('silent');
    await at(67);
    expect(silent, findsOneWidget);
    expect(find.textContaining('FC3 does not answer'), findsOneWidget);
    model.sounding = reaching('volume');
    await at(68);
    expect(silent, findsNothing, reason: 'plugged in again');
  }, skip: lib == null);

  testWidgets("the display: the song, its artist, where it is, its format; the keys", (tester) async {
    final (model, told) = await draw(tester);
    expect(find.text('SECOND SONG'), findsOneWidget, reason: "the display's title, as a deck prints it");
    expect(find.text('Someone'), findsWidgets);
    expect(find.text('1:05'), findsOneWidget, reason: 'the clock');
    expect(find.byKey(const ValueKey('display-format')), findsOneWidget);
    expect(find.text('24 bit'), findsOneWidget);
    expect(find.text('96 kHz'), findsOneWidget);
    expect(find.bySemanticsLabel('Pause'), findsOneWidget, reason: 'playing, the play key pauses');

    await tester.tap(find.byKey(const ValueKey('play')));
    await tester.tap(find.byKey(const ValueKey('next')));
    await tester.tap(find.byKey(const ValueKey('previous')));
    await tester.tap(find.byKey(const ValueKey('shuffle')));
    await tester.tap(find.byKey(const ValueKey('repeat')));
    // The meter's middle: half the song.
    await tester.tap(find.byKey(const ValueKey('meter')));
    await tester.pump();
    expect(told.toggled, 1);
    expect(told.sought.single, closeTo(102.5, 3));
    expect(model.sent, [
      const LibraryIntent.queueNext(),
      const LibraryIntent.queuePrevious(),
      const LibraryIntent.shuffleQueue(),
      const LibraryIntent.turnRepeat(),
    ]);

    // Paused, the play key plays; the logo is back in the format's place.
    told.status = const PlayerStatus(key: 'a:a/2.mp3', playing: false, position: 65.4, duration: 205, rate: 0, bits: 0);
    told.model.refresh();
    await tester.pump();
    expect(find.bySemanticsLabel('Play'), findsOneWidget);
    expect(find.byKey(const ValueKey('display-format')), findsNothing);
  }, skip: lib == null);

  testWidgets("the display's spectrum: each song starts on it, a tap turns it, it falls on a pause", (tester) async {
    final asked = <int>[];
    final (model, told) = await draw(
      tester,
      spectrum: (bands) {
        asked.add(bands);
        return [for (var band = 0; band < bands; band++) 1 - band / bands];
      },
    );
    expect(find.byKey(const ValueKey('display-spectrum')), findsOneWidget, reason: 'a song starts on the spectrum');
    expect(find.byKey(const ValueKey('display-format')), findsNothing);
    expect(asked.toSet(), {12}, reason: "the display's twelve bands, read while it plays");
    expect(find.bySemanticsLabel("Show the song's format"), findsOneWidget);

    // A tap: the song's format; another, the spectrum again.
    await tester.tap(find.byKey(const ValueKey('display-mark')));
    await tester.pump();
    expect(find.byKey(const ValueKey('display-format')), findsOneWidget);
    expect(find.text('24 bit'), findsOneWidget);
    expect(find.bySemanticsLabel('Show the spectrum'), findsOneWidget);
    // The next song starts on the spectrum, wherever it was turned.
    model.apply([LibraryPatch.queue(queueOf(index: 2))]);
    await tester.pump();
    expect(find.byKey(const ValueKey('display-spectrum')), findsOneWidget);

    // Paused: the spectrum stays while its columns and peaks fall, unread; then the logo.
    PlayerStatus paused(bool playing) => PlayerStatus(
      key: 'a:a/3.mp3',
      playing: playing,
      position: 3,
      duration: 205,
      codec: 'FLAC',
      rate: 96000,
      bits: 24,
    );
    told.status = paused(false);
    told.model.refresh();
    await tester.pump();
    final read = asked.length;
    await tester.pump(const Duration(milliseconds: 500));
    expect(find.byKey(const ValueKey('display-spectrum')), findsOneWidget, reason: 'still falling');
    for (var frame = 0; frame < 50; frame++) {
      await tester.pump(const Duration(milliseconds: 100));
    }
    expect(asked.length, read, reason: 'not read while paused');
    expect(find.byKey(const ValueKey('display-spectrum')), findsNothing, reason: 'the logo once it fell');
    expect(find.byKey(const ValueKey('display-mark')), findsNothing);

    // Played again, turned to the format, paused: the logo at once.
    told.status = paused(true);
    told.model.refresh();
    await tester.pump();
    await tester.tap(find.byKey(const ValueKey('display-mark')));
    await tester.pump();
    told.status = paused(false);
    told.model.refresh();
    await tester.pump();
    expect(find.byKey(const ValueKey('display-format')), findsNothing);
    expect(find.byKey(const ValueKey('display-mark')), findsNothing);
  }, skip: lib == null);

  testWidgets('a player with no spectrum (the phone\'s) shows the format, with nothing to turn', (tester) async {
    await draw(tester);
    expect(find.byKey(const ValueKey('display-format')), findsOneWidget);
    expect(find.byKey(const ValueKey('display-spectrum')), findsNothing);
    expect(find.byKey(const ValueKey('display-mark')), findsNothing);
  }, skip: lib == null);

  testWidgets('a lossy song shows its rate, and no depth', (tester) async {
    final (_, told) = await draw(tester);
    for (final codec in ['MP3', 'AAC']) {
      told.status = PlayerStatus(
        key: 'a:a/2.mp3',
        playing: true,
        position: 66,
        duration: 205,
        codec: codec,
        rate: 44100,
        bits: 24,
      );
      told.model.refresh();
      await tester.pump();
      expect(find.text('44.1 kHz'), findsOneWidget, reason: codec);
      expect(find.text('24 bit'), findsNothing, reason: codec);
    }
  }, skip: lib == null);

  testWidgets('repeat says which, and the last track has no next', (tester) async {
    final (model, _) = await draw(tester, queue: queueOf(index: 2, repeat: Repeat.one));
    expect(find.bySemanticsLabel('Repeat: this track'), findsOneWidget);
    expect(
      find.descendant(of: find.byKey(const ValueKey('repeat')), matching: find.text('1')),
      findsOneWidget,
      reason: 'repeating one: its mark',
    );
    await tester.tap(find.byKey(const ValueKey('next')));
    expect(model.sent, isEmpty, reason: 'nothing after it');
  }, skip: lib == null);

  testWidgets('nothing playing: a remark of its own; a track that cannot play says so', (tester) async {
    final (_, told) = await draw(tester);
    told.status = null;
    told.model.refresh();
    tester.view.physicalSize = const Size(1280, 800);
    final model = Heard()
      ..apply([
        LibraryPatch.roots(roots: [root('a', active: true)]),
      ]);
    await tester.pumpWidget(JackbirdApp(model: model, player: told.model, onOpen: () {}));
    expect(find.text('SILENCE IS GOLDEN. MUSIC IS BETTER.'), findsOneWidget);
    expect(find.byKey(const ValueKey('display-clock')), findsNothing);

    model.apply(playing());
    told.status = const PlayerStatus(
      key: 'a:a/2.mp3',
      playing: false,
      position: 0,
      duration: 0,
      rate: 0,
      bits: 0,
      failed: 'no device',
    );
    told.model.refresh();
    await tester.pump();
    expect(find.text('COULD NOT LOAD THE AUDIO.'), findsOneWidget);
    expect(find.text('no device'), findsOneWidget);
  }, skip: lib == null);

  testWidgets('the queue: its parts, a track played, one taken out, what comes next cleared', (tester) async {
    final (model, _) = await draw(tester);
    await tester.tap(find.byKey(const ValueKey('queue-key')));
    await tester.pumpAndSettle();
    expect(find.byKey(const ValueKey('queue')), findsOneWidget);
    expect(find.text('ALBUM A'), findsOneWidget, reason: "the queue's name");
    expect(find.text('QUEUE · 2 OF 3'), findsOneWidget);
    for (final part in ['PLAYED', 'PLAYING', 'QUEUED']) {
      expect(find.text(part), findsOneWidget);
    }
    expect(find.text('Someone - Album A'), findsNWidgets(3));
    expect(find.byKey(const ValueKey('queue-remove:1')), findsNothing, reason: 'the one playing stays');

    await tester.tap(find.byKey(const ValueKey('queue:0')));
    await tester.tap(find.byKey(const ValueKey('queue-remove:2')));
    await tester.tap(find.byKey(const ValueKey('queue-upcoming')));
    await tester.pump();
    expect(model.sent, [
      const LibraryIntent.queueAt(at: 0),
      const LibraryIntent.removeFromQueue(at: 2),
      const LibraryIntent.clearUpcoming(),
    ]);
    // It follows the queue as it changes.
    model.apply([LibraryPatch.queue(queueOf(index: 0))]);
    await tester.pump();
    expect(find.text('QUEUE · 1 OF 3'), findsOneWidget);
  }, skip: lib == null);

  testWidgets('the queue: a track dragged by its grip, the queue saved as a playlist', (tester) async {
    final (model, _) = await draw(tester);
    await tester.tap(find.byKey(const ValueKey('queue-key')));
    await tester.pumpAndSettle();
    expect(find.byKey(const ValueKey('queue-grip:1')), findsNothing, reason: 'the one playing does not move');
    // The played one, dropped on the one queued: played again, queued on purpose there.
    final from = tester.getCenter(find.byKey(const ValueKey('queue-grip:0')));
    final to = tester.getCenter(find.byKey(const ValueKey('queue:2')));
    await tester.timedDragFrom(from, to - from, const Duration(milliseconds: 400));
    await tester.pumpAndSettle();
    // Onto the one playing: nowhere.
    final grip = tester.getCenter(find.byKey(const ValueKey('queue-grip:2')));
    await tester.timedDragFrom(
      grip,
      tester.getCenter(find.byKey(const ValueKey('queue:1'))) - grip,
      const Duration(milliseconds: 400),
    );
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const ValueKey('queue-save')));
    await tester.pump();
    expect(model.sent, [
      const LibraryIntent.moveInQueue(from: 0, to: 2, queued: true),
      const LibraryIntent.openPlaylistDialog(
        mode: PlaylistMode.queue,
        root: 'a',
        tracks: [],
        name: '',
        label: '',
        sub: true,
      ),
    ]);
  }, skip: lib == null);

  testWidgets("the display's heart: the song playing liked, or not", (tester) async {
    final (model, _) = await draw(tester);
    expect(find.bySemanticsLabel('Like Second song'), findsOneWidget);
    await tester.tap(find.byKey(const ValueKey('like')));
    expect(model.sent, [const LibraryIntent.toggleLike(root: 'a', track: 'a/2.mp3')]);
    // Liked: in the folder's Liked.m3u8.
    model.apply([
      const LibraryPatch.playlists(
        root: 'a',
        playlists: [
          Playlist(
            path: 'Liked.m3u8',
            name: 'Liked',
            entries: [PlaylistEntry(path: 'a/2.mp3', raw: 'a/2.mp3')],
          ),
        ],
      ),
    ]);
    await tester.pump();
    expect(find.bySemanticsLabel('Unlike Second song'), findsOneWidget);
  }, skip: lib == null);

  testWidgets("on a phone: the keys in the footer, the queue a sheet", (tester) async {
    final (model, told) = await draw(tester, size: const Size(400, 800));
    expect(find.byKey(const ValueKey('play')), findsOneWidget);
    await tester.tap(find.byKey(const ValueKey('play')));
    expect(told.toggled, 1);
    await tester.tap(find.byKey(const ValueKey('queue-key')));
    await tester.pumpAndSettle();
    expect(find.byKey(const ValueKey('queue')), findsOneWidget);
    await tester.tap(find.byKey(const ValueKey('queue:2')));
    expect(model.sent, [const LibraryIntent.queueAt(at: 2)]);
  }, skip: lib == null);

  testWidgets("the keyboard's media keys", (tester) async {
    final (model, told) = await draw(tester);
    await tester.sendKeyEvent(LogicalKeyboardKey.mediaPlayPause);
    await tester.sendKeyEvent(LogicalKeyboardKey.mediaTrackNext);
    await tester.sendKeyEvent(LogicalKeyboardKey.mediaTrackPrevious);
    await tester.sendKeyEvent(LogicalKeyboardKey.mediaPlay);
    expect(told.toggled, 1, reason: 'already playing: Play does nothing');
    expect(model.sent, [const LibraryIntent.queueNext(), const LibraryIntent.queuePrevious()]);
  }, skip: lib == null);

  // P7 step 8a: the faceplate's locate key, under the queue's (a computer's): the song playing
  // shown in the library, its row brought to the tree's middle.
  testWidgets('the locate key shows the song playing in the library, its row brought into view', (tester) async {
    final (model, told) = await draw(tester);
    // Many albums before the song's: its row far down the tree.
    model.apply([
      LibraryPatch.shelf(
        ShelfPatch(
          root: 'a',
          rows: [
            for (var at = 0; at < 60; at++)
              TreeRow(
                key: 'f$at',
                kind: TreeRowKind.album,
                album: 'f$at',
                label: 'Folder $at',
                depth: 0,
                expanded: false,
              ),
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
          ],
        ),
      ),
    ]);
    await tester.pumpAndSettle();
    expect(find.byKey(const ValueKey('row:a/2.mp3')), findsNothing, reason: 'below the fold');
    final key = tester.getRect(find.byKey(const ValueKey('queue-key')));
    expect(tester.getRect(find.byKey(const ValueKey('locate-key'))).top, greaterThan(key.bottom), reason: 'under it');
    await tester.tap(find.byKey(const ValueKey('locate-key')));
    await tester.pumpAndSettle();
    expect(model.sent, [const LibraryIntent.showTrack(root: 'a', track: 'a/2.mp3', details: false)]);
    final tree = tester.getRect(find.byKey(const ValueKey('shelf-rows')));
    final row = tester.getRect(find.byKey(const ValueKey('row:a/2.mp3')));
    expect(tree.contains(row.center), isTrue, reason: 'in view');
    expect(told.toggled, 0);
    // "Show in library" in Details: its row brought into view too.
    model.onMenuAct!(const MenuAct.revealed(root: 'a', track: 'f0'));
    expect(model.revealAsked, isTrue);
    await tester.pumpAndSettle();
    expect(model.revealAsked, isTrue, reason: 'no row of that track yet: waited for');
    model.onMenuAct!(const MenuAct.revealed(root: 'a', track: 'a/2.mp3'));
    await tester.pumpAndSettle();
    expect(model.revealAsked, isFalse, reason: 'its row found');
  }, skip: lib == null);

  testWidgets('nothing playing, the locate key waits; a phone has none', (tester) async {
    final (model, _) = await draw(
      tester,
      queue: QueueView(
        index: 0,
        repeat: Repeat.off,
        upcoming: Uint32List(0),
        hasNext: false,
        hasPrevious: false,
        asking: false,
        sound: const Sound(transition: Transition.normal, crossfadeSeconds: 6),
      ),
    );
    await tester.tap(find.byKey(const ValueKey('locate-key')));
    await tester.pump();
    expect(model.sent, isEmpty);
    await draw(tester, size: const Size(400, 800));
    expect(find.byKey(const ValueKey('locate-key')), findsNothing);
  }, skip: lib == null);

  testWidgets("a song of an iPod's other library: that library shown first, the song waited for", (tester) async {
    tester.view.physicalSize = const Size(1280, 800);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    const playingOn = 'iPod_Control/Music/F00/ABCD.mp3';
    final model = Heard()
      ..reachesIpods = true
      ..apply([
        // Its Rockbox library shown, the song playing is of Apple's.
        LibraryPatch.roots(roots: [root('nano', active: true, ipod: true, rockbox: true)]),
        LibraryPatch.tracks(root: 'nano', reset: true, put: [song('Music/a.mp3', 'A song', 1)], removed: const []),
        const LibraryPatch.shelf(ShelfPatch(root: 'nano', rows: rows)),
        LibraryPatch.queue(
          QueueView(
            queue: const PlaybackQueue(
              items: [QueueItem(rootId: 'nano', trackId: playingOn)],
              sourceLabel: '',
            ),
            index: 0,
            repeat: Repeat.off,
            upcoming: Uint32List(0),
            hasNext: false,
            hasPrevious: false,
            asking: false,
            sound: const Sound(transition: Transition.normal, crossfadeSeconds: 6),
          ),
        ),
      ]);
    await tester.pumpWidget(JackbirdApp(model: model, player: Told().model, onOpen: () {}));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const ValueKey('locate-key')));
    await tester.pump();
    expect(model.librariesShown, [('nano', false)], reason: "Apple's library shown");
    expect(model.sent, isEmpty, reason: 'the song waited for');
    // Apple's library read: the song is there.
    model.apply([
      LibraryPatch.roots(roots: [root('nano', active: true, ipod: true)]),
      LibraryPatch.tracks(root: 'nano', reset: true, put: [song(playingOn, 'First song', 1)], removed: const []),
    ]);
    await tester.pumpAndSettle();
    expect(model.sent, [const LibraryIntent.showTrack(root: 'nano', track: playingOn, details: false)]);
  }, skip: lib == null);
}
