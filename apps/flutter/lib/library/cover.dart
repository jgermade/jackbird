// A cover as the library holds it (P6 step 2): a reference (`jackbird-cover:<name>`) drawn from its
// file (the folder's `.meta/covers/`, else the app's own, `cover_file`), or a data URL drawn as it
// is; with none, the Deck's empty frame.

import 'dart:io';
import 'dart:typed_data';

import 'package:material_ui/material_ui.dart';

import '../deck/deck.dart';
import '../src/rust/api/library.dart' as engine;

/// Where a cover's picture comes from; none without one. The same source each time for the same
/// cover, so the image cache finds the picture already decoded when a row is built again (a data
/// URL's bytes, decoded anew, would be another image to it), and a file found once is not looked
/// for again.
ImageProvider? coverImage(String? root, String? cover) {
  if (cover == null || cover.isEmpty) return null;
  final data = cover.startsWith('data:');
  if (!data && root == null) return null;
  final key = data ? cover : '$root\u0000$cover';
  final kept = _sources.remove(key);
  if (kept != null) {
    _sources[key] = kept;
    return kept;
  }
  final ImageProvider? found;
  if (data) {
    final bytes = Uri.tryParse(cover)?.data?.contentAsBytes();
    found = bytes == null ? null : MemoryImage(bytes);
  } else {
    final file = engine.coverFile(root: root!, cover: cover);
    found = file == null ? null : FileImage(File(file));
  }
  // None found is not kept: the file may be written later (a folder's `.meta/` being made).
  if (found != null) {
    _sources[key] = found;
    if (_sources.length > _kept) _sources.remove(_sources.keys.first);
  }
  return found;
}

/// The covers' sources, the latest used last; at most `_kept`.
final _sources = <String, ImageProvider>{};
const _kept = 512;

/// A cover's bytes, to be cropped again: a data URL's, or its file's; none without one, or when
/// it cannot be read.
Future<Uint8List?> coverBytes(String? root, String? cover) async {
  if (cover == null || cover.isEmpty) return null;
  if (cover.startsWith('data:')) return Uri.tryParse(cover)?.data?.contentAsBytes();
  if (root == null) return null;
  final file = engine.coverFile(root: root, cover: cover);
  if (file == null) return null;
  try {
    return await File(file).readAsBytes();
  } catch (_) {
    return null;
  }
}

/// A square cover, `size` rem wide. With no picture, an empty square; `band`, a row's (the queue's,
/// the search's): the display's bezel crossed by the stripes' band, as the page's `no-cover`.
class Cover extends StatelessWidget {
  const Cover({super.key, required this.root, required this.cover, required this.size, this.band = false});
  final String? root;
  final String? cover;
  final double size;
  final bool band;

  @override
  Widget build(BuildContext context) {
    final tone = context.tone;
    final side = context.rem(size);
    final found = coverImage(root, cover);
    // Decoded at the size drawn, not the picture's own.
    final image = found == null
        ? null
        : ResizeImage(found, width: (side * MediaQuery.devicePixelRatioOf(context)).ceil());
    final radius = BorderRadius.circular(context.rem(DeckRem.radiusKey));
    if (image == null && band) {
      return SizedBox.square(
        dimension: side,
        child: ClipRRect(
          borderRadius: radius,
          child: ColoredBox(
            color: tone.displayBezel,
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                SizedBox(height: side * .3),
                SizedBox(
                  height: side * .16,
                  child: Row(
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    children: [
                      for (final colour in [tone.stripe1, tone.stripe2, tone.stripe3])
                        Expanded(child: ColoredBox(color: colour)),
                    ],
                  ),
                ),
              ],
            ),
          ),
        ),
      );
    }
    return SizedBox.square(
      dimension: side,
      child: DecoratedBox(
        decoration: BoxDecoration(
          color: tone.sunken,
          borderRadius: radius,
          border: Border.all(color: tone.border),
        ),
        child: image == null
            ? null
            : ClipRRect(
                borderRadius: radius,
                child: Image(
                  image: image,
                  fit: BoxFit.cover,
                  width: side,
                  height: side,
                  errorBuilder: (_, _, _) => const SizedBox.shrink(),
                ),
              ),
      ),
    );
  }
}
