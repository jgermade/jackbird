// The display's spectrum analyser, as theme/default/components/spectrum.html draws it (RECORD/
// 2026-12-03.jackbird-rust-ui-engine.WIP.md, P7 step 8c): columns of fine segments (about 2px each,
// as many as its height holds), lit in the display's ink over unlit ones, like the meter's; over
// each, its peak, a lit segment held a moment at the highest it reached, then falling slowly.
// Decorative: the music is what it shows.
//
// `lines` draws the columns in finer horizontal lines, thinner and closer, the peak one of them;
// `solid` each column whole, lit from the bottom over its unlit ground, its peak a thin line (a
// logical pixel).
// `peaks`: held `hold` ms, then falling `speed` of the height a second (600 ms and 0.4 unless
// given), or null for none drawn.
//
// `source(bands)` gives the levels, from 0 to 1, low frequencies first (or null when there are
// none yet). While `active` it is read on every frame, as the page's is (four times a second under
// reduced motion), and drawn when what it gives changes: a source that gives new levels less often
// than the frames come (the phone's, from Android) is not read less for it. When not active, the
// columns fall slowly to nothing (half the height a second) and the drawing stops. It fills the box it is put in. `onSettled`, if
// given, is called once the columns and their peaks are down after it stops being active, so the
// place that shows it can wait for them before putting something else in its place.

import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/scheduler.dart';
import 'package:flutter/widgets.dart';

import 'theme.dart';

/// How the peaks move: held `hold` ms at the highest their column reached, then falling `speed`
/// of the height a second.
class Peaks {
  const Peaks({required this.hold, required this.speed});
  final double hold;
  final double speed;

  /// Unless told otherwise: held 600 ms, then 0.4 of the height a second.
  static const standard = Peaks(hold: 600, speed: .4);

  @override
  bool operator ==(Object other) => other is Peaks && other.hold == hold && other.speed == speed;

  @override
  int get hashCode => Object.hash(hold, speed);
}

class Spectrum extends StatefulWidget {
  const Spectrum({
    super.key,
    this.source,
    this.bands = 16,
    this.active = false,
    this.lines = false,
    this.solid = false,
    this.peaks = Peaks.standard,
    this.onSettled,
  });

  final List<double>? Function(int bands)? source;
  final int bands;
  final bool active;
  final bool lines;
  final bool solid;
  final Peaks? peaks;
  final VoidCallback? onSettled;

  @override
  State<Spectrum> createState() => _SpectrumState();
}

/// A peak: its level, and when its column last reached it (ms, the spectrum's own clock).
class _Top {
  const _Top(this.level, this.held);
  final double level;
  final double held;
}

/// What is drawn: the columns and their peaks. The painter listens to it.
class _Drawn extends ChangeNotifier {
  List<double> shown = const [];
  List<_Top> tops = const [];

  bool get up => shown.any((level) => level > 0) || tops.any((top) => top.level > 0);

  void changed() => notifyListeners();
}

class _SpectrumState extends State<Spectrum> with SingleTickerProviderStateMixin {
  // The bars: up at once, down by this much a frame, as a meter's needle falls.
  static const _fall = .06;
  // Once not active, slowly, by the clock: this much of the height a second.
  static const _restFall = .5;
  // The pace under reduced motion.
  static const _still = Duration(milliseconds: 250);

  late final Ticker _ticker = createTicker(_tick);
  Timer? _timer;
  Duration? _last;
  double _now = 0;
  bool _reduced = false;
  bool _told = false;
  final _drawn = _Drawn();

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final reduced = MediaQuery.maybeDisableAnimationsOf(context) ?? false;
    if (reduced != _reduced) {
      _reduced = reduced;
      _halt();
    }
    _run();
  }

  @override
  void didUpdateWidget(Spectrum old) {
    super.didUpdateWidget(old);
    if (widget.active != old.active) {
      if (widget.active) _told = false;
      _run();
    }
  }

  @override
  void dispose() {
    _ticker.dispose();
    _timer?.cancel();
    _drawn.dispose();
    super.dispose();
  }

  /// Starts drawing, unless it already does (or there is nothing to draw: told so at once).
  void _run() {
    if (_ticker.isActive || _timer != null) return;
    if (!widget.active && !_drawn.up) {
      _settle();
      return;
    }
    _beat(16);
  }

  void _halt() {
    if (_ticker.isActive) _ticker.stop();
    _timer?.cancel();
    _timer = null;
    _last = null;
  }

  void _tick(Duration elapsed) {
    final last = _last;
    _last = elapsed;
    _beat(last == null ? 16 : math.min(250, (elapsed - last).inMicroseconds / 1000));
  }

  /// One step `elapsed` ms on, then how it goes on: by frames while active, or while something
  /// still falls after; at the still pace under reduced motion; not at all once it is down and
  /// not active.
  void _beat(double elapsed) {
    final changed = _step(elapsed);
    if (!widget.active && !_drawn.up) {
      _halt();
      _settle();
    } else if ((widget.active || changed) && !_reduced) {
      _timer?.cancel();
      _timer = null;
      if (!_ticker.isActive) {
        _last = null;
        _ticker.start();
      }
    } else {
      if (_ticker.isActive) _ticker.stop();
      _timer ??= Timer.periodic(_still, (_) => _beat(_still.inMilliseconds.toDouble()));
    }
  }

  /// Once each time the columns and their peaks are down after it stops being active.
  void _settle() {
    if (_told || widget.active) return;
    _told = true;
    widget.onSettled?.call();
  }

  /// The columns and their peaks `elapsed` ms on; whether any moved.
  bool _step(double elapsed) {
    _now += elapsed;
    final count = math.max(1, widget.bands);
    final source = widget.source;
    final read = widget.active && source != null ? source(count) : null;
    final drop = widget.active ? _fall : _restFall * elapsed / 1000;
    final before = _drawn.shown;
    final shown = [
      for (var band = 0; band < count; band++)
        math
            .max(band < (read?.length ?? 0) ? read![band] : 0.0, (band < before.length ? before[band] : 0.0) - drop)
            .clamp(0.0, 1.0),
    ];
    // A peak rises with its column and is held; then it falls, never below the column. None
    // drawn, none kept.
    final motion = widget.peaks;
    final was = _drawn.tops;
    final tops = motion == null
        ? const <_Top>[]
        : [
            for (var band = 0; band < count; band++)
              () {
                final level = shown[band];
                final peak = band < was.length ? was[band] : const _Top(0, 0);
                if (level >= peak.level) return _Top(level, _now);
                final falling = _now - peak.held > motion.hold
                    ? peak.level - motion.speed * elapsed / 1000
                    : peak.level;
                return _Top(math.max(level, falling), peak.held);
              }(),
          ];
    final changed =
        !_same(before, shown) || !_same([for (final top in was) top.level], [for (final top in tops) top.level]);
    _drawn
      ..shown = shown
      ..tops = tops;
    if (changed) _drawn.changed();
    return changed;
  }

  static bool _same(List<double> a, List<double> b) {
    if (a.length != b.length) return false;
    for (var at = 0; at < a.length; at++) {
      if (a[at] != b[at]) return false;
    }
    return true;
  }

  @override
  Widget build(BuildContext context) {
    final tone = context.tone;
    return SizedBox.expand(
      child: CustomPaint(
        painter: _Columns(
          _drawn,
          lines: widget.lines,
          solid: widget.solid,
          lit: tone.displayFg,
          unlit: tone.displayDim,
          ratio: MediaQuery.maybeDevicePixelRatioOf(context) ?? 1,
        ),
      ),
    );
  }
}

class _Columns extends CustomPainter {
  _Columns(this.drawn, {required this.lines, this.solid = false, required this.lit, required this.unlit, required this.ratio})
    : super(repaint: drawn);
  final _Drawn drawn;
  final bool lines;
  final bool solid;
  final Color lit;
  final Color unlit;
  final double ratio;

  // A segment about this tall (logical px), with a device pixel between two; never fewer than 8.
  static const _step = 2.0;
  static const _minSegments = 8;

  @override
  void paint(Canvas canvas, Size size) {
    final shown = drawn.shown;
    final tops = drawn.tops;
    if (shown.isEmpty || size.isEmpty) return;
    // In device pixels, as the page's canvas: whole ones where it keeps them.
    final width = (size.width * ratio).roundToDouble();
    final height = (size.height * ratio).roundToDouble();
    final pixel = math.max(1, ratio.round()).toDouble();
    // A line: a logical pixel tall, with one between two (half a segment's height).
    final gap = pixel;
    final unit = lines ? pixel : _step * ratio;
    final segments = math.max(_minSegments, ((height + gap) / (unit + gap)).floor());
    final count = shown.length;
    final columnWidth = (width - pixel * (count - 1)) / count;
    // Segments share the height out; lines keep whole device pixels, so each is sharp.
    final segmentHeight = lines ? unit : (height - gap * (segments - 1)) / segments;
    double top(int segment) => height - (segment + 1) * segmentHeight - segment * gap;
    final on = Paint()..color = lit;
    final off = Paint()..color = unlit;
    canvas.save();
    canvas.scale(1 / ratio);
    if (solid) {
      // Each column its ground whole, its level lit over it from the bottom, its peak a line a
      // logical pixel tall resting at the highest it reached (drawn only above the column).
      for (var band = 0; band < count; band++) {
        final x = band * (columnWidth + pixel);
        final high = (shown[band] * height).roundToDouble();
        canvas.drawRect(Rect.fromLTWH(x, 0, columnWidth, height - high), off);
        canvas.drawRect(Rect.fromLTWH(x, height - high, columnWidth, high), on);
        final crest = band < tops.length ? (tops[band].level * height).roundToDouble() : 0.0;
        if (crest > high) canvas.drawRect(Rect.fromLTWH(x, height - crest, columnWidth, pixel), on);
      }
      canvas.restore();
      return;
    }
    for (var band = 0; band < count; band++) {
      final litSegments = (shown[band] * segments).round();
      final peak = band < tops.length ? math.min(segments, (tops[band].level * segments).round()) - 1 : -1;
      final x = band * (columnWidth + pixel);
      for (var segment = 0; segment < segments; segment++) {
        final bright = segment < litSegments || (segment == peak && peak >= litSegments);
        canvas.drawRect(Rect.fromLTWH(x, top(segment), columnWidth, segmentHeight), bright ? on : off);
      }
    }
    canvas.restore();
  }

  @override
  bool shouldRepaint(_Columns old) =>
      old.drawn != drawn || old.lines != lines || old.solid != solid || old.lit != lit || old.unlit != unlit || old.ratio != ratio;
}
