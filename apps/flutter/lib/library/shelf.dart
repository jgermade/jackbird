// The library's pane (P6 step 2): the view the active root is listed by, the search field ("Add
// music" beside it, P7 step 5; the duplicates' and the rescan's keys after), and its rows, as
// `src/views/library.html` draws them. On a computer the tree: a folder (or group) becomes
// current and opens or closes, a song's row is followed, a song's box picks it. On a phone the
// levels: the open folders above what the last one holds; a folder's row enters it, an open one's
// leaves it, and a song (or a folder with nothing to enter) shows in Details.

import 'package:material_ui/material_ui.dart';

import '../deck/deck.dart';
import '../engine/library.dart';
import '../src/rust/api/library.dart' as engine;
import '../src/rust/api/library_wire.dart' hide TextField;
import 'add_music.dart';
import 'cover.dart';
import 'dialogs.dart' show MenuArea;
import 'duplicates.dart';
import 'frame.dart' show words;
import 'ipod.dart' show IpodFoot;

/// The views a root can be listed by, in the web's order, and their names in the catalogues.
const viewLabels = {
  LibraryView.files: 'views.files',
  LibraryView.playlists: 'views.playlists',
  LibraryView.artists: 'views.artists',
  LibraryView.albumsByArtist: 'views.albumsByArtist',
  LibraryView.albums: 'views.albums',
  LibraryView.compilations: 'views.compilations',
};

/// The pane: its head (the view, the search), then the rows.
class LibraryPane extends StatelessWidget {
  const LibraryPane({super.key, required this.model, required this.phone, this.onShown});
  final LibraryModel model;
  final bool phone;

  /// Something is to be seen in Details (a phone slides to it).
  final VoidCallback? onShown;

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      Padding(
        padding: EdgeInsets.all(context.rem(DeckRem.space2)),
        child: Row(
          children: [
            ViewPicker(model: model),
            SizedBox(width: context.rem(DeckRem.space2)),
            Expanded(child: SearchField(model: model)),
            // Adding music to the folder in front, beside the search, as the page has it.
            if (addTarget(model) != null) ...[
              SizedBox(width: context.rem(DeckRem.space2)),
              AddMusicKey(model: model),
            ],
            SizedBox(width: context.rem(DeckRem.space2)),
            HeadKeys(model: model),
          ],
        ),
      ),
      Expanded(
        child: phone ? Levels(model: model, onShown: onShown) : Tree(model: model),
      ),
      // An iPod's tab: its foot, a key to its sheet (P7 step 7).
      if (model.active case final root? when root.caps.ipod) IpodFoot(model: model, root: root, onShown: onShown),
    ],
  );
}

/// At the head's right, as the page has them: the root's duplicates found (their dialog), and the
/// folder scanned again (new, changed and removed files). Neither while its tags are read.
class HeadKeys extends StatelessWidget {
  const HeadKeys({super.key, required this.model});
  final LibraryModel model;

  @override
  Widget build(BuildContext context) {
    final root = model.active;
    final ready = root != null && !root.loading;
    return Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        DeckKey(
          key: const ValueKey('duplicates-find'),
          label: words('duplicates.find'),
          variant: KeyVariant.ghost,
          size: KeySize.sm,
          square: true,
          onPressed: ready ? () => showDuplicates(context, model) : null,
          child: const Glyph(Glyphs.duplicates),
        ),
        SizedBox(width: context.rem(.125)),
        DeckKey(
          key: const ValueKey('rescan'),
          label: words('library.rescan'),
          variant: KeyVariant.ghost,
          size: KeySize.sm,
          square: true,
          onPressed: ready ? () => model.send(engine.LibraryIntent.rescanRoot(root: root.id)) : null,
          child: const Glyph(Glyphs.rescan),
        ),
      ],
    );
  }
}

/// The view the active root is listed by, chosen from a menu.
class ViewPicker extends StatelessWidget {
  const ViewPicker({super.key, required this.model});
  final LibraryModel model;

  @override
  Widget build(BuildContext context) {
    final tone = context.tone;
    final view = model.active?.view ?? LibraryView.files;
    return PopupMenuButton<LibraryView>(
      key: const ValueKey('view-picker'),
      tooltip: words('views.label'),
      color: tone.surface,
      initialValue: view,
      onSelected: (chosen) => model.send(engine.LibraryIntent.setView(view: chosen)),
      itemBuilder: (context) => [
        for (final MapEntry(key: one, value: label) in viewLabels.entries)
          PopupMenuItem(
            value: one,
            child: Text(words(label), style: DeckText.sans(context, weight: DeckType.weightMedium)),
          ),
      ],
      child: DeckBox(
        height: context.rem(DeckRem.controlSm),
        color: tone.field,
        radius: BorderRadius.circular(context.rem(DeckRem.radiusKey)),
        border: Border.all(color: tone.borderStrong),
        padding: EdgeInsets.symmetric(horizontal: context.rem(DeckRem.space2)),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            Text(words(viewLabels[view]!), style: DeckText.sans(context, weight: DeckType.weightMedium)),
            SizedBox(width: context.rem(DeckRem.space1)),
            // ▾, drawn: the faces have no such glyph.
            CustomPaint(size: Size(context.rem(.5), context.rem(.3)), painter: Caret(tone.fgMuted)),
          ],
        ),
      ),
    );
  }
}

/// The search: each change asks the engine, which answers with what it finds in the active root.
class SearchField extends StatefulWidget {
  const SearchField({super.key, required this.model});
  final LibraryModel model;

  @override
  State<SearchField> createState() => _SearchFieldState();
}

class _SearchFieldState extends State<SearchField> {
  late final field = TextEditingController(text: widget.model.found.query);

  @override
  void dispose() {
    field.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final tone = context.tone;
    final style = DeckText.sans(context, size: DeckRem.textMd);
    // Emptied elsewhere (a result chosen): the field follows.
    if (widget.model.found.query.isEmpty && field.text.isNotEmpty) field.clear();
    return SizedBox(
      height: context.rem(DeckRem.controlSm),
      child: TextField(
        key: const ValueKey('search'),
        controller: field,
        style: style,
        cursorColor: tone.accent,
        onChanged: (query) => widget.model.send(engine.LibraryIntent.search(query: query)),
        decoration: InputDecoration(
          isDense: true,
          filled: true,
          fillColor: tone.field,
          hintText: words('search.placeholder'),
          hintStyle: style.copyWith(color: tone.fgSubtle),
          contentPadding: EdgeInsets.symmetric(
            horizontal: context.rem(DeckRem.space2),
            vertical: context.rem(DeckRem.space1),
          ),
          border: OutlineInputBorder(
            borderRadius: BorderRadius.circular(context.rem(DeckRem.radiusKey)),
            borderSide: BorderSide(color: tone.borderStrong),
          ),
          enabledBorder: OutlineInputBorder(
            borderRadius: BorderRadius.circular(context.rem(DeckRem.radiusKey)),
            borderSide: BorderSide(color: tone.borderStrong),
          ),
          focusedBorder: OutlineInputBorder(
            borderRadius: BorderRadius.circular(context.rem(DeckRem.radiusKey)),
            borderSide: BorderSide(color: tone.accent),
          ),
        ),
      ),
    );
  }
}

/// One of the shelf's rows as the Deck draws it.
Widget shelfRow(
  BuildContext context,
  LibraryModel model,
  TreeRow row, {
  required VoidCallback onSelect,
  VoidCallback? onToggle,
}) {
  final root = model.active;
  final song = row.kind == TreeRowKind.track;
  final track = row.trackId;
  return MenuArea(
    key: ValueKey('menu-row:${row.key}'),
    model: model,
    target: MenuFor.row(key: row.key),
    child: ListRow(
      key: ValueKey('row:${row.key}'),
      folder: !song,
      depth: row.depth,
      expanded: row.expanded ?? false,
      chosen: track != null && (root?.selected.contains(track) ?? false),
      current: row.key == root?.activeRowKey,
      lead: song ? (row.trackNumber ?? '') : '',
      label: row.label,
      sub: song ? (row.artist ?? '') : (row.sub ?? ''),
      meta: row.meta ?? '',
      format: song ? (row.format ?? '') : '',
      height: context.rows.rowTwo,
      selectable: song,
      glyph: glyphOf(row),
      cover: coverImage(root?.id, row.cover),
      framed: row.framed ?? false,
      round: row.round ?? false,
      onSelect: onSelect,
      onToggle: onToggle,
      onPick: song && track != null
          ? () {
              model.send(engine.LibraryIntent.currentRow(row: row.key));
              model.send(engine.LibraryIntent.pick(track: track, range: false));
            }
          : null,
    ),
  );
}

/// A computer's tree: every row the shelf lays out, only those in view built.
class Tree extends StatefulWidget {
  const Tree({super.key, required this.model});
  final LibraryModel model;

  @override
  State<Tree> createState() => _TreeState();
}

/// A list of the shelf's rows that brings the row of a track shown in the library into view (the
/// page's `scrollOnReveal`): to its middle, once it lists it.
mixin RevealsRows<T extends StatefulWidget> on State<T> {
  final scroller = ScrollController();

  @override
  void dispose() {
    scroller.dispose();
    super.dispose();
  }

  /// While a reveal is asked, the row shown scrolled to once `listed` holds it (each `extent` tall).
  void follow(LibraryModel model, List<TreeRow> listed, double extent) {
    if (!model.revealAsked) return;
    final track = model.revealedTrack;
    final current = model.active?.activeRowKey;
    final at = track != null
        ? listed.indexWhere((row) => row.trackId == track)
        : listed.indexWhere((row) => row.key == current);
    if (at < 0) return;
    model.revealAsked = false;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted || !scroller.hasClients) return;
      final position = scroller.position;
      final middle = at * extent + extent / 2 - position.viewportDimension / 2;
      scroller.jumpTo(middle.clamp(0.0, position.maxScrollExtent));
    });
  }
}

class _TreeState extends State<Tree> with RevealsRows {
  @override
  Widget build(BuildContext context) {
    final model = widget.model;
    final rows = model.rows;
    final extent = context.rem(context.rows.rowTwo);
    follow(model, rows, extent);
    return ListView.builder(
      key: const ValueKey('shelf-rows'),
      controller: scroller,
      itemExtent: extent,
      itemCount: rows.length,
      itemBuilder: (context, index) {
        final row = rows[index];
        final folder = row.kind != TreeRowKind.track;
        void toggle() => model.send(engine.LibraryIntent.toggleFolder(folder: row.album));
        return shelfRow(
          context,
          model,
          row,
          onSelect: () {
            if (!folder) {
              model.send(engine.LibraryIntent.followRow(row: row.key));
              return;
            }
            // A folder becomes current, so Details shows it, and opens or closes (a leaf has
            // nothing to open).
            model.send(engine.LibraryIntent.currentRow(row: row.key));
            if (row.leaf != true) toggle();
          },
          onToggle: folder && row.leaf != true ? toggle : null,
        );
      },
    );
  }
}

/// A phone's levels: the folders open, from the top one down, then what the last holds.
class Levels extends StatefulWidget {
  const Levels({super.key, required this.model, this.onShown});
  final LibraryModel model;
  final VoidCallback? onShown;

  @override
  State<Levels> createState() => _LevelsState();
}

class _LevelsState extends State<Levels> with RevealsRows {
  @override
  Widget build(BuildContext context) {
    final model = widget.model;
    final onShown = widget.onShown;
    final open = model.levels.open;
    final rows = model.levels.rows;
    final extent = context.rem(context.rows.rowTwo);
    follow(model, [...open, ...rows], extent);
    return ListView.builder(
      key: const ValueKey('shelf-levels'),
      controller: scroller,
      itemExtent: extent,
      itemCount: open.length + rows.length,
      itemBuilder: (context, index) {
        if (index < open.length) {
          final row = open[index];
          return shelfRow(
            context,
            model,
            row,
            onSelect: () => model.send(engine.LibraryIntent.leaveLevel(row: row.key)),
          );
        }
        final row = rows[index - open.length];
        return shelfRow(
          context,
          model,
          row,
          onSelect: () {
            if (row.kind == TreeRowKind.album && row.leaf != true) {
              model.send(engine.LibraryIntent.enterLevel(row: row.key));
              return;
            }
            model.send(engine.LibraryIntent.currentRow(row: row.key));
            onShown?.call();
          },
        );
      },
    );
  }
}

/// A small triangle pointing down.
class Caret extends CustomPainter {
  const Caret(this.color);
  final Color color;

  @override
  void paint(Canvas canvas, Size size) {
    final path = Path()
      ..moveTo(0, 0)
      ..lineTo(size.width, 0)
      ..lineTo(size.width / 2, size.height)
      ..close();
    canvas.drawPath(path, Paint()..color = color);
  }

  @override
  bool shouldRepaint(Caret old) => old.color != color;
}

/// A row's glyph, as the web's `glyphOf` (views/library.html): the liked songs, all of them, or
/// the group of the view it is in; a folder in Files.
RowGlyph glyphOf(TreeRow row) {
  if (row.liked ?? false) return RowGlyph.liked;
  if (row.allSongs ?? false) return RowGlyph.songs;
  return switch (row.inView) {
    LibraryView.artists => RowGlyph.artist,
    LibraryView.albums || LibraryView.compilations => RowGlyph.album,
    LibraryView.albumsByArtist => row.depth == 0 ? RowGlyph.artist : RowGlyph.album,
    LibraryView.playlists => RowGlyph.playlist,
    _ => RowGlyph.folder,
  };
}
