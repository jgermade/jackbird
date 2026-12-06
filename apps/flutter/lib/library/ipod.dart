// The iPod's tab (P7 step 7), as the page's desktop app draws it: its foot at the bottom of the
// library's pane (`src/views/ipod-foot.html`: its name, how full it is, a bar split by content,
// its songs; the whole foot a key to its sheet, the eject key at its right) and its sheet in
// Details (`src/views/ipod-sheet.html`: its model, its drive's space with the bar's legend, what it
// holds, what it says of itself, Rockbox when installed, whether jackbird can send songs to it,
// and the eject key). What they show is the bridge's (`ipod_shown`): what the iPod said of itself
// and its songs counted by the engine's `domain/ipod.rs`.

import 'package:material_ui/material_ui.dart';

import '../deck/deck.dart';
import '../engine/library.dart';
import '../src/rust/api/ipod.dart' show IpodShown;
import '../src/rust/api/library.dart' as engine;
import '../src/rust/api/library_wire.dart' hide TextField;
import 'frame.dart' show counted, words;
import 'server_details.dart' show UsageBar, UsagePart, driveSize, grouped;
import 'shelf.dart' show Caret;
import 'sources.dart' show SourceGlyphs;

/// The row an iPod's sheet shows at, as the engine knows it (`IPOD_ROW`).
const ipodRow = '@ipod';

/// The eject key's glyph (`ipod-foot.html`).
const ejectGlyph = '<path d="M8 2.75 13.25 9H2.75z"/><rect x="2.75" y="11" width="10.5" height="1.75" rx=".4"/>';

/// The sheet's back key's glyph.
const backGlyph =
    '<path d="M10 3.5 5.5 8l4.5 4.5" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>';

/// Each kind of content's colour in the space bar (the page's `TONES`).
Color contentColor(DeckTone tone, String kind) => switch (kind) {
  'music' => tone.accent,
  'covers' => tone.stripe2,
  'photos' => tone.infoLed,
  'rockbox' => tone.stripe1,
  _ => tone.fgMuted,
};

/// The parts of an iPod's space bar.
List<UsagePart> spaceParts(DeckTone tone, IpodShown shown) => [
  for (final part in shown.space?.parts ?? const []) (amount: part.bytes, color: contentColor(tone, part.kind)),
];

/// Whether the active root is an iPod's whose sheet shows.
bool showsIpodSheet(LibraryModel model) {
  final root = model.active;
  return root != null && root.caps.ipod && root.activeRowKey == ipodRow;
}

/// The foot of the library's pane while an iPod's tab is in front.
class IpodFoot extends StatelessWidget {
  const IpodFoot({super.key, required this.model, required this.root, this.onShown});
  final LibraryModel model;
  final RootView root;

  /// Its sheet is to be seen in Details (a phone slides to it).
  final VoidCallback? onShown;

  @override
  Widget build(BuildContext context) {
    final tone = context.tone;
    model.watchIpod(root.id);
    final shown = model.ipodsShown[root.id];
    final open = root.activeRowKey == ipodRow;
    final space = shown?.space;
    // Which library it shows, where Rockbox is on its drive: its own switch, beside the key.
    final switches = shown?.rockbox != null;
    final figures = shown == null
        ? ''
        : '${space == null ? words('ipod.foot.music', {'size': driveSize(shown.music)}) : words('ipod.foot.space', {'used': driveSize(space.used), 'total': driveSize(space.total)})}'
              ' · ${counted('tracks.count', shown.songs)}';
    return DecoratedBox(
      key: const ValueKey('ipod-foot'),
      decoration: BoxDecoration(
        color: tone.surface,
        border: Border(top: BorderSide(color: tone.border)),
      ),
      child: LayoutBuilder(
        builder: (context, room) {
          final openKey = _Hovered(
            id: 'ipod-foot-open',
            label: words('ipod.foot.open', {'name': root.label}),
            onTap: () {
              model.send(const engine.LibraryIntent.currentRow(row: ipodRow));
              onShown?.call();
            },
            child: Padding(
              padding: EdgeInsets.fromLTRB(
                context.rem(DeckRem.space4),
                context.rem(DeckRem.space2),
                context.rem(DeckRem.space4),
                context.rem(DeckRem.space3),
              ),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                spacing: context.rem(DeckRem.space2),
                children: [
                  // The name gives way to the figures, as the page's: they keep their width
                  // (all but the glyph's and 3rem of the name's), the name ends in an ellipsis.
                  LayoutBuilder(
                    builder: (context, room) => Row(
                      spacing: context.rem(DeckRem.space2),
                      children: [
                        Glyph(SourceGlyphs.ipod, size: .875, color: tone.fgMuted),
                        Expanded(
                          child: Text(
                            root.label,
                            maxLines: 1,
                            overflow: TextOverflow.ellipsis,
                            style: DeckText.sans(
                              context,
                              weight: DeckType.weightMedium,
                              color: open ? tone.accent : tone.fg,
                            ),
                          ),
                        ),
                        ConstrainedBox(
                          constraints: BoxConstraints(
                            maxWidth: (room.maxWidth - context.rem(.875 + 2 * DeckRem.space2 + 3)).clamp(
                              0,
                              room.maxWidth,
                            ),
                          ),
                          child: Text(
                            figures,
                            key: const ValueKey('ipod-foot-figures'),
                            maxLines: 1,
                            overflow: TextOverflow.ellipsis,
                            style: DeckText.mono(context, color: tone.fgMuted),
                          ),
                        ),
                      ],
                    ),
                  ),
                  if (shown != null && space != null)
                    UsageBar(parts: spaceParts(tone, shown), max: space.total, label: words('ipod.foot.meter')),
                ],
              ),
            ),
          );
          final extras = [
            if (switches)
              Padding(
                padding: EdgeInsets.symmetric(horizontal: context.rem(DeckRem.space2)),
                child: LibrarySwitch(model: model, root: root),
              ),
            if (model.ipodsHere)
              Padding(
                padding: EdgeInsets.only(right: context.rem(DeckRem.space2)),
                child: DeckKey(
                  key: const ValueKey('ipod-eject'),
                  label: words('ipod.ejectLabel', {'name': root.label}),
                  variant: KeyVariant.ghost,
                  size: KeySize.sm,
                  square: true,
                  onPressed: model.ejecting ? null : () => model.ejectIpod(root.id, root.label),
                  child: Glyph(ejectGlyph, color: tone.fg),
                ),
              ),
          ];
          // The key to the sheet keeps room for its name and figures (17rem, as the page's):
          // where the switch and the eject key would squeeze it, they go under it, at the right.
          if (!switches || room.maxWidth >= context.rem(17 + 9)) {
            return Row(
              children: [
                Expanded(child: openKey),
                ...extras,
              ],
            );
          }
          return Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              openKey,
              Padding(
                padding: EdgeInsets.only(bottom: context.rem(DeckRem.space1)),
                child: Row(mainAxisAlignment: MainAxisAlignment.end, children: extras),
              ),
            ],
          );
        },
      ),
    );
  }
}

/// Which of an iPod's libraries its tab shows (the page's W7): Apple's, its database's songs, or
/// Rockbox's, the music files on its drive; read again in the same tab when another is chosen.
class LibrarySwitch extends StatelessWidget {
  const LibrarySwitch({super.key, required this.model, required this.root});
  final LibraryModel model;
  final RootView root;

  @override
  Widget build(BuildContext context) {
    final tone = context.tone;
    final rockbox = !root.caps.ipodApple;
    String name(bool rockbox) => words(rockbox ? 'ipod.library.rockbox' : 'ipod.library.apple');
    return PopupMenuButton<bool>(
      key: const ValueKey('ipod-library'),
      tooltip: words('ipod.library.label'),
      color: tone.surface,
      initialValue: rockbox,
      onSelected: (chosen) {
        if (chosen != rockbox) model.showIpodLibrary(root.id, rockbox: chosen);
      },
      itemBuilder: (context) => [
        for (final one in const [false, true])
          PopupMenuItem(
            key: ValueKey('ipod-library:${one ? 'rockbox' : 'apple'}'),
            value: one,
            child: Tooltip(
              message: words(one ? 'ipod.library.rockboxTitle' : 'ipod.library.appleTitle'),
              child: Text(name(one), style: DeckText.sans(context, weight: DeckType.weightMedium)),
            ),
          ),
      ],
      child: DeckBox(
        height: context.rem(DeckRem.controlSm),
        color: tone.field,
        radius: BorderRadius.circular(context.rem(DeckRem.radiusKey)),
        border: Border.all(color: tone.borderStrong),
        padding: EdgeInsets.symmetric(horizontal: context.rem(DeckRem.space2)),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            Text(name(rockbox), style: DeckText.sans(context, weight: DeckType.weightMedium)),
            SizedBox(width: context.rem(DeckRem.space1)),
            CustomPaint(size: Size(context.rem(.5), context.rem(.3)), painter: Caret(tone.fgMuted)),
          ],
        ),
      ),
    );
  }
}

/// The foot's key to the sheet: the whole of it, sunken under the pointer.
class _Hovered extends StatefulWidget {
  const _Hovered({required this.id, required this.label, required this.onTap, required this.child});
  final String id;
  final String label;
  final VoidCallback onTap;
  final Widget child;

  @override
  State<_Hovered> createState() => _HoveredState();
}

class _HoveredState extends State<_Hovered> {
  bool over = false;

  @override
  Widget build(BuildContext context) => Semantics(
    button: true,
    label: widget.label,
    child: MouseRegion(
      cursor: SystemMouseCursors.click,
      onEnter: (_) => setState(() => over = true),
      onExit: (_) => setState(() => over = false),
      child: GestureDetector(
        key: ValueKey(widget.id),
        behavior: HitTestBehavior.opaque,
        onTap: widget.onTap,
        child: ColoredBox(color: over ? context.tone.sunken : const Color(0x00000000), child: widget.child),
      ),
    ),
  );
}

/// The iPod's sheet in Details.
class IpodSheet extends StatelessWidget {
  const IpodSheet({super.key, required this.model, required this.root});
  final LibraryModel model;
  final RootView root;

  @override
  Widget build(BuildContext context) {
    final tone = context.tone;
    model.watchIpod(root.id);
    final shown = model.ipodsShown[root.id];
    final space = shown?.space;
    Widget hint(String said, {String? id}) => Text(
      said,
      key: id == null ? null : ValueKey(id),
      style: DeckText.sans(context, color: tone.fgMuted),
    );
    final device = shown == null
        ? const <(String, String)>[]
        : [
            if (shown.firmware case final firmware?) (words('ipod.sheet.firmware'), firmware),
            if (shown.serial case final serial?) (words('ipod.sheet.serial'), serial),
            if (shown.modelNumber case final number?) (words('ipod.sheet.modelNumber'), number),
            if (shown.rockbox case final rockbox?)
              (words('ipod.sheet.rockbox'), rockbox.isEmpty ? words('ipod.sheet.rockboxInstalled') : rockbox),
          ];
    return ListView(
      key: const ValueKey('ipod-sheet'),
      padding: EdgeInsets.fromLTRB(
        context.rem(DeckRem.space6),
        context.rem(DeckRem.space4),
        context.rem(DeckRem.space6),
        context.rem(DeckRem.space6),
      ),
      children: [
        Align(
          alignment: Alignment.centerLeft,
          child: DeckKey(
            key: const ValueKey('ipod-sheet-back'),
            label: words('ipod.sheet.back'),
            variant: KeyVariant.ghost,
            size: KeySize.sm,
            onPressed: () => model.send(const engine.LibraryIntent.currentRow()),
            child: Row(
              mainAxisSize: MainAxisSize.min,
              spacing: context.rem(DeckRem.space1),
              children: [
                Glyph(backGlyph, size: .75, color: tone.fg),
                Text(words('ipod.sheet.back'), style: DeckText.sans(context, weight: DeckType.weightMedium)),
              ],
            ),
          ),
        ),
        SizedBox(height: context.rem(DeckRem.space4)),
        DeckBox(
          color: tone.surface,
          radius: BorderRadius.circular(context.rem(DeckRem.radiusLg)),
          border: Border.all(color: tone.border, width: DeckPx.borderWidth),
          padding: EdgeInsets.symmetric(horizontal: context.rem(DeckRem.space6), vertical: context.rem(DeckRem.space5)),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            spacing: context.rem(DeckRem.space4),
            children: [
              Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                spacing: context.rem(DeckRem.space2),
                children: [
                  DeckText.legend(context, words('ipod.model.${shown?.model ?? 'unknown'}')),
                  Text(
                    root.label,
                    style: DeckText.sans(context, size: DeckRem.textXl, weight: DeckType.weightBold),
                  ),
                ],
              ),
              if (shown != null && space != null) _bar(context, shown, space.total, space.used, space.free),
              if (shown == null) hint(words('ipod.sheet.reading'), id: 'ipod-reading'),
              if (shown != null) ...[
                _Facts(
                  facts: space == null
                      ? [(words('ipod.sheet.music'), driveSize(shown.music))]
                      : [
                          (words('ipod.sheet.capacity'), driveSize(space.total)),
                          (words('ipod.sheet.used'), driveSize(space.used)),
                        ],
                ),
                _Facts(
                  facts: [
                    (words('ipod.sheet.songs'), grouped(shown.songs)),
                    (words('ipod.sheet.albums'), grouped(shown.albums)),
                    (words('ipod.sheet.artists'), grouped(shown.artists)),
                  ],
                ),
                if (device.isNotEmpty) _Facts(facts: device),
                if (shown.writing.isNotEmpty) hint(words(shown.writing), id: 'ipod-writing'),
              ],
              if (model.ipodsHere)
                Align(
                  alignment: Alignment.centerLeft,
                  child: DeckKey(
                    key: const ValueKey('ipod-sheet-eject'),
                    label: words('ipod.eject'),
                    onPressed: model.ejecting ? null : () => model.ejectIpod(root.id, root.label),
                    child: Row(
                      mainAxisSize: MainAxisSize.min,
                      spacing: context.rem(DeckRem.space1),
                      children: [
                        Glyph(ejectGlyph, size: .75, color: tone.fg),
                        Text(words('ipod.eject'), style: DeckText.sans(context, weight: DeckType.weightMedium)),
                      ],
                    ),
                  ),
                ),
            ],
          ),
        ),
      ],
    );
  }

  /// The space bar, a band, its legend under it: each part, then the free space.
  Widget _bar(BuildContext context, IpodShown shown, double total, double used, double free) {
    final tone = context.tone;
    final swatch = context.rem(.625);
    Widget entry(String label, String caption, BoxDecoration look) => Row(
      mainAxisSize: MainAxisSize.min,
      spacing: context.rem(DeckRem.space1),
      children: [
        Container(width: swatch, height: swatch, decoration: look),
        Text(
          label,
          style: DeckText.sans(context, size: DeckRem.textXs, color: tone.fgMuted),
        ),
        Text(caption, style: DeckText.mono(context, color: tone.fg)),
      ],
    );
    final parts = shown.space?.parts ?? const [];
    return Column(
      key: const ValueKey('ipod-space'),
      crossAxisAlignment: CrossAxisAlignment.stretch,
      spacing: context.rem(DeckRem.space3),
      children: [
        UsageBar(
          parts: spaceParts(tone, shown),
          max: total,
          tall: true,
          label: [
            words('ipod.foot.space', {'used': driveSize(used), 'total': driveSize(total)}),
            for (final part in parts) '${words('ipod.content.${part.kind}')}: ${driveSize(part.bytes)}',
            '${words('ipod.content.free')}: ${driveSize(free)}',
          ].join(', '),
        ),
        ExcludeSemantics(
          child: Wrap(
            spacing: context.rem(DeckRem.space4),
            runSpacing: context.rem(DeckRem.space2),
            children: [
              for (final part in parts)
                entry(
                  words('ipod.content.${part.kind}'),
                  driveSize(part.bytes),
                  BoxDecoration(color: contentColor(tone, part.kind), shape: BoxShape.circle),
                ),
              entry(
                words('ipod.content.free'),
                driveSize(free),
                BoxDecoration(
                  color: tone.sunken,
                  shape: BoxShape.circle,
                  border: Border.all(color: tone.border, width: DeckPx.borderWidth),
                ),
              ),
            ],
          ),
        ),
      ],
    );
  }
}

/// A group of facts (the sheet's `dl`): a rule over them, then each, its name over its value, in
/// as many columns of at least 7rem as fit.
class _Facts extends StatelessWidget {
  const _Facts({required this.facts});
  final List<(String, String)> facts;

  @override
  Widget build(BuildContext context) {
    final tone = context.tone;
    final across = context.rem(DeckRem.space5);
    return DecoratedBox(
      decoration: BoxDecoration(
        border: Border(
          top: BorderSide(color: tone.border, width: DeckPx.borderWidth),
        ),
      ),
      child: Padding(
        padding: EdgeInsets.only(top: context.rem(DeckRem.space4)),
        child: LayoutBuilder(
          builder: (context, room) {
            final columns = ((room.maxWidth + across) / (context.rem(7) + across)).floor().clamp(1, 99);
            final width = (room.maxWidth - across * (columns - 1)) / columns;
            return Wrap(
              spacing: across,
              runSpacing: context.rem(DeckRem.space3),
              children: [
                for (final (name, value) in facts)
                  SizedBox(
                    width: width,
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      spacing: context.rem(.125),
                      children: [
                        Text(
                          name,
                          style: DeckText.sans(context, size: DeckRem.textXs, color: tone.fgMuted),
                        ),
                        Text(
                          value,
                          style: DeckText.mono(context, size: DeckRem.textSm, color: tone.fg),
                        ),
                      ],
                    ),
                  ),
              ],
            );
          },
        ),
      ),
    );
  }
}
