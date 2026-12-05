// The Deck's specimen (lib/deck/specimen.dart) drawn at the web's three sizes in both tones, with
// the real faces: test/goldens/ holds what it drew, to put beside the web's
// (scripts/deck-screens.mjs) and to catch a change. `flutter test --update-goldens` redraws them.

import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:jackbird/deck/specimen.dart';
import 'package:jackbird/deck/tokens.dart';

import 'faces.dart';

void main() {
  setUpAll(loadFaces);

  const sizes = [(1280.0, 800.0), (400.0, 800.0), (360.0, 740.0)];
  const tones = {'silver': DeckTone.silver, 'graphite': DeckTone.graphite};
  for (final (width, height) in sizes) {
    for (final MapEntry(key: name, value: tone) in tones.entries) {
      testWidgets('the specimen at ${width.toInt()}×${height.toInt()}, $name', (
        tester,
      ) async {
        tester.view.physicalSize = Size(width, height);
        tester.view.devicePixelRatio = 1;
        addTearDown(tester.view.reset);
        await tester.pumpWidget(
          Directionality(
            textDirection: TextDirection.ltr,
            child: DefaultTextStyle(
              style: const TextStyle(),
              child: Specimen(tone: tone),
            ),
          ),
        );
        // The marks' pictures load from the bundle.
        await tester.runAsync(
          () => Future<void>.delayed(const Duration(milliseconds: 100)),
        );
        await tester.pumpAndSettle();
        await expectLater(
          find.byType(Specimen),
          matchesGoldenFile(
            'goldens/specimen-${width.toInt()}x${height.toInt()}-$name.png',
          ),
        );
      });
    }
  }
}
