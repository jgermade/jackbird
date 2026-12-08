// Keys set in one recess, like a deck's transport (theme/default/components/key-bank.html): the
// recess takes the keys' shape, as a cut in a real panel does. In one row it rises around a taller
// key and drops around the shorter ones beside it, its corners rounded inside and out, its inner
// shadow the well's. Worked out from where the keys are once they are laid out, as the page's is
// from their boxes; with keys on more than one row, the plain rounded recess.

import 'dart:math' as math;

import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';

import 'theme.dart';

/// The keys in a row, `.1875rem` apart, in their recess (`.5rem` round them).
class KeyBank extends StatelessWidget {
  const KeyBank({super.key, required this.children, this.label});
  final List<Widget> children;

  /// What the keys are together, for screen readers ("Transport").
  final String? label;

  @override
  Widget build(BuildContext context) {
    final tone = context.tone;
    final pad = context.rem(.5);
    final bank = Padding(
      padding: EdgeInsets.all(pad),
      child: _Bank(
        well: tone.sunken,
        shade: tone.wellShade,
        pad: pad,
        // The page's: the key's radius and 2px.
        radius: context.rem(DeckRem.radiusKey) + 2,
        spacing: context.rem(.1875),
        children: children,
      ),
    );
    return label == null ? bank : Semantics(container: true, label: label, child: bank);
  }
}

class _Bank extends Flex {
  const _Bank({
    required this.well,
    required this.shade,
    required this.pad,
    required this.radius,
    required super.spacing,
    required super.children,
  }) : super(direction: Axis.horizontal, mainAxisSize: MainAxisSize.min);

  final Color well;
  final Color shade;
  final double pad;
  final double radius;

  @override
  RenderFlex createRenderObject(BuildContext context) => _RenderBank(
    well: well,
    shade: shade,
    pad: pad,
    radius: radius,
    spacing: spacing,
    textDirection: getEffectiveTextDirection(context),
  );

  @override
  void updateRenderObject(BuildContext context, covariant _RenderBank renderObject) {
    super.updateRenderObject(context, renderObject);
    renderObject
      ..well = well
      ..shade = shade
      ..pad = pad
      ..radius = radius;
  }
}

class _RenderBank extends RenderFlex {
  _RenderBank({
    required this._well,
    required this._shade,
    required this._pad,
    required this._radius,
    super.spacing,
    super.textDirection,
  }) : super(direction: Axis.horizontal, mainAxisSize: MainAxisSize.min);

  Color _well;
  set well(Color value) {
    if (value == _well) return;
    _well = value;
    markNeedsPaint();
  }

  Color _shade;
  set shade(Color value) {
    if (value == _shade) return;
    _shade = value;
    markNeedsPaint();
  }

  double _pad;
  set pad(double value) {
    if (value == _pad) return;
    _pad = value;
    markNeedsPaint();
  }

  double _radius;
  set radius(double value) {
    if (value == _radius) return;
    _radius = value;
    markNeedsPaint();
  }

  @override
  void paint(PaintingContext context, Offset offset) {
    final boxes = <Rect>[];
    var child = firstChild;
    while (child != null) {
      final data = child.parentData! as FlexParentData;
      if (child.hasSize && !child.size.isEmpty) boxes.add(data.offset & child.size);
      child = data.nextSibling;
    }
    final outline = bankOutline(boxes, _pad, _radius).shift(offset);
    final canvas = context.canvas;
    canvas.drawPath(outline, Paint()..color = _well);
    // The well's inner shadow (`--mm-well-shadow`, 0 1px 3px): its shade outside the recess,
    // a pixel down and blurred, seen inside it.
    final bounds = outline.getBounds();
    canvas
      ..save()
      ..clipPath(outline);
    final outside = Path()
      ..fillType = PathFillType.evenOdd
      ..addRect(bounds.inflate(8))
      ..addPath(outline, Offset.zero);
    canvas
      ..drawPath(
        outside.shift(const Offset(0, 1)),
        Paint()
          ..color = _shade
          ..maskFilter = const MaskFilter.blur(BlurStyle.normal, 1.5),
      )
      ..restore();
    super.paint(context, offset);
  }
}

/// The recess round `boxes` (the keys, in one row): each grown by `pad`, and their union's
/// outline, stepped where a key is taller than the next, its corners rounded to `radius` (less
/// where a side is too short for it). With keys on more than one row, the rounded rectangle round
/// them all. The page's `shape` (`key-bank.html`).
Path bankOutline(List<Rect> boxes, double pad, double radius) {
  if (boxes.isEmpty) return Path();
  final sorted = [...boxes]..sort((a, b) => a.left.compareTo(b.left));
  if (sorted.any((a) => sorted.any((b) => a.top >= b.bottom))) {
    final all = sorted.reduce((a, b) => a.expandToInclude(b)).inflate(pad);
    return Path()..addRRect(RRect.fromRectAndRadius(all, Radius.circular(radius)));
  }
  final rowTop = sorted.map((box) => box.top).reduce(math.min);
  final rowBottom = sorted.map((box) => box.bottom).reduce(math.max);
  final grown = [for (final box in sorted) box.inflate(pad)];
  // Spans between the grown keys' edges, each as high as the keys over it (a gap wider than the
  // padding is bridged at the lower of its sides).
  final edges = {
    for (final box in grown) ...[box.left, box.right],
  }.toList()..sort();
  final spans = <({double from, double to, double top, double bottom})>[];
  for (var at = 0; at < edges.length - 1; at++) {
    final middle = (edges[at] + edges[at + 1]) / 2;
    final over = grown.where((box) => box.left <= middle && box.right >= middle).toList();
    final before = grown.where((box) => box.right <= middle).lastOrNull;
    final after = grown.where((box) => box.left >= middle).firstOrNull;
    final top = over.isNotEmpty
        ? over.map((box) => box.top).reduce(math.min)
        : math.max(before?.top ?? rowTop, after?.top ?? rowTop);
    final bottom = over.isNotEmpty
        ? over.map((box) => box.bottom).reduce(math.max)
        : math.min(before?.bottom ?? rowBottom, after?.bottom ?? rowBottom);
    final last = spans.lastOrNull;
    if (last != null && last.top == top && last.bottom == bottom) {
      spans[spans.length - 1] = (from: last.from, to: edges[at + 1], top: top, bottom: bottom);
    } else {
      spans.add((from: edges[at], to: edges[at + 1], top: top, bottom: bottom));
    }
  }
  final points = [
    for (final span in spans) ...[Offset(span.from, span.top), Offset(span.to, span.top)],
    for (final span in spans.reversed) ...[Offset(span.to, span.bottom), Offset(span.from, span.bottom)],
  ];
  return _rounded(points, radius);
}

/// A closed path through `points`, each corner rounded to `radius` (less where a side is too short
/// for it), convex or concave alike.
Path _rounded(List<Offset> points, double radius) {
  const kappa = .5523;
  final path = Path();
  final n = points.length;
  for (var at = 0; at < n; at++) {
    final here = points[at];
    final a = points[(at - 1 + n) % n];
    final b = points[(at + 1) % n];
    final toA = (a - here).distance;
    final toB = (b - here).distance;
    if (toA == 0 || toB == 0) {
      at == 0 ? path.moveTo(here.dx, here.dy) : path.lineTo(here.dx, here.dy);
      continue;
    }
    final r = math.min(radius, math.min(toA / 2, toB / 2));
    final p1 = here + (a - here) / toA * r;
    final p2 = here + (b - here) / toB * r;
    final c1 = p1 + (here - p1) * kappa;
    final c2 = p2 + (here - p2) * kappa;
    at == 0 ? path.moveTo(p1.dx, p1.dy) : path.lineTo(p1.dx, p1.dy);
    path.cubicTo(c1.dx, c1.dy, c2.dx, c2.dy, p2.dx, p2.dy);
  }
  return path..close();
}
