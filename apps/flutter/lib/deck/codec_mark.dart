// CodecMark (theme/default/components/codec-mark.html): a format's mark. FLAC and the others lettered
// in Archivo at its heaviest; MP3 and Ogg by their marks (theme/default/marks/, copied to
// assets/marks/ by scripts/deck-tokens.mjs); anything else framed, as a DisplayIcon.

import 'package:flutter/widgets.dart';
import 'package:flutter_svg/flutter_svg.dart';

import 'theme.dart';

const _lettered = {
  'FLAC': 'flac',
  'AAC': 'aac',
  'ALAC': 'alac',
  'WAV': 'pcm',
  'AIFF': 'pcm',
  'OPUS': 'ogg',
};

/// The marks drawn from a picture, and their width over their height.
const _marks = {
  'MP3': ('assets/marks/mp3.svg', 917 / 463),
  'OGG': ('assets/marks/ogg.svg', 510 / 340),
  'VORBIS': ('assets/marks/ogg.svg', 510 / 340),
};

/// A format's mark. `em`: the text size it sits in, in logical pixels; `size`: its height, in em
/// (1.9 by default; a list row's is 1.2). `tinted`: in its codec's colour, as a list draws it.
class CodecMark extends StatelessWidget {
  const CodecMark({
    super.key,
    required this.format,
    required this.em,
    this.size = 1.9,
    this.tinted = false,
    this.color,
  });

  final String format;
  final double em;
  final double size;
  final bool tinted;

  /// The ink when not tinted (the text's around it).
  final Color? color;

  /// The codec's family, as tokens.css names its colours.
  static String codecOf(String format) {
    final name = format.trim().toUpperCase();
    return _lettered[name] ??
        (name == 'MP3' ? 'mp3' : (_marks.containsKey(name) ? 'ogg' : 'other'));
  }

  /// Whether a format loses some of the sound: it has no depth of its own, only its decoder's.
  static bool lossy(String format) => const {'mp3', 'aac', 'ogg'}.contains(codecOf(format));

  static Color colourOf(DeckTone tone, String codec) => switch (codec) {
    'flac' => tone.codecFlac,
    'mp3' => tone.codecMp3,
    'aac' => tone.codecAac,
    'alac' => tone.codecAlac,
    'pcm' => tone.codecPcm,
    'ogg' => tone.codecOgg,
    _ => tone.codecOther,
  };

  @override
  Widget build(BuildContext context) {
    final name = format.trim().toUpperCase();
    if (name.isEmpty) return const SizedBox.shrink();
    final ink = tinted
        ? colourOf(context.tone, codecOf(name))
        : (color ??
              DefaultTextStyle.of(context).style.color ??
              context.tone.fg);
    final height = em * size;
    if (_lettered.containsKey(name)) {
      final font = tinted ? height * .85 : height;
      return Text(
        name.toLowerCase(),
        softWrap: false,
        style: TextStyle(
          fontFamily: DeckType.fontLabel,
          fontVariations: const [
            FontVariation('wght', 900),
            FontVariation('wdth', 100),
          ],
          fontSize: font,
          height: .85,
          letterSpacing: -.045 * font,
          color: ink,
        ),
      );
    }
    final mark = _marks[name];
    if (mark != null) {
      return SvgPicture.asset(
        mark.$1,
        height: height,
        width: height * mark.$2,
        colorFilter: ColorFilter.mode(ink, BlendMode.srcIn),
      );
    }
    final framed = tinted ? em * .8 : em;
    return DecoratedBox(
      decoration: BoxDecoration(
        border: Border.all(
          color: ink,
          width: framed * .1 < 1 ? 1 : framed * .1,
        ),
        borderRadius: BorderRadius.circular(framed * .22),
      ),
      child: Padding(
        padding: EdgeInsets.fromLTRB(
          framed * .4,
          framed * .18,
          framed * .4,
          framed * .14,
        ),
        child: Text(
          name,
          softWrap: false,
          style: TextStyle(
            fontFamily: DeckType.fontLabel,
            fontVariations: const [
              FontVariation('wght', 800),
              FontVariation('wdth', DeckType.stretchLabel),
            ],
            fontSize: framed,
            height: 1,
            letterSpacing: .06 * framed,
            color: ink,
          ),
        ),
      ),
    );
  }
}
