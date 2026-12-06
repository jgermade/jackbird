// Each artist's picture (P7 step 3), as `src/lib/artists.ts` keeps it: none of any file's tags,
// but the folder's own (`.meta/`, the bytes in `.meta/covers/` with the albums' covers). Chosen and
// removed from Details' ⋮ while it shows an artist; drawn round beside their name there.

import 'package:material_ui/material_ui.dart';

import '../deck/deck.dart';
import '../engine/library.dart';
import 'cover.dart';
import 'frame.dart' show words;
import 'picture.dart';

/// The crop for `artist` of the active root (the engine's `ArtistPicture` act): round, at most
/// 512px, "Remove" when they have one; what is chosen kept (`setArtistPicture`). False when it
/// could not be kept.
Future<bool> editArtistPicture(BuildContext context, LibraryModel model, String artist) async {
  final root = model.active?.id;
  if (root == null) return true;
  final current = model.artistPicture(root, artist);
  final from = await coverBytes(root, current);
  if (!context.mounted) return true;
  final chosen = await showPicture(
    context,
    PictureAsk(
      eyebrow: words('artist.dialogEyebrow'),
      title: artist,
      round: true,
      removable: current != null && current.isNotEmpty,
      max: 512,
    ),
    from: from,
    jpeg: model.jpegOf,
  );
  if (chosen == null) return true;
  try {
    await model.setArtistPicture(root, artist, chosen.jpeg);
    return true;
  } catch (_) {
    return false;
  }
}

/// An artist's picture, `size` rem wide, round, ringed as the web's `.crumb-picture`.
class ArtistFace extends StatelessWidget {
  const ArtistFace({super.key, required this.root, required this.picture, required this.size});
  final String? root;
  final String picture;
  final double size;

  @override
  Widget build(BuildContext context) {
    final found = coverImage(root, picture);
    if (found == null) return const SizedBox.shrink();
    final side = context.rem(size);
    return Container(
      width: side,
      height: side,
      decoration: BoxDecoration(
        shape: BoxShape.circle,
        border: Border.all(color: context.tone.border),
      ),
      child: ClipOval(
        child: Image(
          image: ResizeImage(found, width: (side * MediaQuery.devicePixelRatioOf(context)).ceil()),
          fit: BoxFit.cover,
          errorBuilder: (_, _, _) => const SizedBox.shrink(),
        ),
      ),
    );
  }
}
