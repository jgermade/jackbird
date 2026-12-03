// The UI engine's view models as Flutter sees them (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md,
// P0): one notifier that mirrors them, and `send` for what the person does. Nothing here decides:
// every patch from the engine replaces its part as it comes. For P0 the wire is its JSON, read into
// these few classes by hand (typed Dart generated from the Rust is P1's to decide).

import 'dart:async';
import 'dart:convert';

import 'package:file_selector/file_selector.dart';
import 'package:flutter/foundation.dart';

import '../src/rust/api/engine.dart' as engine;

class EngineTab {
  EngineTab.fromJson(Map<String, dynamic> json)
    : id = json['id'] as String,
      label = json['label'] as String,
      active = json['active'] as bool,
      loading = json['loading'] as bool,
      loaded = json['loaded'] as int,
      total = json['total'] as int;
  final String id, label;
  final bool active, loading;
  final int loaded, total;
}

class TreeRow {
  TreeRow.fromJson(Map<String, dynamic> json)
    : key = json['key'] as String,
      folder = json['kind'] == 'folder',
      depth = json['depth'] as int,
      label = json['label'] as String,
      folderPath = json['folder'] as String?,
      expanded = json['expanded'] as bool,
      track = json['track'] as String?,
      trackNumber = json['trackNumber'] as String,
      artist = json['artist'] as String,
      format = json['format'] as String,
      pending = json['pending'] as bool,
      picked = json['picked'] as bool;
  final String key, label, trackNumber, artist, format;
  final String? folderPath, track;
  final bool folder, expanded, pending, picked;
  final int depth;
}

class RowsView {
  const RowsView.empty() : count = 0, start = 0, rows = const [];
  RowsView.fromJson(Map<String, dynamic> json)
    : count = json['count'] as int,
      start = json['start'] as int,
      rows = [
        for (final row in json['rows'] as List)
          TreeRow.fromJson(row as Map<String, dynamic>),
      ];
  final int count, start;
  final List<TreeRow> rows;

  /// The row at `index` of the whole tree, when it is in the window sent.
  TreeRow? at(int index) {
    final offset = index - start;
    return offset >= 0 && offset < rows.length ? rows[offset] : null;
  }
}

class Details {
  Details.fromJson(Map<String, dynamic> json)
    : path = json['path'] as String,
      format = json['format'] as String,
      metadata = json['metadata'] as Map<String, dynamic>?,
      durationMs =
          (json['audio'] as Map<String, dynamic>?)?['durationMs'] as int?;
  final String path, format;
  final Map<String, dynamic>? metadata;
  final int? durationMs;

  String field(String name) => (metadata?[name] as String?) ?? '';
}

/// The engine's view models, as last sent.
class EngineView extends ChangeNotifier {
  List<EngineTab> tabs = const [];
  RowsView rows = const RowsView.empty();
  Details? details;
  Map<String, dynamic>? notice;

  /// Starts the engine: every view model as it is comes first, then every change.
  Future<void> start() async {
    final started = Completer<void>();
    engine
        .startEngine(pickFolder: () => getDirectoryPath())
        .listen(
          (json) {
            _apply(json);
            if (!started.isCompleted) started.complete();
          },
          onError: (Object error) {
            if (!started.isCompleted) started.completeError(error);
          },
        );
    await started.future;
  }

  /// Something the person did (an intent, as the wire has it).
  void send(Map<String, Object?> intent) =>
      engine.dispatch(intent: jsonEncode(intent));

  void _apply(String json) {
    for (final patch in jsonDecode(json) as List) {
      final value = (patch as Map<String, dynamic>)['value'];
      switch (patch['part']) {
        case 'tabs':
          tabs = [
            for (final tab in value as List)
              EngineTab.fromJson(tab as Map<String, dynamic>),
          ];
        case 'rows':
          rows = RowsView.fromJson(value as Map<String, dynamic>);
        case 'details':
          details = value == null
              ? null
              : Details.fromJson(value as Map<String, dynamic>);
        case 'notice':
          notice = value as Map<String, dynamic>?;
      }
    }
    notifyListeners();
  }
}
