// jackbird drawn by Flutter over the UI engine (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md,
// P0): the same slice as the jq79 spike (spike/ui-engine/), from the same engine's view models.
// Phones and wide screens alike: two panes side by side when there is room, one above the other when
// not. The look is plain for now (the Deck in Flutter is a later step).

import 'dart:async';
import 'dart:convert';
import 'dart:io' show Platform, exit;

import 'package:material_ui/material_ui.dart';

import 'engine/view.dart';
import 'src/rust/api/texts.dart' as texts;
import 'src/rust/api/wire.dart' as wire;
import 'src/rust/frb_generated.dart';

const rowHeight = 36.0;

/// The person's language, of those the catalogues have (locales/*.json): Spanish, else English.
String language() =>
    WidgetsBinding.instance.platformDispatcher.locale.languageCode == 'es'
    ? 'es'
    : 'en';

Future<void> main() async {
  await RustLib.init();
  final view = EngineView();
  await view.start();
  runApp(JackbirdApp(view: view));
  // With no dialog (`JACKBIRD_SPIKE_FOLDER`, the host's): that folder opened at once, and measured
  // with `JACKBIRD_SPIKE_MEASURE`.
  if (Platform.environment.containsKey('JACKBIRD_SPIKE_MEASURE')) {
    unawaited(measure(view));
  } else if (Platform.environment.containsKey('JACKBIRD_SPIKE_FOLDER')) {
    view.send(const wire.Intent.openFolder());
  }
}

/// The unattended measure (`JACKBIRD_SPIKE_MEASURE`, with `JACKBIRD_SPIKE_FOLDER`): the folder opened by
/// itself; the first rows, every tag read, and the rows' round trips, printed; then it quits.
Future<void> measure(EngineView view) async {
  Future<int> until(bool Function() ready, Stopwatch clock) async {
    while (!ready()) {
      await Future<void>.delayed(const Duration(milliseconds: 1));
    }
    return clock.elapsedMicroseconds;
  }

  final clock = Stopwatch()..start();
  view.send(const wire.Intent.openFolder());
  final firstRows = await until(() => view.rows.rows.isNotEmpty, clock);
  final allTags = await until(
    () => view.tabs.any((tab) => !tab.loading && tab.total > 0),
    clock,
  );
  final trips = <int>[];
  for (var trip = 1; trip <= 100; trip++) {
    final start = trip % 2;
    final asked = clock.elapsedMicroseconds;
    view.send(wire.Intent.showRows(start: start, count: 40));
    trips.add(await until(() => view.rows.start == start, clock) - asked);
  }
  trips.sort();
  // ignore: avoid_print
  print(
    'JACKBIRD-SPIKE ${jsonEncode({'runtime': 'flutter', 'firstRowsMs': firstRows ~/ 1000, 'allTagsMs': allTags ~/ 1000, 'tracks': view.tabs.first.total, 'rowsRoundTripMedianMs': trips[50] / 1000, 'rowsRoundTripP95Ms': trips[95] / 1000})}',
  );
  exit(0);
}

class JackbirdApp extends StatelessWidget {
  const JackbirdApp({super.key, required this.view});
  final EngineView view;

  @override
  Widget build(BuildContext context) => MaterialApp(
    title: 'jackbird',
    theme: ThemeData(
      colorScheme: ColorScheme.fromSeed(seedColor: const Color(0xFFE5532D)),
    ),
    home: ListenableBuilder(
      listenable: view,
      builder: (context, _) => Library(view: view),
    ),
  );
}

class Library extends StatelessWidget {
  const Library({super.key, required this.view});
  final EngineView view;

  @override
  Widget build(BuildContext context) {
    final notice = view.notice;
    return Scaffold(
      appBar: AppBar(
        title: Row(
          children: [
            OutlinedButton(
              onPressed: () => view.send(const wire.Intent.openFolder()),
              child: const Text('Open folder'),
            ),
            const SizedBox(width: 8),
            Expanded(
              child: SingleChildScrollView(
                scrollDirection: Axis.horizontal,
                child: Row(
                  children: [
                    for (final tab in view.tabs) TabChip(tab: tab, view: view),
                  ],
                ),
              ),
            ),
          ],
        ),
      ),
      body: Column(
        children: [
          if (notice != null)
            Padding(
              padding: const EdgeInsets.all(8),
              child: Text(texts.say(text: notice, language: language())),
            ),
          Expanded(
            child: LayoutBuilder(
              builder: (context, size) {
                final wide = size.maxWidth > 720;
                final panes = [
                  Expanded(flex: 3, child: Tree(view: view)),
                  SizedBox(
                    width: wide ? 320 : null,
                    height: wide ? null : 220,
                    child: DetailsPane(details: view.details),
                  ),
                ];
                return wide ? Row(children: panes) : Column(children: panes);
              },
            ),
          ),
        ],
      ),
    );
  }
}

class TabChip extends StatelessWidget {
  const TabChip({super.key, required this.tab, required this.view});
  final wire.Tab tab;
  final EngineView view;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.only(right: 4),
    child: InputChip(
      selected: tab.active,
      label: Text('${tab.label}  ${tab.loaded}/${tab.total}'),
      onPressed: () => view.send(wire.Intent.selectRoot(root: tab.id)),
      onDeleted: () => view.send(wire.Intent.closeRoot(root: tab.id)),
    ),
  );
}

/// The tree: as tall as all its rows, only the window the engine sent drawn; scrolling asks for
/// the rows that fit.
class Tree extends StatefulWidget {
  const Tree({super.key, required this.view});
  final EngineView view;

  @override
  State<Tree> createState() => _TreeState();
}

class _TreeState extends State<Tree> {
  final scroll = ScrollController();
  String asked = '';

  void ask(double height) {
    final start = scroll.hasClients ? (scroll.offset / rowHeight).floor() : 0;
    final count = (height / rowHeight).ceil() + 2;
    final key = '$start:$count';
    if (key == asked) return;
    asked = key;
    widget.view.send(wire.Intent.showRows(start: start, count: count));
  }

  @override
  Widget build(BuildContext context) {
    final rows = widget.view.rows;
    return LayoutBuilder(
      builder: (context, size) {
        WidgetsBinding.instance.addPostFrameCallback(
          (_) => ask(size.maxHeight),
        );
        return NotificationListener<ScrollNotification>(
          onNotification: (_) {
            ask(size.maxHeight);
            return false;
          },
          child: ListView.builder(
            controller: scroll,
            itemExtent: rowHeight,
            itemCount: rows.count,
            itemBuilder: (context, index) {
              final row = rows.at(index);
              if (row == null) return const SizedBox.shrink();
              final folder = row.kind == wire.RowKind.folder;
              return InkWell(
                onTap: () => widget.view.send(
                  folder
                      ? wire.Intent.toggleFolder(path: row.folder!)
                      : wire.Intent.pickTrack(track: row.track!),
                ),
                child: Container(
                  color: row.picked
                      ? Theme.of(context).colorScheme.secondaryContainer
                      : null,
                  padding: EdgeInsets.only(
                    left: 12 + row.depth * 20.0,
                    right: 12,
                  ),
                  child: Row(
                    children: [
                      SizedBox(
                        width: 40,
                        child: Text(
                          folder ? (row.expanded ? '▾' : '▸') : row.trackNumber,
                        ),
                      ),
                      Expanded(
                        child: Text(
                          row.label,
                          overflow: TextOverflow.ellipsis,
                          style: TextStyle(
                            fontWeight: folder ? FontWeight.w600 : null,
                          ),
                        ),
                      ),
                      SizedBox(
                        width: 160,
                        child: Text(
                          row.artist,
                          overflow: TextOverflow.ellipsis,
                        ),
                      ),
                      SizedBox(
                        width: 48,
                        child: Text(
                          row.format,
                          style: const TextStyle(
                            fontFamily: 'monospace',
                            fontSize: 12,
                          ),
                        ),
                      ),
                    ],
                  ),
                ),
              );
            },
          ),
        );
      },
    );
  }
}

class DetailsPane extends StatelessWidget {
  const DetailsPane({super.key, required this.details});
  final wire.Details? details;

  @override
  Widget build(BuildContext context) {
    final details = this.details;
    if (details == null) return const Center(child: Text('Pick a track'));
    String minutes(int ms) =>
        '${ms ~/ 60000}:${(ms ~/ 1000 % 60).toString().padLeft(2, '0')}';
    final tags = details.metadata;
    final durationMs = details.audio?.durationMs;
    final facts = {
      'Artist': tags?.artist ?? '',
      'Album': tags?.album ?? '',
      'Year': tags?.year ?? '',
      'Track': tags?.trackNumber ?? '',
      'Format': details.format,
      'Length': durationMs == null ? '' : minutes(durationMs),
      'Path': details.path,
    };
    return ListView(
      padding: const EdgeInsets.all(16),
      children: [
        Text(
          (tags?.title ?? '').isEmpty ? details.path : tags!.title,
          style: Theme.of(context).textTheme.titleLarge,
        ),
        const SizedBox(height: 12),
        for (final fact in facts.entries)
          Padding(
            padding: const EdgeInsets.symmetric(vertical: 2),
            child: Row(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                SizedBox(width: 64, child: Text(fact.key)),
                Expanded(child: Text(fact.value)),
              ],
            ),
          ),
      ],
    );
  }
}
