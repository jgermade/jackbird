// The Deck in Flutter (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, P1 step 7): the tone and
// the root size the components draw with, as theme/default/tokens.css gives them to the web. Every
// value comes from tokens.dart (generated from that file); the components here only arrange them.

import 'package:flutter/widgets.dart';

import 'tokens.dart';

export 'tokens.dart';

/// The root size: 18px, and from 420px wide down a share of the width, so the whole interface
/// shrinks linearly from its size at 421px (tokens.css, `--mm-root-phone`).
double rootFor(double width) => width <= 420 ? width * 18 / 421 : 18;

/// The Deck's tone and root for what is under it.
class Deck extends InheritedWidget {
  const Deck({
    super.key,
    required this.tone,
    required this.root,
    this.rows = DeckRows.comfortable,
    required super.child,
  });

  /// Silver or Graphite.
  final DeckTone tone;

  /// Logical pixels per rem.
  final double root;

  /// How tall the lists' rows are: the density chosen in Preferences (comfortable unless chosen).
  final DeckRows rows;

  static Deck of(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<Deck>()!;

  /// `value` rem in logical pixels.
  double rem(double value) => value * root;

  @override
  bool updateShouldNotify(Deck old) => old.tone != tone || old.root != root || old.rows != rows;
}

/// Shortcuts for a component's build.
extension DeckContext on BuildContext {
  Deck get deck => Deck.of(this);
  DeckTone get tone => Deck.of(this).tone;
  DeckRows get rows => Deck.of(this).rows;
  double rem(double value) => Deck.of(this).rem(value);
}

/// The type the components use, as tokens.css and content.css set it.
abstract final class DeckText {
  /// IBM Plex Sans.
  static TextStyle sans(
    BuildContext context, {
    double size = DeckRem.textSm,
    FontWeight weight = DeckType.weightRegular,
    Color? color,
    double height = DeckType.leadingTight,
  }) => TextStyle(
    fontFamily: DeckType.fontSans,
    fontSize: context.rem(size),
    fontWeight: weight,
    height: height,
    color: color ?? context.tone.fg,
  );

  /// IBM Plex Mono, with tabular figures.
  static TextStyle mono(
    BuildContext context, {
    double size = DeckRem.textXs,
    FontWeight weight = DeckType.weightRegular,
    Color? color,
    double letterSpacing = 0,
  }) => TextStyle(
    fontFamily: DeckType.fontMono,
    fontSize: context.rem(size),
    fontWeight: weight,
    color: color ?? context.tone.fgSubtle,
    letterSpacing: letterSpacing * context.rem(size),
    fontFeatures: const [FontFeature.tabularFigures()],
  );

  /// Archivo, a variable face: its width (`font-stretch`) and weight as axes.
  static TextStyle label(
    BuildContext context, {
    double size = DeckRem.textLabel,
    double weight = 600,
    double stretch = DeckType.stretchLabel,
    double tracking = DeckType.trackingLabel,
    Color? color,
    double height = DeckType.leadingTight,
  }) => TextStyle(
    fontFamily: DeckType.fontLabel,
    fontSize: context.rem(size),
    fontVariations: [
      FontVariation('wght', weight),
      FontVariation('wdth', stretch),
    ],
    letterSpacing: tracking * context.rem(size),
    height: height,
    color: color ?? context.tone.fgMuted,
  );

  /// `.mm-legend`: a printed label, upper case.
  static Text legend(BuildContext context, String text, {Color? color}) => Text(
    text.toUpperCase(),
    maxLines: 1,
    overflow: TextOverflow.ellipsis,
    style: label(context, color: color),
  );
}

/// A box drawn as the CSS draws one: its ground (a colour or a gradient), its outer shadows, its
/// inset shadows inside its edge (Flutter has none of its own), and its border.
class DeckBox extends StatelessWidget {
  const DeckBox({
    super.key,
    this.color,
    this.gradient,
    this.radius = BorderRadius.zero,
    this.border,
    this.shadows = const [],
    this.padding,
    this.width,
    this.height,
    this.child,
  });

  final Color? color;
  final Gradient? gradient;
  final BorderRadius radius;
  final Border? border;
  final List<DeckShadow> shadows;
  final EdgeInsetsGeometry? padding;
  final double? width;
  final double? height;
  final Widget? child;

  @override
  Widget build(BuildContext context) {
    final inset = shadows.where((shadow) => shadow.inset).toList();
    Widget? content = child;
    if (padding != null) content = Padding(padding: padding!, child: content);
    return SizedBox(
      width: width,
      height: height,
      child: CustomPaint(
        foregroundPainter: inset.isEmpty ? null : _InsetPainter(inset, radius),
        child: DecoratedBox(
          decoration: BoxDecoration(
            color: color,
            gradient: gradient,
            borderRadius: radius,
            border: border,
            boxShadow: [
              for (final shadow in shadows)
                if (!shadow.inset) shadow.box,
            ],
          ),
          child: content,
        ),
      ),
    );
  }
}

/// Inset shadows: each one the shadow of the box's outside, cast inwards and cut to the box.
class _InsetPainter extends CustomPainter {
  _InsetPainter(this.shadows, this.radius);
  final List<DeckShadow> shadows;
  final BorderRadius radius;

  @override
  void paint(Canvas canvas, Size size) {
    final box = radius.toRRect(Offset.zero & size);
    canvas.save();
    canvas.clipRRect(box);
    for (final shadow in shadows) {
      final hole = box.deflate(shadow.spread).shift(Offset(shadow.x, shadow.y));
      final outside = Path()
        ..fillType = PathFillType.evenOdd
        ..addRect((Offset.zero & size).inflate(shadow.blur * 2 + 20))
        ..addRRect(hole);
      final paint = Paint()..color = shadow.color;
      if (shadow.blur > 0) {
        paint.maskFilter = MaskFilter.blur(BlurStyle.normal, shadow.blur / 2);
      }
      canvas.drawPath(outside, paint);
    }
    canvas.restore();
  }

  @override
  bool shouldRepaint(_InsetPainter old) =>
      old.shadows != shadows || old.radius != radius;
}
