// The iPod dialog (P7 step 7d), as the page's `ipod-dialog.html` over `src/lib/ipod.ts`: songs of
// a folder of this computer sent to an iPod (which one, when several are plugged in; the Mac's
// settings to keep them; the songs it seems to have already, left out unless kept; the tracks that
// cannot go; for Rockbox's library, its root folders and patterns, kept, and where each song goes),
// and a question before songs are taken off one. What each send takes is worked out natively
// (`ipod_send_plan`, from `domain/ipod.rs`), and done there (`send_to_ipod`, `remove_from_ipod`).

import 'package:material_ui/material_ui.dart';

import '../deck/deck.dart';
import '../engine/library.dart';
import '../src/rust/api/ipod.dart' as ipod;
import 'form.dart';
import 'frame.dart' show counted, words;
import 'people.dart' show failure;

/// The dialog drawn over the one in front, as wide as the page's small one.
Future<void> _showOver(BuildContext context, Widget dialog) {
  final deck = Deck.of(context);
  return showDialog<void>(
    context: context,
    barrierDismissible: false,
    builder: (context) => Dialog(
      backgroundColor: Colors.transparent,
      insetPadding: EdgeInsets.all(deck.root),
      child: ConstrainedBox(
        constraints: BoxConstraints(maxWidth: deck.root * 25, maxHeight: MediaQuery.sizeOf(context).height * .9),
        child: Deck(tone: deck.tone, root: deck.root, rows: deck.rows, child: dialog),
      ),
    ),
  );
}

/// Asks before sending `tracks` of the tab `root` to an iPod (the page's `askSend`): the iPods
/// looked for first; none that takes songs, nothing opens.
/// `to`, the drive of the one "Copy to…" was answered with, is the only one offered.
Future<void> showIpodSend(
  BuildContext context,
  LibraryModel model,
  String root,
  List<String> tracks, {
  String? to,
}) async {
  await model.lookForIpods();
  final targets = [
    for (final one in model.ipodTargets)
      if (to == null || one.path == to) one,
  ];
  if (targets.isEmpty || tracks.isEmpty || !context.mounted) return;
  final layout = await model.rockboxLayout();
  ipod.IpodSendPlan? plan;
  var problem = '';
  try {
    plan = await model.ipodSendPlan(root, tracks, targets.first.path, layout);
  } catch (error) {
    problem = '$error';
  }
  if (!context.mounted) return;
  await _showOver(
    context,
    IpodSendDialog(
      model: model,
      root: root,
      tracks: tracks,
      targets: targets,
      layout: layout,
      plan: plan,
      problem: problem,
    ),
  );
}

/// Asks before taking `tracks` of an iPod's tab `root` off it (the page's `askRemove`).
Future<void> showIpodRemove(BuildContext context, LibraryModel model, String root, List<String> tracks) {
  if (tracks.isEmpty) return Future.value();
  final first = model.tracks[root]?[tracks.first];
  final name = tracks.length == 1 && first != null
      ? (first.metadata.title.isEmpty ? first.name : first.metadata.title)
      : counted('tracks.count', tracks.length);
  return _showOver(context, IpodRemoveDialog(model: model, root: root, tracks: tracks, name: name));
}

class IpodSendDialog extends StatefulWidget {
  const IpodSendDialog({
    super.key,
    required this.model,
    required this.root,
    required this.tracks,
    required this.targets,
    required this.layout,
    this.plan,
    this.problem = '',
  });

  final LibraryModel model;
  final String root;
  final List<String> tracks;

  /// The iPods plugged in that take songs, the first chosen.
  final List<ipod.IpodFound> targets;
  final ipod.IpodLayout layout;
  final ipod.IpodSendPlan? plan;
  final String problem;

  @override
  State<IpodSendDialog> createState() => _IpodSendDialogState();
}

class _IpodSendDialogState extends State<IpodSendDialog> {
  late String target = widget.targets.first.path;
  late ipod.IpodLayout layout = widget.layout;
  late ipod.IpodSendPlan? plan = widget.plan;
  late String problem = widget.problem;
  bool keep = false;
  bool busy = false;

  /// The plan asked last: an older answer is not shown over it.
  int asked = 0;

  LibraryModel get model => widget.model;

  /// The songs it sends: those the iPod seems to have, left out unless kept.
  List<ipod.IpodSong> get files => [
    for (final song in plan?.songs ?? const <ipod.IpodSong>[])
      if (keep || !song.duplicate) song,
  ];

  /// Nothing goes while a root folder these songs would take is none of Rockbox's.
  bool get refused => (plan?.rockbox ?? false) && files.any((song) => song.refused);

  /// What it sends worked out again: another iPod chosen, or Rockbox's layout changed.
  Future<void> replan() async {
    final mine = ++asked;
    try {
      final now = await model.ipodSendPlan(widget.root, widget.tracks, target, layout);
      if (!mounted || mine != asked) return;
      setState(() {
        plan = now;
        problem = '';
      });
    } catch (error) {
      if (mounted && mine == asked) setState(() => problem = '$error');
    }
  }

  void choose(String path) {
    if (path == target || busy) return;
    setState(() => target = path);
    replan();
  }

  void setLayout({String? root, String? pattern, String? compilationRoot, String? compilationPattern}) {
    layout = ipod.IpodLayout(
      root: root ?? layout.root,
      pattern: pattern ?? layout.pattern,
      compilationRoot: compilationRoot ?? layout.compilationRoot,
      compilationPattern: compilationPattern ?? layout.compilationPattern,
    );
    replan();
  }

  Future<void> confirm() async {
    final sending = files;
    if (sending.isEmpty) {
      Navigator.of(context).pop();
      return;
    }
    if (refused || busy) return;
    setState(() {
      busy = true;
      problem = '';
    });
    try {
      final sent = await model.sendToIpod(widget.root, [for (final song in sending) song.track], target, layout);
      if (!mounted) return;
      Navigator.of(context).pop();
      model.ipodSent(target, sent);
    } catch (error) {
      if (mounted) {
        setState(() {
          busy = false;
          problem = '$error';
        });
      }
    }
  }

  @override
  Widget build(BuildContext context) {
    final shown = plan;
    final sending = files;
    final rockbox = shown?.rockbox ?? false;
    final duplicates = [
      for (final song in shown?.songs ?? const <ipod.IpodSong>[])
        if (song.duplicate) song.title,
    ];
    final compilations = sending.any((song) => song.compilation);
    void cancel() => Navigator.of(context).pop();
    final gap = context.rem(DeckRem.space2);
    return DialogFrame(
      key: const ValueKey('ipod-send-dialog'),
      eyebrow: words('ipod.eyebrow'),
      title: counted('ipod.sendTitle', shown?.songs.length ?? widget.tracks.length),
      onClose: busy ? null : cancel,
      closeLabel: words('ipod.close'),
      keys: [
        wordKey(
          context,
          'ipod-send-cancel',
          words('editor.cancel'),
          variant: KeyVariant.ghost,
          onPressed: busy ? null : cancel,
        ),
        wordKey(
          context,
          'ipod-send',
          words('ipod.send'),
          variant: KeyVariant.primary,
          onPressed: busy || shown == null || sending.isEmpty || refused ? null : confirm,
        ),
      ],
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        spacing: context.rem(DeckRem.space3),
        children: [
          if (widget.targets.length > 1)
            Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              spacing: gap,
              children: [
                DeckText.legend(context, words('ipod.to')),
                // The chosen one's ground inside the list's border, its corners rounded with it.
                DecoratedBox(
                  position: DecorationPosition.foreground,
                  decoration: BoxDecoration(
                    border: Border.all(color: context.tone.border),
                    borderRadius: BorderRadius.circular(context.rem(DeckRem.radiusKey)),
                  ),
                  child: ClipRRect(
                    borderRadius: BorderRadius.circular(context.rem(DeckRem.radiusKey)),
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.stretch,
                      children: [
                        for (final (at, one) in widget.targets.indexed)
                          DecoratedBox(
                            position: DecorationPosition.foreground,
                            decoration: BoxDecoration(
                              border: at == 0 ? null : Border(top: BorderSide(color: context.tone.border)),
                            ),
                            child: _target(context, one, chosen: one.path == target),
                          ),
                      ],
                    ),
                  ),
                ),
              ],
            ),
          if (shown != null && !rockbox) _warning(context, words('ipod.macWarning')),
          if (rockbox) ...[
            _hint(context, words('ipod.rockboxHint')),
            _field(
              context,
              id: 'rockbox-root',
              label: words('ipod.rockboxRoot'),
              value: layout.root,
              hint: words('ipod.rockboxRootHint'),
              onChanged: (root) => setLayout(root: root),
            ),
            _field(
              context,
              id: 'rockbox-pattern',
              label: words('ipod.rockboxPattern'),
              value: layout.pattern,
              hint: words('drop.patternHint'),
              onChanged: (pattern) => setLayout(pattern: pattern),
            ),
            // Songs their tags mark as a compilation go by a root and pattern of their own.
            if (compilations) ...[
              _field(
                context,
                id: 'rockbox-compilation-root',
                label: words('ipod.rockboxCompilationRoot'),
                value: layout.compilationRoot,
                hint: words('ipod.rockboxCompilationHint'),
                onChanged: (root) => setLayout(compilationRoot: root),
              ),
              _field(
                context,
                id: 'rockbox-compilation-pattern',
                label: words('ipod.rockboxCompilationPattern'),
                value: layout.compilationPattern,
                hint: words('ipod.rockboxCompilationHint'),
                onChanged: (pattern) => setLayout(compilationPattern: pattern),
              ),
            ],
            if (refused) failure(context, words('ipod.rockboxRootRefused'), id: 'ipod-root-refused'),
            if (sending.isNotEmpty)
              Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                spacing: gap,
                children: [
                  DeckText.legend(context, words('ipod.rockboxPlaces')),
                  ConstrainedBox(
                    constraints: BoxConstraints(maxHeight: context.rem(12)),
                    child: SingleChildScrollView(
                      key: const ValueKey('ipod-places'),
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.stretch,
                        spacing: gap,
                        children: [for (final song in sending) _place(context, song)],
                      ),
                    ),
                  ),
                ],
              ),
          ],
          if (duplicates.isNotEmpty)
            Column(
              key: const ValueKey('ipod-duplicates'),
              crossAxisAlignment: CrossAxisAlignment.stretch,
              spacing: gap,
              children: [
                _hint(context, counted('ipod.duplicates', duplicates.length)),
                ConstrainedBox(
                  constraints: BoxConstraints(maxHeight: context.rem(8)),
                  child: SingleChildScrollView(
                    child: Padding(
                      padding: EdgeInsets.only(left: context.rem(DeckRem.space4)),
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.stretch,
                        children: [
                          for (final title in duplicates)
                            Text('• $title', style: DeckText.sans(context, size: DeckRem.textSm)),
                        ],
                      ),
                    ),
                  ),
                ),
                Align(
                  alignment: Alignment.centerLeft,
                  child: DeckCheck(
                    key: const ValueKey('ipod-keep-duplicates'),
                    label: words('ipod.keepDuplicates'),
                    on: keep,
                    onChanged: busy ? null : (on) => setState(() => keep = on),
                  ),
                ),
              ],
            ),
          if ((shown?.skipped ?? 0) > 0)
            _hint(context, counted(rockbox ? 'ipod.skippedRockbox' : 'ipod.skipped', shown!.skipped)),
          if (shown != null && sending.isEmpty) _hint(context, words('ipod.nothing'), id: 'ipod-nothing'),
          if (problem.isNotEmpty) failure(context, problem, id: 'ipod-problem'),
        ],
      ),
    );
  }

  /// An iPod to send to, as the page's `.choice`: the chosen one sunken and bold.
  Widget _target(BuildContext context, ipod.IpodFound one, {required bool chosen}) {
    final tone = context.tone;
    return Semantics(
      button: true,
      selected: chosen,
      child: GestureDetector(
        key: ValueKey('ipod-target:${one.path}'),
        behavior: HitTestBehavior.opaque,
        onTap: () => choose(one.path),
        child: Container(
          constraints: BoxConstraints(minHeight: context.rem(2.5)),
          color: chosen ? tone.sunken : null,
          padding: EdgeInsets.symmetric(vertical: context.rem(DeckRem.space2), horizontal: context.rem(DeckRem.space3)),
          alignment: Alignment.centerLeft,
          child: Text(
            one.name,
            maxLines: 1,
            overflow: TextOverflow.ellipsis,
            style: DeckText.sans(
              context,
              size: DeckRem.textSm,
              weight: chosen ? DeckType.weightBold : DeckType.weightRegular,
            ),
          ),
        ),
      ),
    );
  }

  /// A song and where it goes in Rockbox's library, from the drive's root.
  Widget _place(BuildContext context, ipod.IpodSong song) {
    final tone = context.tone;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      spacing: context.rem(.125),
      children: [
        Text(
          song.path,
          maxLines: 1,
          overflow: TextOverflow.ellipsis,
          style: DeckText.sans(context, size: DeckRem.textXs, color: tone.fgSubtle),
        ),
        Text(
          song.place,
          style: DeckText.mono(context, size: DeckRem.textSm, color: tone.fg),
        ),
      ],
    );
  }

  /// A field of Rockbox's layout, its hint under it.
  Widget _field(
    BuildContext context, {
    required String id,
    required String label,
    required String value,
    required String hint,
    required ValueChanged<String> onChanged,
  }) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      DeckField(id: id, label: label, value: value, onChanged: onChanged),
      note(context, hint),
    ],
  );
}

class IpodRemoveDialog extends StatefulWidget {
  const IpodRemoveDialog({
    super.key,
    required this.model,
    required this.root,
    required this.tracks,
    required this.name,
  });

  final LibraryModel model;
  final String root;
  final List<String> tracks;

  /// The song's title, or how many.
  final String name;

  @override
  State<IpodRemoveDialog> createState() => _IpodRemoveDialogState();
}

class _IpodRemoveDialogState extends State<IpodRemoveDialog> {
  bool busy = false;
  String problem = '';

  Future<void> confirm() async {
    setState(() {
      busy = true;
      problem = '';
    });
    try {
      final removed = await widget.model.removeFromIpod(widget.root, widget.tracks);
      if (!mounted) return;
      Navigator.of(context).pop();
      widget.model.ipodRemoved(widget.root, removed);
    } catch (error) {
      if (mounted) {
        setState(() {
          busy = false;
          problem = '$error';
        });
      }
    }
  }

  @override
  Widget build(BuildContext context) {
    void cancel() => Navigator.of(context).pop();
    return DialogFrame(
      key: const ValueKey('ipod-remove-dialog'),
      eyebrow: words('ipod.eyebrow'),
      title: words('ipod.removeTitle', {'name': widget.name}),
      onClose: busy ? null : cancel,
      closeLabel: words('ipod.close'),
      keys: [
        wordKey(
          context,
          'ipod-remove-cancel',
          words('editor.cancel'),
          variant: KeyVariant.ghost,
          onPressed: busy ? null : cancel,
        ),
        wordKey(context, 'ipod-remove', words('ipod.remove'), danger: true, onPressed: busy ? null : confirm),
      ],
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        spacing: context.rem(DeckRem.space3),
        children: [
          _hint(context, words('ipod.removeHint')),
          if (problem.isNotEmpty) failure(context, problem, id: 'ipod-problem'),
        ],
      ),
    );
  }
}

/// A word to know, as the page's `.hint`: muted, small.
Widget _hint(BuildContext context, String text, {String? id}) => Text(
  text,
  key: id == null ? null : ValueKey(id),
  style: DeckText.sans(context, size: DeckRem.textSm, color: context.tone.fgMuted),
);

/// A warning, as the page's `.warning`: the warning's soft colour, its bar at its left.
Widget _warning(BuildContext context, String text) {
  final tone = context.tone;
  return Container(
    key: const ValueKey('ipod-mac-warning'),
    padding: EdgeInsets.symmetric(vertical: context.rem(DeckRem.space2), horizontal: context.rem(DeckRem.space3)),
    decoration: BoxDecoration(
      color: tone.warnSoft,
      borderRadius: BorderRadius.circular(context.rem(DeckRem.radiusKey)),
      border: Border(left: BorderSide(color: tone.warnLed, width: 3)),
    ),
    child: Text(
      text,
      style: DeckText.sans(context, size: DeckRem.textSm, color: tone.warn),
    ),
  );
}
