// What the library's drawing tests feed the model with: a model that hears its intents, roots,
// songs and rows as the engine sends them.

import 'package:jackbird/engine/library.dart';
import 'package:jackbird/src/rust/api/library.dart';
import 'package:jackbird/src/rust/api/library_wire.dart';

/// A model whose intents are heard instead of sent.
class Heard extends LibraryModel {
  final sent = <LibraryIntent>[];

  @override
  Future<void> send(LibraryIntent intent) async => sent.add(intent);
}

RootView root(
  String id, {
  bool active = false,
  bool loading = false,
  List<String> selected = const [],
  LibraryView view = LibraryView.files,
}) => RootView(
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
  view: view,
  expandedAlbums: const [],
  activeRowKey: 'a/1.mp3',
  selected: selected,
);

Track song(String id, String title, int disc) => Track(
  id: id,
  name: id.split('/').last,
  relativePath: id,
  size: 1,
  checksum: '',
  metadata: TrackMetadata(
    title: title,
    artist: 'Someone',
    album: 'Album A',
    year: '2001',
    genre: 'Rock',
    trackNumber: '1',
    discNumber: '$disc',
    albumArtist: '',
    compilation: '',
    composer: '',
    comment: '',
    lyrics: '',
    bpm: '',
  ),
  audio: const AudioProps(durationMs: 205000, bitrate: 320, sampleRate: 44100, channels: 2, bits: 16, vbr: false),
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
