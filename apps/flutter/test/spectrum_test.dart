// The Deck's spectrum (P7 step 8c), as theme/default/components/spectrum.html: read with its bands
// while active, on every frame while what it reads moves (four times a second while it does not, or
// under reduced motion); once not active, its columns and peaks fall, unread, and it says so once
// they are down.

import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:jackbird/deck/deck.dart';
import 'package:jackbird/deck/spectrum.dart';

void main() {
  Widget boxed(Spectrum spectrum, {bool reduced = false}) => MediaQuery(
    data: MediaQueryData(disableAnimations: reduced),
    child: Deck(
      tone: DeckTone.silver,
      root: 18,
      child: Center(child: SizedBox(width: 63, height: 45, child: spectrum)),
    ),
  );

  testWidgets('read with its bands while active; still levels let it rest', (tester) async {
    final asked = <int>[];
    List<double> levels(int bands) {
      asked.add(bands);
      return List.filled(bands, .5);
    }

    await tester.pumpWidget(boxed(Spectrum(source: levels, bands: 12, active: true)));
    // Nothing moves once the columns are up: no frame waits (pumpAndSettle returns).
    await tester.pumpAndSettle();
    expect(asked.toSet(), {12});
    final read = asked.length;
    // Still read, four times a second, in case the music moves again.
    await tester.pump(const Duration(seconds: 1));
    expect(asked.length, read + 4);
  });

  testWidgets('not active: unread; it falls, then says so once', (tester) async {
    var asked = 0;
    var settled = 0;
    Spectrum spectrum(bool active) => Spectrum(
      source: (bands) {
        asked++;
        return List.filled(bands, 1);
      },
      bands: 12,
      active: active,
      onSettled: () => settled++,
    );
    await tester.pumpWidget(boxed(spectrum(true)));
    await tester.pump(const Duration(milliseconds: 16));
    final read = asked;
    await tester.pumpWidget(boxed(spectrum(false)));
    // Half the height a second: a full column takes two; its peak is held 600 ms, then falls
    // 0.4 of the height a second.
    await tester.pump(const Duration(seconds: 1));
    expect(settled, 0, reason: 'still falling');
    for (var frame = 0; frame < 40; frame++) {
      await tester.pump(const Duration(milliseconds: 100));
    }
    expect(settled, 1);
    expect(asked, read, reason: 'not read once not active');
    await tester.pump(const Duration(seconds: 1));
    expect(settled, 1, reason: 'said once');
  });

  testWidgets('nothing up and not active: says so at once', (tester) async {
    var settled = 0;
    await tester.pumpWidget(boxed(Spectrum(source: (bands) => null, onSettled: () => settled++)));
    expect(settled, 1);
  });

  testWidgets('under reduced motion: four times a second, no frames between', (tester) async {
    var asked = 0;
    var level = 0.0;
    await tester.pumpWidget(
      boxed(
        Spectrum(
          source: (bands) {
            asked++;
            // Always moving.
            level = level >= .9 ? .1 : level + .1;
            return List.filled(bands, level);
          },
          active: true,
        ),
        reduced: true,
      ),
    );
    final first = asked;
    expect(tester.binding.hasScheduledFrame, isFalse, reason: 'no frame asked for: a timer reads it');
    await tester.pump(const Duration(seconds: 1));
    expect(asked, first + 4);
  });
}
