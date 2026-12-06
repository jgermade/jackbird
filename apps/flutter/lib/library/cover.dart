// A cover as the library holds it (P6 step 2): a reference (`jackbird-cover:<name>`) drawn from its
// file (the folder's `.meta/covers/`, else the app's own, `cover_file`), or a data URL drawn as it
// is; with none, the Deck's empty frame.

import 'dart:io';
import 'dart:typed_data';

import 'package:material_ui/material_ui.dart';

import '../deck/deck.dart';
import '../src/rust/api/library.dart' as engine;

/// Where a cover's picture comes from; none without one.
ImageProvider? coverImage(String? root, String? cover) {
  if (cover == null || cover.isEmpty) return null;
  if (cover.startsWith('data:')) {
    final data = Uri.tryParse(cover)?.data?.contentAsBytes();
    return data == null ? null : MemoryImage(data);
  }
  if (root == null) return null;
  final file = engine.coverFile(root: root, cover: cover);
  return file == null ? null : FileImage(File(file));
}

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

/// A square cover, `size` rem wide.
class Cover extends StatelessWidget {
  const Cover({super.key, required this.root, required this.cover, required this.size});
  final String? root;
  final String? cover;
  final double size;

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
