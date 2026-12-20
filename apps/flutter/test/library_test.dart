import 'dart:typed_data';

// The library's model (lib/engine/library.dart, P2 step 8): what the engine sends, put in place.
// No engine here: the patches are made as the bridge gives them.

import 'package:flutter_test/flutter_test.dart';
import 'package:jackbird/engine/library.dart';
import 'package:jackbird/src/rust/api/library.dart';
import 'package:jackbird/src/rust/api/library_wire.dart';
import 'package:jackbird/src/rust/api/wire.dart';

TrackMetadata _tags(String title) => TrackMetadata(
      title: title,
      artist: '',
      album: '',
      year: '',
      genre: '',
      trackNumber: '',
      discNumber: '',
      albumArtist: '',
      compilation: '',
      composer: '',
      comment: '',
      lyrics: '',
      bpm: '',
    );

Track _track(String path, {String title = ''}) =>
    Track(id: path, name: path.split('/').last, relativePath: path, size: 1, checksum: '', metadata: _tags(title));

RootView _root(String id, {bool active = false}) => RootView(
      id: id,
      label: id,
      active: active,
      caps: const Caps(bulk: true, listed: false, readOnly: false, sums: true, ipod: false, ipodApple: false, allTracks: false, family: false, shared: false, served: false),
      loading: false,
      loaded: 0,
      view: LibraryView.files,
      expandedAlbums: const [],
      selected: const [],
    );

void main() {
  test('the roots and their tracks: put, changed, removed, and all again', () {
    final model = LibraryModel();
    var told = 0;
    model.addListener(() => told++);
    model.apply([
      LibraryPatch.roots(roots: [_root('a', active: true), _root('b')]),
      LibraryPatch.tracks(root: 'a', reset: false, put: [_track('x.mp3'), _track('y.mp3')], removed: const []),
    ]);
    expect(told, 1, reason: 'one notice for what came together');
    expect(model.active?.id, 'a');
    expect(model.tracks['a']!.keys, ['x.mp3', 'y.mp3']);

    model.apply([
      LibraryPatch.tracks(root: 'a', reset: false, put: [_track('y.mp3', title: 'Why')], removed: const ['x.mp3']),
    ]);
    expect(model.tracks['a']!.keys, ['y.mp3']);
    expect(model.tracks['a']!['y.mp3']!.metadata.title, 'Why');

    model.apply([LibraryPatch.tracks(root: 'a', reset: true, put: [_track('z.mp3')], removed: const [])]);
    expect(model.tracks['a']!.keys, ['z.mp3']);

    model.apply([LibraryPatch.roots(roots: [_root('b', active: true)])]);
    expect(model.tracks.containsKey('a'), false, reason: 'a closed root keeps nothing');
  });

  test('the shelf: only the parts sent change', () {
    final model = LibraryModel();
    const row = TreeRow(key: 'folder:A', kind: TreeRowKind.album, album: 'A', label: 'A', depth: 0);
    model.apply([
      const LibraryPatch.shelf(
        ShelfPatch(root: 'a', rows: [row], scope: ScopeView(label: 'A', trackIds: ['A/1.mp3'], ordered: false, whole: false)),
      ),
    ]);
    expect(model.rows, [row]);
    expect(model.scope.label, 'A');

    model.apply([const LibraryPatch.shelf(ShelfPatch(root: 'a', crumbs: [Crumb(label: 'a'), Crumb(key: 'folder:A', label: 'A')]))]);
    expect(model.rows, [row], reason: 'rows not sent stay');
    expect(model.crumbs.map((crumb) => crumb.label), ['a', 'A']);
  });

  test('the queue is kept, and what the player is asked goes to it', () {
    final model = LibraryModel();
    final acts = <PlayerAct>[];
    model.onPlayerAct = acts.add;
    final plays = <String>[];
    model.onPlayed = (root, path) => plays.add('$root:$path');
    model.apply([
      LibraryPatch.queue(QueueView(
        queue: PlaybackQueue(items: [QueueItem(rootId: 'a', trackId: 'w.mp3'), QueueItem(rootId: 'a', trackId: 'x.mp3'), QueueItem(rootId: 'a', trackId: 'y.mp3', queued: true), QueueItem(rootId: 'a', trackId: 'z.mp3')], sourceLabel: ''),
        label: Text(key: '{text}', params: {'text': 'A'}, texts: {}),
        index: 1,
        repeat: Repeat.off,
        upcoming: Uint32List(0),
        hasNext: false,
        hasPrevious: false,
        asking: false,
        resume: Resume(at: 12.5, play: true),
        sound: Sound(transition: Transition.gapless, crossfadeSeconds: 6),
      )),
      const LibraryPatch.player(act: PlayerAct.play),
      const LibraryPatch.played(root: 'a', path: 'x.mp3'),
    ]);
    expect(model.currentKey, 'a:x.mp3');
    expect([for (var at = 0; at < 4; at++) model.partOf(at)], [QueuePart.played, QueuePart.current, QueuePart.queued, QueuePart.suggested]);
    expect(acts, [PlayerAct.play]);
    expect(plays, ['a:x.mp3']);
  });
}
