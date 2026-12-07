// The picture crop's sums (lib/library/crop.dart), held to the cases of the web's helper
// (src/helpers/crop.test.ts).

import 'package:flutter_test/flutter_test.dart';
import 'package:jackbird/library/crop.dart';

void main() {
  // A wide picture, 400 × 200.
  const w = 400.0;
  const h = 200.0;

  test("covers the frame with the picture's shorter side", () {
    expect(coverScale(w, h, 100), .5);
    expect(coverScale(100, 300, 300), 3);
  });

  test("keeps the zoom in range and the picture's edges outside the frame", () {
    expect(clampView(w, h, 100, const CropView(zoom: .5)), const CropView());
    expect(clampView(w, h, 100, const CropView(zoom: 9)).zoom, maxZoom);
    // At zoom 1 the wide picture is 200 × 100 over a 100 frame: 50 spare each side across, none down.
    expect(clampView(w, h, 100, const CropView(x: 80, y: 30)), const CropView(x: 50));
  });

  test("zooms round the frame's centre", () {
    expect(zoomView(w, h, 100, const CropView(x: 20), 2), const CropView(zoom: 2, x: 40));
  });

  test('gives the part of the picture the frame shows', () {
    // Centred at zoom 1: the middle 200 × 200 of the 400 × 200 picture.
    expect(sourceRect(w, h, 100, const CropView()), (sx: 100.0, sy: 0.0, side: 200.0));
    // Moved right as far as it goes: its left part shows.
    expect(sourceRect(w, h, 100, const CropView(x: 50)), (sx: 0.0, sy: 0.0, side: 200.0));
    // Zoom 2: a 100 × 100 square from the middle.
    expect(sourceRect(w, h, 100, const CropView(zoom: 2)), (sx: 150.0, sy: 50.0, side: 100.0));
  });
}
