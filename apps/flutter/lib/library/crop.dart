// The picture crop's sums (P7 step 3), as `src/helpers/crop.ts` does them for the web: a picture
// laid over a square frame, scaled and moved, always covering it. The frame's geometry, as the
// queue's `queueLands` is the web's `lands`: held by `test/crop_test.dart` to the helper's cases.

import 'dart:math' as math;

/// The least and the most a picture is zoomed (1: it just covers the frame).
const minZoom = 1.0;
const maxZoom = 4.0;

/// How a picture lies over a square frame: `zoom` (1 = it just covers the frame) and its centre's
/// offset from the frame's centre, in frame pixels.
class CropView {
  const CropView({this.zoom = 1, this.x = 0, this.y = 0});
  final double zoom;
  final double x;
  final double y;

  @override
  bool operator ==(Object other) => other is CropView && other.zoom == zoom && other.x == x && other.y == y;

  @override
  int get hashCode => Object.hash(zoom, x, y);

  @override
  String toString() => 'CropView(zoom: $zoom, x: $x, y: $y)';
}

/// The part of a picture a frame shows, in the picture's pixels.
typedef SourceRect = ({double sx, double sy, double side});

/// The scale at which a `width` × `height` picture just covers a square frame of `frame` pixels.
double coverScale(double width, double height, double frame) => frame / math.min(width, height);

/// The view kept within bounds: the zoom between [minZoom] and [maxZoom], and the picture's edges
/// never inside the frame.
CropView clampView(double width, double height, double frame, CropView view) {
  final zoom = math.min(maxZoom, math.max(minZoom, view.zoom));
  final scale = coverScale(width, height, frame) * zoom;
  final spareX = math.max(0.0, (width * scale - frame) / 2);
  final spareY = math.max(0.0, (height * scale - frame) / 2);
  return CropView(zoom: zoom, x: view.x.clamp(-spareX, spareX), y: view.y.clamp(-spareY, spareY));
}

/// The view after zooming to `zoom` round the frame's centre, kept within bounds.
CropView zoomView(double width, double height, double frame, CropView view, double zoom) {
  final ratio = zoom / view.zoom;
  return clampView(width, height, frame, CropView(zoom: zoom, x: view.x * ratio, y: view.y * ratio));
}

/// The part of the picture the frame shows, in the picture's pixels: what is drawn into the crop.
SourceRect sourceRect(double width, double height, double frame, CropView view) {
  final kept = clampView(width, height, frame, view);
  final scale = coverScale(width, height, frame) * kept.zoom;
  final side = frame / scale;
  return (sx: width / 2 - kept.x / scale - side / 2, sy: height / 2 - kept.y / scale - side / 2, side: side);
}
