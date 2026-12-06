// The album lookup (P6 step 4), the rename tab's third way, as `src/views/lookup-panel.html` draws
// it: the album and artist to look for and where, the releases found (the best fit first), then the
// one chosen: its cover, a box per tag it gives, and per file what would change. The dialog's key
// writes them (`applyLookup`). Its requests are asked natively, by the shared host.

import 'package:material_ui/material_ui.dart';

import '../deck/deck.dart';
import '../engine/library.dart';
import '../src/rust/api/library.dart' as engine;
import '../src/rust/api/library_wire.dart' hide TextField;
import 'form.dart';
import 'frame.dart' show counted, say, words;

/// A tag's label, as the lookup's columns say it.
String lookupLabel(LookupField field) => switch (field) {
  LookupField.title => 'field.title',
  LookupField.artist => 'field.artist',
  LookupField.album => 'field.album',
  LookupField.albumArtist => 'field.albumArtist',
  LookupField.trackNumber => 'field.track',
  LookupField.discNumber => 'field.disc',
  LookupField.year => 'field.year',
  LookupField.genre => 'field.genre',
  _ => 'lookup.ids',
};

/// A source by its name.
String sourceName(LookupSource source) => switch (source) {
  LookupSource.musicbrainz => 'MusicBrainz',
  LookupSource.discogs => 'Discogs',
};

class LookupPanel extends StatelessWidget {
  const LookupPanel({super.key, required this.model});
  final LibraryModel model;

  @override
  Widget build(BuildContext context) {
    final lookup = model.lookup;
    if (lookup == null) return const SizedBox.shrink();
    final tone = context.tone;
    final gap = context.rem(DeckRem.space3);
    void search() => model.send(const engine.LibraryIntent.searchReleases());
    final chosen = lookup.chosen;
    final terms = Row(
      crossAxisAlignment: CrossAxisAlignment.end,
      children: [
        Expanded(
          child: DeckField(
            id: 'lookup-album',
            label: words('field.album'),
            value: lookup.album,
            onChanged: (album) => model.send(engine.LibraryIntent.lookupTerms(album: album)),
            onSubmitted: (_) => search(),
          ),
        ),
        SizedBox(width: gap),
        Expanded(
          child: DeckField(
            id: 'lookup-artist',
            label: words('field.artist'),
            value: lookup.artist,
            onChanged: (artist) => model.send(engine.LibraryIntent.lookupTerms(artist: artist)),
            onSubmitted: (_) => search(),
          ),
        ),
        SizedBox(width: gap),
        wordKey(
          context,
          'lookup-search',
          words('lookup.search'),
          onPressed: lookup.busy != null || (lookup.album.trim().isEmpty && lookup.artist.trim().isEmpty)
              ? null
              : search,
        ),
      ],
    );
    final sources = Wrap(
      spacing: gap,
      crossAxisAlignment: WrapCrossAlignment.center,
      children: [
        Text(words('lookup.sources'), style: DeckText.sans(context, color: tone.fgMuted)),
        for (final source in LookupSource.values)
          DeckCheck(
            key: ValueKey('lookup-source:${source.name}'),
            label: sourceName(source),
            on: lookup.sources.contains(source),
            // One at least.
            onChanged: lookup.sources.length == 1 && lookup.sources.contains(source)
                ? null
                : (on) => model.send(engine.LibraryIntent.toggleLookupSource(source: source, on_: on)),
          ),
      ],
    );
    return Column(
      key: const ValueKey('lookup'),
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        terms,
        SizedBox(height: context.rem(DeckRem.space2)),
        sources,
        note(context, words('lookup.source')),
        for (final error in lookup.errors) note(context, say(error), bad: true, id: 'lookup-error'),
        if (lookup.busy == LookupBusy.search || lookup.busy == LookupBusy.release)
          note(
            context,
            words(lookup.busy == LookupBusy.release ? 'lookup.reading' : 'lookup.search'),
            id: 'lookup-busy',
          ),
        SizedBox(height: gap),
        if (chosen != null)
          _Chosen(model: model, lookup: lookup, chosen: chosen)
        else if (lookup.searched && lookup.candidates.isEmpty && lookup.busy == null)
          note(context, words('lookup.none'), id: 'lookup-none')
        else
          for (final candidate in lookup.candidates) _CandidateRow(model: model, candidate: candidate),
      ],
    );
  }
}

class _CandidateRow extends StatelessWidget {
  const _CandidateRow({required this.model, required this.candidate});
  final LibraryModel model;
  final Candidate candidate;

  @override
  Widget build(BuildContext context) {
    final release = candidate.release;
    final tone = context.tone;
    final facts = [
      release.artist,
      release.year,
      release.country,
      release.format,
      if (release.trackCount case final count?) counted('tracks.count', count),
    ].where((fact) => fact.isNotEmpty).join(' · ');
    return GestureDetector(
      key: ValueKey('release:${release.source.name}:${release.id}'),
      behavior: HitTestBehavior.opaque,
      onTap: () => model.send(engine.LibraryIntent.chooseRelease(source: release.source, id: release.id)),
      child: Padding(
        padding: EdgeInsets.symmetric(vertical: context.rem(DeckRem.space2)),
        child: Row(
          children: [
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(
                    '${sourceName(release.source)} · ${release.title}',
                    style: DeckText.sans(context, size: DeckRem.textMd, weight: DeckType.weightMedium),
                  ),
                  Text(facts, style: DeckText.sans(context, color: tone.fgMuted)),
                ],
              ),
            ),
            Text(words('lookup.fit', {'fit': '${candidate.fit}'}), style: DeckText.mono(context)),
          ],
        ),
      ),
    );
  }
}

class _Chosen extends StatelessWidget {
  const _Chosen({required this.model, required this.lookup, required this.chosen});
  final LibraryModel model;
  final LookupView lookup;
  final ChosenView chosen;

  @override
  Widget build(BuildContext context) {
    final tone = context.tone;
    final release = chosen.release;
    final cover = lookup.cover;
    final ticked = lookup.fields.toSet();
    final idsTicked = chosen.ids.isNotEmpty && chosen.ids.every(ticked.contains);
    final picture = cover.state == CoverState.ready ? Uri.tryParse(cover.dataUrl)?.data?.contentAsBytes() : null;
    return Column(
      key: const ValueKey('lookup-chosen'),
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Row(
          children: [
            wordKey(
              context,
              'lookup-back',
              '‹ ${words('lookup.back')}',
              variant: KeyVariant.ghost,
              onPressed: () => model.send(const engine.LibraryIntent.leaveRelease()),
            ),
            SizedBox(width: context.rem(DeckRem.space2)),
            Expanded(
              child: Text(
                '${sourceName(release.source)} · ${release.title} · ${release.artist}',
                style: DeckText.sans(context, weight: DeckType.weightMedium),
              ),
            ),
            Text(words('lookup.fit', {'fit': '${chosen.fit}'}), style: DeckText.mono(context)),
          ],
        ),
        SizedBox(height: context.rem(DeckRem.space2)),
        if (picture != null)
          Row(
            children: [
              Image.memory(picture, width: context.rem(6), height: context.rem(6), fit: BoxFit.cover),
              SizedBox(width: context.rem(DeckRem.space3)),
              Expanded(
                child: DeckCheck(
                  key: const ValueKey('lookup-cover'),
                  label: words('lookup.cover'),
                  on: cover.on_,
                  onChanged: (on) => model.send(engine.LibraryIntent.toggleLookupCover(on_: on)),
                ),
              ),
            ],
          )
        else if (cover.state case final state?)
          note(
            context,
            words(switch (state) {
              CoverState.loading => 'lookup.coverLoading',
              CoverState.discogs => 'lookup.coverDiscogs',
              _ => 'lookup.coverNone',
            }),
          ),
        if (chosen.columns.isEmpty && chosen.ids.isEmpty && cover.state != CoverState.ready)
          note(context, words('lookup.nothing'))
        else
          Wrap(
            spacing: context.rem(DeckRem.space3),
            runSpacing: context.rem(DeckRem.space1),
            children: [
              for (final field in chosen.columns)
                DeckCheck(
                  key: ValueKey('lookup-field:${field.name}'),
                  label: words(lookupLabel(field)),
                  on: ticked.contains(field),
                  onChanged: (on) => model.send(engine.LibraryIntent.toggleLookupField(field: field, on_: on)),
                ),
              if (chosen.ids.isNotEmpty)
                DeckCheck(
                  key: const ValueKey('lookup-ids'),
                  label: words('lookup.ids'),
                  on: idsTicked,
                  onChanged: (on) => model.send(engine.LibraryIntent.toggleLookupIds(on_: on)),
                ),
            ],
          ),
        if (chosen.unpaired > 0) note(context, counted('lookup.unpaired', chosen.unpaired)),
        SizedBox(height: context.rem(DeckRem.space2)),
        for (final plan in chosen.plans)
          Padding(
            key: ValueKey('lookup-plan:${plan.trackId}'),
            padding: EdgeInsets.symmetric(vertical: context.rem(DeckRem.space1)),
            child: Row(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Expanded(
                  child: Text(
                    plan.name,
                    style: DeckText.mono(context, size: DeckRem.textSm, color: tone.fgMuted),
                  ),
                ),
                Expanded(
                  flex: 2,
                  child: Text(
                    plan.changes.isEmpty
                        ? '—'
                        : [
                            for (final change in plan.changes)
                              if (chosen.columns.contains(change.field))
                                '${words(lookupLabel(change.field))}: ${change.to}',
                          ].join(' · '),
                    style: DeckText.sans(context, color: plan.track == null ? tone.fgSubtle : tone.fg),
                  ),
                ),
              ],
            ),
          ),
      ],
    );
  }
}
