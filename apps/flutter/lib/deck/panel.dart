// Panel, Led and Display (theme/default/components/{panel,led,display}.html), drawn from tokens.

import 'package:flutter/widgets.dart';

import 'theme.dart';

/// A panel with a chassis head: the title printed on a strip at the top, `actions` at its right,
/// the body, and a `foot`. `flush` drops the body's padding, for a list.
class Panel extends StatelessWidget {
  const Panel({
    super.key,
    this.title = '',
    this.actions = const [],
    this.flush = false,
    this.foot,
    required this.child,
  });

  final String title;
  final List<Widget> actions;
  final bool flush;
  final Widget? foot;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final tone = context.tone;
    final radius = context.rem(DeckRem.radiusMd);
    final hasHead = title.isNotEmpty || actions.isNotEmpty;
    return DeckBox(
      color: tone.surface,
      radius: BorderRadius.circular(radius),
      border: Border.all(color: tone.border, width: DeckPx.borderWidth),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        mainAxisSize: MainAxisSize.min,
        children: [
          if (hasHead)
            DeckBox(
              gradient: LinearGradient(
                begin: Alignment.topCenter,
                end: Alignment.bottomCenter,
                colors: [tone.chassisHi, tone.chassis],
              ),
              radius: BorderRadius.vertical(top: Radius.circular(radius - 1)),
              border: Border(
                bottom: BorderSide(
                  color: tone.chassisLo,
                  width: DeckPx.borderWidth,
                ),
              ),
              padding: EdgeInsets.symmetric(
                vertical: context.rem(DeckRem.space1),
                horizontal: context.rem(DeckRem.space4),
              ),
              child: ConstrainedBox(
                constraints: BoxConstraints(
                  minHeight:
                      context.rem(2.25) - 2 * context.rem(DeckRem.space1) - 1,
                ),
                child: Row(
                  children: [
                    Expanded(child: DeckText.legend(context, title)),
                    for (final action in actions) ...[
                      SizedBox(width: context.rem(DeckRem.space2)),
                      action,
                    ],
                  ],
                ),
              ),
            ),
          Flexible(
            fit: FlexFit.loose,
            child: Padding(
              padding: flush
                  ? EdgeInsets.zero
                  : EdgeInsets.all(context.rem(DeckRem.space4)),
              child: child,
            ),
          ),
          if (foot != null)
            DecoratedBox(
              decoration: BoxDecoration(
                border: Border(top: BorderSide(color: tone.border)),
              ),
              child: Padding(
                padding: EdgeInsets.symmetric(
                  vertical: context.rem(DeckRem.space3),
                  horizontal: context.rem(DeckRem.space4),
                ),
                child: foot,
              ),
            ),
        ],
      ),
    );
  }
}

/// What an LED's colour is.
enum LedTone { accent, ok, warn, bad }

/// A small indicator light. Decorative: what it means is said in words beside it.
class Led extends StatelessWidget {
  const Led({super.key, this.on = false, this.tone = LedTone.accent});
  final bool on;
  final LedTone tone;

  @override
  Widget build(BuildContext context) {
    final colours = context.tone;
    final lit = switch (tone) {
      LedTone.accent => colours.accent,
      LedTone.ok => colours.okLed,
      LedTone.warn => colours.warnLed,
      LedTone.bad => colours.badLed,
    };
    final size = context.rem(.375);
    return DeckBox(
      width: size,
      height: size,
      color: on ? lit : colours.ledOff,
      radius: BorderRadius.circular(size),
      shadows: on
          ? [DeckShadow(x: 0, y: 0, blur: size, spread: 0, color: lit)]
          : colours.ledInset,
    );
  }
}

/// The display window, where state is shown: an LCD in Silver, a VFD in Graphite, its dot grid
/// unlit behind. `joined`: something is joined to its right edge, so its right corners are square.
class Display extends StatelessWidget {
  const Display({super.key, this.joined = false, required this.children});
  final bool joined;
  final List<Widget> children;

  @override
  Widget build(BuildContext context) {
    final tone = context.tone;
    final key = context.rem(DeckRem.radiusKey);
    BorderRadius corners(double radius) => joined
        ? BorderRadius.horizontal(left: Radius.circular(radius))
        : BorderRadius.circular(radius);
    final gap = context.rem(DeckRem.space1);
    return DeckBox(
      color: tone.displayRim,
      radius: corners(key + 2),
      padding: const EdgeInsets.all(1),
      child: ClipRRect(
        borderRadius: corners(key + 1),
        child: CustomPaint(
          painter: _DotGrid(
            tone.displayBg,
            tone.displayDim,
            context.rem(DeckRem.displayDot),
          ),
          child: DeckBox(
            radius: corners(key + 1),
            shadows: tone.displayInset,
            padding: EdgeInsets.symmetric(
              vertical: context.rem(DeckRem.space2),
              horizontal: context.rem(DeckRem.space3),
            ),
            child: DefaultTextStyle.merge(
              style: TextStyle(
                color: tone.displayFg,
                shadows: [
                  for (final glow in tone.displayGlow)
                    Shadow(
                      offset: Offset(glow.x, glow.y),
                      blurRadius: glow.blur,
                      color: glow.color,
                    ),
                ],
              ),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                mainAxisSize: MainAxisSize.min,
                children: [
                  for (final (at, child) in children.indexed) ...[
                    if (at > 0) SizedBox(height: gap),
                    child,
                  ],
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }
}

/// The display's ground and its unlit dots (`radial-gradient(dim .9px, transparent 1.1px)` on a
/// grid of `--mm-display-dot`).
class _DotGrid extends CustomPainter {
  _DotGrid(this.ground, this.dot, this.pitch);
  final Color ground;
  final Color dot;
  final double pitch;

  @override
  void paint(Canvas canvas, Size size) {
    canvas.drawRect(Offset.zero & size, Paint()..color = ground);
    final paint = Paint()..color = dot;
    for (var y = pitch / 2; y < size.height; y += pitch) {
      for (var x = pitch / 2; x < size.width; x += pitch) {
        canvas.drawCircle(Offset(x, y), 1, paint);
      }
    }
  }

  @override
  bool shouldRepaint(_DotGrid old) =>
      old.ground != ground || old.dot != dot || old.pitch != pitch;
}

/// `.mm-display-row`: a row of a display with its ends apart.
class DisplayRow extends StatelessWidget {
  const DisplayRow({super.key, required this.children});
  final List<Widget> children;

  @override
  Widget build(BuildContext context) => Row(
    mainAxisAlignment: MainAxisAlignment.spaceBetween,
    children: [
      for (final (at, child) in children.indexed) ...[
        if (at > 0) SizedBox(width: context.rem(DeckRem.space3)),
        child,
      ],
    ],
  );
}

/// `.mm-display-label`: a small printed label in a display.
class DisplayLabel extends StatelessWidget {
  const DisplayLabel(this.text, {super.key});
  final String text;

  @override
  Widget build(BuildContext context) => Text(
    text.toUpperCase(),
    maxLines: 1,
    softWrap: false,
    style: DeckText.label(
      context,
      size: DeckRem.textLabelSm,
      weight: 700,
      tracking: .16,
      color: context.tone.displayFg,
    ),
  );
}

/// `.mm-display-title`: a display's line of text, cut short with an ellipsis.
class DisplayTitle extends StatelessWidget {
  const DisplayTitle(this.text, {super.key});
  final String text;

  @override
  Widget build(BuildContext context) => Text(
    text.toUpperCase(),
    maxLines: 1,
    overflow: TextOverflow.ellipsis,
    style: DeckText.mono(
      context,
      size: DeckRem.textMd,
      weight: DeckType.weightBold,
      letterSpacing: .04,
      color: context.tone.displayFg,
    ),
  );
}
