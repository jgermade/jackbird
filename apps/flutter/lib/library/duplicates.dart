// The active root's duplicates (P7 step 4), as `src/views/duplicates-dialog.html` draws them:
// exact copies, the same audio, the one kept said; and, apart, songs that may be the same (the same
// artist and title, other audio), the best in quality said, none marked by themselves. The engine
// finds them (`Duplicates`, over `domain/duplicates.rs`), again as the root's tracks change while
// the dialog is open. Rows are marked by hand, or the extra exact copies at once; nothing is deleted
// here: the marked ones become the selection, and the selection dialog's Delete tab asks as always.

import 'package:material_ui/material_ui.dart';

import '../deck/deck.dart';
import '../engine/library.dart';
import '../src/rust/api/library.dart' as engine;
import '../src/rust/api/library_wire.dart';
import 'form.dart';
import 'frame.dart' show counted, words;

/// What the dialog was closed for: a song shown in the library, or songs to delete.
class DuplicatesDone {
  const DuplicatesDone.show(String this.track) : tracks = const [];
  const DuplicatesDone.delete(this.tracks) : track = null;

  final String? track;
  final List<String> tracks;
}

/// The dialog over the root in front, its duplicates asked for while it is open; then what it was
/// closed for: the song shown in the tree, or the marked songs picked and the selection's Delete
/// tab opened.
Future<void> showDuplicates(BuildContext context, LibraryModel model) async {
  final root = model.active;
  if (root == null) return;
  final deck = Deck.of(context);
  model.askDuplicates(root.id);
  final done = await showDialog<DuplicatesDone>(
    context: context,
    barrierDismissible: false,
    builder: (context) => Dialog(
      backgroundColor: Colors.transparent,
      insetPadding: EdgeInsets.all(deck.root),
      child: ConstrainedBox(
        constraints: BoxConstraints(maxWidth: deck.root * 47.5, maxHeight: MediaQuery.sizeOf(context).height * .9),
        child: Deck(
          tone: deck.tone,
          root: deck.root,
          rows: deck.rows,
          child: ListenableBuilder(
            listenable: model,
            builder: (context, _) => DuplicatesDialog(model: model, label: root.label),
          ),
        ),
      ),
    ),
  );
  await model.askDuplicates(null);
  if (done == null) return;
  if (done.track case final track?) {
    await model.send(engine.LibraryIntent.showTrack(root: root.id, track: track, details: false));
  } else if (done.tracks.isNotEmpty) {
    await model.send(const engine.LibraryIntent.clearSelection());
    await model.send(engine.LibraryIntent.pickMany(tracks: done.tracks, on_: true));
    await model.send(const engine.LibraryIntent.openDialog(tab: DialogTab.danger));
  }
}

class DuplicatesDialog extends StatefulWidget {
  const DuplicatesDialog({super.key, required this.model, required this.label});
  final LibraryModel model;

  /// The root's tab's name.
  final String label;

  @override
  State<DuplicatesDialog> createState() => _DuplicatesDialogState();
}

class _DuplicatesDialogState extends State<DuplicatesDialog> {
  /// The songs marked, in the order they were (none each time the dialog opens).
  List<String> marked = const [];

  void mark(String id, bool on) => setState(() {
    marked = on
        ? {...marked, id}.toList()
        : [
            for (final one in marked)
              if (one != id) one,
          ];
  });

  /// Every exact copy but the one kept.
  void markExtra(DuplicatesView view) => setState(() {
    marked = {
      ...marked,
      for (final set in view.exact)
        for (final copy in set.copies)
          if (copy.id != set.chosen) copy.id,
    }.toList();
  });

  @override
  Widget build(BuildContext context) {
    final view = widget.model.duplicates;
    void close([DuplicatesDone? done]) => Navigator.of(context).pop(done);
    final exact = view?.exact ?? const <DuplicateSet>[];
    final probable = view?.probable ?? const <DuplicateSet>[];
    final unchecked = view?.unchecked ?? 0;
    return DialogFrame(
      key: const ValueKey('duplicates-dialog'),
      eyebrow: words('duplicates.eyebrow'),
      title: words('duplicates.title', {'name': widget.label}),
      onClose: close,
      closeLabel: words('duplicates.close'),
      keys: [
        if (exact.isNotEmpty)
          wordKey(
            context,
            'duplicates-extra',
            words('duplicates.selectExtra'),
            variant: KeyVariant.ghost,
            onPressed: () => markExtra(view!),
          ),
        wordKey(context, 'duplicates-close', words('duplicates.close'), variant: KeyVariant.ghost, onPressed: close),
        wordKey(
          context,
          'duplicates-delete',
          counted('duplicates.delete', marked.length),
          danger: true,
          onPressed: marked.isEmpty ? null : () => close(DuplicatesDone.delete(marked)),
        ),
      ],
      // Nothing until the engine has said (the same turn it was asked).
      child: view == null
          ? const SizedBox.shrink()
          : Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                if (exact.isEmpty && probable.isEmpty) _note(context, words('duplicates.none')),
                if (unchecked > 0) _note(context, counted('duplicates.unchecked', unchecked)),
                if (exact.isNotEmpty)
                  _kind(
                    context,
                    legend: '${words('duplicates.exact')} · ${exact.length}',
                    hint: words('duplicates.exactHint'),
                    sets: exact,
                    exact: true,
                  ),
                if (probable.isNotEmpty)
                  _kind(
                    context,
                    legend: '${words('duplicates.probable')} · ${probable.length}',
                    hint: words('duplicates.probableHint'),
                    sets: probable,
                    exact: false,
                  ),
              ].separatedBy(SizedBox(height: context.rem(DeckRem.space5))),
            ),
    );
  }

  /// A kind of copies: its legend and hint, then its groups.
  Widget _kind(
    BuildContext context, {
    required String legend,
    required String hint,
    required List<DuplicateSet> sets,
    required bool exact,
  }) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      DeckText.legend(context, legend),
      _note(context, hint),
      for (final set in sets) _group(context, set, exact),
    ].separatedBy(SizedBox(height: context.rem(DeckRem.space3))),
  );

  /// A group: its song and artist, then its copies, ruled.
  Widget _group(BuildContext context, DuplicateSet set, bool exact) {
    final tone = context.tone;
    return Column(
      key: ValueKey('duplicates-group:${set.key}'),
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Text.rich(
          TextSpan(
            text: set.title,
            children: [
              if (set.artist.isNotEmpty)
                TextSpan(
                  text: ' — ${set.artist}',
                  style: TextStyle(color: tone.fgMuted, fontWeight: DeckType.weightRegular),
                ),
            ],
          ),
          style: DeckText.sans(context, weight: DeckType.weightBold),
        ),
        SizedBox(height: context.rem(DeckRem.space1)),
        DecoratedBox(
          decoration: BoxDecoration(
            border: Border(top: BorderSide(color: tone.border)),
          ),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [for (final copy in set.copies) _copy(context, copy, set.chosen == copy.id, exact)],
          ),
        ),
      ],
    );
  }

  /// A copy's row: its box, where it is, its facts, its flag (kept, or the best), its key to show it.
  /// Narrow (a phone), the facts and the flag go under where it is; wide, the facts take at most
  /// half the row, cut short past it.
  Widget _copy(BuildContext context, DuplicateCopy copy, bool chosen, bool exact) {
    final tone = context.tone;
    final on = marked.contains(copy.id);
    final at = exact ? 'dup' : 'dup-p';
    final flag = chosen ? (exact ? 'duplicates.kept' : 'duplicates.best') : null;
    final path = Text(copy.path, style: DeckText.mono(context, color: tone.fg));
    Text facts({required bool wraps}) => Text(
      [copy.facts, if (copy.cover) words('duplicates.cover')].join(' · '),
      maxLines: wraps ? null : 1,
      overflow: wraps ? null : TextOverflow.ellipsis,
      style: DeckText.sans(context, size: DeckRem.textXs, color: tone.fgMuted),
    );
    final gap = SizedBox(width: context.rem(DeckRem.space3));
    return Container(
      key: ValueKey('$at-row:${copy.id}'),
      constraints: BoxConstraints(minHeight: context.rem(context.rows.row)),
      padding: EdgeInsets.symmetric(horizontal: context.rem(DeckRem.space2)),
      decoration: BoxDecoration(
        color: on ? tone.badSoft : null,
        border: Border(bottom: BorderSide(color: tone.border)),
      ),
      child: LayoutBuilder(
        builder: (context, room) {
          final narrow = room.maxWidth < context.rem(30);
          return Row(
            children: [
              DeckCheck(
                key: ValueKey('$at:${copy.id}'),
                label: words('duplicates.mark', {'name': copy.path.split('/').last}),
                on: on,
                bare: true,
                onChanged: (value) => mark(copy.id, value),
              ),
              gap,
              if (narrow)
                Expanded(
                  child: Padding(
                    padding: EdgeInsets.symmetric(vertical: context.rem(DeckRem.space2)),
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      spacing: context.rem(DeckRem.space1),
                      children: [path, facts(wraps: true), if (flag != null) _flag(context, flag, exact)],
                    ),
                  ),
                )
              else ...[
                Expanded(child: path),
                gap,
                ConstrainedBox(
                  constraints: BoxConstraints(maxWidth: room.maxWidth / 2),
                  child: facts(wraps: false),
                ),
                gap,
                _flag(context, flag, exact),
              ],
              gap,
              DeckKey(
                key: ValueKey('$at-show:${copy.id}'),
                label: words('duplicates.show'),
                variant: KeyVariant.ghost,
                size: KeySize.sm,
                square: true,
                onPressed: () => Navigator.of(context).pop(DuplicatesDone.show(copy.id)),
                child: const Glyph(Glyphs.reveal),
              ),
            ],
          );
        },
      ),
    );
  }

  /// Kept, or the best. Wide, always there, empty on the rows that are neither, so the columns hold.
  Widget _flag(BuildContext context, String? said, bool exact) {
    final tone = context.tone;
    return Container(
      constraints: BoxConstraints(minWidth: context.rem(6)),
      padding: EdgeInsets.symmetric(vertical: 1, horizontal: context.rem(DeckRem.space2)),
      decoration: said == null
          ? null
          : BoxDecoration(
              color: exact ? tone.accentSoft : tone.sunken,
              borderRadius: BorderRadius.circular(DeckPx.radiusFull),
            ),
      child: Text(
        said == null ? '' : words(said),
        textAlign: TextAlign.center,
        maxLines: 1,
        softWrap: false,
        style: DeckText.sans(context, size: DeckRem.textXs, color: exact ? tone.accentInk : tone.fg),
      ),
    );
  }

  Widget _note(BuildContext context, String said) =>
      Text(said, style: DeckText.sans(context, color: context.tone.fgMuted));
}

extension on List<Widget> {
  /// The widgets with `gap` between each two.
  List<Widget> separatedBy(Widget gap) => [
    for (final (at, one) in indexed) ...[if (at > 0) gap, one],
  ];
}
