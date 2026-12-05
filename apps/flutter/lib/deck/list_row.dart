// ListRow (theme/default/components/list-row.html): one row of the library tree, a folder or a
// track. The slice's part of it: the glyph (a folder, open or not; a track's codec mark or a disc;
// or a selectable track's SelectBox), the lead (a track number), the title and a line under it, the
// meta at its end, a playable track's cue (▶, or the bars on the one playing); chosen, current,
// playing and muted. Covers and the action slot come with the views that use them.

import 'package:flutter/foundation.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_svg/flutter_svg.dart';

import 'codec_mark.dart';
import 'theme.dart';

const _folder =
    '<svg viewBox="0 0 16 16"><path d="M1.5 3.5h4.2l1.4 1.6h7.4v8.4h-13z" fill="none" stroke="black" stroke-width="1.2" stroke-linejoin="round"/></svg>';
const _open =
    '<svg viewBox="0 0 16 16"><path d="M1.5 13V3.5h4.2l1.4 1.6h5.4v2.2M1.5 13l2.1-5.7h11.1L12.6 13z" fill="none" stroke="black" stroke-width="1.2" stroke-linejoin="round"/></svg>';
const _note =
    '<svg viewBox="0 0 16 16"><path d="M6.25 12.25V3.5l6.5-1.5v2.75L6.25 6.25" fill="none" stroke="black" stroke-width="1.2" stroke-linejoin="round"/><circle cx="4.5" cy="12.25" r="1.85" fill="black"/></svg>';
const _play =
    '<svg viewBox="0 0 16 16"><path d="M4.5 3v10L13 8z" fill="black"/></svg>';
const _disc =
    '<svg viewBox="0 0 16 16"><circle cx="8" cy="8" r="6" fill="none" stroke="black" stroke-width="1.2"/><circle cx="8" cy="8" r="1.6" fill="black"/></svg>';

class ListRow extends StatefulWidget {
  const ListRow({
    super.key,
    this.folder = false,
    this.depth = 0,
    this.expanded = false,
    this.chosen = false,
    this.current = false,
    this.playing = false,
    this.muted = false,
    this.lead = '',
    required this.label,
    this.sub = '',
    this.meta = '',
    this.format = '',
    this.height,
    this.selectable = false,
    this.playable = false,
    this.onSelect,
    this.onToggle,
    this.onPick,
  });

  final bool folder;
  final int depth;
  final bool expanded;

  /// Its selection.
  final bool chosen;

  /// The row the keyboard is on, apart from the selection.
  final bool current;
  final bool playing;

  /// It stands for something missing.
  final bool muted;

  /// A small mono prefix (a track number).
  final String lead;
  final String label;

  /// A second line under the label (a track's artist).
  final String sub;
  final String meta;

  /// A track's format: its mark in its glyph's place.
  final String format;

  /// Every row this tall, in rem (a list drawn a window at a time); none, as tall as the density.
  final double? height;
  final VoidCallback? onSelect;

  /// A track with a SelectBox in its glyph's place, for a list whose press plays: the box's press
  /// is `onPick`.
  final bool selectable;
  final VoidCallback? onPick;

  /// A track that ends in a cue: ▶ (on a pointer, only while pointed at), the bars while playing.
  final bool playable;

  /// A folder's glyph (or the room left of it) pressed: open or close it.
  final VoidCallback? onToggle;

  @override
  State<ListRow> createState() => _ListRowState();
}

class _ListRowState extends State<ListRow> {
  bool hovered = false;
  bool pressed = false;

  @override
  Widget build(BuildContext context) {
    final row = widget;
    final tone = context.tone;
    final indent = row.folder ? row.depth : (row.depth - 1).clamp(0, 1 << 20);
    // A pointer's layout (wider than 720px): a selectable row's box only while pointed at or chosen,
    // its glyph otherwise; a phone's, the box always (smaller and faded unless chosen).
    final pointer = MediaQuery.sizeOf(context).width > 720;
    // A computer's pointer hovers (the web's `hover: hover`): the ▶ shows only on the row pointed
    // at. A phone's touch does not: it is always there.
    final hovers = switch (defaultTargetPlatform) {
      TargetPlatform.linux ||
      TargetPlatform.macOS ||
      TargetPlatform.windows => true,
      _ => false,
    };
    final pickable = !row.folder && row.selectable;
    final marked = !row.folder && row.format.isNotEmpty;
    final iconWidth = context.rem(marked ? 1.75 : 1.125);
    final gap = context.rem(DeckRem.space2);
    final left = context.rem(DeckRem.space3 + .1875 + indent);
    final right = context.rem(row.folder ? 1.125 - .5 : DeckRem.space3);
    final ground = row.chosen
        ? tone.accentSoft
        : pressed
        ? tone.sunken
        : (hovered || row.current)
        ? tone.hover
        : null;
    final ink = row.playing
        ? tone.accentInk
        : row.muted
        ? tone.fgSubtle
        : tone.fg;
    final weight = row.folder || row.playing
        ? DeckType.weightBold
        : DeckType.weightRegular;
    final italic = row.muted ? FontStyle.italic : FontStyle.normal;

    Widget glyph;
    if (marked) {
      glyph = Opacity(
        opacity: .7,
        child: CodecMark(
          format: row.format,
          em: context.rem(.5625),
          size: 1.2,
          tinted: true,
        ),
      );
    } else {
      glyph = SvgPicture.string(
        row.folder ? (row.expanded ? _open : _folder) : _disc,
        width: context.rem(1),
        height: context.rem(1),
        colorFilter: ColorFilter.mode(tone.fgMuted, BlendMode.srcIn),
      );
    }
    if (pickable) {
      final boxShown = !pointer || hovered || row.chosen || row.current;
      final note = marked
          ? glyph
          : SvgPicture.string(
              _note,
              width: context.rem(1),
              height: context.rem(1),
              colorFilter: ColorFilter.mode(tone.fgSubtle, BlendMode.srcIn),
            );
      glyph = boxShown
          ? GestureDetector(
              behavior: HitTestBehavior.opaque,
              onTap: row.onPick,
              child: Transform.scale(
                scale: .75,
                child: Opacity(
                  opacity: row.chosen || row.current || hovered ? 1 : .55,
                  child: SelectBox(chosen: row.chosen),
                ),
              ),
            )
          : (pointer ? note : const SizedBox.shrink());
    }
    final icon = SizedBox(
      width: iconWidth,
      child: Center(child: glyph),
    );

    final title = Text(
      row.label,
      maxLines: 1,
      overflow: TextOverflow.ellipsis,
      style: DeckText.sans(
        context,
        weight: weight,
        color: ink,
      ).copyWith(fontStyle: italic),
    );
    final label = Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        title,
        if (row.sub.isNotEmpty) ...[
          SizedBox(height: context.rem(.0625)),
          Text(
            row.sub,
            maxLines: 1,
            overflow: TextOverflow.ellipsis,
            style: DeckText.sans(
              context,
              size: DeckRem.textXs,
              weight: DeckType.weightLight,
              color: tone.fgMuted,
            ),
          ),
        ],
      ],
    );
    final labelled = row.lead.isEmpty
        ? label
        : Row(
            children: [
              ConstrainedBox(
                constraints: BoxConstraints(
                  minWidth: 1.5 * context.rem(DeckRem.textXs),
                ),
                child: Text(row.lead, style: DeckText.mono(context)),
              ),
              SizedBox(width: gap),
              Expanded(child: label),
            ],
          );

    final height = row.height != null
        ? context.rem(row.height!)
        : context.rem(row.sub.isNotEmpty ? DeckRem.rowTwo : DeckRem.row);
    Widget body = Container(
      height: height,
      color: ground,
      foregroundDecoration: row.current && !row.chosen
          ? BoxDecoration(border: Border.all(color: tone.borderStrong))
          : null,
      padding: EdgeInsets.only(left: left, right: right),
      child: Row(
        children: [
          if (row.folder && row.onToggle != null)
            GestureDetector(
              behavior: HitTestBehavior.opaque,
              onTap: row.onToggle,
              child: icon,
            )
          else
            icon,
          SizedBox(width: gap),
          Expanded(child: labelled),
          if (row.meta.isNotEmpty) ...[
            SizedBox(width: gap),
            Text(
              row.meta,
              style: DeckText.mono(
                context,
                color: row.muted ? tone.fgSubtle : null,
              ).copyWith(fontStyle: italic),
            ),
          ],
          if (!row.folder && (row.playable || row.playing)) ...[
            SizedBox(width: gap),
            SizedBox(
              width: context.rem(1.5),
              child: Center(
                child: row.playing
                    ? const EqBars()
                    : Opacity(
                        opacity: !hovers || hovered ? 1 : 0,
                        child: SvgPicture.string(
                          _play,
                          width: context.rem(.75),
                          height: context.rem(.75),
                          colorFilter: ColorFilter.mode(
                            tone.fgMuted,
                            BlendMode.srcIn,
                          ),
                        ),
                      ),
              ),
            ),
          ],
        ],
      ),
    );
    return MouseRegion(
      onEnter: (_) => setState(() => hovered = true),
      onExit: (_) => setState(() => hovered = false),
      cursor: SystemMouseCursors.click,
      child: GestureDetector(
        behavior: HitTestBehavior.opaque,
        onTapDown: (_) => setState(() => pressed = true),
        onTapUp: (_) => setState(() => pressed = false),
        onTapCancel: () => setState(() => pressed = false),
        onTap: row.onSelect,
        child: body,
      ),
    );
  }
}

/// A box to choose a row by (select-box.html): a well when not chosen, the accent with a tick when
/// chosen.
class SelectBox extends StatelessWidget {
  const SelectBox({super.key, this.chosen = false});
  final bool chosen;

  @override
  Widget build(BuildContext context) {
    final tone = context.tone;
    final size = context.rem(1);
    return DeckBox(
      width: size,
      height: size,
      color: chosen ? tone.accent : tone.field,
      radius: BorderRadius.circular(2),
      border: Border.all(
        color: chosen ? tone.accentHover : tone.borderStrong,
        width: DeckPx.borderWidth,
      ),
      shadows: chosen ? const [] : tone.wellShadow,
      child: chosen
          ? CustomPaint(painter: _Tick(tone.onAccent, context.rem(1)))
          : null,
    );
  }
}

/// The tick: a .25 × .5rem corner, two pixels thick, turned 45°.
class _Tick extends CustomPainter {
  _Tick(this.color, this.rem);
  final Color color;
  final double rem;

  @override
  void paint(Canvas canvas, Size size) {
    canvas.translate(size.width / 2, size.height / 2 - 1);
    canvas.rotate(0.785398);
    final w = .25 * rem;
    final h = .5 * rem;
    final paint = Paint()
      ..color = color
      ..style = PaintingStyle.stroke
      ..strokeWidth = 2;
    canvas.drawPath(
      Path()
        ..moveTo(w / 2 - 1, -h / 2)
        ..lineTo(w / 2 - 1, h / 2 - 1)
        ..lineTo(-w / 2, h / 2 - 1),
      paint,
    );
  }

  @override
  bool shouldRepaint(_Tick old) => old.color != color || old.rem != rem;
}

/// Three level bars that mark the track playing (eq-bars.html), still: each at .4 of its height.
class EqBars extends StatelessWidget {
  const EqBars({super.key});

  @override
  Widget build(BuildContext context) {
    final height = context.rem(.75);
    final width = context.rem(.8125);
    // .1875rem each, 2px apart: narrower where the root is small, so the three fit.
    final bar = [
      context.rem(.1875),
      (width - 4) / 3,
    ].reduce((a, b) => a < b ? a : b);
    return SizedBox(
      width: width,
      height: height,
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.end,
        mainAxisAlignment: MainAxisAlignment.spaceBetween,
        children: [
          for (final _ in [0, 1, 2]) ...[
            Container(
              width: bar,
              height: height * .4,
              color: context.tone.accent,
            ),
          ],
        ],
      ),
    );
  }
}
