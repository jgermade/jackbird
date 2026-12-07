// Tabs (theme/default/components/tabs.html): tabs on the chassis, the open folders. The open one
// joins the panel below and carries the stripes. `compact`, at 720px and below: the open tab alone,
// with a caret, and every tab in its drop-down. Keys after the tabs (`end`), and at the bar's right
// end (`aside`).

import 'package:flutter/widgets.dart';

import 'theme.dart';

/// A tab: its id, its label, small mono text after it (a count).
class TabItem {
  const TabItem({required this.id, required this.label, this.meta = ''});
  final String id;
  final String label;
  final String meta;
}

class Tabs extends StatelessWidget {
  const Tabs({
    super.key,
    required this.items,
    required this.active,
    required this.onSelect,
    this.onClose,
    this.compact = false,
    this.onPicker,
    this.end = const [],
    this.aside = const [],
  });

  final List<TabItem> items;
  final String? active;
  final ValueChanged<String> onSelect;

  /// The close key's press; none, no close keys.
  final ValueChanged<String>? onClose;

  /// The open tab alone, with a caret: its press calls `onPicker`, which shows every tab.
  final bool compact;
  final VoidCallback? onPicker;

  /// Keys right after the tabs, that do not scroll.
  final List<Widget> end;

  /// Keys at the bar's right end, pushed along by the tabs and `end` when the bar is tight.
  final List<Widget> aside;

  @override
  Widget build(BuildContext context) {
    final tone = context.tone;
    final shown = compact
        ? items.where((item) => item.id == active).toList()
        : items;
    return DecoratedBox(
      decoration: BoxDecoration(
        gradient: LinearGradient(
          begin: Alignment.topCenter,
          end: Alignment.bottomCenter,
          colors: [tone.chassis, tone.chassisHi],
        ),
        border: Border(top: BorderSide(color: tone.border)),
      ),
      child: Padding(
        padding: EdgeInsets.only(top: context.rem(DeckRem.space2)),
        child: Row(
          crossAxisAlignment: CrossAxisAlignment.end,
          children: [
            Expanded(
              child: Row(
                crossAxisAlignment: CrossAxisAlignment.end,
                children: [
                  Flexible(
                    child: SingleChildScrollView(
                      scrollDirection: Axis.horizontal,
                      // With keys at the end, the gap before them is theirs (a padding cannot be negative).
                      padding: EdgeInsets.only(
                        left: context.rem(DeckRem.space3),
                        right: end.isEmpty ? context.rem(DeckRem.space3) : 0,
                      ),
                      child: Row(
                        crossAxisAlignment: CrossAxisAlignment.end,
                        children: [
                          for (final (at, item) in shown.indexed) ...[
                            if (at > 0)
                              SizedBox(width: context.rem(DeckRem.space1)),
                            _Tab(
                              item: item,
                              on: item.id == active,
                              caret: compact,
                              onPress: compact && onPicker != null
                                  ? onPicker!
                                  : () => onSelect(item.id),
                              onClose: compact || onClose == null
                                  ? null
                                  : () => onClose!(item.id),
                            ),
                          ],
                        ],
                      ),
                    ),
                  ),
                  if (end.isNotEmpty)
                    Padding(
                      padding: EdgeInsets.only(
                        left: context.rem(DeckRem.space2),
                        bottom: context.rem(DeckRem.space1),
                      ),
                      child: Row(children: end),
                    ),
                ],
              ),
            ),
            if (aside.isNotEmpty)
              Padding(
                padding: EdgeInsets.only(
                  left: context.rem(DeckRem.space2),
                  right: context.rem(DeckRem.space3),
                  bottom: context.rem(DeckRem.space1),
                ),
                child: Row(
                  spacing: context.rem(DeckRem.space2),
                  children: aside,
                ),
              ),
          ],
        ),
      ),
    );
  }
}

class _Tab extends StatelessWidget {
  const _Tab({
    required this.item,
    required this.on,
    required this.caret,
    required this.onPress,
    this.onClose,
  });

  final TabItem item;
  final bool on;
  final bool caret;
  final VoidCallback onPress;
  final VoidCallback? onClose;

  @override
  Widget build(BuildContext context) {
    final tone = context.tone;
    final corner = Radius.circular(context.rem(.3125));
    final stripe = context.rem(.25);
    final tab = DeckBox(
      color: on ? tone.surface : null,
      radius: BorderRadius.vertical(top: corner),
      border: on
          ? Border(
              top: BorderSide(color: tone.border),
              left: BorderSide(color: tone.border),
              right: BorderSide(color: tone.border),
            )
          : const Border(
              top: BorderSide(color: Color(0x00000000)),
              left: BorderSide(color: Color(0x00000000)),
              right: BorderSide(color: Color(0x00000000)),
            ),
      shadows: on
          ? [
              DeckShadow(
                x: 0,
                y: -context.rem(.125),
                blur: context.rem(.375),
                spread: 0,
                color: const Color(0x2E000000),
              ),
            ]
          : const [],
      child: Stack(
        clipBehavior: Clip.none,
        children: [
          Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              GestureDetector(
                behavior: HitTestBehavior.opaque,
                onTap: onPress,
                child: SizedBox(
                  height: context.rem(on ? 2.375 : 2),
                  child: Padding(
                    padding: EdgeInsets.symmetric(
                      horizontal: context.rem(DeckRem.space4),
                    ),
                    child: Row(
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        Text(
                          item.label,
                          softWrap: false,
                          style: DeckText.sans(
                            context,
                            weight: DeckType.weightMedium,
                            color: on ? tone.fg : tone.fgMuted,
                          ),
                        ),
                        if (item.meta.isNotEmpty) ...[
                          SizedBox(width: context.rem(DeckRem.space2)),
                          Text(item.meta, style: DeckText.mono(context)),
                        ],
                        if (caret) ...[
                          SizedBox(width: context.rem(DeckRem.space2)),
                          CustomPaint(
                            size: Size.square(context.rem(.625)),
                            painter: _Glyph(tone.fgMuted, caret: true),
                          ),
                        ],
                      ],
                    ),
                  ),
                ),
              ),
              if (onClose != null)
                Padding(
                  padding: EdgeInsets.only(right: context.rem(DeckRem.space2)),
                  child: Transform.translate(
                    offset: Offset(-context.rem(DeckRem.space2), 0),
                    child: GestureDetector(
                      behavior: HitTestBehavior.opaque,
                      onTap: onClose,
                      child: SizedBox.square(
                        dimension: context.rem(1.25),
                        child: Center(
                          child: CustomPaint(
                            size: Size.square(context.rem(.625)),
                            painter: _Glyph(tone.fgSubtle, caret: false),
                          ),
                        ),
                      ),
                    ),
                  ),
                ),
            ],
          ),
          if (on)
            Positioned(
              top: -1,
              left: -1,
              right: -1,
              height: stripe,
              child: ClipRRect(
                borderRadius: BorderRadius.vertical(top: corner),
                child: Row(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    for (final colour in [
                      tone.stripe1,
                      tone.stripe2,
                      tone.stripe3,
                    ])
                      Expanded(child: ColoredBox(color: colour)),
                  ],
                ),
              ),
            ),
        ],
      ),
    );
    return tab;
  }
}

/// The close key's ×, or the picker's caret, on a 10 × 10 grid.
class _Glyph extends CustomPainter {
  _Glyph(this.color, {required this.caret});
  final Color color;
  final bool caret;

  @override
  void paint(Canvas canvas, Size size) {
    final unit = size.width / 10;
    final paint = Paint()
      ..color = color
      ..style = PaintingStyle.stroke
      ..strokeWidth = 1.5 * unit
      ..strokeCap = StrokeCap.round
      ..strokeJoin = StrokeJoin.round;
    final path = Path();
    if (caret) {
      path
        ..moveTo(2 * unit, 3.5 * unit)
        ..lineTo(5 * unit, 6.5 * unit)
        ..lineTo(8 * unit, 3.5 * unit);
    } else {
      path
        ..moveTo(1.5 * unit, 1.5 * unit)
        ..lineTo(8.5 * unit, 8.5 * unit)
        ..moveTo(8.5 * unit, 1.5 * unit)
        ..lineTo(1.5 * unit, 8.5 * unit);
    }
    canvas.drawPath(path, paint);
  }

  @override
  bool shouldRepaint(_Glyph old) => old.color != color || old.caret != caret;
}
