// The app's times on a large folder (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, P6 step 7),
// taken as the desktop app's are (`JACKBIRD_CHECK_MEASURE`, src/lib/sources/check.ts) and driven by
// scripts/measure-apps.mjs: with `JACKBIRD_MEASURE=1`, the app opens JACKBIRD_LIBRARY_FOLDER itself
// once its first frame is drawn, times what a person waits for, writes the report to
// JACKBIRD_CHECK_REPORT (and prints it) and quits.
//
// On a phone (M2 step 4, `measurePhone`), asked by the launch intent's check, it opens nothing and
// quits not: it says in the log when the folder its session opened again is drawn, and when it is
// read, for scripts/makepad-measure.mjs to time by the log's own clock, as it times the Makepad app.

import 'dart:convert' show jsonEncode;
import 'dart:io' show File, exit;

import 'package:flutter/widgets.dart';

import 'engine/library.dart';
import 'src/rust/api/library.dart' as engine;
import 'src/rust/api/library_wire.dart' show TreeRowKind;

/// What the search looks for: in the measure's folder (200 artists × 10 albums), ten artists.
const _query = 'Artist 01';

/// Two frames drawn: what was put in the model is on screen (the desktop's two animation frames).
Future<void> _drawn() async {
  await WidgetsBinding.instance.endOfFrame;
  await WidgetsBinding.instance.endOfFrame;
}

/// Waits until `ready` says so (or ten minutes, or `seconds`); whether it did.
Future<bool> _until(bool Function() ready, {int seconds = 600}) async {
  for (var step = 0; step < seconds * 200 && !ready(); step += 1) {
    await Future<void>.delayed(const Duration(milliseconds: 5));
  }
  return ready();
}

/// The first scrollable under the widget keyed `key`.
ScrollableState? _scrollable(Key key) {
  Element? keyed;
  void find(Element element) {
    if (keyed != null) return;
    if (element.widget.key == key) {
      keyed = element;
      return;
    }
    element.visitChildren(find);
  }

  WidgetsBinding.instance.rootElement?.visitChildren(find);
  ScrollableState? found;
  void inside(Element element) {
    if (found != null) return;
    if (element is StatefulElement && element.state is ScrollableState) {
      found = element.state as ScrollableState;
      return;
    }
    element.visitChildren(inside);
  }

  keyed?.visitChildren(inside);
  return found;
}

/// Measures the app on `folder`, reports and quits.
Future<void> measure(LibraryModel model, String folder, String? report) async {
  final times = <String, Object?>{};
  try {
    await _drawn();
    // When the app's first frame was drawn, for the driver to tell from when it started the app.
    times['drawnAt'] = DateTime.now().millisecondsSinceEpoch;
    final clock = Stopwatch()..start();
    final opening = model.open(folder);
    await _until(() => model.rows.isNotEmpty);
    await _drawn();
    times['firstRows'] = clock.elapsedMilliseconds;
    await opening;
    final read = model.active;
    await _until(() {
      final root = model.active;
      return root != null && !root.loading && root.loaded > 0 && (model.tracks[root.id]?.length ?? 0) == root.loaded;
    });
    times['read'] = clock.elapsedMilliseconds;
    times['tracks'] = model.active?.loaded ?? 0;
    if (read == null) times['error'] = 'no root in front';
    await Future<void>.delayed(const Duration(seconds: 1));

    final closed = model.rows.where((row) => row.kind != TreeRowKind.track && row.expanded != true).firstOrNull;
    times['opened'] = -1;
    if (closed != null) {
      final before = model.rows;
      clock.reset();
      await model.send(engine.LibraryIntent.toggleFolder(folder: closed.album));
      await _until(() => !identical(model.rows, before));
      await _drawn();
      times['opened'] = clock.elapsedMilliseconds;
    }

    times['scrolled'] = -1;
    if (_scrollable(const ValueKey('shelf-rows')) case final rows?) {
      clock.reset();
      rows.position.jumpTo(rows.position.pixels + 4000);
      await _drawn();
      times['scrolled'] = clock.elapsedMilliseconds;
    }

    clock.reset();
    await model.send(const engine.LibraryIntent.search(query: _query));
    await _until(() => model.found.query == _query);
    await _drawn();
    times['searched'] = clock.elapsedMilliseconds;
    times['found'] = model.found.total;
    times['rows'] = model.rows.length;
  } catch (error) {
    times['error'] = '$error';
  }
  final text = jsonEncode({'measure': times});
  debugPrint('JACKBIRD-CHECK $text');
  if (report != null) File(report).writeAsStringSync(text);
  exit(0);
}

/// The measure on a phone (M2 step 4): the app started by scripts/makepad-measure.mjs with the
/// measure in its launch intent's check. It says in the log, by lines the script reads, when its
/// first frame is drawn, when the rows of the folder its session opened again are, and when every
/// song of it is read and drawn: the times are the log's. Then it stays, as a person's app does, for
/// the memory and a scroll.
Future<void> measurePhone(LibraryModel model) async {
  void point(String said) => debugPrint('JACKBIRD-MEASURE $said');
  await _drawn();
  point('drawn');
  // The folders the session kept are reopened before the app is drawn; their tabs may come a moment
  // after.
  if (!await _until(() => model.roots.isNotEmpty, seconds: 10)) {
    point('error no folder opened again');
    return;
  }
  if (!await _until(() => model.rows.isNotEmpty || model.levels.rows.isNotEmpty)) {
    point('error no rows in ten minutes');
    return;
  }
  await _drawn();
  point('firstRows');
  final read = await _until(() {
    final root = model.active;
    return root != null && !root.loading && root.loaded > 0 && (model.tracks[root.id]?.length ?? 0) == root.loaded;
  });
  if (!read) {
    point('error not read in ten minutes');
    return;
  }
  await _drawn();
  // The folder by its name, last (it may have spaces), and how many are open: the script measures
  // one alone.
  point('read tracks=${model.active?.loaded ?? 0} roots=${model.roots.length} label=${model.active?.label ?? ''}');
}
