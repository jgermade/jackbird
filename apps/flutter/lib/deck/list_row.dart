// ListRow (theme/default/components/list-row.html): one row of the library tree, a folder or a
// track. The slice's part of it: the glyph (a folder, open or not; a track's codec mark or a disc;
// or a selectable track's SelectBox), the lead (a track number), the title and a line under it, the
// meta at its end, a playable track's cue (▶, or the bars on the one playing); chosen, current,
// playing and muted. A picture in place of the glyph (`cover`: an album's, an artist's, round; a
// track's own, under its box), or the room for one (`framed`), so the rows line up. The action
// slot comes with the views that use it.

import 'package:flutter/foundation.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_svg/flutter_svg.dart';

import 'codec_mark.dart';
import 'theme.dart';

const _folder =
    '<svg viewBox="0 0 16 16"><path d="M1.5 3.5h4.2l1.4 1.6h7.4v8.4h-13z" fill="none" stroke="black" stroke-width="1.2" stroke-linejoin="round"/></svg>';
const _open =
    '<svg viewBox="0 0 16 16"><path d="M1.5 13V3.5h4.2l1.4 1.6h5.4v2.2M1.5 13l2.1-5.7h11.1L12.6 13z" fill="none" stroke="black" stroke-width="1.2" stroke-linejoin="round"/></svg>';
// A group's glyph in the views (list-row.html's `glyph`): an artist, an album, the liked songs,
// all of them, a playlist.
const _artist =
    '<svg viewBox="0 0 16 16"><g fill="none" stroke="black" stroke-width="1.2" stroke-linecap="round"><circle cx="8" cy="5.25" r="2.5"/><path d="M3 13.75c.6-2.6 2.6-4 5-4s4.4 1.4 5 4"/></g></svg>';
const _album =
    '<svg viewBox="0 0 16 16"><circle cx="8" cy="8" r="6" fill="none" stroke="black" stroke-width="1.2"/><circle cx="8" cy="8" r="1.4" fill="black"/></svg>';
const _liked =
    '<svg viewBox="0 0 16 16"><path d="M8 13.5S2 9.9 2 5.9C2 4 3.4 2.6 5.2 2.6c1.2 0 2.2.6 2.8 1.6.6-1 1.6-1.6 2.8-1.6C12.6 2.6 14 4 14 5.9c0 4-6 7.6-6 7.6z" fill="none" stroke="black" stroke-width="1.2" stroke-linejoin="round"/></svg>';
const _songs =
    '<svg viewBox="0 0 16 16"><path d="M6 12.5V3.75l7.25-1.5v8.75" fill="none" stroke="black" stroke-width="1.2" stroke-linejoin="round"/><circle cx="4.5" cy="12.5" r="1.6" fill="black"/><circle cx="11.75" cy="11" r="1.6" fill="black"/></svg>';
const _playlist =
    '<svg viewBox="0 0 16 16"><g fill="none" stroke="black" stroke-width="1.2" stroke-linecap="round"><path d="M2 4h8M2 7.5h8M2 11h5M12.25 12.5V5.5l2-.75"/></g><circle cx="11" cy="12.5" r="1.3" fill="black"/></svg>';

/// A folder's glyph: a folder (open or not), or a view's group.
enum RowGlyph { folder, artist, album, liked, songs, playlist }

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
    this.glyph = RowGlyph.folder,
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
    this.cover,
    this.framed = false,
    this.round = false,
    this.onSelect,
    this.onToggle,
    this.onPick,
  });

  final bool folder;

  /// A folder's glyph (a view's group: an artist, an album…).
  final RowGlyph glyph;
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

  /// A picture in place of the glyph: a folder's (an album's cover, an artist's picture), or a
  /// track's own cover, under its box.
  final ImageProvider? cover;

  /// The room for a picture even without one (its glyph in a frame), lined up with those that have.
  final bool framed;

  /// The picture (or its frame) round: an artist's.
  final bool round;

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
    // A picture's room (`.covered`): 1.75rem, a whole even number of pixels as the web's.
    final roomy = row.cover != null || row.framed;
    final coverSide = (context.rem(1.75) / 2).round() * 2.0;
    final marked = !row.folder && !roomy && row.format.isNotEmpty;
    // A selectable track with a number and no picture's room: the number in its box, which always
    // shows (`list-row.html`'s `.numbered`), and not beside the title.
    final numbered = pickable && !roomy && boxNumber(row.lead).isNotEmpty;
    final iconWidth = numbered
        ? context.rem(2)
        : roomy
        ? coverSide
        : context.rem(marked ? 1.75 : 1.125);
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
        !row.folder
            ? _disc
            : switch (row.glyph) {
                RowGlyph.folder => row.expanded ? _open : _folder,
                RowGlyph.artist => _artist,
                RowGlyph.album => _album,
                RowGlyph.liked => _liked,
                RowGlyph.songs => _songs,
                RowGlyph.playlist => _playlist,
              },
        width: context.rem(1),
        height: context.rem(1),
        colorFilter: ColorFilter.mode(tone.fgMuted, BlendMode.srcIn),
      );
    }
    // The picture, or its frame without one: the key's corners, round for an artist; ringed.
    Widget? picture;
    if (roomy) {
      final radius = row.round ? null : BorderRadius.circular(context.rem(DeckRem.radiusKey));
      final shape = row.round ? BoxShape.circle : BoxShape.rectangle;
      final cover = row.cover;
      picture = cover == null
          ? Container(
              width: coverSide,
              height: coverSide,
              decoration: BoxDecoration(
                color: tone.sunken,
                shape: shape,
                borderRadius: radius,
                border: Border.all(color: tone.border, width: DeckPx.borderWidth),
              ),
              // A folder's glyph in its frame; a track's frame is empty.
              child: row.folder ? Center(child: glyph) : null,
            )
          : Container(
              width: coverSide,
              height: coverSide,
              foregroundDecoration: BoxDecoration(
                shape: shape,
                borderRadius: radius,
                border: Border.all(color: tone.border, width: DeckPx.borderWidth),
              ),
              child: ClipPath(
                clipper: ShapeBorderClipper(
                  shape: row.round
                      ? const CircleBorder()
                      : RoundedRectangleBorder(borderRadius: radius!),
                ),
                child: Image(
                  image: ResizeImage(
                    cover,
                    width: (coverSide * MediaQuery.devicePixelRatioOf(context)).ceil(),
                  ),
                  fit: BoxFit.cover,
                  errorBuilder: (_, _, _) => const SizedBox.shrink(),
                ),
              ),
            );
      if (row.folder) glyph = picture;
    }
    if (numbered) {
      glyph = GestureDetector(
        behavior: HitTestBehavior.opaque,
        onTap: row.onPick,
        child: SelectBox(chosen: row.chosen, number: row.lead),
      );
    } else if (pickable) {
      final boxShown = !pointer || hovered || row.chosen || row.current;
      final note = marked
          ? glyph
          : SvgPicture.string(
              _note,
              width: context.rem(1),
              height: context.rem(1),
              colorFilter: ColorFilter.mode(tone.fgSubtle, BlendMode.srcIn),
            );
      final box = GestureDetector(
        behavior: HitTestBehavior.opaque,
        onTap: row.onPick,
        child: Transform.scale(
          scale: .75,
          child: Opacity(
            opacity: row.chosen || row.current || hovered ? 1 : .55,
            child: SelectBox(chosen: row.chosen),
          ),
        ),
      );
      // A track with a picture's room: its box over the picture (or the frame), shown as on any
      // row; no glyph.
      glyph = picture != null
          ? Stack(
              alignment: Alignment.center,
              children: [picture, if (boxShown) box],
            )
          : boxShown
          ? box
          : (pointer ? note : const SizedBox.shrink());
    } else if (!row.folder && picture != null) {
      glyph = picture;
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
    final labelled = row.lead.isEmpty || numbered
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
        : context.rem(row.sub.isNotEmpty ? context.rows.rowTwo : context.rows.row);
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

/// A track's number as a box holds it: "03/12" is 3; one with no digits first, as it is.
String boxNumber(String number) {
  final text = number.trim();
  final digits = RegExp(r'^\d+').stringMatch(text);
  return digits != null ? '${int.parse(digits)}' : text.split('/').first.trim();
}

/// A box to choose a row by (select-box.html): a well when not chosen, the accent with a tick when
/// chosen.
class SelectBox extends StatelessWidget {
  const SelectBox({super.key, this.chosen = false, this.number = ''});
  final bool chosen;

  /// A track's number, drawn inside a larger box (`select-box.html`'s `number`): its border
  /// light and no well, no tick; chosen, filled in the accent with no border.
  final String number;

  @override
  Widget build(BuildContext context) {
    final tone = context.tone;
    final shown = boxNumber(number);
    if (shown.isNotEmpty) {
      final side = context.rem(1.25);
      return DeckBox(
        height: side,
        color: chosen ? tone.accent : tone.field,
        radius: BorderRadius.circular(context.rem(DeckRem.radiusKey)),
        border: Border.all(
          color: chosen
              ? const Color(0x00000000)
              : tone.border.withValues(alpha: tone.border.a * .55),
          width: DeckPx.borderWidth,
        ),
        padding: EdgeInsets.symmetric(horizontal: context.rem(.125)),
        child: ConstrainedBox(
          constraints: BoxConstraints(
            minWidth: side - context.rem(.25) - 2 * DeckPx.borderWidth,
          ),
          child: Center(
            widthFactor: 1,
            child: Text(
              shown,
              style: DeckText.mono(
                context,
                size: DeckRem.textMd,
                color: chosen ? tone.onAccent : tone.fg,
              ).copyWith(height: 1),
            ),
          ),
        ),
      );
    }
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
