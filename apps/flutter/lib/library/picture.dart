// The picture crop (P7 step 3), as the web's `views/picture-crop.html`, `picture-keys.html` and
// `lib/picture.ts` draw it: a picture chosen (or, on a computer, dropped), laid in a square frame
// (under a round mask for an artist), dragged and zoomed (the slider, the wheel or a pinch, the
// arrows and + −), always covering the frame, and given back as a JPEG no larger than asked nor
// than the part of the picture the frame shows. The pixels are drawn here; the JPEG is written by
// the bridge (`jpegOf`), as the page's canvas writes it. A cover asks it over the edit dialog, an
// artist's picture from Details' ⋮. Flutter reads no picture from the clipboard without a package:
// no Paste key.

import 'dart:io' show Platform;
import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:desktop_drop/desktop_drop.dart';
import 'package:file_selector/file_selector.dart';
import 'package:flutter/gestures.dart' show PointerScrollEvent;
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../deck/deck.dart';
import 'crop.dart';
import 'form.dart';
import 'frame.dart' show words;

/// What the crop is asked for.
class PictureAsk {
  const PictureAsk({
    required this.eyebrow,
    required this.title,
    required this.round,
    required this.removable,
    required this.max,
  });
  final String eyebrow;
  final String title;

  /// The mask round (an artist), else square (a cover).
  final bool round;

  /// There is a picture to remove.
  final bool removable;

  /// The crop's largest side, in pixels; a smaller part of the picture is not made larger.
  final int max;
}

/// What the crop gave: a JPEG, or none (the picture removed).
class PictureChosen {
  const PictureChosen(this.jpeg);
  final Uint8List? jpeg;
}

/// Pixels (RGBA, `width` × `height`) written as a JPEG.
typedef JpegWriter = Future<Uint8List> Function(Uint8List rgba, int width, int height);

/// The pictures a person may choose: those Flutter decodes.
const pictureTypes = XTypeGroup(
  label: 'images',
  extensions: ['jpg', 'jpeg', 'png', 'webp', 'gif', 'bmp'],
  mimeTypes: ['image/jpeg', 'image/png', 'image/webp', 'image/gif', 'image/bmp'],
  uniformTypeIdentifiers: ['public.image'],
);

/// Files can be dropped on the app (a computer's).
bool get canDrop => !(Platform.isAndroid || Platform.isIOS);

/// Opens the crop for `ask` over what shows, from the picture there is (`from`, its bytes) or
/// none. What it gave; null when it was closed.
Future<PictureChosen?> showPicture(BuildContext context, PictureAsk ask, {Uint8List? from, required JpegWriter jpeg}) {
  final deck = Deck.of(context);
  return showDialog<PictureChosen>(
    context: context,
    barrierDismissible: false,
    builder: (context) => Dialog(
      backgroundColor: Colors.transparent,
      insetPadding: EdgeInsets.all(deck.root),
      child: ConstrainedBox(
        constraints: BoxConstraints(maxWidth: deck.root * 26),
        child: Deck(
          tone: deck.tone,
          root: deck.root,
          rows: deck.rows,
          child: PictureDialog(ask: ask, from: from, jpeg: jpeg),
        ),
      ),
    ),
  );
}

/// The crop: its frame or, before a picture, where one is chosen; its keys at the foot.
class PictureDialog extends StatefulWidget {
  const PictureDialog({super.key, required this.ask, required this.jpeg, this.from});
  final PictureAsk ask;
  final JpegWriter jpeg;
  final Uint8List? from;

  @override
  State<PictureDialog> createState() => _PictureDialogState();
}

class _PictureDialogState extends State<PictureDialog> {
  ui.Image? image;
  CropView view = const CropView();
  bool failed = false;
  bool over = false;
  bool saving = false;

  /// The frame's side, as last drawn (the view's offsets are in its pixels).
  double frame = 1;

  /// Where a drag or a pinch started, and the view then.
  (Offset, CropView)? grabbed;
  final focus = FocusNode();

  double get width => image!.width.toDouble();
  double get height => image!.height.toDouble();

  @override
  void initState() {
    super.initState();
    if (widget.from case final bytes?) bring(bytes);
  }

  @override
  void dispose() {
    image?.dispose();
    focus.dispose();
    super.dispose();
  }

  /// A picture brought in (chosen, dropped, the one there is): decoded and framed whole; what was
  /// shown goes. One that cannot be read says so.
  Future<void> bring(Uint8List bytes) async {
    setState(() {
      image?.dispose();
      image = null;
      failed = false;
    });
    try {
      final codec = await ui.instantiateImageCodec(bytes);
      final decoded = (await codec.getNextFrame()).image;
      codec.dispose();
      if (!mounted) {
        decoded.dispose();
        return;
      }
      setState(() {
        image = decoded;
        view = const CropView();
      });
      focus.requestFocus();
    } catch (_) {
      if (mounted) setState(() => failed = true);
    }
  }

  Future<void> choose() async {
    final file = await openFile(acceptedTypeGroups: const [pictureTypes]);
    if (file != null) await bring(await file.readAsBytes());
  }

  void place(CropView to) {
    if (image == null) return;
    setState(() => view = clampView(width, height, frame, to));
  }

  void zoom(double to) {
    if (image == null) return;
    setState(() => view = zoomView(width, height, frame, view, to.clamp(minZoom, maxZoom)));
  }

  KeyEventResult key(FocusNode _, KeyEvent event) {
    if (event is! KeyDownEvent && event is! KeyRepeatEvent) return KeyEventResult.ignored;
    final step = HardwareKeyboard.instance.isShiftPressed ? 24.0 : 8.0;
    final moves = {
      LogicalKeyboardKey.arrowLeft: (-step, 0.0),
      LogicalKeyboardKey.arrowRight: (step, 0.0),
      LogicalKeyboardKey.arrowUp: (0.0, -step),
      LogicalKeyboardKey.arrowDown: (0.0, step),
    };
    if (moves[event.logicalKey] case (final dx, final dy)) {
      place(CropView(zoom: view.zoom, x: view.x + dx, y: view.y + dy));
    } else if (event.character == '+' || event.character == '=') {
      zoom(view.zoom * 1.1);
    } else if (event.character == '-') {
      zoom(view.zoom / 1.1);
    } else {
      return KeyEventResult.ignored;
    }
    return KeyEventResult.handled;
  }

  /// The crop given back: what the frame shows, as a JPEG no larger than asked nor than that part
  /// of the picture.
  Future<void> save() async {
    final picture = image;
    if (picture == null || saving) return;
    setState(() => saving = true);
    try {
      final (:sx, :sy, :side) = sourceRect(width, height, frame, view);
      final out = math.max(1, math.min(widget.ask.max, side.round()));
      final recorder = ui.PictureRecorder();
      Canvas(recorder).drawImageRect(
        picture,
        Rect.fromLTWH(sx, sy, side, side),
        Rect.fromLTWH(0, 0, out.toDouble(), out.toDouble()),
        Paint()..filterQuality = FilterQuality.high,
      );
      final drawn = await recorder.endRecording().toImage(out, out);
      final pixels = await drawn.toByteData(format: ui.ImageByteFormat.rawRgba);
      drawn.dispose();
      final jpeg = await widget.jpeg(pixels!.buffer.asUint8List(), out, out);
      if (mounted) Navigator.of(context).pop(PictureChosen(jpeg));
    } catch (_) {
      if (mounted) setState(() => failed = true);
    } finally {
      if (mounted) setState(() => saving = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final tone = context.tone;
    frame = context.rem(14);
    final gap = context.rem(DeckRem.space3);
    final picture = image;
    final body = Column(
      mainAxisSize: MainAxisSize.min,
      children: [
        if (picture != null) stage(context, picture) else drop(context),
        if (picture != null) ...[
          SizedBox(height: gap),
          Row(
            children: [
              DeckText.legend(context, words('artist.zoom')),
              Expanded(
                child: Slider(
                  key: const ValueKey('picture-zoom'),
                  value: view.zoom,
                  min: minZoom,
                  max: maxZoom,
                  activeColor: tone.accent,
                  onChanged: zoom,
                ),
              ),
              DeckKey(
                key: const ValueKey('picture-other'),
                label: words('artist.otherPicture'),
                size: KeySize.sm,
                variant: KeyVariant.ghost,
                onPressed: choose,
                child: Text(words('artist.otherPicture'), style: DeckText.sans(context, weight: DeckType.weightMedium)),
              ),
            ],
          ),
          note(context, words('picture.dragHint')),
        ],
        if (failed) note(context, words('artist.pictureFailed'), bad: true, id: 'picture-failed'),
      ],
    );
    return DialogFrame(
      key: const ValueKey('picture-dialog'),
      eyebrow: widget.ask.eyebrow,
      title: widget.ask.title,
      onClose: saving ? null : () => Navigator.of(context).pop(),
      closeLabel: words('artist.close'),
      keys: [
        if (widget.ask.removable)
          wordKey(
            context,
            'picture-remove',
            words('picture.remove'),
            variant: KeyVariant.ghost,
            onPressed: saving ? null : () => Navigator.of(context).pop(const PictureChosen(null)),
          ),
        wordKey(
          context,
          'picture-cancel',
          words('editor.cancel'),
          variant: KeyVariant.ghost,
          onPressed: saving ? null : () => Navigator.of(context).pop(),
        ),
        wordKey(
          context,
          'picture-save',
          words('picture.save'),
          variant: KeyVariant.primary,
          onPressed: picture == null || saving ? null : save,
        ),
      ],
      child: canDrop
          ? DropTarget(
              onDragEntered: (_) => setState(() => over = true),
              onDragExited: (_) => setState(() => over = false),
              onDragDone: (details) async {
                setState(() => over = false);
                if (details.files.isEmpty) return;
                await bring(await details.files.first.readAsBytes());
              },
              child: body,
            )
          : body,
    );
  }

  /// The frame: the picture under the mask, dragged, pinched, wheeled and moved by keys.
  Widget stage(BuildContext context, ui.Image picture) {
    final tone = context.tone;
    return Semantics(
      label: words('artist.cropLabel'),
      child: Focus(
        focusNode: focus,
        onKeyEvent: key,
        child: Listener(
          onPointerSignal: (signal) {
            if (signal is PointerScrollEvent) zoom(view.zoom * math.exp(-signal.scrollDelta.dy * 0.002));
          },
          child: GestureDetector(
            key: const ValueKey('picture-stage'),
            onScaleStart: (start) => grabbed = (start.focalPoint, view),
            onScaleUpdate: (update) {
              final (from, was) = grabbed ?? (update.focalPoint, view);
              final zoomed = zoomView(width, height, frame, was, (was.zoom * update.scale).clamp(minZoom, maxZoom));
              final moved = update.focalPoint - from;
              place(CropView(zoom: zoomed.zoom, x: zoomed.x + moved.dx, y: zoomed.y + moved.dy));
            },
            onScaleEnd: (_) => grabbed = null,
            child: MouseRegion(
              cursor: SystemMouseCursors.grab,
              child: CustomPaint(
                size: Size.square(frame),
                painter: _Framed(
                  picture,
                  view,
                  round: widget.ask.round,
                  ground: tone.sunken,
                  radius: context.rem(DeckRem.radiusMd),
                  over: over ? tone.accent : null,
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }

  /// Before a picture: where one is dropped (a computer's) or chosen.
  Widget drop(BuildContext context) {
    final tone = context.tone;
    return DeckBox(
      key: const ValueKey('picture-drop'),
      width: frame,
      height: frame,
      color: tone.sunken,
      radius: BorderRadius.circular(context.rem(DeckRem.radiusMd)),
      border: Border.all(color: over ? tone.accent : tone.border, width: over ? 2 : 1),
      padding: EdgeInsets.all(context.rem(DeckRem.space3)),
      child: Column(
        mainAxisAlignment: MainAxisAlignment.center,
        children: [
          Text(
            words(canDrop ? 'picture.dropHint' : 'picture.chooseHint'),
            textAlign: TextAlign.center,
            style: DeckText.sans(context, color: tone.fgMuted),
          ),
          SizedBox(height: context.rem(DeckRem.space3)),
          DeckKey(
            key: const ValueKey('picture-choose'),
            label: words('artist.chooseFile'),
            size: KeySize.sm,
            onPressed: choose,
            child: Text(words('artist.chooseFile'), style: DeckText.sans(context, weight: DeckType.weightMedium)),
          ),
        ],
      ),
    );
  }
}

/// The picture at its view in the frame, and the mask over it: the frame's edge for a cover; for
/// an artist, round, the corners dimmed.
class _Framed extends CustomPainter {
  _Framed(this.picture, this.view, {required this.round, required this.ground, required this.radius, this.over});
  final ui.Image picture;
  final CropView view;
  final bool round;
  final Color ground;
  final double radius;

  /// A file dragged over it: its edge in this colour.
  final Color? over;

  @override
  void paint(Canvas canvas, Size size) {
    final frame = size.width;
    final whole = Offset.zero & size;
    final corner = RRect.fromRectAndRadius(whole, Radius.circular(radius));
    canvas.save();
    canvas.clipRRect(corner);
    canvas.drawRect(whole, Paint()..color = ground);
    final (w, h) = (picture.width.toDouble(), picture.height.toDouble());
    final scale = coverScale(w, h, frame) * view.zoom;
    final (dw, dh) = (w * scale, h * scale);
    canvas.drawImageRect(
      picture,
      Rect.fromLTWH(0, 0, w, h),
      Rect.fromLTWH(frame / 2 - dw / 2 + view.x, frame / 2 - dh / 2 + view.y, dw, dh),
      Paint()..filterQuality = FilterQuality.medium,
    );
    final edge = Paint()
      ..style = PaintingStyle.stroke
      ..strokeWidth = 2
      ..color = over ?? Colors.white.withValues(alpha: .85);
    if (round) {
      canvas.drawPath(
        Path()
          ..fillType = PathFillType.evenOdd
          ..addRect(whole)
          ..addOval(whole),
        Paint()..color = Colors.black.withValues(alpha: .5),
      );
      canvas.drawOval(whole.deflate(1), edge);
    } else {
      canvas.drawRRect(corner.deflate(1), edge);
    }
    canvas.restore();
  }

  @override
  bool shouldRepaint(_Framed old) =>
      old.picture != picture || old.view != view || old.round != round || old.over != over || old.ground != ground;
}
