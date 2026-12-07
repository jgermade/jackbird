// The library's pane (P6 step 2): its head, the views as keys (those shown in Preferences, the one
// the active root is listed by down) and at its right the duplicates' and the rescan's keys; then
// its rows, as `src/views/library.html` draws them (the search and "Add music" are the tabs' bar's,
// `frame.dart`). On a computer the tree: a folder (or group) becomes
// current and opens or closes, a song's row is followed, a song's box picks it. On a phone the
// levels: the open folders above what the last one holds; a folder's row enters it, an open one's
// leaves it, and a song (or a folder with nothing to enter) shows in Details.

import 'package:material_ui/material_ui.dart';

import '../deck/deck.dart';
import '../engine/library.dart';
import '../src/rust/api/library.dart' as engine;
import '../src/rust/api/library_wire.dart' hide TextField;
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

/// The pane: its head (the views, the duplicates, the rescan), then the rows.
class LibraryPane extends StatelessWidget {
  const LibraryPane({super.key, required this.model, required this.phone, this.onShown});
  final LibraryModel model;
  final bool phone;

  /// Something is to be seen in Details (a phone slides to it).
  final VoidCallback? onShown;

  @override
  Widget build(BuildContext context) {
    final tone = context.tone;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        DecoratedBox(
          decoration: BoxDecoration(
            color: tone.surface,
            border: Border(bottom: BorderSide(color: tone.border)),
          ),
          child: ConstrainedBox(
            constraints: BoxConstraints(minHeight: context.rem(2.75)),
            child: Padding(
              padding: EdgeInsets.fromLTRB(
                context.rem(DeckRem.space2),
                context.rem(DeckRem.space1),
                context.rem(DeckRem.space4),
                context.rem(DeckRem.space1),
              ),
              child: Row(
                children: [
                  Expanded(child: ViewKeys(model: model)),
                  SizedBox(width: context.rem(DeckRem.space3)),
                  HeadKeys(model: model),
                ],
              ),
            ),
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

/// The views' glyphs (`src/components/view-glyph.html`), each in a 16-unit box.
const viewGlyphs = {
  LibraryView.files: '<path d="M1.75 4.25v8.5h12.5v-7H7.5L6 4.25z" fill="none" stroke="#000" stroke-width="1.4" stroke-linejoin="round"/>',
  LibraryView.playlists: '<path d="M2 4h8M2 7.5h8M2 11h5M12.25 12.5V5.5l2-.75" fill="none" stroke="#000" stroke-width="1.4" stroke-linecap="round"/><circle cx="11" cy="12.5" r="1.3"/>',
  LibraryView.artists: '<circle cx="8" cy="5.25" r="2.5" fill="none" stroke="#000" stroke-width="1.4"/><path d="M3 13.75c.6-2.6 2.6-4 5-4s4.4 1.4 5 4" fill="none" stroke="#000" stroke-width="1.4" stroke-linecap="round"/>',
  LibraryView.albumsByArtist: '<circle cx="5" cy="4.5" r="2" fill="none" stroke="#000" stroke-width="1.4"/><path d="M1.5 11.5c.4-2 1.8-3.25 3.5-3.25" fill="none" stroke="#000" stroke-width="1.4" stroke-linecap="round"/><circle cx="11" cy="10.5" r="3.75" fill="none" stroke="#000" stroke-width="1.4"/><circle cx="11" cy="10.5" r=".8"/>',
  LibraryView.albums:
      '<circle cx="8" cy="8" r="6" fill="none" stroke="#000" stroke-width="1.4"/><circle cx="8" cy="8" r="1.4"/>',
  LibraryView.compilations: '<circle cx="6" cy="8" r="4.75" fill="none" stroke="#000" stroke-width="1.4"/><circle cx="6" cy="8" r=".8"/><path d="M10 3.6a4.75 4.75 0 0 1 0 8.8M12.75 3.6a4.75 4.75 0 0 1 0 8.8" fill="none" stroke="#000" stroke-width="1.4" stroke-linecap="round"/>',
};

/// The views shown before the preferences come: all but Artists (the engine's `default_shown`).
const defaultShownViews = [
  LibraryView.files,
  LibraryView.playlists,
  LibraryView.albumsByArtist,
  LibraryView.albums,
  LibraryView.compilations,
];

/// The views chosen in Preferences as keys, flat on the head; the one the active root is listed by
/// is down. A view hidden while the root is listed by it: the root goes to the first one shown.
class ViewKeys extends StatelessWidget {
  const ViewKeys({super.key, required this.model});
  final LibraryModel model;

  @override
  Widget build(BuildContext context) {
    final root = model.active;
    final view = root?.view ?? LibraryView.files;
    final shown = model.preferences?.shownViews ?? defaultShownViews;
    if (root != null && shown.isNotEmpty && !shown.contains(view)) {
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (model.active?.view == view) model.send(engine.LibraryIntent.setView(view: shown.first));
      });
    }
    return Semantics(
      container: true,
      label: words('views.label'),
      child: Wrap(
        spacing: context.rem(.125),
        runSpacing: context.rem(.125),
        children: [
          for (final one in shown)
            DeckKey(
              key: ValueKey('head-view:${one.name}'),
              label: words(viewLabels[one]!),
              variant: KeyVariant.ghost,
              size: KeySize.sm,
              square: true,
              pressed: one == view,
              onPressed: () => model.send(engine.LibraryIntent.setView(view: one)),
              child: Glyph(viewGlyphs[one]!),
            ),
        ],
      ),
    );
  }
}

/// One of the shelf's rows as the Deck draws it: at `depth` if given (a phone's, none); an open
/// level's (`level`), open, not indented, its picture's frame only where it has a picture, and
/// never current.
Widget shelfRow(
  BuildContext context,
  LibraryModel model,
  TreeRow row, {
  required VoidCallback onSelect,
  VoidCallback? onToggle,
  int? depth,
  bool level = false,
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
      depth: level ? 0 : depth ?? row.depth,
      expanded: level || (row.expanded ?? false),
      chosen: track != null && (root?.selected.contains(track) ?? false),
      current: !level && row.key == root?.activeRowKey,
      lead: song ? (row.trackNumber ?? '') : '',
      label: row.label,
      sub: song ? (row.artist ?? '') : (row.sub ?? ''),
      meta: row.meta ?? '',
      format: song ? (row.format ?? '') : '',
      height: context.rows.rowTwo,
      selectable: song,
      glyph: glyphOf(row),
      cover: coverImage(root?.id, row.cover),
      framed: !level && (row.framed ?? false),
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

/// A phone's levels (`library.html`): the folders open, from the top one down, on the sunken band
/// under the head, then what the last holds, not indented, scrolling under them. An open level has
/// two zones: its ‹ leaves it (the ones under it closing too), the rest of it shows it in Details.
/// A folder's row enters it; a song, or a folder with nothing to enter, shows in Details.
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
    final tone = context.tone;
    final extent = context.rem(context.rows.rowTwo);
    follow(model, rows, extent);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (open.isNotEmpty)
          DecoratedBox(
            key: const ValueKey('levels'),
            decoration: BoxDecoration(
              color: tone.sunken,
              border: Border(bottom: BorderSide(color: tone.border)),
            ),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                for (final (at, row) in open.indexed)
                  SizedBox(
                    height: extent,
                    child: Row(
                      crossAxisAlignment: CrossAxisAlignment.stretch,
                      children: [
                        LevelBack(
                          key: ValueKey('leave:${row.key}'),
                          label: words('tree.leave', {'title': row.label}),
                          // Each ‹ a step right of the one above it, the group centred.
                          shift: (at - (open.length - 1) / 2) * context.rem(.625),
                          onLeave: () => model.send(engine.LibraryIntent.leaveLevel(row: row.key)),
                        ),
                        Expanded(
                          child: shelfRow(
                            context,
                            model,
                            row,
                            level: true,
                            onSelect: () {
                              model.send(engine.LibraryIntent.currentRow(row: row.key));
                              onShown?.call();
                            },
                          ),
                        ),
                      ],
                    ),
                  ),
              ],
            ),
          ),
        Expanded(
          child: ListView.builder(
            key: const ValueKey('shelf-levels'),
            controller: scroller,
            itemExtent: extent,
            itemCount: rows.length,
            itemBuilder: (context, index) {
              final row = rows[index];
              return shelfRow(
                context,
                model,
                row,
                depth: 0,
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
          ),
        ),
      ],
    );
  }
}

/// An open level's way back: a zone as wide on every level (a golden rectangle on the row's
/// height), a little lighter than the band, its ‹ moved by `shift` (how deep the level is).
class LevelBack extends StatelessWidget {
  const LevelBack({super.key, required this.label, required this.shift, required this.onLeave});
  final String label;
  final double shift;
  final VoidCallback onLeave;

  @override
  Widget build(BuildContext context) {
    final tone = context.tone;
    return Semantics(
      button: true,
      label: label,
      excludeSemantics: true,
      child: GestureDetector(
        behavior: HitTestBehavior.opaque,
        onTap: onLeave,
        child: Container(
          width: context.rem(context.rows.rowTwo) * 1.618,
          color: tone.surface,
          alignment: Alignment.center,
          child: Transform.translate(
            offset: Offset(shift, 0),
            child: Glyph(
              '<path d="M10 3.5 5.5 8l4.5 4.5" fill="none" stroke="#000" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"/>',
              size: 1,
              color: tone.fgMuted,
            ),
          ),
        ),
      ),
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
