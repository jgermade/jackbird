// The queue (P6 step 3), as `src/views/queue-dialog.html`, `queue-panel.html` and `queue-list.html`
// draw it: where it comes from, its tracks in their four parts (played, playing, queued on
// purpose, suggested: `LibraryModel.partOf`), each with its cover, title, artist and album, and
// its length (the bars on the one playing). A track tapped plays (`queueAt`); its key takes it out;
// the head's keys clear what comes next, what was played, or the whole queue. On a computer it is
// a dialog; on a phone a sheet over the panes, dragged down to close.

import 'package:material_ui/material_ui.dart';

import '../deck/deck.dart';
import '../engine/library.dart';
import '../engine/player.dart';
import '../src/rust/api/library.dart' as engine;
import '../src/rust/api/library_wire.dart' show PlaylistMode;
import 'cover.dart';
import 'frame.dart' show say, words;
import 'sheet.dart' show minutes, codecOf;

/// The words a part is headed with.
const partLabels = {
  QueuePart.played: 'queue.played',
  QueuePart.current: 'queue.playing',
  QueuePart.queued: 'queue.queued',
  QueuePart.suggested: 'queue.suggested',
};

/// Opens the queue: a dialog on a computer, a sheet on a phone. `deck` is the Deck it is drawn
/// with (a route is not under the page's own). Done once it is closed.
Future<void> showQueue(
  BuildContext context, {
  required LibraryModel model,
  required PlayerModel player,
  required bool phone,
}) {
  final deck = Deck.of(context);
  Widget drawn(BuildContext context) => Deck(
    tone: deck.tone,
    root: deck.root,
    rows: deck.rows,
    child: ListenableBuilder(
      listenable: Listenable.merge([model, player]),
      builder: (context, _) => QueuePanel(model: model, player: player),
    ),
  );
  if (phone) {
    return showModalBottomSheet<void>(
      context: context,
      isScrollControlled: true,
      showDragHandle: true,
      backgroundColor: deck.tone.surface,
      builder: (context) => FractionallySizedBox(heightFactor: .8, child: drawn(context)),
    );
  }
  return showDialog<void>(
    context: context,
    builder: (context) => Dialog(
      backgroundColor: Colors.transparent,
      child: ConstrainedBox(
        constraints: BoxConstraints(maxWidth: deck.root * 36, maxHeight: MediaQuery.sizeOf(context).height * .8),
        child: drawn(context),
      ),
    ),
  );
}

/// The queue's panel: its head (where it comes from, the track's place; its keys) and its list.
class QueuePanel extends StatelessWidget {
  const QueuePanel({super.key, required this.model, required this.player});
  final LibraryModel model;
  final PlayerModel player;

  @override
  Widget build(BuildContext context) {
    final queue = model.queue;
    final items = queue?.queue?.items ?? const [];
    final index = queue?.index ?? 0;
    final title = queue?.label == null ? words('queue.title') : say(queue!.label!);
    final eyebrow = items.isEmpty
        ? words('queue.title')
        : words('queue.eyebrow', {'position': '${index + 1}', 'total': '${items.length}'});
    // Glyphs alone, so the head keeps its room on a phone; their words are their labels.
    Widget action(String id, String label, String glyph, VoidCallback? onPressed) => DeckKey(
      key: ValueKey('queue-$id'),
      label: words(label),
      size: KeySize.sm,
      square: true,
      onPressed: onPressed,
      child: Glyph(glyph),
    );
    return Panel(
      key: const ValueKey('queue'),
      title: title,
      flush: true,
      actions: [
        // The queue as a playlist of the folder playing (the playlist dialog asks its name).
        action(
          'save',
          'queue.saveAsPlaylist',
          Glyphs.saveList,
          items.isEmpty
              ? null
              : () => model.send(
                  engine.LibraryIntent.openPlaylistDialog(
                    mode: PlaylistMode.queue,
                    root: items[index.clamp(0, items.length - 1)].rootId,
                    tracks: const [],
                    name: '',
                    label: '',
                    sub: true,
                  ),
                ),
        ),
        action(
          'upcoming',
          'queue.clearUpcoming',
          Glyphs.clearUpcoming,
          index < items.length - 1 ? () => model.send(const engine.LibraryIntent.clearUpcoming()) : null,
        ),
        action(
          'played',
          'queue.clearPlayed',
          Glyphs.clearPlayed,
          index > 0 ? () => model.send(const engine.LibraryIntent.clearPlayed()) : null,
        ),
        action(
          'new',
          'queue.new',
          Glyphs.newQueue,
          items.isEmpty ? null : () => model.send(const engine.LibraryIntent.clearQueue()),
        ),
      ],
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        mainAxisSize: MainAxisSize.min,
        children: [
          Padding(padding: EdgeInsets.all(context.rem(DeckRem.space2)), child: DeckText.legend(context, eyebrow)),
          Flexible(
            child: QueueList(model: model, player: player),
          ),
        ],
      ),
    );
  }
}

/// The queue's tracks, by part; only the rows in view are built.
class QueueList extends StatelessWidget {
  const QueueList({super.key, required this.model, required this.player});
  final LibraryModel model;
  final PlayerModel player;

  @override
  Widget build(BuildContext context) {
    final items = model.queue?.queue?.items ?? const [];
    if (items.isEmpty) {
      return Padding(
        padding: EdgeInsets.all(context.rem(DeckRem.space4)),
        child: Text(words('queue.empty'), style: DeckText.sans(context, color: context.tone.fgMuted)),
      );
    }
    // Each part's heading, then its rows, in the parts' order.
    final lines = <Object>[];
    for (final part in QueuePart.values) {
      final inPart = [
        for (var at = 0; at < items.length; at++)
          if (model.partOf(at) == part) at,
      ];
      if (inPart.isEmpty) continue;
      lines
        ..add(part)
        ..addAll(inPart);
    }
    final rootLabels = {for (final root in model.roots) root.id: root.label};
    final several = rootLabels.length > 1;
    return ListView.builder(
      key: const ValueKey('queue-rows'),
      shrinkWrap: true,
      itemCount: lines.length,
      itemBuilder: (context, line) => switch (lines[line]) {
        final QueuePart part => Padding(
          padding: EdgeInsets.fromLTRB(
            context.rem(DeckRem.space3),
            context.rem(DeckRem.space3),
            context.rem(DeckRem.space3),
            context.rem(DeckRem.space1),
          ),
          child: DeckText.legend(context, words(partLabels[part]!)),
        ),
        final int at => QueueRow(
          model: model,
          player: player,
          at: at,
          rootLabel: several ? rootLabels[items[at].rootId] : null,
        ),
        _ => const SizedBox.shrink(),
      },
    );
  }
}

/// Whether a track of the queue dragged from `from` can land at `to` (the web's `lands`): among the
/// upcoming ones (a played one too, which is played again), or a played one among the played. The
/// one playing does not move, and nothing takes its place.
bool queueLands(LibraryModel model, int from, int to) {
  final lifted = model.partOf(from);
  final under = model.partOf(to);
  final upcoming = under == QueuePart.queued || under == QueuePart.suggested;
  return lifted != QueuePart.current && (upcoming || (lifted == QueuePart.played && under == QueuePart.played));
}

/// A track dropped at `to`: moved there, into that row's part (queued on purpose, or not).
void dropInQueue(LibraryModel model, int from, int to) {
  if (from == to || !queueLands(model, from, to)) return;
  model.send(engine.LibraryIntent.moveInQueue(from: from, to: to, queued: model.partOf(to) == QueuePart.queued));
}

/// A row's grip, its cover, and the cover of the one playing, in rem (queue-list.html's grid).
const _gripRem = 1.25;
const _coverRem = 2.25;
const _playingCoverRem = 3.0;

/// One track of the queue: dragged by its grip, a row it can land on marked.
class QueueRow extends StatelessWidget {
  const QueueRow({super.key, required this.model, required this.player, required this.at, this.rootLabel});
  final LibraryModel model;
  final PlayerModel player;
  final int at;

  /// Its folder's name, when several are open.
  final String? rootLabel;

  @override
  Widget build(BuildContext context) {
    final tone = context.tone;
    final item = model.queue!.queue!.items[at];
    final track = model.tracks[item.rootId]?[item.trackId];
    final current = model.partOf(at) == QueuePart.current;
    final title = track == null
        ? item.trackId.split('/').last
        : (track.metadata.title.isEmpty ? track.name : track.metadata.title);
    final line = [
      if (track != null) track.metadata.artist.isEmpty ? words('album.unknownArtist') : track.metadata.artist,
      if (track != null && track.metadata.album.isNotEmpty) track.metadata.album,
    ].join(' - ');
    final sub = track == null ? words('queue.missing') : (rootLabel == null ? line : '$line · $rootLabel');
    final length = track?.audio?.durationMs;
    final codec = track == null ? '' : codecOf(track);
    Widget row(bool over, bool before) => GestureDetector(
      key: ValueKey('queue:$at'),
      behavior: HitTestBehavior.opaque,
      onTap: () => model.send(engine.LibraryIntent.queueAt(at: at)),
      child: Container(
        height: context.rem(context.rows.rowQueue),
        decoration: BoxDecoration(
          color: current ? tone.accentSoft : null,
          // Where it would land: a line before the row (moving up) or after it (moving down).
          border: over
              ? Border(
                  top: before ? BorderSide(color: tone.accent, width: 2) : BorderSide.none,
                  bottom: before ? BorderSide.none : BorderSide(color: tone.accent, width: 2),
                )
              : null,
        ),
        padding: EdgeInsets.symmetric(horizontal: context.rem(DeckRem.space3)),
        child: Row(
          children: [
            // The grip, then the cover, as the web's grid (queue-list.html). The one playing has no
            // grip: its larger cover takes the grip's room and the cover's, its right edge on the
            // others'.
            if (current)
              SizedBox(
                width: context.rem(_gripRem + DeckRem.space3 + _coverRem),
                child: Align(
                  alignment: Alignment.centerRight,
                  child: Cover(
                    root: item.rootId,
                    cover: track?.metadata.coverDataUrl,
                    size: _playingCoverRem,
                    band: true,
                  ),
                ),
              )
            else ...[
              Draggable<int>(
                key: ValueKey('queue-grip:$at'),
                data: at,
                axis: Axis.vertical,
                feedback: Material(
                  color: tone.surface,
                  elevation: 4,
                  child: Padding(
                    padding: EdgeInsets.all(context.rem(DeckRem.space2)),
                    child: Text(title, style: DeckText.sans(context, weight: DeckType.weightMedium)),
                  ),
                ),
                child: MouseRegion(
                  cursor: SystemMouseCursors.grab,
                  child: SizedBox(
                    width: context.rem(_gripRem),
                    height: context.rem(context.rows.rowQueue),
                    child: Center(child: Glyph(Glyphs.grip, size: .75, color: tone.fgSubtle)),
                  ),
                ),
              ),
              SizedBox(width: context.rem(DeckRem.space3)),
              Cover(root: item.rootId, cover: track?.metadata.coverDataUrl, size: _coverRem, band: true),
            ],
            SizedBox(width: context.rem(DeckRem.space3)),
            Expanded(
              child: Column(
                mainAxisAlignment: MainAxisAlignment.center,
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(
                    title,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: DeckText.sans(
                      context,
                      size: DeckRem.textMd,
                      weight: current ? DeckType.weightBold : DeckType.weightMedium,
                      color: track == null ? tone.fgSubtle : tone.fg,
                    ),
                  ),
                  Text(
                    sub,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: DeckText.sans(context, color: tone.fgMuted),
                  ),
                ],
              ),
            ),
            SizedBox(width: context.rem(DeckRem.space2)),
            if (current && player.playing)
              const EqBars()
            else if (length != null && length > 0)
              Text(minutes(length), style: DeckText.mono(context, color: codecInk(tone, codec))),
            SizedBox(width: context.rem(DeckRem.space2)),
            // The one playing stays: another becomes current first.
            if (current)
              SizedBox(width: context.rem(DeckRem.controlSm))
            else
              DeckKey(
                key: ValueKey('queue-remove:$at'),
                label: words('queue.remove', {'title': title}),
                variant: KeyVariant.ghost,
                size: KeySize.sm,
                square: true,
                onPressed: () => model.send(engine.LibraryIntent.removeFromQueue(at: at)),
                child: const Glyph(Glyphs.close, size: .625),
              ),
          ],
        ),
      ),
    );
    return DragTarget<int>(
      onWillAcceptWithDetails: (details) => details.data != at && queueLands(model, details.data, at),
      onAcceptWithDetails: (details) => dropInQueue(model, details.data, at),
      builder: (context, candidates, _) => row(candidates.isNotEmpty, candidates.isNotEmpty && candidates.first! > at),
    );
  }
}

/// A codec's ink, as a length takes it (its family's colour).
Color codecInk(DeckTone tone, String codec) => switch (CodecMark.codecOf(codec)) {
  'flac' => tone.codecFlacInk,
  'mp3' => tone.codecMp3Ink,
  'aac' => tone.codecAacInk,
  'alac' => tone.codecAlacInk,
  'pcm' => tone.codecPcmInk,
  'ogg' => tone.codecOggInk,
  _ => tone.codecOtherInk,
};
