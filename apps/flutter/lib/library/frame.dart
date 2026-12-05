// The library's frame (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, P6 step 1): the roots as
// tabs, "open folder", what the library says, and the shelf's rows under them. Everything drawn is
// the engine's (`LibraryModel`); what the person does goes back as intents. On a wide screen the
// tabs over the rows; on a phone (720px and less) the tabs as one, with a drop-down. The shelf's
// levels, albums, Details and the search come in step 2.

import 'package:material_ui/material_ui.dart';

import '../deck/deck.dart';
import '../engine/library.dart';
import '../src/rust/api/library.dart' as engine;
import '../src/rust/api/library_wire.dart';
import '../src/rust/api/texts.dart' as texts;
import '../src/rust/api/wire.dart' as wire;

/// The person's language, of those the catalogues have (locales/*.json): Spanish, else English.
String language() =>
    WidgetsBinding.instance.platformDispatcher.locale.languageCode == 'es'
    ? 'es'
    : 'en';

/// A text the engine sent, in the person's language.
String say(wire.Text text) => texts.say(text: text, language: language());

/// One of the catalogues' texts by its key (the web's own words, `locales/*.json`).
String words(String key, [Map<String, String> params = const {}]) =>
    say(wire.Text(key: key, params: params, texts: const {}));

/// The open roots as tabs: each with its songs read of all while it is read.
List<TabItem> tabItems(LibraryModel model) => [
  for (final root in model.roots)
    TabItem(
      id: root.id,
      label: root.label,
      meta: root.loading
          ? '${root.loaded}/${root.total ?? '…'}'
          : '${model.tracks[root.id]?.length ?? root.loaded}',
    ),
];

/// The library: its tabs, its notice, the active root's rows; "open folder" when none is open.
class LibraryFrame extends StatefulWidget {
  const LibraryFrame({super.key, required this.model, required this.onOpen});
  final LibraryModel model;

  /// "Open folder": the system's dialog, then the folder as a tab.
  final VoidCallback onOpen;

  @override
  State<LibraryFrame> createState() => _LibraryFrameState();
}

class _LibraryFrameState extends State<LibraryFrame> {
  /// On a phone, the tabs' drop-down: every tab, the open one ticked.
  Future<void> pickTab(BuildContext context) async {
    final model = widget.model;
    final box = context.findRenderObject() as RenderBox;
    final at = box.localToGlobal(Offset.zero);
    final chosen = await showMenu<String>(
      context: context,
      color: context.tone.surface,
      position: RelativeRect.fromLTRB(at.dx, at.dy + box.size.height, at.dx, 0),
      items: [
        for (final root in model.roots)
          PopupMenuItem(
            value: root.id,
            child: Text(
              '${root.active ? '✓ ' : ''}${root.label}',
              style: DeckText.sans(context, weight: DeckType.weightMedium),
            ),
          ),
      ],
    );
    if (chosen != null) {
      await model.send(engine.LibraryIntent.selectRoot(root: chosen));
    }
  }

  @override
  Widget build(BuildContext context) {
    final model = widget.model;
    final tone = context.tone;
    final phone = MediaQuery.sizeOf(context).width <= 720;
    final notice = model.notice.error ?? model.notice.info;
    final tabs = Builder(
      builder: (context) => Tabs(
        items: tabItems(model),
        active: model.active?.id,
        compact: phone,
        onPicker: () => pickTab(context),
        onSelect: (root) =>
            model.send(engine.LibraryIntent.selectRoot(root: root)),
        onClose: (root) =>
            model.send(engine.LibraryIntent.closeRoot(root: root)),
        end: [OpenKey(onOpen: widget.onOpen)],
      ),
    );
    return SafeArea(
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          tabs,
          if (notice != null)
            Padding(
              padding: EdgeInsets.all(context.rem(DeckRem.space2)),
              child: Text(
                say(notice),
                key: const ValueKey('notice'),
                style: DeckText.sans(
                  context,
                  color: model.notice.error != null ? tone.bad : tone.fgMuted,
                ),
              ),
            ),
          Expanded(
            child: ColoredBox(
              color: tone.surface,
              child: model.roots.isEmpty
                  ? Nothing(onOpen: widget.onOpen)
                  : ShelfRows(model: model),
            ),
          ),
        ],
      ),
    );
  }
}

/// The key that opens a folder, as the Deck's keys look (key.html's small one).
class OpenKey extends StatelessWidget {
  const OpenKey({super.key, required this.onOpen});
  final VoidCallback onOpen;

  @override
  Widget build(BuildContext context) {
    final tone = context.tone;
    return Semantics(
      button: true,
      label: words('landing.open'),
      child: GestureDetector(
        key: const ValueKey('open-folder'),
        onTap: onOpen,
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
          padding: EdgeInsets.symmetric(
            horizontal: context.rem(DeckRem.space3),
          ),
          child: Center(
            child: Text(
              words('landing.open').toUpperCase(),
              style: DeckText.label(context, color: tone.fg),
            ),
          ),
        ),
      ),
    );
  }
}

/// No folder open: what the library is for, and the key that opens one.
class Nothing extends StatelessWidget {
  const Nothing({super.key, required this.onOpen});
  final VoidCallback onOpen;

  @override
  Widget build(BuildContext context) => Center(
    child: ConstrainedBox(
      constraints: BoxConstraints(maxWidth: context.rem(28)),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          Text(
            words('landing.body'),
            textAlign: TextAlign.center,
            style: DeckText.sans(context, color: context.tone.fgMuted),
          ),
          SizedBox(height: context.rem(DeckRem.space4)),
          OpenKey(onOpen: onOpen),
        ],
      ),
    ),
  );
}

/// The active root's rows, as the shelf lays them out: a folder (or group, or disc) opens and
/// closes; a song is picked (played in step 3). Only the rows in view are built.
class ShelfRows extends StatelessWidget {
  const ShelfRows({super.key, required this.model});
  final LibraryModel model;

  @override
  Widget build(BuildContext context) {
    final rows = model.rows;
    final root = model.active;
    final selected = (root?.selected ?? const []).toSet();
    final current = root?.activeRowKey;
    final height = context.rem(DeckRem.rowTwo);
    return ListView.builder(
      key: const ValueKey('shelf-rows'),
      itemExtent: height,
      itemCount: rows.length,
      itemBuilder: (context, index) {
        final row = rows[index];
        final song = row.kind == TreeRowKind.track;
        final track = row.trackId;
        void markCurrent() =>
            model.send(engine.LibraryIntent.currentRow(row: row.key));
        return ListRow(
          key: ValueKey('row:${row.key}'),
          folder: !song,
          depth: row.depth,
          expanded: row.expanded ?? false,
          chosen: track != null && selected.contains(track),
          current: row.key == current,
          lead: song ? (row.trackNumber ?? '') : '',
          label: row.label,
          sub: song ? (row.artist ?? '') : (row.sub ?? ''),
          meta: row.meta ?? '',
          format: song ? (row.format ?? '') : '',
          height: DeckRem.rowTwo,
          onSelect: () {
            markCurrent();
            if (song && track != null) {
              model.send(engine.LibraryIntent.pick(track: track, range: false));
            } else if (!song) {
              model.send(engine.LibraryIntent.toggleFolder(folder: row.album));
            }
          },
          onToggle: song
              ? null
              : () => model.send(
                  engine.LibraryIntent.toggleFolder(folder: row.album),
                ),
        );
      },
    );
  }
}
