// The Deck's specimen: the slice's components with the theme demo's example data
// (theme/default/demo.html, "In context", the faceplate's display and the codecs), to be put
// beside the web's in screenshots (test/deck_test.dart, scripts/deck-screens.mjs).

import 'package:flutter/widgets.dart';

import 'deck.dart';

/// The demo's tracks: number, title.
const _tracks = [
  ('01', 'So What'),
  ('02', 'Freddie Freeloader'),
  ('03', 'Blue in Green'),
  ('04', 'All Blues'),
  ('05', 'Flamenco Sketches'),
];

/// The demo's open tabs.
const specimenRoots = [
  TabItem(id: 'music', label: 'Music', meta: '739'),
  TabItem(id: 'jazz', label: 'Jazz archive', meta: '2 114'),
  TabItem(id: 'usb', label: 'Car USB', meta: '96'),
];

/// The demo's library: Miles Davis and Kind of Blue open, the first and third tracks chosen, the
/// first playing.
List<ListRow> specimenRows() => [
  const ListRow(folder: true, label: 'Miles Davis', meta: '5', expanded: true),
  const ListRow(
    folder: true,
    depth: 1,
    label: '1959 - Kind of Blue',
    meta: '5',
    expanded: true,
  ),
  for (final (at, (number, title)) in _tracks.indexed)
    ListRow(
      depth: 2,
      label: title,
      meta: number,
      chosen: at == 0 || at == 2,
      playing: at == 0,
      selectable: true,
      playable: true,
    ),
  const ListRow(folder: true, label: 'Talking Heads', meta: '8'),
  const ListRow(folder: true, label: 'Björk', meta: '10'),
  const ListRow(folder: true, label: 'Nina Simone', meta: '14'),
];

/// The tabs and the library under them, as the demo's `.app` (its library pane).
class SpecimenLibrary extends StatelessWidget {
  const SpecimenLibrary({super.key});

  @override
  Widget build(BuildContext context) {
    final tone = context.tone;
    return DeckBox(
      color: tone.surface,
      radius: BorderRadius.circular(context.rem(DeckRem.radiusLg)),
      border: Border.all(color: tone.chassisLo),
      shadows: tone.shadowMd,
      child: ClipRRect(
        borderRadius: BorderRadius.circular(context.rem(DeckRem.radiusLg) - 1),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Tabs(
              items: specimenRoots,
              active: 'music',
              onSelect: (_) {},
              onClose: (_) {},
            ),
            LayoutBuilder(
              builder: (context, size) {
                final library = Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    DecoratedBox(
                      decoration: BoxDecoration(
                        color: tone.hover,
                        border: Border(bottom: BorderSide(color: tone.border)),
                      ),
                      child: Padding(
                        padding: EdgeInsets.all(context.rem(DeckRem.space3)),
                        child: Row(
                          children: [
                            Expanded(
                              child: DeckText.legend(
                                context,
                                'Library · 739 tracks',
                              ),
                            ),
                            const Led(on: true, tone: LedTone.ok),
                          ],
                        ),
                      ),
                    ),
                    Padding(
                      padding: EdgeInsets.symmetric(
                        vertical: context.rem(DeckRem.space2),
                      ),
                      child: Column(children: specimenRows()),
                    ),
                  ],
                );
                // Beside the album sheet from 721px (the demo's panes), the whole width below.
                if (size.maxWidth <= 720) return library;
                return Row(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    DecoratedBox(
                      decoration: BoxDecoration(
                        border: Border(right: BorderSide(color: tone.border)),
                      ),
                      child: SizedBox(
                        width: context.rem(18.75),
                        child: library,
                      ),
                    ),
                  ],
                );
              },
            ),
          ],
        ),
      ),
    );
  }
}

/// The faceplate's display, stopped on the first track.
class SpecimenDisplay extends StatelessWidget {
  const SpecimenDisplay({super.key});

  @override
  Widget build(BuildContext context) => const Display(
    children: [
      DisplayRow(
        children: [DisplayLabel('■ Stop'), DisplayLabel('Track 01/05')],
      ),
      DisplayRow(
        children: [Expanded(child: DisplayTitle('So What — Miles Davis'))],
      ),
    ],
  );
}

/// The demo's codecs, tinted, and the LEDs.
class SpecimenIndicators extends StatelessWidget {
  const SpecimenIndicators({super.key});

  @override
  Widget build(BuildContext context) => Panel(
    title: 'Codecs',
    actions: const [
      Led(),
      Led(on: true),
      Led(on: true, tone: LedTone.ok),
      Led(on: true, tone: LedTone.warn),
      Led(on: true, tone: LedTone.bad),
    ],
    child: Wrap(
      spacing: context.rem(DeckRem.space4),
      runSpacing: context.rem(DeckRem.space3),
      crossAxisAlignment: WrapCrossAlignment.center,
      children: [
        for (final codec in [
          'MP3',
          'FLAC',
          'AAC',
          'ALAC',
          'WAV',
          'AIFF',
          'OGG',
          'OPUS',
          'WMA',
        ])
          CodecMark(
            format: codec,
            em: context.rem(.5625),
            size: 1.2,
            tinted: true,
          ),
      ],
    ),
  );
}

/// All three on the page's ground, at a width's root, in a tone.
class Specimen extends StatelessWidget {
  const Specimen({super.key, required this.tone});
  final DeckTone tone;

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, size) => Deck(
      tone: tone,
      root: rootFor(size.maxWidth),
      child: Builder(
        builder: (context) => ColoredBox(
          color: tone.bg,
          child: SingleChildScrollView(
            padding: EdgeInsets.all(context.rem(DeckRem.space4)),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                const SpecimenDisplay(),
                SizedBox(height: context.rem(DeckRem.space5)),
                const SpecimenLibrary(),
                SizedBox(height: context.rem(DeckRem.space5)),
                const SpecimenIndicators(),
              ],
            ),
          ),
        ),
      ),
    ),
  );
}
