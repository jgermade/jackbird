// Preferences (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, P7 step 1): the engine's
// (crates/ui-engine's library/preferences.rs), as the web's dialog shows them, in its sections:
// General (the tone, the rows, the spectrum, the language), Library (the views shown, the songs in
// the tree, where the lookup looks) and Sound (between songs; the output: a computer's, or the
// phone's bit-perfect to a USB DAC). Each change is the engine's `prefer`; what it
// sends back is drawn, and kept in `preferences.json` (main.dart).

import 'dart:io' show Platform;

import 'package:material_ui/material_ui.dart';

import '../deck/deck.dart';
import '../engine/library.dart';
import '../engine/phone.dart' show PhoneOutput;
import '../src/rust/api/library_wire.dart';
import '../src/rust/api/player.dart' show OutputDevice, OutputNow;
import 'form.dart';
import 'frame.dart';
import 'lookup.dart' show sourceName;

/// Whether the app is dark: `JACKBIRD_TONE` (silver, graphite: the Deck's screenshots), else the
/// tone chosen in Preferences, else the system's.
bool darkFor(LibraryModel model, BuildContext context) => switch (Platform.environment['JACKBIRD_TONE']) {
  'graphite' => true,
  'silver' => false,
  _ => switch (model.preferences?.tone) {
    Tone.dark => true,
    Tone.light => false,
    _ => MediaQuery.platformBrightnessOf(context) == Brightness.dark,
  },
};

/// The Deck's tone for the app.
DeckTone toneFor(LibraryModel model, BuildContext context) =>
    darkFor(model, context) ? DeckTone.graphite : DeckTone.silver;

/// How tall the lists' rows are: the density chosen in Preferences (helpers/density.ts), else
/// comfortable.
DeckRows rowsFor(LibraryModel model) => switch (model.preferences?.density) {
  Density.compact => DeckRows.compact,
  Density.spacious => DeckRows.spacious,
  _ => DeckRows.comfortable,
};

/// The views in their order, as the library's head has them.
const views = [
  LibraryView.files,
  LibraryView.playlists,
  LibraryView.albumsByArtist,
  LibraryView.albums,
  LibraryView.compilations,
];

/// Opens Preferences: a dialog on a computer, a sheet on a phone. Done once it is closed.
Future<void> showPreferences(BuildContext context, {required LibraryModel model, required bool phone}) {
  final root = Deck.of(context).root;
  // Drawn in the tone chosen: it changes as it is chosen.
  Widget drawn(BuildContext context) => ListenableBuilder(
    listenable: model,
    builder: (context, _) => Deck(
      tone: toneFor(model, context),
      root: root,
      rows: rowsFor(model),
      child: PreferencesPanel(model: model, onClose: () => Navigator.of(context).pop()),
    ),
  );
  if (phone) {
    return showModalBottomSheet<void>(
      context: context,
      isScrollControlled: true,
      showDragHandle: true,
      backgroundColor: toneFor(model, context).surface,
      builder: (context) => FractionallySizedBox(heightFactor: .9, child: drawn(context)),
    );
  }
  return showDialog<void>(
    context: context,
    builder: (context) => Dialog(
      backgroundColor: Colors.transparent,
      child: ConstrainedBox(
        constraints: BoxConstraints(maxWidth: root * 40, maxHeight: MediaQuery.sizeOf(context).height * .85),
        child: drawn(context),
      ),
    ),
  );
}

/// The sections of Preferences.
enum Section { general, library, sound }

/// Preferences: its sections as tabs, the open one's settings under them.
class PreferencesPanel extends StatefulWidget {
  const PreferencesPanel({super.key, required this.model, this.onClose});
  final LibraryModel model;
  final VoidCallback? onClose;

  @override
  State<PreferencesPanel> createState() => _PreferencesPanelState();
}

class _PreferencesPanelState extends State<PreferencesPanel> {
  Section section = Section.general;

  /// The devices the output chosen can use, asked once for each kind shown (the page's
  /// `loadDevices` as its dialog opens).
  (OutputKind, Future<List<OutputDevice>>)? devices;

  /// What the phone's player can do, asked once as the panel opens (the page's `loadPhoneOutput`).
  Future<PhoneOutput>? phoneInfo;

  Future<List<OutputDevice>> devicesFor(OutputKind kind) {
    final asked = devices;
    if (asked != null && asked.$1 == kind) return asked.$2;
    final future = widget.model.outputDevices(kind);
    devices = (kind, future);
    return future;
  }

  @override
  Widget build(BuildContext context) {
    final model = widget.model;
    final now = model.preferences;
    return DialogFrame(
      eyebrow: words('app.name'),
      title: words('preferences.title'),
      onClose: widget.onClose,
      closeLabel: words('preferences.close'),
      tabs: DeckChoice<Section>(
        id: 'preferences-section',
        options: [for (final one in Section.values) (one, words('preferences.section.${one.name}'))],
        value: section,
        onChanged: (one) => setState(() => section = one),
      ),
      child: now == null
          ? const SizedBox.shrink()
          : switch (section) {
              Section.general => general(context, now),
              Section.library => library(context, now),
              Section.sound => sound(context, now),
            },
    );
  }

  /// A setting: its legend, its control, and what it does (and what else is to be said of it).
  Widget setting(
    BuildContext context,
    String legend,
    Widget control, {
    String hint = '',
    List<Widget> more = const [],
  }) => Padding(
    padding: EdgeInsets.only(bottom: context.rem(DeckRem.space4)),
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        DeckText.legend(context, legend),
        SizedBox(height: context.rem(DeckRem.space1)),
        control,
        if (hint.isNotEmpty) note(context, hint),
        ...more,
      ],
    ),
  );

  void prefer(PreferencesChange change) => widget.model.prefer(change);

  /// A choice's caption, over it (the page's `.caption`).
  Widget caption(BuildContext context, String text) => Text(
    text,
    style: DeckText.sans(context, size: DeckRem.textXs, color: context.tone.fgMuted),
  );

  /// A fall as the page names it (`very-slow`).
  static String fallName(PeakFall fall) => fall == PeakFall.verySlow ? 'very-slow' : fall.name;

  Widget general(BuildContext context, Preferences now) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      setting(
        context,
        words('preferences.appearance'),
        DeckChoice<Tone>(
          id: 'tone',
          options: [for (final tone in Tone.values) (tone, words('preferences.tone.${tone.name}'))],
          value: now.tone,
          onChanged: (tone) => prefer(PreferencesChange(tone: tone)),
        ),
      ),
      setting(
        context,
        words('preferences.density'),
        DeckChoice<Density>(
          id: 'density',
          options: [for (final density in Density.values) (density, words('preferences.density.${density.name}'))],
          value: now.density,
          onChanged: (density) => prefer(PreferencesChange(density: density)),
        ),
        hint: words('preferences.densityHint'),
      ),
      // The display spectrum's look and how its peaks fall (`helpers/spectrum.ts`), on Android too
      // (its player's spectrum: P7 step 9c).
      setting(
        context,
        words('preferences.spectrum'),
        Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          spacing: context.rem(DeckRem.space2),
          children: [
            caption(context, words('preferences.spectrumLook')),
            DeckChoice<SpectrumLook>(
              id: 'spectrum-look',
              options: [for (final look in SpectrumLook.values) (look, words('preferences.spectrumLook.${look.name}'))],
              value: now.spectrumLook,
              onChanged: (look) => prefer(PreferencesChange(spectrumLook: look)),
            ),
            caption(context, words('preferences.peakFall')),
            DeckChoice<PeakFall>(
              id: 'peak-fall',
              options: [for (final fall in PeakFall.values) (fall, words('preferences.peakFall.${fallName(fall)}'))],
              value: now.peakFall,
              onChanged: (fall) => prefer(PreferencesChange(peakFall: fall)),
            ),
          ],
        ),
        hint: words('preferences.spectrumHint'),
      ),
      setting(
        context,
        words('preferences.language'),
        DeckChoice<String>(
          id: 'language',
          // The system's when none was chosen.
          options: const [('en', 'English'), ('es', 'Español')],
          value: language(),
          onChanged: (language) => prefer(PreferencesChange(language: language)),
        ),
        hint: words('preferences.languageHint'),
      ),
    ],
  );

  Widget library(BuildContext context, Preferences now) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      setting(
        context,
        words('preferences.views'),
        Wrap(
          spacing: context.rem(DeckRem.space3),
          runSpacing: context.rem(DeckRem.space1),
          children: [
            for (final view in views)
              DeckCheck(
                key: ValueKey('view:${view.name}'),
                label: words('views.${view.name}'),
                on: now.shownViews.contains(view),
                // The last one shown stays.
                onChanged: now.shownViews.length == 1 && now.shownViews.contains(view)
                    ? null
                    : (on) => prefer(
                        PreferencesChange(
                          showView: ShowView(view: view, on_: on),
                        ),
                      ),
              ),
          ],
        ),
        hint: words('preferences.viewsHint'),
      ),
      setting(
        context,
        words('preferences.songsInFolders'),
        DeckCheck(
          key: const ValueKey('songs-in-folders'),
          label: words(now.songsInFolders ? 'preferences.songsInFoldersOn' : 'preferences.songsInFoldersOff'),
          on: now.songsInFolders,
          onChanged: (on) => prefer(PreferencesChange(songsInFolders: on)),
        ),
      ),
      setting(
        context,
        words('preferences.songsInViews'),
        DeckCheck(
          key: const ValueKey('songs-in-views'),
          label: words(now.songsInViews ? 'preferences.songsInViewsOn' : 'preferences.songsInViewsOff'),
          on: now.songsInViews,
          onChanged: (on) => prefer(PreferencesChange(songsInViews: on)),
        ),
      ),
      setting(
        context,
        words('preferences.articlesLast'),
        DeckCheck(
          key: const ValueKey('articles-last'),
          label: words(now.articlesLast ? 'preferences.articlesLastOn' : 'preferences.articlesLastOff'),
          on: now.articlesLast,
          onChanged: (on) => prefer(PreferencesChange(articlesLast: on)),
        ),
      ),
      // Only Android tells when the phone charges; iOS keeps classifying.
      if (widget.model.onPhone && Platform.isAndroid)
        setting(
          context,
          words('preferences.classifyCharging'),
          DeckCheck(
            key: const ValueKey('classify-charging'),
            label: words(
              now.classifyOnlyCharging ? 'preferences.classifyChargingOn' : 'preferences.classifyChargingOff',
            ),
            on: now.classifyOnlyCharging,
            onChanged: (on) => prefer(PreferencesChange(classifyOnlyCharging: on)),
          ),
        ),
      setting(
        context,
        words('preferences.suggestShared'),
        DeckCheck(
          key: const ValueKey('suggest-shared'),
          label: words(now.suggestShared ? 'preferences.suggestSharedOn' : 'preferences.suggestSharedOff'),
          on: now.suggestShared,
          onChanged: (on) => prefer(PreferencesChange(suggestShared: on)),
        ),
      ),
      setting(
        context,
        words('lookup.sources'),
        Wrap(
          spacing: context.rem(DeckRem.space3),
          children: [
            for (final source in LookupSource.values)
              DeckCheck(
                key: ValueKey('source:${source.name}'),
                label: sourceName(source),
                on: now.lookupSources.contains(source),
                // One at least.
                onChanged: now.lookupSources.length == 1 && now.lookupSources.contains(source)
                    ? null
                    : (on) => prefer(
                        PreferencesChange(
                          lookupSources: [
                            for (final one in LookupSource.values)
                              if (one == source ? on : now.lookupSources.contains(one)) one,
                          ],
                        ),
                      ),
              ),
          ],
        ),
      ),
    ],
  );

  Widget sound(BuildContext context, Preferences now) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      setting(
        context,
        words('transition.label'),
        DeckChoice<Transition>(
          id: 'transition',
          options: [for (final way in Transition.values) (way, words('transition.${way.name}'))],
          value: now.transition,
          onChanged: (way) => prefer(PreferencesChange(transition: way)),
        ),
        hint: words('transition.${now.transition.name}Hint'),
        more: [
          // The native player's limits, on a computer (its player is always native).
          if (!Platform.isAndroid && now.transition != Transition.normal)
            note(context, words('transition.nativeLimits'), id: 'transition-native-limits'),
        ],
      ),
      if (now.transition == Transition.crossfade)
        setting(
          context,
          words('transition.seconds'),
          Row(
            children: [
              Expanded(
                child: Slider(
                  key: const ValueKey('crossfade-seconds'),
                  value: now.crossfadeSeconds,
                  min: 1,
                  max: 12,
                  divisions: 11,
                  activeColor: context.tone.accent,
                  onChanged: (seconds) => prefer(PreferencesChange(crossfadeSeconds: seconds.roundToDouble())),
                ),
              ),
              Text(
                words('transition.secondsValue', {'seconds': '${now.crossfadeSeconds.round()}'}),
                style: DeckText.sans(context, color: context.tone.fgMuted),
              ),
            ],
          ),
        ),
      if (widget.model.onPhone) phoneOutput(context, now) else output(context, now),
    ],
  );

  /// The output on the phone (the page's, E6b-D10): what sounds now and how it reaches the device,
  /// and "Bit-perfect to a USB DAC" (greyed below Android 14), with the DAC connected or none and,
  /// once on, the formats the DAC takes; and "jackbird's own player" (M0: crates/audio through
  /// AAudio in place of Media3, a test of the way to the DAC; the Flutter app's alone).
  Widget phoneOutput(BuildContext context, Preferences now) {
    final sounding = widget.model.outputNow();
    final offered = widget.model.phoneOffered();
    return FutureBuilder<PhoneOutput>(
      future: phoneInfo ??= widget.model.phoneOutput(),
      builder: (context, found) {
        final possible = found.data?.possible ?? false;
        final usb = found.data?.usb;
        return setting(
          context,
          words('output.title'),
          Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            spacing: context.rem(DeckRem.space2),
            children: [
              note(context, words('output.phoneAbout')),
              if (sounding != null) nowSounding(context, sounding),
              DeckCheck(
                key: const ValueKey('bit-perfect'),
                label: words('output.bitPerfect'),
                on: now.bitPerfect,
                onChanged: possible ? (on) => prefer(PreferencesChange(bitPerfect: on)) : null,
              ),
              DeckCheck(
                key: const ValueKey('own-player'),
                label: words('output.ownPlayer'),
                on: now.ownPlayer,
                onChanged: (on) => prefer(PreferencesChange(ownPlayer: on)),
              ),
            ],
          ),
          hint: words(possible ? 'output.bitPerfectHint' : 'output.bitPerfectOld'),
          more: [
            if (possible) note(context, usb != null ? words('output.usb', {'device': usb}) : words('output.noUsb')),
            if (now.bitPerfect && offered.isNotEmpty) note(context, words('output.offered', {'formats': offered})),
            note(context, words('output.ownPlayerHint')),
          ],
        );
      },
    );
  }

  /// "Now: FLAC 24 bit · 96 kHz → USB DAC · 96 kHz · bit-perfect".
  Widget nowSounding(BuildContext context, OutputNow sounding) => Text(
    words('output.now', {
      'format': sounding.format,
      'device': sounding.device,
      'rate': sounding.rate,
      'fidelity': words('output.fidelity.${sounding.fidelity}'),
    }),
    key: const ValueKey('output-now'),
    style: DeckText.sans(context, color: context.tone.fg),
  );

  /// The output, on a computer (the desktop app's): native shared or exclusive (Flutter has no
  /// embedded one: a choice of it plays shared), the device (the system's default, or one the
  /// kind can use), and how the song sounding reaches its device.
  Widget output(BuildContext context, Preferences now) {
    final kind = now.output == OutputKind.exclusive ? OutputKind.exclusive : OutputKind.shared;
    final sounding = widget.model.outputNow();
    return setting(
      context,
      words('output.title'),
      Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        spacing: context.rem(DeckRem.space2),
        children: [
          note(context, words('output.about')),
          if (sounding != null) nowSounding(context, sounding),
          caption(context, words('output.kind')),
          DeckChoice<OutputKind>(
            id: 'output-kind',
            options: [
              for (final one in [OutputKind.shared, OutputKind.exclusive]) (one, words('output.${one.name}')),
            ],
            value: kind,
            onChanged: (one) => prefer(PreferencesChange(output: one)),
          ),
          caption(context, words('output.device')),
          FutureBuilder<List<OutputDevice>>(
            future: devicesFor(kind),
            builder: (context, found) => DeckChoice<String>(
              id: 'output-device',
              options: [
                ('', words('output.defaultDevice')),
                for (final device in found.data ?? const <OutputDevice>[]) (device.id, device.name),
              ],
              value: now.outputDevice,
              onChanged: (id) => prefer(PreferencesChange(outputDevice: id)),
            ),
          ),
        ],
      ),
      hint: words('output.kindHintNative'),
    );
  }
}
