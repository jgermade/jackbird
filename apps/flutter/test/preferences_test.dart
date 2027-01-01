// Preferences (P7 step 1): the engine's, drawn in their sections; each change sent as `prefer`,
// what comes back drawn (the tone, the language) and kept. The texts are said by the built
// library: run with its path in JACKBIRD_RUST_LIB; skipped without.

import 'dart:io';

import 'package:flutter/widgets.dart' show Size, ValueKey;
import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:jackbird/deck/deck.dart';
import 'package:jackbird/engine/library.dart' show chosenLanguage;
import 'package:jackbird/main.dart';
import 'package:jackbird/src/rust/api/library.dart';
import 'package:jackbird/src/rust/api/library_wire.dart';
import 'package:jackbird/src/rust/api/player.dart' show OutputDevice, OutputNow;
import 'package:jackbird/src/rust/frb_generated.dart';

import 'library_fixtures.dart';

void main() {
  final lib = Platform.environment['JACKBIRD_RUST_LIB'];
  setUpAll(() async {
    if (lib != null) await RustLib.init(externalLibrary: ExternalLibrary.open(lib));
  });
  tearDown(() => chosenLanguage = '');

  testWidgets('Preferences: each change sent, what comes back drawn and kept', (tester) async {
    final kept = <String>[];
    final model = Heard()
      ..onKeepPreferences = kept.add
      ..apply([
        LibraryPatch.roots(roots: [root('a', active: true)]),
        LibraryPatch.preferences(preferences: preferences(), saved: '{"tone":"auto"}'),
      ]);
    expect(kept, ['{"tone":"auto"}'], reason: 'kept as the engine wrote it');
    tester.view.physicalSize = const Size(1280, 800);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(JackbirdApp(model: model, onOpen: () {}));
    await tester.pump();

    await tester.tap(find.byKey(const ValueKey('open-preferences')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const ValueKey('tone:dark')));
    final sent = model.sent.whereType<LibraryIntent_Prefer>().last.field0;
    expect(sent.tone, Tone.dark);
    expect(sent.language, isNull, reason: 'only the field changed');

    // The engine's answer: the app turns graphite, its words Spanish.
    model.apply([
      LibraryPatch.preferences(
        preferences: preferences(tone: Tone.dark, language: 'es'),
        saved: '{}',
      ),
    ]);
    await tester.pumpAndSettle();
    final deck = tester.widget<Deck>(find.byType(Deck).first);
    expect(deck.tone, DeckTone.graphite);
    expect(find.text('Preferencias'), findsOneWidget);

    // Library: the songs in Files, and a view hidden (two are shown: either can go).
    await tester.tap(find.byKey(const ValueKey('preferences-section:library')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const ValueKey('songs-in-folders')));
    expect(model.sent.whereType<LibraryIntent_Prefer>().last.field0.songsInFolders, true);
    await tester.tap(find.byKey(const ValueKey('view:albums')));
    final hidden = model.sent.whereType<LibraryIntent_Prefer>().last.field0.showView!;
    expect((hidden.view, hidden.on_), (LibraryView.albums, false));

    // Sound: the crossfade's length shows with the crossfade.
    await tester.tap(find.byKey(const ValueKey('preferences-section:sound')));
    await tester.pumpAndSettle();
    expect(find.byKey(const ValueKey('crossfade-seconds')), findsNothing);
    await tester.tap(find.byKey(const ValueKey('transition:crossfade')));
    expect(model.sent.whereType<LibraryIntent_Prefer>().last.field0.transition, Transition.crossfade);
  }, skip: lib == null);

  testWidgets("The display spectrum's look and its peaks' fall, each chosen sent", (tester) async {
    final model = Heard()
      ..apply([
        LibraryPatch.roots(roots: [root('a', active: true)]),
        LibraryPatch.preferences(preferences: preferences(), saved: '{}'),
      ]);
    tester.view.physicalSize = const Size(1280, 800);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(JackbirdApp(model: model, onOpen: () {}));
    await tester.pump();
    await tester.tap(find.byKey(const ValueKey('open-preferences')));
    await tester.pumpAndSettle();
    expect(find.text('SPECTRUM'), findsOneWidget, reason: 'its legend, as a label prints it');
    expect(find.text('Fine lines'), findsOneWidget);
    expect(find.text('Very slow'), findsOneWidget, reason: "the page's words for each fall");

    await tester.ensureVisible(find.byKey(const ValueKey('spectrum-look:lines')));
    await tester.tap(find.byKey(const ValueKey('spectrum-look:lines')));
    expect(model.sent.whereType<LibraryIntent_Prefer>().last.field0.spectrumLook, SpectrumLook.lines);
    await tester.ensureVisible(find.byKey(const ValueKey('peak-fall:verySlow')));
    await tester.tap(find.byKey(const ValueKey('peak-fall:verySlow')));
    final sent = model.sent.whereType<LibraryIntent_Prefer>().last.field0;
    expect((sent.peakFall, sent.spectrumLook), (PeakFall.verySlow, null), reason: 'only the field changed');
  }, skip: lib == null);

  testWidgets("The output, on a computer: its kind and device sent, the devices each can use, what sounds now", (
    tester,
  ) async {
    const usb = OutputDevice(id: 'usb', name: 'USB DAC', default_: false);
    const speakers = OutputDevice(id: 'speakers', name: 'Speakers', default_: true);
    final model = Heard()
      ..devices = const {
        OutputKind.shared: [speakers, usb],
        OutputKind.exclusive: [usb],
      }
      ..sounding = const OutputNow(
        format: 'FLAC 24 bit · 96 kHz',
        device: 'USB DAC',
        rate: '96 kHz',
        fidelity: 'bit-perfect',
        dac: false,
      )
      ..apply([
        LibraryPatch.roots(roots: [root('a', active: true)]),
        LibraryPatch.preferences(preferences: preferences(), saved: '{}'),
      ]);
    tester.view.physicalSize = const Size(1280, 800);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(JackbirdApp(model: model, onOpen: () {}));
    await tester.pump();
    await tester.tap(find.byKey(const ValueKey('open-preferences')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const ValueKey('preferences-section:sound')));
    await tester.pumpAndSettle();

    // Gapless: the native player's limits said; what sounds now, and how it reaches the device.
    expect(find.byKey(const ValueKey('transition-native-limits')), findsOneWidget);
    expect(find.text('Now: FLAC 24 bit · 96 kHz → USB DAC · 96 kHz · bit-perfect'), findsOneWidget);
    // Shared or exclusive (no embedded output here); the system's default and the devices shared can use.
    expect(find.byKey(const ValueKey('output-kind:embedded')), findsNothing);
    expect(model.devicesAsked, [OutputKind.shared]);
    for (final key in ['output-device:', 'output-device:speakers', 'output-device:usb']) {
      expect(find.byKey(ValueKey(key)), findsOneWidget, reason: key);
    }

    await tester.ensureVisible(find.byKey(const ValueKey('output-kind:exclusive')));
    await tester.tap(find.byKey(const ValueKey('output-kind:exclusive')));
    expect(model.sent.whereType<LibraryIntent_Prefer>().last.field0.output, OutputKind.exclusive);
    // The engine's answer: the devices exclusive can use, asked for.
    model.apply([
      LibraryPatch.preferences(
        preferences: preferences(output: OutputKind.exclusive),
        saved: '{}',
      ),
    ]);
    await tester.pumpAndSettle();
    expect(model.devicesAsked, [OutputKind.shared, OutputKind.exclusive]);
    expect(find.byKey(const ValueKey('output-device:speakers')), findsNothing);
    await tester.ensureVisible(find.byKey(const ValueKey('output-device:usb')));
    await tester.tap(find.byKey(const ValueKey('output-device:usb')));
    final sent = model.sent.whereType<LibraryIntent_Prefer>().last.field0;
    expect((sent.outputDevice, sent.output), ('usb', null), reason: 'only the field changed');
  }, skip: lib == null);

  testWidgets("The output, on the phone: what sounds now, bit-perfect to a USB DAC, the DAC and what it takes", (
    tester,
  ) async {
    final model = Heard()
      ..phone = true
      ..phoneCan = (possible: true, usb: 'USB Audio DAC')
      ..offered = '16/24 bit · 44.1–192 kHz'
      ..sounding = const OutputNow(
        format: 'FLAC 24 bit · 96 kHz',
        device: 'USB Audio DAC',
        rate: '96 kHz',
        fidelity: 'volume',
        dac: true,
      )
      ..apply([
        LibraryPatch.roots(roots: [root('a', active: true)]),
        LibraryPatch.preferences(preferences: preferences(), saved: '{}'),
      ]);
    tester.view.physicalSize = const Size(1280, 800);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(JackbirdApp(model: model, onOpen: () {}));
    await tester.pump();
    await tester.tap(find.byKey(const ValueKey('open-preferences')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const ValueKey('preferences-section:sound')));
    await tester.pumpAndSettle();

    // Not a computer's output: no kind, no device.
    expect(find.byKey(const ValueKey('output-kind:shared')), findsNothing);
    expect(find.byKey(const ValueKey('output-device:')), findsNothing);
    expect(find.textContaining('Now: FLAC 24 bit · 96 kHz → USB Audio DAC · 96 kHz'), findsOneWidget);
    expect(find.text('USB DAC: USB Audio DAC'), findsOneWidget);
    // What the DAC takes, only once bit-perfect is on.
    expect(find.textContaining('16/24 bit'), findsNothing);
    expect(model.phoneAsked, 1, reason: 'asked as the panel opens');

    await tester.ensureVisible(find.byKey(const ValueKey('bit-perfect')));
    await tester.tap(find.byKey(const ValueKey('bit-perfect')));
    expect(model.sent.whereType<LibraryIntent_Prefer>().last.field0.bitPerfect, isTrue);
    model.apply([LibraryPatch.preferences(preferences: preferences(bitPerfect: true), saved: '{}')]);
    await tester.pumpAndSettle();
    expect(find.text('The DAC takes bit-perfect: 16/24 bit · 44.1–192 kHz'), findsOneWidget);
    expect(model.phoneAsked, 1, reason: 'not asked again as it is drawn again');

    // jackbird's own player (M0), off until turned on, with what it is.
    expect(find.textContaining('It is experimental, and bit-perfect does not need it'), findsOneWidget);
    await tester.ensureVisible(find.byKey(const ValueKey('own-player')));
    await tester.tap(find.byKey(const ValueKey('own-player')));
    expect(model.sent.whereType<LibraryIntent_Prefer>().last.field0.ownPlayer, isTrue);
  }, skip: lib == null);

  testWidgets('The output, on a phone that cannot: bit-perfect greyed, Android 14 said', (tester) async {
    final model = Heard()
      ..phone = true
      ..apply([
        LibraryPatch.roots(roots: [root('a', active: true)]),
        LibraryPatch.preferences(preferences: preferences(), saved: '{}'),
      ]);
    tester.view.physicalSize = const Size(1280, 800);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(JackbirdApp(model: model, onOpen: () {}));
    await tester.pump();
    await tester.tap(find.byKey(const ValueKey('open-preferences')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const ValueKey('preferences-section:sound')));
    await tester.pumpAndSettle();

    expect(find.byKey(const ValueKey('output-now')), findsNothing, reason: 'nothing sounds');
    expect(find.text('Bit-perfect output needs Android 14 or later.'), findsOneWidget);
    // Neither the DAC nor its absence said: it cannot be anyway.
    expect(find.textContaining('USB DAC:'), findsNothing);
    expect(find.text('No USB DAC connected.'), findsNothing);
    final sent = model.sent.length;
    await tester.ensureVisible(find.byKey(const ValueKey('bit-perfect')));
    await tester.tap(find.byKey(const ValueKey('bit-perfect')));
    expect(model.sent, hasLength(sent), reason: 'greyed: nothing sent');
  }, skip: lib == null);

  testWidgets('The rows as tall as the density chosen (helpers/density.ts)', (tester) async {
    final model = Heard()
      ..apply([
        LibraryPatch.roots(roots: [root('a', active: true)]),
        LibraryPatch.tracks(root: 'a', reset: true, put: [song('a/1.mp3', 'First song', 1)], removed: const []),
        const LibraryPatch.shelf(ShelfPatch(root: 'a', rows: rows)),
        LibraryPatch.preferences(preferences: preferences(), saved: '{}'),
      ]);
    tester.view.physicalSize = const Size(1280, 800);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(JackbirdApp(model: model, onOpen: () {}));
    await tester.pump();
    // At 18px a rem: a tree row (two lines here) 2.75rem comfortable, 2.25rem compact, 3.25rem spacious.
    double tall() => tester.getSize(find.byKey(const ValueKey('row:a/1.mp3'))).height;
    expect(tall(), 2.75 * 18);

    for (final (density, rem) in [(Density.compact, 2.25), (Density.spacious, 3.25)]) {
      model.apply([
        LibraryPatch.preferences(
          preferences: preferences(density: density),
          saved: '{}',
        ),
      ]);
      await tester.pumpAndSettle();
      expect(tall(), rem * 18, reason: density.name);
      expect(tester.widget<Deck>(find.byType(Deck).first).rows.rowTwo, rem);
    }
  }, skip: lib == null);
}
