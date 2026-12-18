// The faceplate (P6 step 3), as `src/views/faceplate.html`, `deck-display.html` and
// `deck-keys.html` draw it: the display (the logo lit, or while it plays the spectrum or the
// song's format; the title, the artist and the clock; the meter, tapped or dragged to move the
// song), the play modes on its bezel (shuffle, repeat), the transport keys and the queue's key. On
// a phone (720px and less) the keys go to a footer of their own (`FooterKeys`). Everything shown is
// the engine's queue (`LibraryModel.queue`) and the native player's status (`PlayerModel`); the
// queue's keys are the library's intents, the play key and the meter the player's.

import 'dart:async';

import 'package:flutter_svg/flutter_svg.dart';
import 'package:material_ui/material_ui.dart';

import '../deck/deck.dart';
import '../deck/spectrum.dart';
import '../engine/library.dart';
import '../engine/player.dart';
import '../src/rust/api/library.dart' as engine;
import '../src/rust/api/player.dart' as engine_player;
import '../src/rust/api/library_wire.dart' hide TextField;
import 'frame.dart' show say, words;
import 'sheet.dart' show codecOf;

/// The remark the display makes while nothing plays (`faceplate.idle.1` to `12`): chosen at start.
int idleLine = 1;

/// The current track as the display names it.
class NowPlaying {
  const NowPlaying({
    required this.key,
    required this.title,
    required this.artist,
    this.track,
    this.rootId = '',
    this.trackId = '',
  });
  final String key;

  /// Its root and its id there.
  final String rootId;
  final String trackId;
  final String title;
  final String artist;
  final Track? track;

  static NowPlaying? of(LibraryModel model) {
    final key = model.currentKey;
    final queue = model.queue;
    if (key == null || queue == null) return null;
    final item = queue.queue!.items[queue.index];
    final track = model.tracks[item.rootId]?[item.trackId];
    final name = item.trackId.split('/').last;
    final title = track?.metadata.title ?? '';
    return NowPlaying(
      key: key,
      title: title.isEmpty ? (track?.name ?? name) : title,
      artist: track?.metadata.artist ?? '',
      track: track,
      rootId: item.rootId,
      trackId: item.trackId,
    );
  }
}

/// A clock's minutes and seconds.
String clock(double seconds) {
  final whole = seconds.isFinite && seconds > 0 ? seconds.floor() : 0;
  return '${whole ~/ 60}:${(whole % 60).toString().padLeft(2, '0')}';
}

/// The queue key's words: where it comes from, and the track's place in it.
String queueLabel(LibraryModel model) {
  final queue = model.queue;
  final items = queue?.queue?.items ?? const [];
  if (queue == null || items.isEmpty) return words('queue.title');
  final params = {'position': '${queue.index + 1}', 'total': '${items.length}'};
  final label = queue.label;
  return label == null ? words('queue.openUnnamed', params) : words('queue.open', {...params, 'source': say(label)});
}

/// The faceplate: on a computer the display and the keys side by side; on a phone the display alone.
class Faceplate extends StatelessWidget {
  const Faceplate({
    super.key,
    required this.model,
    required this.player,
    required this.phone,
    required this.queueOpen,
    required this.onQueue,
  });

  final LibraryModel model;
  final PlayerModel player;
  final bool phone;
  final bool queueOpen;
  final VoidCallback onQueue;

  @override
  Widget build(BuildContext context) {
    final tone = context.tone;
    final space = context.rem(phone ? DeckRem.space2 : DeckRem.space3);
    return DeckBox(
      gradient: LinearGradient(
        begin: Alignment.topCenter,
        end: Alignment.bottomCenter,
        colors: [tone.chassisHi, tone.chassis],
      ),
      border: Border(bottom: BorderSide(color: tone.chassisLo)),
      padding: EdgeInsets.symmetric(vertical: space, horizontal: context.rem(phone ? DeckRem.space3 : DeckRem.space4)),
      child: phone
          ? DisplayUnit(model: model, player: player)
          : Row(
              children: [
                Expanded(
                  child: DisplayUnit(model: model, player: player),
                ),
                SizedBox(width: context.rem(DeckRem.space4)),
                Transport(model: model, player: player),
                SizedBox(width: context.rem(DeckRem.space3)),
                // The queue's key, and under it the song playing shown in the library.
                Column(
                  mainAxisSize: MainAxisSize.min,
                  spacing: context.rem(DeckRem.space1),
                  children: [
                    QueueKey(model: model, open: queueOpen, onPressed: onQueue, size: KeySize.sm),
                    LocateKey(model: model),
                  ],
                ),
              ],
            ),
    );
  }
}

/// A phone's footer: the transport and the queue's key, spread across it.
class FooterKeys extends StatelessWidget {
  const FooterKeys({
    super.key,
    required this.model,
    required this.player,
    required this.queueOpen,
    required this.onQueue,
    this.onPreferences,
  });

  final LibraryModel model;
  final PlayerModel player;
  final bool queueOpen;
  final VoidCallback onQueue;

  /// Opens Preferences (a phone's: the tabs have no room for its key).
  final VoidCallback? onPreferences;

  @override
  Widget build(BuildContext context) {
    final tone = context.tone;
    return DeckBox(
      gradient: LinearGradient(
        begin: Alignment.topCenter,
        end: Alignment.bottomCenter,
        colors: [tone.chassisHi, tone.chassis],
      ),
      border: Border(top: BorderSide(color: tone.chassisLo)),
      padding: EdgeInsets.symmetric(vertical: context.rem(DeckRem.space2), horizontal: context.rem(DeckRem.space3)),
      // As the page's footer (`deck-keys.html`, `place="footer"`): Preferences at the left, the
      // transport in its recess in the middle, the queue's key at the right.
      child: Row(
        mainAxisAlignment: MainAxisAlignment.spaceBetween,
        children: [
          if (onPreferences case final onPreferences?)
            DeckKey(
              key: const ValueKey('open-preferences'),
              label: words('preferences.open'),
              square: true,
              onPressed: onPreferences,
              child: const Glyph(Glyphs.preferences),
            ),
          Transport(model: model, player: player),
          QueueKey(model: model, open: queueOpen, onPressed: onQueue, size: KeySize.md),
        ],
      ),
    );
  }
}

/// Previous, play or pause, next. Drawn again as the player's state changes (the frame is not).
class Transport extends StatelessWidget {
  const Transport({super.key, required this.model, required this.player});
  final LibraryModel model;
  final PlayerModel player;

  @override
  Widget build(BuildContext context) => ListenableBuilder(listenable: player, builder: (context, _) => _keys(context));

  Widget _keys(BuildContext context) {
    final current = model.currentKey != null;
    final queue = model.queue;
    final playing = player.playing;
    // In one recess, as the page's (`key-bank.html`).
    return KeyBank(
      label: words('faceplate.transport'),
      children: [
        DeckKey(
          key: const ValueKey('previous'),
          label: words('playback.previous'),
          square: true,
          onPressed: current && (queue?.hasPrevious ?? false)
              ? () => model.send(const engine.LibraryIntent.queuePrevious())
              : null,
          child: const Glyph(Glyphs.previous),
        ),
        // Lit while the music plays; paused with a song loaded, its edge stays orange.
        DeckKey(
          key: const ValueKey('play'),
          label: words(playing ? 'faceplate.pause' : 'faceplate.play'),
          square: true,
          size: KeySize.lg,
          variant: playing ? KeyVariant.primary : KeyVariant.secondary,
          pressed: playing,
          armed: current && !playing,
          onPressed: current ? player.toggle : null,
          child: Glyph(playing ? Glyphs.pause : Glyphs.play, size: 1),
        ),
        DeckKey(
          key: const ValueKey('next'),
          label: words('playback.next'),
          square: true,
          onPressed: current && (queue?.hasNext ?? false)
              ? () => model.send(const engine.LibraryIntent.queueNext())
              : null,
          child: const Glyph(Glyphs.next),
        ),
      ],
    );
  }
}

/// The queue's key: down while the queue is open.
class QueueKey extends StatelessWidget {
  const QueueKey({super.key, required this.model, required this.open, required this.onPressed, required this.size});
  final LibraryModel model;
  final bool open;
  final VoidCallback onPressed;
  final KeySize size;

  @override
  Widget build(BuildContext context) => DeckKey(
    key: const ValueKey('queue-key'),
    label: queueLabel(model),
    square: true,
    size: size,
    pressed: open,
    onPressed: model.queue?.queue != null || open ? onPressed : null,
    child: const Glyph(Glyphs.queue),
  );
}

/// The song playing shown in the library (the page's `faceplate.locate`): its row brought into view.
class LocateKey extends StatelessWidget {
  const LocateKey({super.key, required this.model});
  final LibraryModel model;

  @override
  Widget build(BuildContext context) => DeckKey(
    key: const ValueKey('locate-key'),
    label: words('faceplate.locate'),
    square: true,
    size: KeySize.sm,
    onPressed: model.currentKey != null ? model.locatePlaying : null,
    child: const Glyph(Glyphs.locate),
  );
}

/// The display, and the play modes joined to its right edge.
class DisplayUnit extends StatelessWidget {
  const DisplayUnit({super.key, required this.model, required this.player});
  final LibraryModel model;
  final PlayerModel player;

  // Drawn again as the player's state changes (five times a second while a song plays), alone: the
  // library's frame is drawn again only as the library changes.
  @override
  Widget build(BuildContext context) => ListenableBuilder(listenable: player, builder: (context, _) => _unit(context));

  Widget _unit(BuildContext context) {
    final tone = context.tone;
    final now = NowPlaying.of(model);
    final status = player.status;
    final failed = now != null ? status?.failed : null;
    final marquee = now == null && model.roots.isEmpty;
    final title = marquee
        ? words('faceplate.marquee')
        : failed != null
        ? words('playback.loadFailed')
        : now?.title ?? words('faceplate.idle.$idleLine');
    // No sample music here: a folder, or a server (the welcome's two tabs).
    final artist = marquee ? words('faceplate.marqueeSubApp') : (failed ?? now?.artist ?? '');
    final sounding = now != null && status?.key == now.key;
    final position = sounding ? player.position : 0.0;
    final length = sounding && player.duration > 0 ? player.duration : (now?.track?.audio?.durationMs ?? 0) / 1000;
    final small = DeckText.mono(context, size: DeckRem.textXs, color: tone.displayFg);
    return IntrinsicHeight(
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Expanded(
            child: Display(
              joined: true,
              // Two columns, as the page's (`deck-display.html`, `.lcd`): the mark at the left, as
              // tall as the display (the spectrum, playing), and beside it the two lines with the
              // meter under them.
              children: [
                IntrinsicHeight(
                  child: Row(
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    children: [
                      _Mark(model: model, player: player, now: now),
                      SizedBox(width: context.rem(DeckRem.space3)),
                      Expanded(
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.stretch,
                          mainAxisSize: MainAxisSize.min,
                          children: [
                            DisplayTitle(title, key: const ValueKey('display-title')),
                            SizedBox(height: context.rem(DeckRem.space1)),
                            Row(
                              children: [
                                Expanded(
                                  child: Text(
                                    artist.isEmpty ? ' ' : artist,
                                    key: const ValueKey('display-artist'),
                                    maxLines: 1,
                                    overflow: TextOverflow.ellipsis,
                                    style: small,
                                  ),
                                ),
                                if (now != null) ...[
                                  LikeKey(model: model, now: now),
                                  SizedBox(width: context.rem(DeckRem.space2)),
                                  Text(clock(position), key: const ValueKey('display-clock'), style: small),
                                ],
                              ],
                            ),
                            SizedBox(height: context.rem(DeckRem.space1)),
                            Meter(
                              position: position,
                              length: length,
                              onSeek: sounding && length > 0 ? player.seek : null,
                            ),
                          ],
                        ),
                      ),
                    ],
                  ),
                ),
              ],
            ),
          ),
          Modes(model: model),
        ],
      ),
    );
  }
}

/// The display's heart: the song playing liked (the root's `Liked.m3u8`), or not; a tap likes it,
/// or no longer. None where the root cannot be written, or before the song is read.
class LikeKey extends StatelessWidget {
  const LikeKey({super.key, required this.model, required this.now});
  final LibraryModel model;
  final NowPlaying now;

  @override
  Widget build(BuildContext context) {
    final root = model.roots.where((one) => one.id == now.rootId).firstOrNull;
    final track = now.track;
    if (root == null || root.caps.readOnly || track == null) return const SizedBox.shrink();
    final on = isLiked(model.playlists[root.id] ?? const [], track.relativePath);
    return Semantics(
      button: true,
      toggled: on,
      label: words(on ? 'likes.unlike' : 'likes.like', {'title': now.title}),
      excludeSemantics: true,
      child: GestureDetector(
        key: const ValueKey('like'),
        behavior: HitTestBehavior.opaque,
        onTap: () => model.send(engine.LibraryIntent.toggleLike(root: root.id, track: now.trackId)),
        child: Glyph(on ? Glyphs.heart : Glyphs.heartOutline, size: .75, color: context.tone.displayFg),
      ),
    );
  }
}

/// Whether a track (by its path in the folder) is in the folder's liked songs (`Liked.m3u8`,
/// compared without case: the engine's `domain/playlists.rs`).
bool isLiked(List<Playlist> playlists, String relativePath) {
  final liked = playlists.where((playlist) => playlist.path.toLowerCase() == 'liked.m3u8').firstOrNull;
  return liked?.entries.any((entry) => entry.path == relativePath) ?? false;
}

/// What the display's left shows while the music plays: the song's format, or the spectrum.
enum MarkView { format, spectrum }

/// The display's left: the logo, lit; while the music plays the spectrum (where the player gives
/// one) or the song's codec and its rate and depth, a tap turning from one to the other, each song
/// starting on the spectrum (`deck-display.html`'s `markView`). On a pause the spectrum stays while
/// its columns and peaks fall, and half a second after that the logo takes its place; the format
/// gives way at once.
class _Mark extends StatefulWidget {
  const _Mark({required this.model, required this.player, required this.now});
  final LibraryModel model;
  final PlayerModel player;
  final NowPlaying? now;

  @override
  State<_Mark> createState() => _MarkState();
}

class _MarkState extends State<_Mark> {
  // Its bands: the page's compact display's (its box is the format's).
  static const bands = 12;
  // The logo back this long after the spectrum fell.
  static const logoAfter = Duration(milliseconds: 500);

  MarkView view = MarkView.spectrum;
  String? song;
  bool was = false;
  bool falling = false;
  Timer? wait;

  @override
  void initState() {
    super.initState();
    song = widget.now?.key;
    was = widget.player.playing;
  }

  @override
  void didUpdateWidget(_Mark old) {
    super.didUpdateWidget(old);
    final key = widget.now?.key;
    if (key != song) {
      song = key;
      if (key != null) view = MarkView.spectrum;
    }
    final on = widget.player.playing;
    if (was && !on && view == MarkView.spectrum && widget.player.spectral) falling = true;
    if (on) {
      wait?.cancel();
      falling = false;
    }
    was = on;
  }

  @override
  void dispose() {
    wait?.cancel();
    super.dispose();
  }

  void settled() {
    wait?.cancel();
    wait = Timer(logoAfter, () {
      if (mounted && !widget.player.playing) setState(() => falling = false);
    });
  }

  void turn() => setState(() {
    view = view == MarkView.format ? MarkView.spectrum : MarkView.format;
    // Turned while the spectrum fell after a pause: nothing left to wait for.
    if (!widget.player.playing) falling = false;
  });

  @override
  Widget build(BuildContext context) {
    final tone = context.tone;
    final player = widget.player;
    final now = widget.now;
    final status = player.status;
    final codec = status?.codec ?? (now?.track == null ? null : codecOf(now!.track!));
    final hasCodec = codec != null && codec.isNotEmpty;
    final side = context.rem(2.5);
    final spectral = player.spectral;
    final shown = player.playing || falling;
    // One column whatever it shows, so the lines beside it stay put as the music plays or stops.
    final column = side * 1.4;
    if (!shown || (!spectral && !hasCodec)) {
      return SizedBox(
        width: column,
        child: Center(
          child: SvgPicture.asset(
            'assets/brand/jackbird.svg',
            width: side,
            height: side,
            colorFilter: ColorFilter.mode(tone.displayFg, BlendMode.srcIn),
          ),
        ),
      );
    }
    final Widget drawn;
    if (spectral && (view == MarkView.spectrum || !hasCodec)) {
      final preferences = widget.model.preferences;
      final fall = preferences?.peakFall ?? PeakFall.fast;
      final motion = engine_player.peakMotionOf(fall: fall);
      drawn = Spectrum(
        key: const ValueKey('display-spectrum'),
        source: player.spectrum,
        bands: bands,
        active: player.playing,
        lines: preferences?.spectrumLook == SpectrumLook.lines,
        solid: preferences?.spectrumLook == SpectrumLook.solid,
        peaks: motion == null ? null : Peaks(hold: motion.holdMs, speed: motion.speed),
        onSettled: settled,
      );
    } else {
      final quality = [
        // A lossy song has no depth: what the player says is what it decodes it to.
        if ((status?.bits ?? 0) > 0 && !CodecMark.lossy(codec!)) '${status!.bits} bit',
        if ((status?.rate ?? 0) > 0) '${_khz(status!.rate)} kHz',
      ];
      drawn = Column(
        key: const ValueKey('display-format'),
        mainAxisAlignment: MainAxisAlignment.center,
        children: [
          CodecMark(format: codec!, em: context.rem(.5), size: 1.2, color: tone.displayFg),
          for (final line in quality)
            Text(
              line,
              style: DeckText.mono(context, size: DeckRem.textLabelSm, color: tone.displayFg),
            ),
        ],
      );
    }
    // As tall as the display's lines and meter (the row it is in stretches it).
    final box = SizedBox(width: column, child: drawn);
    // Only a player with a spectrum has two things to show here.
    if (!spectral) return box;
    final next = view == MarkView.format ? 'faceplate.showSpectrum' : 'faceplate.showFormat';
    return Semantics(
      button: true,
      label: words(next),
      excludeSemantics: true,
      child: GestureDetector(
        key: const ValueKey('display-mark'),
        behavior: HitTestBehavior.opaque,
        onTap: turn,
        child: MouseRegion(cursor: SystemMouseCursors.click, child: box),
      ),
    );
  }

  static String _khz(int rate) {
    final khz = rate / 1000;
    return khz == khz.roundToDouble() ? '${khz.round()}' : khz.toStringAsFixed(1);
  }
}

/// The song's place, in segments: tapped or dragged, it moves the song there.
class Meter extends StatelessWidget {
  const Meter({super.key, required this.position, required this.length, this.onSeek});
  final double position;
  final double length;
  final void Function(double seconds)? onSeek;

  static const segments = 40;

  @override
  Widget build(BuildContext context) {
    final tone = context.tone;
    final level = length > 0 ? (position / length).clamp(0.0, 1.0) : 0.0;
    // Where it was touched, over the meter's width (measured then: no layout callback, so the
    // display's row can size itself to its content).
    void seek(Offset at) {
      final width = (context.findRenderObject() as RenderBox?)?.size.width ?? 0;
      if (width > 0) onSeek?.call((at.dx / width).clamp(0.0, 1.0) * length);
    }

    return Semantics(
      slider: true,
      label: words('faceplate.position'),
      value: words('faceplate.positionText', {'position': clock(position), 'duration': clock(length)}),
      child: GestureDetector(
        key: const ValueKey('meter'),
        behavior: HitTestBehavior.opaque,
        onTapDown: onSeek == null ? null : (details) => seek(details.localPosition),
        onHorizontalDragUpdate: onSeek == null ? null : (details) => seek(details.localPosition),
        child: SizedBox(
          height: context.rem(.5),
          width: double.infinity,
          child: CustomPaint(painter: _Segments(level, tone.displayFg, tone.displayDim)),
        ),
      ),
    );
  }
}

class _Segments extends CustomPainter {
  _Segments(this.level, this.lit, this.dim);
  final double level;
  final Color lit;
  final Color dim;

  @override
  void paint(Canvas canvas, Size size) {
    const count = Meter.segments;
    final pitch = size.width / count;
    final on = (level * count).ceil();
    for (var at = 0; at < count; at++) {
      final rect = Rect.fromLTWH(at * pitch, 0, pitch * .7, size.height);
      canvas.drawRect(rect, Paint()..color = at < on ? lit : dim);
    }
  }

  @override
  bool shouldRepaint(_Segments old) => old.level != level || old.lit != lit || old.dim != dim;
}

/// The play modes, keys on the display's bezel: shuffle (an action: what is left mixed) and repeat
/// (off, the whole queue, this track), lit while on.
class Modes extends StatelessWidget {
  const Modes({super.key, required this.model});
  final LibraryModel model;

  @override
  Widget build(BuildContext context) {
    final tone = context.tone;
    final queue = model.queue;
    final repeat = queue?.repeat ?? Repeat.off;
    final radius = Radius.circular(context.rem(DeckRem.radiusKey) + 1);
    Widget mode({
      required String id,
      required String label,
      required Widget glyph,
      required VoidCallback? onPressed,
      required BorderRadius corners,
    }) => Expanded(
      child: Semantics(
        button: true,
        label: label,
        excludeSemantics: true,
        child: Tooltip(
          message: label,
          waitDuration: const Duration(milliseconds: 600),
          child: GestureDetector(
            key: ValueKey(id),
            behavior: HitTestBehavior.opaque,
            onTap: onPressed,
            child: DeckBox(
              width: context.rem(2),
              gradient: LinearGradient(
                begin: Alignment.topCenter,
                end: Alignment.bottomCenter,
                colors: [tone.keyTop, tone.keyBottom],
              ),
              radius: corners,
              border: Border.all(color: tone.displayRim),
              child: Center(
                child: Opacity(opacity: onPressed == null ? .5 : 1, child: glyph),
              ),
            ),
          ),
        ),
      ),
    );
    final on = switch (repeat) {
      Repeat.off => tone.fgMuted,
      Repeat.all => tone.accent,
      Repeat.one => tone.infoLed,
    };
    return Column(
      children: [
        mode(
          id: 'shuffle',
          label: words('faceplate.shuffleQueue'),
          glyph: Glyph(Glyphs.shuffle, color: tone.fgMuted),
          onPressed: queue?.queue == null ? null : () => model.send(const engine.LibraryIntent.shuffleQueue()),
          corners: BorderRadius.only(topRight: radius),
        ),
        mode(
          id: 'repeat',
          label: words(switch (repeat) {
            Repeat.off => 'faceplate.repeatOff',
            Repeat.all => 'faceplate.repeatAll',
            Repeat.one => 'faceplate.repeatOne',
          }),
          glyph: Stack(
            clipBehavior: Clip.none,
            children: [
              Glyph(Glyphs.repeat, color: on),
              if (repeat == Repeat.one)
                Positioned(
                  right: -context.rem(.3),
                  bottom: -context.rem(.2),
                  child: Text('1', style: DeckText.label(context, size: .5, weight: 700, color: tone.infoLed)),
                ),
            ],
          ),
          onPressed: () => model.send(const engine.LibraryIntent.turnRepeat()),
          corners: BorderRadius.only(bottomRight: radius),
        ),
      ],
    );
  }
}
