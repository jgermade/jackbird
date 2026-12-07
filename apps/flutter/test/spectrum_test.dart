// The Deck's spectrum (P7 step 8c), as theme/default/components/spectrum.html: read with its bands
// while active, on every frame, whether what it reads moved or not (four times a second under
// reduced motion); once not active, its columns and peaks fall, unread, and it says so once they
// are down.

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

  testWidgets('read with its bands on every frame while active, still levels too', (tester) async {
    final asked = <int>[];
    List<double> levels(int bands) {
      asked.add(bands);
      return List.filled(bands, .5);
    }

    await tester.pumpWidget(boxed(Spectrum(source: levels, bands: 12, active: true)));
    for (var frame = 0; frame < 10; frame++) {
      await tester.pump(const Duration(milliseconds: 16));
    }
    expect(asked.toSet(), {12});
    // The levels are the same each time (a phone's come fewer than the frames): read on each
    // frame all the same, not four times a second.
    final read = asked.length;
    for (var frame = 0; frame < 30; frame++) {
      await tester.pump(const Duration(milliseconds: 16));
    }
    expect(asked.length, read + 30);
    // Still waiting on the next frame: drawing goes on while it is active.
    expect(tester.binding.hasScheduledFrame, true);
  });

  testWidgets('levels that come less often than the frames: drawn as they come', (tester) async {
    // New levels every third frame, as the phone's come over its channel.
    var frame = 0;
    final drawn = <double>[];
    List<double> levels(int bands) {
      final level = (frame ~/ 3) % 2 == 0 ? .8 : .2;
      drawn.add(level);
      return List.filled(bands, level);
    }

    await tester.pumpWidget(boxed(Spectrum(source: levels, bands: 4, active: true)));
    for (; frame < 60; frame++) {
      await tester.pump(const Duration(milliseconds: 16));
    }
    // Read on each of the 60 frames (a stall reads four times a second: about 4 in a second).
    expect(drawn.length, greaterThanOrEqualTo(60));
    // Turned off: it falls, then stops.
    await tester.pumpWidget(boxed(Spectrum(source: levels, bands: 4, active: false)));
    await tester.pumpAndSettle();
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
    // The frame that turns it off still reads, as the frames before it did (its tick comes before
    // the widget is built anew); none after it.
    await tester.pumpWidget(boxed(spectrum(false)));
    final read = asked;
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
