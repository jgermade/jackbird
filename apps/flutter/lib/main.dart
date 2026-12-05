// jackbird drawn by Flutter over the UI engine (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md,
// P0): the same slice as the jq79 spike (spike/ui-engine/), from the same engine's view models.
// Drawn with the Deck (lib/deck/, P1 step 7), in the system's tone: on a wide screen the tabs over the
// tree and the track's panel; on a phone (720px and less) the faceplate's display on top, the tabs as
// one with a drop-down, and the tree and the track as two panes a swipe apart.

import 'dart:async';
import 'dart:convert';
import 'dart:io' show Platform, exit;

import 'package:material_ui/material_ui.dart';

import 'deck/deck.dart';
import 'engine/view.dart';
import 'src/rust/api/texts.dart' as texts;
import 'src/rust/api/wire.dart' as wire;
import 'src/rust/frb_generated.dart';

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
    debugShowCheckedModeBanner: false,
    home: Builder(
      builder: (context) {
        // The system's tone, or `JACKBIRD_TONE` (silver, graphite: the Deck's screenshots).
        final dark = switch (Platform.environment['JACKBIRD_TONE']) {
          'graphite' => true,
          'silver' => false,
          _ => MediaQuery.platformBrightnessOf(context) == Brightness.dark,
        };
        final tone = dark ? DeckTone.graphite : DeckTone.silver;
        return LayoutBuilder(
          builder: (context, size) => Deck(
            tone: tone,
            root: rootFor(size.maxWidth),
            child: ColoredBox(
              color: tone.bg,
              child: DefaultTextStyle(
                style: TextStyle(fontFamily: DeckType.fontSans, color: tone.fg),
                child: ListenableBuilder(
                  listenable: view,
                  builder: (context, _) => Library(view: view),
                ),
              ),
            ),
          ),
        );
      },
    ),
  );
}

/// The open folders as tabs, each with its tracks read of all.
List<TabItem> tabItems(EngineView view) => [
  for (final tab in view.tabs)
    TabItem(
      id: tab.id,
      label: tab.label,
      meta: tab.loading ? '${tab.loaded}/${tab.total}' : '${tab.total}',
    ),
];

String? activeTab(EngineView view) =>
    view.tabs.where((tab) => tab.active).firstOrNull?.id;

/// The key that opens a folder, as the Deck's keys look (key.html's small one).
class OpenKey extends StatelessWidget {
  const OpenKey({super.key, required this.view});
  final EngineView view;

  @override
  Widget build(BuildContext context) {
    final tone = context.tone;
    return GestureDetector(
      onTap: () => view.send(const wire.Intent.openFolder()),
      child: DeckBox(
        height: context.rem(DeckRem.controlSm),
        gradient: LinearGradient(
          begin: Alignment.topCenter,
          end: Alignment.bottomCenter,
          colors: [tone.keyTop, tone.keyBottom],
        ),
        radius: BorderRadius.circular(context.rem(DeckRem.radiusKey)),
        border: Border.all(color: tone.borderStrong),
        shadows: tone.keyShadow,
        padding: EdgeInsets.symmetric(horizontal: context.rem(DeckRem.space3)),
        child: Center(
          child: Text(
            'OPEN FOLDER',
            style: DeckText.label(context, color: tone.fg),
          ),
        ),
      ),
    );
  }
}

class Library extends StatefulWidget {
  const Library({super.key, required this.view});
  final EngineView view;

  @override
  State<Library> createState() => _LibraryState();
}

class _LibraryState extends State<Library> {
  final panes = PageController();

  @override
  void dispose() {
    panes.dispose();
    super.dispose();
  }

  /// On a phone, the tabs' drop-down: every tab, the open one ticked.
  Future<void> pickTab(BuildContext context) async {
    final view = widget.view;
    final box = context.findRenderObject() as RenderBox;
    final at = box.localToGlobal(Offset.zero);
    final chosen = await showMenu<String>(
      context: context,
      color: context.tone.surface,
      position: RelativeRect.fromLTRB(at.dx, at.dy + box.size.height, at.dx, 0),
      items: [
        for (final tab in view.tabs)
          PopupMenuItem(
            value: tab.id,
            child: Text(
              '${tab.active ? '✓ ' : ''}${tab.label}',
              style: DeckText.sans(context, weight: DeckType.weightMedium),
            ),
          ),
      ],
    );
    if (chosen != null) view.send(wire.Intent.selectRoot(root: chosen));
  }

  @override
  Widget build(BuildContext context) {
    final view = widget.view;
    final notice = view.notice;
    final phone = MediaQuery.sizeOf(context).width <= 720;
    final tree = Tree(
      view: view,
      onPicked: phone
          ? () => panes.animateToPage(
              1,
              duration: DeckMotion.durationSlow,
              curve: DeckMotion.ease,
            )
          : null,
    );
    final details = DetailsPane(details: view.details);
    final tabs = Builder(
      builder: (context) => Tabs(
        items: tabItems(view),
        active: activeTab(view),
        compact: phone,
        onPicker: () => pickTab(context),
        onSelect: (root) => view.send(wire.Intent.selectRoot(root: root)),
        onClose: (root) => view.send(wire.Intent.closeRoot(root: root)),
        end: [OpenKey(view: view)],
      ),
    );
    final tone = context.tone;
    return SafeArea(
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          if (phone)
            DecoratedBox(
              decoration: BoxDecoration(color: tone.chassis),
              child: Padding(
                padding: EdgeInsets.all(context.rem(DeckRem.space3)),
                child: NowShown(details: view.details),
              ),
            ),
          tabs,
          if (notice != null)
            Padding(
              padding: EdgeInsets.all(context.rem(DeckRem.space2)),
              child: Text(
                texts.say(text: notice, language: language()),
                style: DeckText.sans(context, color: tone.fgMuted),
              ),
            ),
          Expanded(
            child: ColoredBox(
              color: tone.surface,
              child: phone
                  ? PageView(controller: panes, children: [tree, details])
                  : Row(
                      crossAxisAlignment: CrossAxisAlignment.stretch,
                      children: [
                        Expanded(child: tree),
                        DecoratedBox(
                          decoration: BoxDecoration(
                            border: Border(
                              left: BorderSide(color: tone.border),
                            ),
                            color: tone.bg,
                          ),
                          child: SizedBox(
                            width: context.rem(22),
                            child: Padding(
                              padding: EdgeInsets.all(
                                context.rem(DeckRem.space3),
                              ),
                              child: details,
                            ),
                          ),
                        ),
                      ],
                    ),
            ),
          ),
        ],
      ),
    );
  }
}

/// The display: the track picked, its format and length; the app's name with none.
class NowShown extends StatelessWidget {
  const NowShown({super.key, required this.details});
  final wire.Details? details;

  @override
  Widget build(BuildContext context) {
    final details = this.details;
    final tags = details?.metadata;
    final title = details == null
        ? 'jackbird'
        : [
            (tags?.title ?? '').isEmpty ? details.path : tags!.title,
            if ((tags?.artist ?? '').isNotEmpty) tags!.artist,
          ].join(' — ');
    final length = details?.audio?.durationMs;
    return Display(
      children: [
        DisplayRow(
          children: [
            DisplayLabel(details == null ? '■ Stop' : details.format),
            DisplayLabel(length == null ? '' : minutes(length)),
          ],
        ),
        DisplayRow(children: [Expanded(child: DisplayTitle(title))]),
      ],
    );
  }
}

String minutes(int ms) =>
    '${ms ~/ 60000}:${(ms ~/ 1000 % 60).toString().padLeft(2, '0')}';

/// The tree: as tall as all its rows, only the window the engine sent drawn; scrolling asks for
/// the rows that fit. Every row as tall as one with a line under its title.
class Tree extends StatefulWidget {
  const Tree({super.key, required this.view, this.onPicked});
  final EngineView view;

  /// A track picked (a phone slides to its pane).
  final VoidCallback? onPicked;

  @override
  State<Tree> createState() => _TreeState();
}

class _TreeState extends State<Tree> {
  final scroll = ScrollController();
  String asked = '';

  void ask(double height, double rowHeight) {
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
    final rowHeight = context.rem(DeckRem.rowTwo);
    return LayoutBuilder(
      builder: (context, size) {
        WidgetsBinding.instance.addPostFrameCallback(
          (_) => ask(size.maxHeight, rowHeight),
        );
        return NotificationListener<ScrollNotification>(
          onNotification: (_) {
            ask(size.maxHeight, rowHeight);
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
              void press() {
                if (folder) {
                  widget.view.send(wire.Intent.toggleFolder(path: row.folder!));
                } else {
                  widget.view.send(wire.Intent.pickTrack(track: row.track!));
                  widget.onPicked?.call();
                }
              }

              return ListRow(
                folder: folder,
                depth: row.depth,
                expanded: row.expanded,
                chosen: row.picked,
                muted: row.pending,
                lead: folder ? '' : row.trackNumber,
                label: row.label,
                sub: folder ? '' : row.artist,
                format: folder ? '' : row.format,
                height: DeckRem.rowTwo,
                onSelect: press,
                onToggle: folder ? press : null,
              );
            },
          ),
        );
      },
    );
  }
}

/// The track picked: its display, then its facts as a panel lists them.
class DetailsPane extends StatelessWidget {
  const DetailsPane({super.key, required this.details});
  final wire.Details? details;

  @override
  Widget build(BuildContext context) {
    final details = this.details;
    final tone = context.tone;
    if (details == null) {
      return Center(child: DeckText.legend(context, 'Pick a track'));
    }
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
    return SingleChildScrollView(
      child: Panel(
        title: 'Track',
        actions: [
          CodecMark(
            format: details.format,
            em: context.rem(.5625),
            size: 1.2,
            tinted: true,
          ),
        ],
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            NowShown(details: details),
            SizedBox(height: context.rem(DeckRem.space3)),
            for (final fact in facts.entries)
              Padding(
                padding: EdgeInsets.symmetric(
                  vertical: context.rem(DeckRem.space1),
                ),
                child: Row(
                  crossAxisAlignment: CrossAxisAlignment.baseline,
                  textBaseline: TextBaseline.alphabetic,
                  children: [
                    SizedBox(
                      width: context.rem(4.5),
                      child: DeckText.legend(context, fact.key),
                    ),
                    Expanded(
                      child: Text(
                        fact.value,
                        style: fact.key == 'Path'
                            ? DeckText.mono(context, color: tone.fgMuted)
                            : DeckText.sans(context),
                      ),
                    ),
                  ],
                ),
              ),
          ],
        ),
      ),
    );
  }
}
