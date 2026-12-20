// The search (`src/views/search-panel.html`, `src/lib/search.ts`): its field and what it finds in
// the active root, a few artists and albums, then the songs, best first. On a phone it is a layer
// under the tabs, over the panes (`SearchLayer`); on a computer, a dialog (`showSearchDialog`). The tabs'
// bar's key opens it and closes it, as it was left: its query kept, to go on from it. A choice
// closes it and shows what was chosen in Details: an artist or an album its group, a song itself.
// Above what it finds, what the engine suggests as a filter is written (`key:` → the library's
// keys with their counts): a tap, or Enter, takes it into the field
// (RECORD/2026-12-15.song-classification.WIP.md, 1e).

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../deck/deck.dart';
import '../engine/library.dart';
import '../src/rust/api/library.dart' as engine;
import '../src/rust/api/library_wire.dart' hide TextField;
import '../src/rust/api/texts.dart' as texts show lit;
import 'cover.dart';
import 'form.dart' show DialogFrame;
import 'frame.dart' show counted, words;
import 'queue.dart' show codecInk;

/// A suggestion taken: the query it makes, in the field and to the engine.
void takeSuggestion(LibraryModel model, SearchSuggestion one) {
  model.searchTaken.value = one.query;
  model.send(engine.LibraryIntent.search(query: one.query));
}

/// The first of what the search finds, chosen (Enter in its field): a suggestion, else an artist,
/// an album, a song.
void chooseFirst(LibraryModel model, VoidCallback onChosen) {
  final found = model.found;
  if (found.suggestions.firstOrNull case final one?) {
    takeSuggestion(model, one);
    return;
  }
  final group = found.artists.firstOrNull ?? found.albums.firstOrNull;
  if (group != null) {
    chooseGroup(model, group, onChosen);
  } else if (found.results.firstOrNull case final result?) {
    chooseSong(model, result.id, onChosen);
  }
}

/// An artist or an album chosen: Details shows its group (in Artists or Albums).
void chooseGroup(LibraryModel model, SearchGroup group, VoidCallback onChosen) {
  model.send(
    engine.LibraryIntent.goToGroup(
      track: group.trackId,
      group: group.kind == GroupKind.artist ? Group.artist : Group.album,
    ),
  );
  onChosen();
}

/// A song chosen: Details shows it.
void chooseSong(LibraryModel model, String track, VoidCallback onChosen) {
  if (model.active?.id case final root?) {
    model.send(engine.LibraryIntent.showTrack(root: root, track: track, details: true));
  }
  onChosen();
}

/// The search's field: each change asks the engine, which answers with what it finds. It takes the
/// focus as it comes; Enter chooses the first of what is found.
class SearchField extends StatefulWidget {
  const SearchField({super.key, required this.model, required this.onChosen});
  final LibraryModel model;
  final VoidCallback onChosen;

  @override
  State<SearchField> createState() => _SearchFieldState();
}

class _SearchFieldState extends State<SearchField> {
  late final field = TextEditingController(text: widget.model.found.query)
    ..selection = TextSelection(baseOffset: 0, extentOffset: widget.model.found.query.length);

  final focus = FocusNode();

  @override
  void initState() {
    super.initState();
    widget.model.searchTaken.addListener(taken);
  }

  /// A suggestion taken: its query in the field, the caret at its end, the focus kept.
  void taken() {
    final query = widget.model.searchTaken.value;
    if (query == null) return;
    widget.model.searchTaken.value = null;
    field.value = TextEditingValue(
      text: query,
      selection: TextSelection.collapsed(offset: query.length),
    );
    focus.requestFocus();
  }

  @override
  void dispose() {
    widget.model.searchTaken.removeListener(taken);
    field.dispose();
    focus.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final tone = context.tone;
    final style = DeckText.sans(context, size: DeckRem.textMd);
    OutlineInputBorder edge(Color colour) => OutlineInputBorder(
      borderRadius: BorderRadius.circular(context.rem(DeckRem.radiusKey)),
      borderSide: BorderSide(color: colour),
    );
    return Row(
      children: [
        // The lens before the field.
        Glyph(Glyphs.search, size: 1, color: tone.fgSubtle),
        SizedBox(width: context.rem(DeckRem.space2)),
        Expanded(
          child: Semantics(
            label: words('search.label'),
            child: SizedBox(
              height: context.rem(DeckRem.controlMd),
              child: TextField(
                key: const ValueKey('search'),
                controller: field,
                focusNode: focus,
                autofocus: true,
                style: style,
                cursorColor: tone.accent,
                textInputAction: TextInputAction.search,
                onChanged: (query) => widget.model.send(engine.LibraryIntent.search(query: query)),
                onSubmitted: (_) => chooseFirst(widget.model, widget.onChosen),
                decoration: InputDecoration(
                  isDense: true,
                  filled: true,
                  fillColor: tone.field,
                  hintText: words('search.placeholder'),
                  hintStyle: style.copyWith(color: tone.fgSubtle),
                  contentPadding: EdgeInsets.symmetric(
                    horizontal: context.rem(DeckRem.space3),
                    vertical: context.rem(DeckRem.space2),
                  ),
                  border: edge(tone.borderStrong),
                  enabledBorder: edge(tone.borderStrong),
                  focusedBorder: edge(tone.accent),
                ),
              ),
            ),
          ),
        ),
      ],
    );
  }
}

/// The search on a phone: under the tabs, over the panes; its field on the sunken ground, what it
/// finds scrolling under it. Escape closes it, as the system's back does.
class SearchLayer extends StatelessWidget {
  const SearchLayer({super.key, required this.model, required this.onChosen, required this.onClose});
  final LibraryModel model;

  /// Something chosen: the search closes, Details comes.
  final VoidCallback onChosen;
  final VoidCallback onClose;

  @override
  Widget build(BuildContext context) {
    final tone = context.tone;
    return CallbackShortcuts(
      bindings: {const SingleActivator(LogicalKeyboardKey.escape): onClose},
      child: ColoredBox(
        key: const ValueKey('search-layer'),
        color: tone.surface,
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            DecoratedBox(
              decoration: BoxDecoration(
                color: tone.sunken,
                border: Border(bottom: BorderSide(color: tone.border)),
              ),
              child: Padding(
                padding: EdgeInsets.symmetric(
                  horizontal: context.rem(DeckRem.space3),
                  vertical: context.rem(DeckRem.space2),
                ),
                child: SearchField(model: model, onChosen: onChosen),
              ),
            ),
            Expanded(
              child: Found(model: model, onChosen: onChosen),
            ),
          ],
        ),
      ),
    );
  }
}

/// The search on a computer: its field and what it finds in a dialog (`search-dialog.html`), until
/// it is closed or something is chosen.
Future<void> showSearchDialog(BuildContext context, LibraryModel model) {
  final deck = Deck.of(context);
  return showDialog<void>(
    context: context,
    builder: (context) {
      void close() => Navigator.of(context).pop();
      return Dialog(
        backgroundColor: Colors.transparent,
        insetPadding: EdgeInsets.all(deck.root),
        child: ConstrainedBox(
          constraints: BoxConstraints(maxWidth: deck.root * 35, maxHeight: MediaQuery.sizeOf(context).height * .9),
          child: Deck(
            tone: deck.tone,
            root: deck.root,
            rows: deck.rows,
            child: Builder(
              builder: (context) => DialogFrame(
                key: const ValueKey('search-dialog'),
                title: words('search.title'),
                onClose: close,
                closeLabel: words('people.close'),
                scrolls: false,
                child: ListenableBuilder(
                  listenable: model,
                  builder: (context, _) => Column(
                    mainAxisSize: MainAxisSize.min,
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    children: [
                      SearchField(model: model, onChosen: close),
                      if (model.found.query.trim().isNotEmpty) ...[
                        SizedBox(height: context.rem(DeckRem.space3)),
                        Flexible(
                          child: Found(model: model, onChosen: close, shrinkWrap: true),
                        ),
                      ],
                    ],
                  ),
                ),
              ),
            ),
          ),
        ),
      );
    },
  );
}

/// What the search finds: a few artists and albums, then the songs, best first; past the songs
/// drawn, how many more. Each as a row of the queue: its cover, its title, a line under it, and a
/// song's length in its codec's colour (a group's ›); what was typed lit where it is found.
/// Nothing while nothing is typed.
class Found extends StatelessWidget {
  const Found({super.key, required this.model, required this.onChosen, this.shrinkWrap = false});
  final LibraryModel model;
  final VoidCallback onChosen;

  /// As tall as what it lists (in a dialog), else as its room.
  final bool shrinkWrap;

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
    Widget note(String text) => Padding(
      padding: EdgeInsets.all(context.rem(DeckRem.space3)),
      child: Text(
        text,
        style: DeckText.sans(context, size: DeckRem.textSm, color: tone.fgMuted),
      ),
    );
    Widget group(SearchGroup group) => FoundRow(
      key: ValueKey('found:${group.kind.name}:${group.key}'),
      root: root,
      cover: group.cover,
      round: group.kind == GroupKind.artist,
      title: group.title,
      sub: group.kind == GroupKind.artist
          ? counted('tracks.count', group.count)
          : (group.sub.isEmpty ? words('album.unknownArtist') : group.sub),
      query: found.query,
      end: Glyph(
        '<path d="M6 3.5 10.5 8 6 12.5" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>',
        size: .875,
        color: tone.fgSubtle,
      ),
      onTap: () => chooseGroup(model, group, onChosen),
    );
    final typed = found.query.trim().isNotEmpty;
    final more = found.total - found.results.length;
    // Built as they come into view, as the songs found can be many.
    final lines = <Widget Function()>[
      if (typed && found.total == 0 && found.artists.isEmpty && found.albums.isEmpty && found.suggestions.isEmpty)
        () => note(words('search.none')),
      // A search with a filter, not kept yet: kept as a smart list (2d).
      if (found.canSave)
        () => Padding(
          padding: EdgeInsets.fromLTRB(
            context.rem(DeckRem.space3),
            context.rem(DeckRem.space2),
            context.rem(DeckRem.space3),
            0,
          ),
          child: Align(
            alignment: Alignment.centerRight,
            child: DeckKey(
              key: const ValueKey('save-smart-list'),
              label: words('search.saveSmart'),
              size: KeySize.sm,
              onPressed: () => model.send(const engine.LibraryIntent.saveSmartList()),
              child: Text(
                words('search.saveSmart').toUpperCase(),
                style: DeckText.label(context, color: tone.fg),
              ),
            ),
          ),
        ),
      if (found.suggestions.isNotEmpty) ...[
        () => head('search.filters'),
        for (final one in found.suggestions)
          () =>
              SuggestionRow(key: ValueKey('suggested:${one.text}'), one: one, onTap: () => takeSuggestion(model, one)),
      ],
      if (found.artists.isNotEmpty) ...[
        () => head('search.artists'),
        for (final one in found.artists) () => group(one),
      ],
      if (found.albums.isNotEmpty) ...[() => head('search.albums'), for (final one in found.albums) () => group(one)],
      if (found.results.isNotEmpty) ...[
        if (found.artists.isNotEmpty || found.albums.isNotEmpty) () => head('search.songs'),
        for (final result in found.results)
          () => FoundRow(
            key: ValueKey('found:song:${result.id}'),
            root: root,
            cover: result.cover,
            title: result.title,
            sub: [
              result.artist.isEmpty ? words('album.unknownArtist') : result.artist,
              result.album,
            ].where((part) => part.isNotEmpty).join(' - '),
            query: found.query,
            end: ConstrainedBox(
              constraints: BoxConstraints(minWidth: context.rem(2)),
              child: Text(
                result.duration,
                textAlign: TextAlign.end,
                style: DeckText.mono(
                  context,
                  size: DeckRem.textXs,
                  weight: DeckType.weightMedium,
                  color: codecInk(tone, result.codec),
                ),
              ),
            ),
            onTap: () => chooseSong(model, result.id, onChosen),
          ),
      ],
      if (more > 0) () => note(counted('search.more', more)),
    ];
    if (!typed) return const SizedBox.shrink();
    return ListView.builder(
      key: const ValueKey('found'),
      shrinkWrap: shrinkWrap,
      itemCount: lines.length,
      itemBuilder: (context, at) => lines[at](),
    );
  }
}

/// One of what the search finds, as a row of the queue (`queue-list.html`): its cover (an artist's
/// round), its title over its line, and at its end `end`.
class FoundRow extends StatelessWidget {
  const FoundRow({
    super.key,
    required this.root,
    required this.cover,
    this.round = false,
    required this.title,
    required this.sub,
    required this.query,
    required this.end,
    required this.onTap,
  });

  final String? root;
  final String? cover;
  final bool round;
  final String title;
  final String sub;

  /// What was typed: lit where it is found.
  final String query;
  final Widget end;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final tone = context.tone;
    Widget lines(String text, TextStyle style) => Text.rich(
      TextSpan(
        children: [
          for (final part in texts.lit(text: text, query: query))
            TextSpan(
              text: part.text,
              style: part.hit ? TextStyle(color: tone.accentInk, fontWeight: FontWeight.w700) : null,
            ),
        ],
      ),
      maxLines: 1,
      overflow: TextOverflow.ellipsis,
      style: style,
    );
    final art = Cover(root: root, cover: cover, size: 2.25, band: true);
    return GestureDetector(
      behavior: HitTestBehavior.opaque,
      onTap: onTap,
      child: Container(
        constraints: BoxConstraints(minHeight: context.rem(context.rows.rowQueue)),
        padding: EdgeInsets.symmetric(horizontal: context.rem(DeckRem.space3), vertical: context.rem(DeckRem.space1)),
        decoration: BoxDecoration(
          color: tone.surface,
          border: Border(bottom: BorderSide(color: tone.border)),
        ),
        child: Row(
          children: [
            round ? ClipOval(child: art) : art,
            SizedBox(width: context.rem(DeckRem.space3)),
            Expanded(
              child: Column(
                mainAxisSize: MainAxisSize.min,
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  lines(title, DeckText.sans(context, size: DeckRem.textSm, color: tone.fg)),
                  SizedBox(height: context.rem(.125)),
                  lines(sub, DeckText.sans(context, size: DeckRem.textXs, color: tone.fgMuted)),
                ],
              ),
            ),
            SizedBox(width: context.rem(DeckRem.space3)),
            end,
          ],
        ),
      ),
    );
  }
}

/// A filter suggested: what it writes, what it is (a value's label, or what the filter does), and
/// how many songs it finds. Tapped, the field keeps the focus.
class SuggestionRow extends StatelessWidget {
  const SuggestionRow({super.key, required this.one, required this.onTap});
  final SearchSuggestion one;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final tone = context.tone;
    final mono = DeckText.mono(context, size: DeckRem.textXs, weight: DeckType.weightMedium, color: tone.accentInk);
    return TextFieldTapRegion(
      child: GestureDetector(
        behavior: HitTestBehavior.opaque,
        onTap: onTap,
        child: Container(
          constraints: BoxConstraints(minHeight: context.rem(2.5)),
          padding: EdgeInsets.symmetric(horizontal: context.rem(DeckRem.space3), vertical: context.rem(DeckRem.space1)),
          decoration: BoxDecoration(
            color: tone.surface,
            border: Border(bottom: BorderSide(color: tone.border)),
          ),
          child: Row(
            children: [
              ConstrainedBox(
                constraints: BoxConstraints(minWidth: context.rem(5.5)),
                child: Text(one.text, style: mono),
              ),
              SizedBox(width: context.rem(DeckRem.space3)),
              Expanded(
                child: Text(
                  one.name ? words('search.filter.${one.kind.name}') : one.label,
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: DeckText.sans(context, size: DeckRem.textSm, color: tone.fg),
                ),
              ),
              if (one.count case final count?) ...[
                SizedBox(width: context.rem(DeckRem.space3)),
                Text(
                  '$count',
                  style: DeckText.mono(context, size: DeckRem.textXs, color: tone.fgMuted),
                ),
              ],
            ],
          ),
        ),
      ),
    );
  }
}
