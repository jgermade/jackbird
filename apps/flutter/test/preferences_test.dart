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
import 'package:jackbird/src/rust/frb_generated.dart';

import 'library_fixtures.dart';

/// The preferences as the engine sends them by default, with `tone`, `language` and the songs in
/// Files as given.
Preferences preferences({Tone tone = Tone.auto, String language = '', bool songsInFolders = false}) => Preferences(
  tone: tone,
  language: language,
  density: Density.comfortable,
  shownViews: const [LibraryView.files, LibraryView.albums],
  songsInFolders: songsInFolders,
  songsInViews: false,
  spectrumLook: SpectrumLook.segments,
  peakFall: PeakFall.fast,
  autoMini: true,
  transition: Transition.gapless,
  crossfadeSeconds: 6,
  output: OutputKind.shared,
  outputDevice: '',
  bitPerfect: false,
  renamePattern: '%track% - %title%',
  renameDirection: Direction.toName,
  dropPattern: '%artist%/%year% - %album%/%track% %title%',
  dropReadPattern: '%artist% - %album%/%track% %title%',
  dropCompilationPattern: '_compilations/%album%/%track% %title%',
  lookupSources: const [LookupSource.musicbrainz, LookupSource.discogs],
);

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
}
