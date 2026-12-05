// Each artist's picture (RECORD/2026-11-03.deck-design-system.WIP.md, 23): no tag of any file, but
// the folder's own, in its `.meta/` (`MetaSnapshot.artists`, the bytes in `.meta/covers/` with the
// albums' covers, lib/covers.ts). Chosen and removed from the details' breadcrumb while it shows an
// artist (views/album-sheet.html); drawn round in the artist rows and beside their name.

import { $toRaw } from "jq79";
import { artistName } from "../helpers/views";
import { coverSrc, internCoverBytes } from "./covers";
import { t } from "./i18n";
import { library } from "./library";
import { flushMeta } from "./meta";
import { openPicture } from "./picture";
import { act } from "./ui-engine/library";

/**
 * Gives `artist` in the root `rootId` a picture (`file`, an image: the dialog's crop), or takes it
 * away (`null`); then the folder's `.meta/` is written. A root that cannot be written (an iPod, a
 * folder Safari reads) keeps it for the session. Says why when the picture cannot be read or kept.
 */
export async function setArtistPicture(rootId: string, artist: string, file: Blob | null): Promise<void> {
  const key = artistName(artist);
  let ref: string | null = null;
  if (file) {
    if (!file.type.startsWith("image/")) return;
    try {
      ref = internCoverBytes({ mime: file.type, data: new Uint8Array(await file.arrayBuffer()) });
    } catch {
      library.errorMessage = t("artist.pictureFailed");
      return;
    }
  }
  // The engine keeps it (library/shelf.rs) and sends the root's pictures back (`artists`).
  act({ type: "artistPicture", root: rootId, artist: key, picture: ref });
  const root = $toRaw(library).roots.find((item) => item.id === rootId);
  if (!root || root.source.readOnly) return;
  await flushMeta(rootId).catch(() => {
    library.errorMessage = t("artist.pictureNotKept");
  });
}

/**
 * The picture dialog for an artist of a root (Details' ⋮, while it shows them): round, to paste,
 * drop or choose one and crop it (lib/picture.ts); what is chosen is kept as `setArtistPicture` does.
 */
export async function editArtistPicture(rootId: string, artist: string): Promise<void> {
  const root = $toRaw(library).roots.find((item) => item.id === rootId);
  const current = coverSrc(root?.metaSnapshot.artists?.[artistName(artist)] ?? null);
  const result = await openPicture({ eyebrow: t("artist.dialogEyebrow"), title: artist, round: true, removable: !!current, max: 512, place: "modal" }, current);
  if (result !== undefined) await setArtistPicture(rootId, artist, result);
}
