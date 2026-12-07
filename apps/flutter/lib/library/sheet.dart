// Details (P6 step 2): what the shelf's scope holds, as `src/views/album-sheet.html` shows it: its
// breadcrumb, then its albums (a cover, who and when, its discs and songs) or, in the Playlists
// view, a card per list. While a search has words, what it finds takes the place: artists and
// albums go to their group, a song shows in Details.

import 'package:material_ui/material_ui.dart';

import '../deck/deck.dart';
import '../engine/library.dart';
import '../src/rust/api/library.dart' as engine;
import '../src/rust/api/library_wire.dart' hide TextField;
import 'artists.dart';
import 'cover.dart';
import 'dialogs.dart' show MenuArea, showLibraryMenu;
import 'frame.dart' show counted, words;
import 'ipod.dart' show IpodSheet, showsIpodSheet;
import 'shelf.dart' show viewLabels;

/// A counted text of the catalogues (`tracks.count`: "1 track", "3 tracks").

/// A length in minutes and seconds.
String minutes(double ms) {
  final seconds = ms ~/ 1000;
  return '${seconds ~/ 60}:${(seconds % 60).toString().padLeft(2, '0')}';
}

/// A song's codec as its mark shows it: its file's extension.
String codecOf(Track track) {
  final dot = track.relativePath.lastIndexOf('.');
  return dot < 0 ? '' : track.relativePath.substring(dot + 1).toUpperCase();
}

/// Details, or what the search finds.
class Sheet extends StatelessWidget {
  const Sheet({super.key, required this.model, required this.phone, this.onShown});
  final LibraryModel model;
  final bool phone;

  /// A search's choice is to be seen in Details (a phone stays on it).
  final VoidCallback? onShown;

  @override
  Widget build(BuildContext context) {
    if (model.found.query.isNotEmpty) return Found(model: model, onShown: onShown);
    final root = model.active;
    // An iPod's sheet, shown from its foot (P7 step 7).
    if (root != null && showsIpodSheet(model)) return IpodSheet(model: model, root: root);
    final listing = root?.view == LibraryView.playlists;
    // A scope not in an order of its own sends no ids: its albums name them.
    final empty = model.scope.trackIds.isEmpty && model.albums.isEmpty && !listing;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Crumbs(model: model, phone: phone),
        Expanded(
          child: empty
              ? const Prompt()
              // One line each (a card's head, a disc's label, a song), built only when in view: a
              // large root's scope can be one album of thousands of songs.
              : _lazy(context, listing),
        ),
      ],
    );
  }

  Widget _lazy(BuildContext context, bool listing) {
    final lines = listing
        ? [for (final list in model.lists) () => ListCardView(model: model, list: list)]
        : [for (final album in model.albums) ...albumLines(model, album)];
    return ListView.builder(
      key: const ValueKey('sheet'),
      padding: EdgeInsets.all(context.rem(DeckRem.space3)),
      itemCount: lines.length,
      itemBuilder: (context, at) => lines[at](),
    );
  }
}

/// An album of the scope as Details' lines: its head (cover, who and when), then its discs'
/// labels and songs, each line a slice of the album's card.
List<Widget Function()> albumLines(LibraryModel model, AlbumView album) {
  final held = model.tracks[model.active?.id] ?? const <String, Track>{};
  final parts = <Widget Function()>[
    for (final disc in album.discs) ...[
      if (album.discs.length > 1) () => _DiscLabel(number: disc.number.toInt()),
      for (final id in disc.trackIds)
        if (held[id] case final track?) () => SongRow(model: model, track: track, albumArtist: album.artist),
    ],
  ];
  return [
    () => CardSlice(
      key: ValueKey('album:${album.key}'),
      first: true,
      last: parts.isEmpty,
      child: AlbumHead(model: model, album: album),
    ),
    for (final (at, part) in parts.indexed) () => CardSlice(last: at == parts.length - 1, child: part()),
  ];
}

/// A slice of a card (a `Panel`'s frame): its top edge on the first, its bottom on the last.
class CardSlice extends StatelessWidget {
  const CardSlice({super.key, this.first = false, this.last = false, required this.child});
  final bool first;
  final bool last;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final tone = context.tone;
    final radius = context.rem(DeckRem.radiusMd);
    final space = context.rem(DeckRem.space4);
    // The whole frame drawn, its open edges past the slice and clipped away.
    final past = 2 * (radius + DeckPx.borderWidth);
    return Padding(
      padding: EdgeInsets.only(bottom: last ? space : 0),
      child: ClipRect(
        child: Stack(
          children: [
            Positioned(
              left: 0,
              right: 0,
              top: first ? 0 : -past,
              bottom: last ? 0 : -past,
              child: DeckBox(
                color: tone.surface,
                radius: BorderRadius.circular(radius),
                border: Border.all(color: tone.border, width: DeckPx.borderWidth),
              ),
            ),
            Padding(padding: EdgeInsets.fromLTRB(space, first ? space : 0, space, last ? space : 0), child: child),
          ],
        ),
      ),
    );
  }
}

class _DiscLabel extends StatelessWidget {
  const _DiscLabel({required this.number});
  final int number;

  @override
  Widget build(BuildContext context) => Padding(
    padding: EdgeInsets.symmetric(horizontal: context.rem(DeckRem.space3), vertical: context.rem(DeckRem.space1)),
    child: DeckText.legend(context, 'CD $number'),
  );
}

/// Nothing in scope: what Details is for.
class Prompt extends StatelessWidget {
  const Prompt({super.key});

  @override
  Widget build(BuildContext context) => Center(
    child: Padding(
      padding: EdgeInsets.all(context.rem(DeckRem.space4)),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          Text(
            words('detail.promptTitle'),
            textAlign: TextAlign.center,
            style: DeckText.sans(context, size: DeckRem.textLg, weight: DeckType.weightMedium),
          ),
          SizedBox(height: context.rem(DeckRem.space2)),
          Text(
            words('detail.promptBody'),
            textAlign: TextAlign.center,
            style: DeckText.sans(context, color: context.tone.fgMuted),
          ),
        ],
      ),
    ),
  );
}

/// Where the scope comes from: the view's name over the whole root, else each step to it; a step
/// above the last goes back to it.
class Crumbs extends StatelessWidget {
  const Crumbs({super.key, required this.model, required this.phone});
  final LibraryModel model;
  final bool phone;

  void goTo(String? key) {
    if (!phone) {
      model.send(engine.LibraryIntent.currentRow(row: key));
      return;
    }
    // A phone's levels follow: a step's level entered, or the top one left.
    final top = model.levels.open.firstOrNull;
    if (key != null) {
      model.send(engine.LibraryIntent.enterLevel(row: key));
    } else if (top != null) {
      model.send(engine.LibraryIntent.leaveLevel(row: top.key));
    } else {
      model.send(const engine.LibraryIntent.currentRow());
    }
  }

  /// The artist Details shows (the breadcrumb's last step an artist's group), by name; else none.
  String? get shownArtist {
    final last = model.crumbs.lastOrNull;
    final key = last?.key;
    return key != null && artistOfKey(key) != null ? last!.label : null;
  }

  @override
  Widget build(BuildContext context) {
    final tone = context.tone;
    final crumbs = model.crumbs;
    final root = model.active;
    final view = root?.view ?? LibraryView.files;
    final style = DeckText.sans(context, size: DeckRem.textMd, weight: DeckType.weightMedium);
    final artist = shownArtist;
    final picture = artist == null ? null : model.artistPicture(root?.id, artist);
    final name = crumbs.lastOrNull?.label ?? words(viewLabels[view]!);
    return Padding(
      padding: EdgeInsets.fromLTRB(
        context.rem(DeckRem.space3),
        context.rem(DeckRem.space2),
        context.rem(DeckRem.space3),
        0,
      ),
      child: Row(
        children: [
          Expanded(
            child: Wrap(
              key: const ValueKey('crumbs'),
              spacing: context.rem(DeckRem.space1),
              crossAxisAlignment: WrapCrossAlignment.center,
              children: [
                if (crumbs.isEmpty) Text(words(viewLabels[view]!), style: style),
                for (final (at, crumb) in crumbs.indexed) ...[
                  if (at > 0) Text('›', style: style.copyWith(color: tone.fgSubtle)),
                  if (at < crumbs.length - 1)
                    GestureDetector(
                      onTap: () => goTo(crumb.key),
                      child: Text(crumb.label, style: style.copyWith(color: tone.accentInk)),
                    )
                  else
                    Row(
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        // The artist's picture beside their name, round.
                        if (picture != null && picture.isNotEmpty) ...[
                          ArtistFace(key: const ValueKey('crumb-picture'), root: root?.id, picture: picture, size: 1.5),
                          SizedBox(width: context.rem(DeckRem.space2)),
                        ],
                        Text(crumb.label, style: style),
                      ],
                    ),
                ],
              ],
            ),
          ),
          // The rest of what it shows does (play next, add to the queue; an artist's picture while
          // it shows an artist). Not in Lists, whose cards have their own.
          if (root != null && view != LibraryView.playlists)
            Builder(
              builder: (context) => DeckKey(
                key: const ValueKey('shown-menu'),
                label: words('menu.folder', {'title': name}),
                variant: KeyVariant.ghost,
                size: KeySize.sm,
                square: true,
                onPressed: () {
                  final box = context.findRenderObject()! as RenderBox;
                  final at = box.localToGlobal(Offset(0, box.size.height));
                  showLibraryMenu(context, model, MenuFor.shown(artist: artist), at);
                },
                child: const Glyph(Glyphs.dots),
              ),
            ),
        ],
      ),
    );
  }
}

/// An album's head in Details: its cover, who and when, how many songs, and a key that plays it.
class AlbumHead extends StatelessWidget {
  const AlbumHead({super.key, required this.model, required this.album});
  final LibraryModel model;
  final AlbumView album;

  @override
  Widget build(BuildContext context) {
    final tone = context.tone;
    final root = model.active?.id;
    final count = album.discs.fold(0, (sum, disc) => sum + disc.trackIds.length);
    final line = [
      album.artist.isEmpty ? words('album.unknownArtist') : album.artist,
      album.year,
      album.genre,
    ].where((part) => part.isNotEmpty).join(' · ');
    return MenuArea(
      model: model,
      target: MenuFor.album(title: album.title, tracks: [for (final disc in album.discs) ...disc.trackIds]),
      child: Padding(
        padding: EdgeInsets.all(context.rem(DeckRem.space3)),
        child: Row(
          children: [
            Cover(root: root, cover: album.coverDataUrl, size: 4.5),
            SizedBox(width: context.rem(DeckRem.space3)),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(
                    album.title,
                    style: DeckText.sans(context, size: DeckRem.textLg, weight: DeckType.weightMedium),
                  ),
                  SizedBox(height: context.rem(DeckRem.space1)),
                  Text(line, style: DeckText.sans(context, color: tone.fgMuted)),
                  SizedBox(height: context.rem(DeckRem.space1)),
                  Text(counted('tracks.count', count), style: DeckText.mono(context)),
                ],
              ),
            ),
            // The album played from its first song, the queue named after it.
            if (root != null)
              DeckKey(
                key: ValueKey('play-album:${album.key}'),
                label: words('lists.playLabel', {'name': album.title}),
                variant: KeyVariant.ghost,
                size: KeySize.sm,
                square: true,
                onPressed: () => model.send(
                  engine.LibraryIntent.playTracks(
                    root: root,
                    tracks: [for (final disc in album.discs) ...disc.trackIds],
                    at: 0,
                    label: album.title,
                    toggle: false,
                    shuffle: false,
                  ),
                ),
                child: const Glyph(Glyphs.play),
              ),
          ],
        ),
      ),
    );
  }
}

/// A song in Details: its number, title, artist (when not the album's), length and codec; tapped,
/// it plays; its box picks it.
class SongRow extends StatelessWidget {
  const SongRow({super.key, required this.model, required this.track, this.albumArtist = ''});
  final LibraryModel model;
  final Track track;
  final String albumArtist;

  @override
  Widget build(BuildContext context) {
    final tags = track.metadata;
    final selected = model.active?.selected.contains(track.id) ?? false;
    final length = track.audio?.durationMs;
    void pick() => model.send(engine.LibraryIntent.pick(track: track.id, range: false));
    return MenuArea(
      model: model,
      target: MenuFor.track(track: track.id),
      child: ListRow(
        key: ValueKey('song:${track.id}'),
        chosen: selected,
        playing: model.currentKey == '${model.active?.id}:${track.id}',
        lead: tags.trackNumber,
        label: tags.title.isEmpty ? track.name : tags.title,
        sub: tags.artist == albumArtist ? '' : tags.artist,
        meta: length == null ? '' : minutes(length),
        format: codecOf(track),
        selectable: true,
        // A song tapped plays (what Details shows becomes the queue); its box picks it.
        onSelect: () => model.send(engine.LibraryIntent.play(track: track.id, how: How.play)),
        onPick: pick,
      ),
    );
  }
}

/// A list of the Playlists view: its name, its songs and how long they last, then each entry.
class ListCardView extends StatelessWidget {
  const ListCardView({super.key, required this.model, required this.list});
  final LibraryModel model;
  final ListCard list;

  /// A playlist of a root that can be written: its entries move (by their grip) and go out.
  bool get editable => list.path != null && model.active != null && !model.active!.caps.readOnly;

  /// One entry: in a playlist that can be written, dragged by its grip onto another's place, and
  /// taken out by its key (its file stays).
  Widget entryRow(BuildContext context, String? root, ListEntry entry) {
    final tone = context.tone;
    final path = list.path;
    Widget row(bool over, bool before) => DecoratedBox(
      decoration: BoxDecoration(
        border: over
            ? Border(
                top: before ? BorderSide(color: tone.accent, width: 2) : BorderSide.none,
                bottom: before ? BorderSide.none : BorderSide(color: tone.accent, width: 2),
              )
            : const Border(),
      ),
      child: Row(
        children: [
          if (editable)
            Draggable<int>(
              key: ValueKey('entry-grip:${entry.key}'),
              data: entry.index,
              axis: Axis.vertical,
              feedback: Material(
                color: tone.surface,
                elevation: 4,
                child: Padding(
                  padding: EdgeInsets.all(context.rem(DeckRem.space2)),
                  child: Text(entry.title, style: DeckText.sans(context, weight: DeckType.weightMedium)),
                ),
              ),
              child: MouseRegion(
                cursor: SystemMouseCursors.grab,
                child: SizedBox(
                  width: context.rem(1.25),
                  height: context.rem(2.5),
                  child: Center(child: Glyph(Glyphs.grip, size: .75, color: tone.fgSubtle)),
                ),
              ),
            )
          else
            SizedBox(width: context.rem(DeckRem.space2)),
          Cover(root: root, cover: entry.cover, size: 1.75),
          Expanded(
            child: ListRow(
              key: ValueKey('entry:${entry.key}'),
              muted: entry.missing,
              label: entry.title,
              sub: entry.missing ? words('lists.missing') : entry.sub,
              onSelect: entry.missing || entry.trackId == null
                  ? null
                  : () => model.send(engine.LibraryIntent.pick(track: entry.trackId!, range: false)),
            ),
          ),
          if (editable && root != null && path != null)
            DeckKey(
              key: ValueKey('entry-out:${entry.key}'),
              label: words('menu.removeFromPlaylist'),
              variant: KeyVariant.ghost,
              size: KeySize.sm,
              square: true,
              onPressed: () =>
                  model.send(engine.LibraryIntent.removePlaylistEntry(root: root, path: path, index: entry.index)),
              child: const Glyph(Glyphs.close, size: .625),
            ),
        ],
      ),
    );
    if (!editable || root == null || path == null) return row(false, false);
    return DragTarget<int>(
      onWillAcceptWithDetails: (details) => details.data != entry.index,
      onAcceptWithDetails: (details) => model.send(
        engine.LibraryIntent.movePlaylistEntry(root: root, path: path, from: details.data, to: entry.index),
      ),
      builder: (context, candidates, _) =>
          row(candidates.isNotEmpty, candidates.isNotEmpty && candidates.first! > entry.index),
    );
  }

  @override
  Widget build(BuildContext context) {
    final tone = context.tone;
    final root = model.active?.id;
    return Padding(
      padding: EdgeInsets.only(bottom: context.rem(DeckRem.space4)),
      child: Panel(
        key: ValueKey('list:${list.key}'),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Padding(
              padding: EdgeInsets.all(context.rem(DeckRem.space3)),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Row(
                    children: [
                      Expanded(
                        child: Text(
                          list.name,
                          style: DeckText.sans(context, size: DeckRem.textLg, weight: DeckType.weightMedium),
                        ),
                      ),
                      // Its songs as an `.m3u8` file, for other players.
                      if (root != null && list.trackIds.isNotEmpty)
                        DeckKey(
                          key: ValueKey('export:${list.key}'),
                          label: words('menu.exportPlaylist'),
                          size: KeySize.sm,
                          onPressed: () => model.send(
                            engine.LibraryIntent.exportList(root: root, name: list.name, tracks: list.trackIds),
                          ),
                          child: Text(
                            words('menu.exportPlaylist'),
                            style: DeckText.sans(context, weight: DeckType.weightMedium),
                          ),
                        ),
                    ],
                  ),
                  SizedBox(height: context.rem(DeckRem.space1)),
                  Text(
                    [
                      counted('tracks.count', list.trackIds.length),
                      if (list.durationMs > 0) minutes(list.durationMs),
                    ].join(' · '),
                    style: DeckText.mono(context),
                  ),
                ],
              ),
            ),
            list.entries.isEmpty
                ? Padding(
                    padding: EdgeInsets.all(context.rem(DeckRem.space3)),
                    child: Text(words('lists.empty'), style: DeckText.sans(context, color: tone.fgMuted)),
                  )
                : Column(
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    children: [for (final entry in list.entries) entryRow(context, root, entry)],
                  ),
          ],
        ),
      ),
    );
  }
}

/// What the search finds: a few artists and albums, then the songs, best first.
class Found extends StatelessWidget {
  const Found({super.key, required this.model, this.onShown});
  final LibraryModel model;
  final VoidCallback? onShown;

  void chosen() {
    model.send(const engine.LibraryIntent.search(query: ''));
    onShown?.call();
  }

  @override
  Widget build(BuildContext context) {
    final found = model.found;
    final root = model.active?.id;
    final tone = context.tone;
    Widget head(String key) => Padding(
      padding: EdgeInsets.fromLTRB(
        context.rem(DeckRem.space3),
        context.rem(DeckRem.space3),
        context.rem(DeckRem.space3),
        context.rem(DeckRem.space1),
      ),
      child: DeckText.legend(context, words(key)),
    );
    Widget group(SearchGroup group) => GestureDetector(
      key: ValueKey('found:${group.kind.name}:${group.key}'),
      behavior: HitTestBehavior.opaque,
      onTap: () {
        model.send(
          engine.LibraryIntent.goToGroup(
            track: group.trackId,
            group: group.kind == GroupKind.artist ? Group.artist : Group.album,
          ),
        );
        chosen();
      },
      child: Padding(
        padding: EdgeInsets.symmetric(horizontal: context.rem(DeckRem.space3), vertical: context.rem(DeckRem.space1)),
        child: Row(
          children: [
            Cover(root: root, cover: group.cover, size: 2),
            SizedBox(width: context.rem(DeckRem.space2)),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(group.title, style: DeckText.sans(context, weight: DeckType.weightMedium)),
                  Text(
                    group.kind == GroupKind.artist
                        ? counted('tracks.count', group.count)
                        : (group.sub.isEmpty ? words('album.unknownArtist') : group.sub),
                    style: DeckText.sans(context, color: tone.fgMuted),
                  ),
                ],
              ),
            ),
          ],
        ),
      ),
    );
    // Built as they come into view, as the songs found can be thousands.
    final lines = <Widget Function()>[
      if (found.total == 0 && found.artists.isEmpty && found.albums.isEmpty)
        () => Padding(
          padding: EdgeInsets.all(context.rem(DeckRem.space4)),
          child: Text(words('search.none'), style: DeckText.sans(context, color: tone.fgMuted)),
        ),
      if (found.artists.isNotEmpty) ...[
        () => head('search.artists'),
        for (final one in found.artists) () => group(one),
      ],
      if (found.albums.isNotEmpty) ...[() => head('search.albums'), for (final one in found.albums) () => group(one)],
      if (found.results.isNotEmpty) ...[
        () => head('search.songs'),
        for (final result in found.results)
          () => ListRow(
            key: ValueKey('found:song:${result.id}'),
            label: result.title,
            sub: [
              result.artist.isEmpty ? words('album.unknownArtist') : result.artist,
              result.album,
            ].where((part) => part.isNotEmpty).join(' - '),
            meta: result.duration,
            format: result.codec,
            onSelect: () {
              if (root != null) {
                model.send(engine.LibraryIntent.showTrack(root: root, track: result.id, details: true));
              }
              chosen();
            },
          ),
      ],
    ];
    return ListView.builder(
      key: const ValueKey('found'),
      itemCount: lines.length,
      itemBuilder: (context, at) => lines[at](),
    );
  }
}
