// Key (theme/default/components/key.html): a hardware key, drawn from tokens. Its glyph is a
// 16×16 SVG of the web's own (`Glyph`), in the key's ink.

import 'package:flutter/widgets.dart';
import 'package:flutter_svg/flutter_svg.dart';

import 'theme.dart';

/// How a key looks: raised metal, lit in the accent (the play key while the music plays), or flat.
enum KeyVariant { secondary, primary, ghost }

/// How big a key is: `controlSm`, `controlMd`, `controlLg` high.
enum KeySize { sm, md, lg }

/// A key: `label` says what it does (to screen readers, and as its tooltip); `onPressed` null
/// disables it. `pressed`: down (a latching key that is on). `armed`: its edge in the accent (the
/// play key, paused with a song loaded).
class DeckKey extends StatefulWidget {
  const DeckKey({
    super.key,
    required this.label,
    required this.child,
    this.onPressed,
    this.variant = KeyVariant.secondary,
    this.size = KeySize.md,
    this.square = false,
    this.pressed = false,
    this.armed = false,
  });

  final String label;
  final Widget child;
  final VoidCallback? onPressed;
  final KeyVariant variant;
  final KeySize size;
  final bool square;
  final bool pressed;
  final bool armed;

  @override
  State<DeckKey> createState() => _DeckKeyState();
}

class _DeckKeyState extends State<DeckKey> {
  bool down = false;

  @override
  Widget build(BuildContext context) {
    final tone = context.tone;
    final enabled = widget.onPressed != null;
    final height = context.rem(switch (widget.size) {
      KeySize.sm => DeckRem.controlSm,
      KeySize.md => DeckRem.controlMd,
      KeySize.lg => DeckRem.controlLg,
    });
    final low = down || widget.pressed;
    final primary = widget.variant == KeyVariant.primary;
    final ghost = widget.variant == KeyVariant.ghost;
    // A ghost key's ink is muted; latched, it is the accent's ink (the library's view in use).
    final ink = primary
        ? tone.onAccentKey
        : !enabled
        ? tone.fgSubtle
        : ghost
        ? (widget.pressed ? tone.accentInk : tone.fgMuted)
        : tone.fg;
    final face = ghost
        ? null
        : primary
        ? LinearGradient(
            begin: Alignment.topCenter,
            end: Alignment.bottomCenter,
            colors: [tone.accentHover, tone.accent],
          )
        : LinearGradient(
            begin: Alignment.topCenter,
            end: Alignment.bottomCenter,
            colors: low ? [tone.keyDown, tone.keyDown] : [tone.keyTop, tone.keyBottom],
          );
    // A ghost key held or latched is down in the panel: sunken, and latched in its shadow.
    final shadows = ghost
        ? (widget.pressed ? tone.keyPressed : const <DeckShadow>[])
        : primary
        ? (low ? tone.keyPressedSignal : tone.keyShadowSignal)
        : (low ? tone.keyPressed : tone.keyShadow);
    return Semantics(
      button: true,
      enabled: enabled,
      toggled: widget.pressed ? true : null,
      label: widget.label,
      excludeSemantics: true,
      child: GestureDetector(
        behavior: HitTestBehavior.opaque,
        onTapDown: enabled ? (_) => setState(() => down = true) : null,
        onTapUp: enabled ? (_) => setState(() => down = false) : null,
        onTapCancel: enabled ? () => setState(() => down = false) : null,
        onTap: widget.onPressed,
        child: Opacity(
          opacity: enabled ? 1 : .55,
          child: DeckBox(
            width: widget.square ? height : null,
            height: height,
            color: ghost && low ? tone.sunken : null,
            gradient: face,
            radius: BorderRadius.circular(context.rem(DeckRem.radiusKey)),
            border: ghost
                ? null
                : Border.all(color: widget.armed ? tone.accent : (primary ? tone.accentInk : tone.borderStrong)),
            shadows: shadows,
            padding: widget.square ? null : EdgeInsets.symmetric(horizontal: context.rem(DeckRem.space3)),
            child: Transform.translate(
              offset: Offset(0, low ? 1 : 0),
              // As wide as its words where it is free to be (a row of keys that wraps), wider only
              // when it is made so.
              child: Center(
                widthFactor: widget.square ? null : 1,
                child: IconTheme(
                  data: IconThemeData(color: ink, size: context.rem(.875)),
                  child: DefaultTextStyle.merge(
                    style: TextStyle(color: ink),
                    child: widget.child,
                  ),
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}

/// A 16×16 glyph of the web's (an SVG's inside: paths, rects, circles), in the ink around it
/// (`IconTheme`), `size` rem square (the theme's icon size by default).
class Glyph extends StatelessWidget {
  const Glyph(this.svg, {super.key, this.size, this.color});

  /// What goes inside `<svg viewBox="0 0 16 16">`: its shapes, with their fill or stroke as
  /// `currentColor`.
  final String svg;
  final double? size;
  final Color? color;

  @override
  Widget build(BuildContext context) {
    final theme = IconTheme.of(context);
    final side = size == null ? (theme.size ?? context.rem(.875)) : context.rem(size!);
    final ink = color ?? theme.color ?? context.tone.fg;
    return SvgPicture.string(
      '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16">$svg</svg>',
      width: side,
      height: side,
      colorFilter: ColorFilter.mode(ink, BlendMode.srcIn),
    );
  }
}

/// The web's transport and queue glyphs (views/deck-keys.html, deck-display.html).
abstract final class Glyphs {
  static const previous = '<rect x="2" y="3" width="2" height="10"/><path d="M14 3v10L5 8z"/>';
  static const next = '<rect x="12" y="3" width="2" height="10"/><path d="M2 3v10l9-5z"/>';
  static const play = '<path d="M4 2.5v11L13.5 8z"/>';
  static const pause = '<rect x="3.5" y="3" width="3" height="10"/><rect x="9.5" y="3" width="3" height="10"/>';
  static const queue =
      '<path d="M2.5 4h11M2.5 8h11M2.5 12h7" fill="none" stroke="#000" stroke-width="1.6" stroke-linecap="round"/>';
  static const shuffle =
      '<path d="M2 4.5h2.5c3 0 4 7 7 7H14M2 11.5h2.5c1.2 0 2-1 2.6-2.2M9 6.7c.6-1.2 1.4-2.2 2.5-2.2H14M12.25 2.75 14 4.5l-1.75 1.75M12.25 9.75 14 11.5l-1.75 1.75" fill="none" stroke="#000" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"/>';
  static const repeat =
      '<path d="M3 7V6a2 2 0 0 1 2-2h8M11 2l2 2-2 2M13 9v1a2 2 0 0 1-2 2H3M5 14l-2-2 2-2" fill="none" stroke="#000" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"/>';

  /// The queue's: a new one (a blank sheet), what comes next cleared, what was played cleared.
  static const newQueue =
      '<path d="M4 1.75h5.5L12.5 4.75v9.5H4zM9.5 1.75v3h3M8.25 7.5v4.5M6 9.75h4.5" fill="none" stroke="#000" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"/>';
  static const clearUpcoming =
      '<path d="M2.5 4h11M2.5 8h6M2.5 12h4.5M10 10.5l3.5 3.5M13.5 10.5 10 14" fill="none" stroke="#000" stroke-width="1.4" stroke-linecap="round"/>';
  static const clearPlayed =
      '<path d="M2.5 12h11M2.5 8h6M2.5 4h4.5M10 2l3.5 3.5M13.5 2 10 5.5" fill="none" stroke="#000" stroke-width="1.4" stroke-linecap="round"/>';
  static const close =
      '<path d="M3.2 3.2l9.6 9.6M12.8 3.2l-9.6 9.6" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round"/>';

  /// The queue saved as a playlist: a list and a plus.
  static const saveList =
      '<path d="M2.5 4h8M2.5 8h8M2.5 12h5M12 9.5v5M9.5 12h5" fill="none" stroke="#000" stroke-width="1.4" stroke-linecap="round"/>';

  /// A menu's key (`menu.html`'s ⋮).
  static const dots = '<circle cx="8" cy="3.25" r="1.4"/><circle cx="8" cy="8" r="1.4"/><circle cx="8" cy="12.75" r="1.4"/>';

  /// A row's grip, to drag it (six dots).
  static const grip =
      '<circle cx="6" cy="4" r="1.2"/><circle cx="10" cy="4" r="1.2"/><circle cx="6" cy="8" r="1.2"/><circle cx="10" cy="8" r="1.2"/><circle cx="6" cy="12" r="1.2"/><circle cx="10" cy="12" r="1.2"/>';

  /// A heart: a song liked (filled) or not (`heartOutline`).
  static const heart = '<path d="M8 14s-5.5-3.4-5.5-7.4A3 3 0 0 1 8 4.6a3 3 0 0 1 5.5 2C13.5 10.6 8 14 8 14z"/>';
  static const heartOutline =
      '<path d="M8 13.4s-5-3.1-5-6.8A2.6 2.6 0 0 1 8 5.2a2.6 2.6 0 0 1 5 1.4c0 3.7-5 6.8-5 6.8z" fill="none" stroke="#000" stroke-width="1.4" stroke-linejoin="round"/>';

  /// The library's head (`library.html`): its duplicates found, two notes one over the other (the
  /// web's back square is hidden under the front one's surface; here its seen edges alone, as the
  /// glyph is drawn in one ink), and the folder scanned again.
  static const duplicates =
      '<path d="M5.25 10.5H2A1.25 1.25 0 0 1 .75 9.25V2A1.25 1.25 0 0 1 2 .75h7.25A1.25 1.25 0 0 1 10.5 2v3.25M5.25 5.25v10h10v-10z" fill="none" stroke="#000" stroke-width="1.4" stroke-linejoin="round"/><path d="M9.6 12.6V8.4l2.9-.7" fill="none" stroke="#000" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"/><circle cx="8.75" cy="12.6" r="1.05"/>';
  static const rescan =
      '<path d="M13.25 8A5.25 5.25 0 1 1 11.7 4.3M12.25 1.75v2.9h-2.9" fill="none" stroke="#000" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"/>';

  /// The tabs' bar (`faceplate.html`): the search's lens, the selection's pen (its dialog, on
  /// Edit), the selection cleared (an ×, `close`'s a little bigger and bolder).
  static const search =
      '<circle cx="7" cy="7" r="4.75" fill="none" stroke="#000" stroke-width="1.4"/><path d="M10.5 10.5 14 14" fill="none" stroke="#000" stroke-width="1.4" stroke-linecap="round"/>';
  static const edit =
      '<path d="M9.6 2.9 13.1 6.4 5.85 13.65H2.35v-3.5L9.6 2.9z" fill="none" stroke="#000" stroke-width="1.4" stroke-linejoin="round"/><path d="M8.35 4.15 11.85 7.65" fill="none" stroke="#000" stroke-width="1.4" stroke-linecap="round"/>';
  static const clear =
      '<path d="M2.4 2.4l11.2 11.2M13.6 2.4l-11.2 11.2" fill="none" stroke="#000" stroke-width="2.4" stroke-linecap="round"/>';

  /// A song shown where it is (`duplicates-dialog.html`'s crosshair).
  static const reveal =
      '<circle cx="8" cy="8" r="4.75" fill="none" stroke="#000" stroke-width="1.5"/><path d="M8 1v2.5M8 12.5V15M1 8h2.5M12.5 8H15" fill="none" stroke="#000" stroke-width="1.5" stroke-linecap="round"/>';

  /// The song playing shown in the library: a sight's ring and its centre.
  static const locate =
      '<circle cx="8" cy="8" r="4.75" fill="none" stroke="#000" stroke-width="1.5"/><path d="M8 1v2.5M8 12.5V15M1 8h2.5M12.5 8H15" fill="none" stroke="#000" stroke-width="1.5" stroke-linecap="round"/><circle cx="8" cy="8" r="1.25" fill="#000"/>';

  /// Preferences: a gear (`deck-keys.html`'s).
  static const preferences =
      '<path fill-rule="evenodd" d="M6.40 2.84L6.56 0.89L9.44 0.89L9.60 2.84A5.4 5.4 0 0 1 10.52 3.22L12.01 1.96L14.04 3.99L12.78 5.48A5.4 5.4 0 0 1 13.16 6.40L15.11 6.56L15.11 9.44L13.16 9.60A5.4 5.4 0 0 1 12.78 10.52L14.04 12.01L12.01 14.04L10.52 12.78A5.4 5.4 0 0 1 9.60 13.16L9.44 15.11L6.56 15.11L6.40 13.16A5.4 5.4 0 0 1 5.48 12.78L3.99 14.04L1.96 12.01L3.22 10.52A5.4 5.4 0 0 1 2.84 9.60L0.89 9.44L0.89 6.56L2.84 6.40A5.4 5.4 0 0 1 3.22 5.48L1.96 3.99L3.99 1.96L5.48 3.22A5.4 5.4 0 0 1 6.40 2.84ZM10.4 8A2.4 2.4 0 1 0 5.6 8A2.4 2.4 0 1 0 10.4 8Z"/>';
}
