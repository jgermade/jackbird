// "Open" (P7 step 5), as the page draws it (`src/views/sources-dialog.html`, `sources-panel.html`,
// over `src/lib/adding.ts`): a Folder tab (the tabs closed lately, the music shared with one on the
// server one is in, and this device's folder, chosen in the system's dialog) and a Server tab (its
// address and the email to sign in with). A dialog once something is open; the welcome, in the
// library's place, while nothing is. For the owners of the server one is in, a folder of its
// machine too (`machine_folder.dart`, P7 step 6c); the sample music is the browser demo's alone.
// On a computer, an iPod tab (P7 step 7): the iPods plugged in, watched while "Open" shows.

import 'dart:async';

import 'package:flutter_svg/flutter_svg.dart';
import 'package:material_ui/material_ui.dart';

import '../deck/deck.dart';
import '../engine/library.dart';
import '../src/rust/api/ipod.dart' as ipod;
import '../src/rust/api/library.dart' as engine;
import '../src/rust/api/library_wire.dart' show Role;
import 'form.dart';
import 'frame.dart' show words;
import 'machine_folder.dart';

/// "Open"'s tabs.
enum SourceTab { folder, server, ipod }

/// The tabs "Open" has here: an iPod's on a computer only.
List<SourceTab> sourceTabs(LibraryModel model) => [
  SourceTab.folder,
  SourceTab.server,
  if (model.ipodsHere) SourceTab.ipod,
];

/// A tab's name.
String tabLabel(SourceTab tab) => words(switch (tab) {
  SourceTab.folder => 'sources.folderTab',
  SourceTab.server => 'sources.serverTab',
  SourceTab.ipod => 'sources.ipodTab',
});

/// The page's glyphs for "Open" (`sources-panel.html`, `faceplate.html`).
abstract final class SourceGlyphs {
  /// The key that opens "Open": a folder, open.
  static const open =
      '<path d="M1.75 12.75V3.5a.75.75 0 0 1 .75-.75h3.25l1.5 1.5h5.5a.75.75 0 0 1 .75.75v1.75M1.75 12.75 3.6 7.25h11.15l-1.85 5.5z" fill="none" stroke="#000" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"/>';

  /// A folder closed lately.
  static const folder =
      '<path d="M1.75 4.25v8.5h12.5v-7H7.5L6 4.25z" fill="none" stroke="#000" stroke-width="1.4" stroke-linejoin="round"/>';

  /// An iPod (`sources-panel.html`, `ipod-foot.html`).
  static const ipod =
      '<path d="M4.75 1.75h6.5v12.5h-6.5z" fill="none" stroke="#000" stroke-width="1.4" stroke-linejoin="round"/><circle cx="8" cy="10" r="2" fill="none" stroke="#000" stroke-width="1.4"/>';

  /// Someone's music shared with one.
  static const person =
      '<circle cx="8" cy="5.25" r="2.5" fill="none" stroke="#000" stroke-width="1.4"/><path d="M3 13.75c.6-2.6 2.6-4 5-4s4.4 1.4 5 4" fill="none" stroke="#000" stroke-width="1.4" stroke-linecap="round"/>';
}

/// "Open" as a dialog (something is open already), on its Folder tab. `onFolder`: this device's
/// folder chosen (the system's dialog).
Future<void> showSources(BuildContext context, LibraryModel model, {required VoidCallback onFolder}) {
  final deck = Deck.of(context);
  return showDialog<void>(
    context: context,
    barrierDismissible: false,
    builder: (context) => Dialog(
      backgroundColor: Colors.transparent,
      insetPadding: EdgeInsets.all(deck.root),
      child: ConstrainedBox(
        constraints: BoxConstraints(maxWidth: deck.root * 25, maxHeight: MediaQuery.sizeOf(context).height * .9),
        child: Deck(
          tone: deck.tone,
          root: deck.root,
          rows: deck.rows,
          child: ListenableBuilder(
            listenable: model,
            builder: (context, _) => SourcesDialog(model: model, onFolder: onFolder),
          ),
        ),
      ),
    ),
  );
}

class SourcesDialog extends StatefulWidget {
  const SourcesDialog({super.key, required this.model, required this.onFolder});
  final LibraryModel model;
  final VoidCallback onFolder;

  @override
  State<SourcesDialog> createState() => _SourcesDialogState();
}

class _SourcesDialogState extends State<SourcesDialog> {
  SourceTab tab = SourceTab.folder;

  @override
  Widget build(BuildContext context) {
    void close() => Navigator.of(context).pop();
    return DialogFrame(
      key: const ValueKey('sources-dialog'),
      eyebrow: words('sources.eyebrow'),
      title: tab == SourceTab.server ? words('sources.server') : tabLabel(tab),
      onClose: close,
      closeLabel: words('sources.close'),
      tabs: Padding(
        padding: EdgeInsets.fromLTRB(
          context.rem(DeckRem.space4),
          0,
          context.rem(DeckRem.space4),
          context.rem(DeckRem.space2),
        ),
        child: DeckChoice<SourceTab>(
          id: 'sources-tab',
          value: tab,
          options: [for (final one in sourceTabs(widget.model)) (one, tabLabel(one))],
          onChanged: (chosen) => setState(() => tab = chosen),
        ),
      ),
      child: SourcesPanel(model: widget.model, tab: tab, onFolder: widget.onFolder, onDone: close),
    );
  }
}

/// While nothing is open: the page's welcome, its logo, its question, and "Open"'s panel on the
/// tab chosen over it (in the roots' bar's place, `LibraryFrame`).
class Welcome extends StatelessWidget {
  const Welcome({super.key, required this.model, required this.tab, required this.onFolder});
  final LibraryModel model;
  final SourceTab tab;
  final VoidCallback onFolder;

  @override
  Widget build(BuildContext context) {
    final tone = context.tone;
    final phone = MediaQuery.sizeOf(context).width <= 480;
    final wide = MediaQuery.sizeOf(context).width > 640;
    return ColoredBox(
      color: tone.sheet,
      child: SingleChildScrollView(
        key: const ValueKey('welcome'),
        padding: EdgeInsets.fromLTRB(
          context.rem(DeckRem.space4),
          context.rem(DeckRem.space6),
          context.rem(DeckRem.space4),
          context.rem(DeckRem.space6),
        ),
        child: Center(
          child: ConstrainedBox(
            constraints: BoxConstraints(maxWidth: context.rem(wide ? 46 : 32)),
            child: LayoutBuilder(
              builder: (context, room) {
                // Where there is room, the question as large as the page draws it (3.2% of its width).
                final large = room.maxWidth >= context.rem(36);
                return Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    Center(
                      child: SvgPicture.asset(
                        'assets/brand/jackbird.svg',
                        width: context.rem(phone ? 6.5 : 9),
                        height: context.rem(phone ? 6.5 : 9) * 1061 / 1152,
                      ),
                    ),
                    SizedBox(height: context.rem((phone ? DeckRem.space2 : DeckRem.space4) + DeckRem.space4)),
                    Padding(
                      padding: large
                          ? EdgeInsets.only(top: context.rem(DeckRem.space2), bottom: context.rem(DeckRem.space4))
                          : EdgeInsets.zero,
                      child: Text(
                        words('sources.welcome'),
                        key: const ValueKey('welcome-lead'),
                        style: large
                            ? DeckText.sans(
                                context,
                                color: tone.fg,
                                height: 1.25,
                              ).copyWith(fontSize: room.maxWidth * .032)
                            : DeckText.sans(context, size: DeckRem.textMd, color: tone.fg),
                      ),
                    ),
                    SizedBox(height: context.rem(DeckRem.space4)),
                    SourcesPanel(model: model, tab: tab, onFolder: onFolder),
                  ],
                );
              },
            ),
          ),
        ),
      ),
    );
  }
}

/// What "Open" offers on a tab (`sources-panel.html`). `onDone`: something was chosen (the dialog
/// closes).
class SourcesPanel extends StatefulWidget {
  const SourcesPanel({super.key, required this.model, required this.tab, required this.onFolder, this.onDone});
  final LibraryModel model;
  final SourceTab tab;
  final VoidCallback onFolder;
  final VoidCallback? onDone;

  @override
  State<SourcesPanel> createState() => _SourcesPanelState();
}

class _SourcesPanelState extends State<SourcesPanel> {
  String address = '';
  String email = '';
  String problem = '';

  /// The music shared with one on the server one is in, once asked (for whom, and where).
  List<engine.SharedShelf> shared = const [];
  String? sharedFor;

  /// Why the iPod chosen could not be opened.
  String ipodProblem = '';

  /// What is plugged in, looked at every 3 s while "Open" shows (`lib/ipod.ts`'s watch), and the
  /// mount points last seen.
  Timer? watch;
  String seen = '\u0000';

  LibraryModel get model => widget.model;

  @override
  void initState() {
    super.initState();
    if (model.ipodsHere) {
      watch = Timer.periodic(const Duration(seconds: 3), (_) => lookAtMounts());
      lookAtMounts();
    }
  }

  @override
  void dispose() {
    watch?.cancel();
    super.dispose();
  }

  /// Reads the iPods again when what is plugged in changed (an unplugged one's tab closes).
  Future<void> lookAtMounts() async {
    final List<String> now;
    try {
      now = [...await model.ipodMounts()]..sort();
    } catch (_) {
      return;
    }
    final joined = now.join('\n');
    if (!mounted || joined == seen) return;
    seen = joined;
    await model.lookForIpods();
  }

  /// Opens an iPod: "Open" closes once it is open; why not, said under the list.
  Future<void> openIpod(ipod.IpodFound found) async {
    setState(() => ipodProblem = '');
    try {
      await model.openIpod(found);
      widget.onDone?.call();
    } catch (error) {
      if (mounted) setState(() => ipodProblem = '$error');
    }
  }

  /// Asks the server one is in for the music shared with one, once for each person there.
  void readShared() {
    final me = model.account?.me;
    final home = model.home;
    final whose = me == null || home == null ? null : '$home|${me.id}';
    if (whose == sharedFor) return;
    sharedFor = whose;
    shared = const [];
    if (whose == null) return;
    model.shelves().then((found) {
      if (mounted && sharedFor == whose) setState(() => shared = found);
    }, onError: (Object _) {});
  }

  bool get ready => address.trim().isNotEmpty && email.contains('@');

  void connect() {
    if (!ready) return;
    if (serverAddress(address) == null) {
      setState(() => problem = words('instance.notAddress'));
      return;
    }
    widget.onDone?.call();
    model.connectFrom(address, email);
  }

  @override
  Widget build(BuildContext context) {
    readShared();
    return switch (widget.tab) {
      SourceTab.folder => _folder(context),
      SourceTab.server => _server(context),
      SourceTab.ipod => _ipod(context),
    };
  }

  /// The iPods plugged in, each opening as a tab of its songs (`sources-panel.html`).
  Widget _ipod(BuildContext context) {
    final tone = context.tone;
    final hint = DeckText.sans(context, color: tone.fgMuted);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Text(words('sources.ipodHint'), style: hint),
        SizedBox(height: context.rem(DeckRem.space3)),
        if (model.ipods.isEmpty)
          Text(words('sources.noIpod'), key: const ValueKey('no-ipod'), style: hint)
        else
          _list(context, null, [
            for (final found in model.ipods)
              Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  _choice(
                    context,
                    'ipod:${found.path}',
                    SourceGlyphs.ipod,
                    found.name,
                    words('sources.openIpod', {'name': found.name}),
                    () => openIpod(found),
                  ),
                  if (!found.writable && !found.needsSysinfo)
                    Padding(
                      padding: EdgeInsets.fromLTRB(
                        context.rem(DeckRem.space3),
                        0,
                        context.rem(DeckRem.space3),
                        context.rem(DeckRem.space2),
                      ),
                      child: Text(words('sources.ipodReadOnly'), style: hint),
                    ),
                ],
              ),
          ]),
        if (ipodProblem.isNotEmpty) note(context, ipodProblem, bad: true, id: 'ipod-problem'),
      ],
    );
  }

  Widget _folder(BuildContext context) {
    final tone = context.tone;
    final lists = [
      if (model.recent.isNotEmpty)
        _list(context, words('sources.recent'), [
          for (final closed in model.recent)
            _choice(
              context,
              'recent:${closed.saved}',
              SourceGlyphs.folder,
              closed.label,
              words('sources.reopen', {'name': closed.label}),
              () {
                widget.onDone?.call();
                model.reopenRecent(closed);
              },
            ),
        ]),
      if (shared.isNotEmpty)
        _list(context, words('sources.sharedWithMe'), [
          for (final shelf in shared)
            _choice(
              context,
              'shared:${shelf.shelf}',
              SourceGlyphs.person,
              words('sources.sharedBy', {'name': shelf.name}),
              null,
              () {
                widget.onDone?.call();
                model.openServerMusic(shelf: shelf.shelf, label: words('sources.sharedBy', {'name': shelf.name}));
              },
            ),
        ]),
    ];
    // A folder of the server one is in, for its owners: its machine's folders, in a dialog over
    // this one; once one is open, this closes.
    final home = model.home;
    final owner = home != null && model.account?.me?.role == Role.owner;
    final server = home?.replaceFirst(RegExp('^https?://'), '') ?? '';
    // This device's folder: the system's dialog (Android's picker on a phone).
    final device = Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text(words('sources.chooseFolderHint'), style: DeckText.sans(context, color: tone.fgMuted)),
        SizedBox(height: context.rem(DeckRem.space2)),
        wordKey(
          context,
          'open-folder',
          words('sources.chooseFolder'),
          variant: KeyVariant.primary,
          onPressed: () {
            widget.onDone?.call();
            widget.onFolder();
          },
        ),
        if (owner) ...[
          SizedBox(height: context.rem(DeckRem.space4)),
          Text(words('sources.serverFolderHint'), style: DeckText.sans(context, color: tone.fgMuted)),
          SizedBox(height: context.rem(DeckRem.space2)),
          wordKey(
            context,
            'open-server-folder',
            words('sources.chooseServerFolder', {'server': server}),
            onPressed: () => showMachineFolder(
              context,
              list: model.machineFolder,
              chosen: (path) async {
                await model.openServerFolder(path);
                widget.onDone?.call();
              },
            ),
          ),
        ],
      ],
    );
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        for (final list in lists) ...[list, SizedBox(height: context.rem(DeckRem.space3))],
        // After the lists, a line over it, as the page's `.recent + .source`.
        if (lists.isNotEmpty)
          DecoratedBox(
            decoration: BoxDecoration(
              border: Border(top: BorderSide(color: tone.border)),
            ),
            child: Padding(
              padding: EdgeInsets.only(top: context.rem(DeckRem.space3)),
              child: device,
            ),
          )
        else
          device,
      ],
    );
  }

  /// A list of choices under its legend (if it has one), framed as the page's `.list`.
  Widget _list(BuildContext context, String? legend, List<Widget> choices) {
    final tone = context.tone;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (legend != null) ...[DeckText.legend(context, legend), SizedBox(height: context.rem(DeckRem.space2))],
        DecoratedBox(
          decoration: BoxDecoration(
            border: Border.all(color: tone.border),
            borderRadius: BorderRadius.circular(context.rem(DeckRem.radiusKey)),
          ),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              for (final (at, choice) in choices.indexed)
                if (at == 0)
                  choice
                else
                  DecoratedBox(
                    decoration: BoxDecoration(
                      border: Border(top: BorderSide(color: tone.border)),
                    ),
                    child: choice,
                  ),
            ],
          ),
        ),
      ],
    );
  }

  /// A choice of a list: its glyph and its name, pressed as a whole.
  Widget _choice(BuildContext context, String id, String glyph, String name, String? said, VoidCallback onPressed) {
    final tone = context.tone;
    return Semantics(
      button: true,
      label: said ?? name,
      excludeSemantics: true,
      child: GestureDetector(
        key: ValueKey(id),
        behavior: HitTestBehavior.opaque,
        onTap: onPressed,
        child: Container(
          constraints: BoxConstraints(minHeight: context.rem(2.75)),
          padding: EdgeInsets.symmetric(vertical: context.rem(DeckRem.space2), horizontal: context.rem(DeckRem.space3)),
          child: Row(
            children: [
              Glyph(glyph, size: 1, color: tone.fgMuted),
              SizedBox(width: context.rem(DeckRem.space2)),
              Expanded(
                child: Text(name, maxLines: 1, overflow: TextOverflow.ellipsis, style: DeckText.sans(context)),
              ),
            ],
          ),
        ),
      ),
    );
  }

  Widget _server(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      Text(words('sources.serverHint'), style: DeckText.sans(context, color: context.tone.fgMuted)),
      SizedBox(height: context.rem(DeckRem.space3)),
      DeckField(
        id: 'server-address',
        label: words('instance.address'),
        placeholder: words('instance.addressHint'),
        value: address,
        onChanged: (typed) => setState(() {
          address = typed;
          problem = '';
        }),
        onSubmitted: (_) => connect(),
      ),
      SizedBox(height: context.rem(DeckRem.space3)),
      DeckField(
        id: 'server-email',
        label: words('account.email'),
        value: email,
        onChanged: (typed) => setState(() => email = typed),
        onSubmitted: (_) => connect(),
      ),
      note(context, words('instance.emailHint')),
      if (problem.isNotEmpty) note(context, problem, bad: true, id: 'server-problem'),
      SizedBox(height: context.rem(DeckRem.space2)),
      Align(
        alignment: Alignment.centerRight,
        child: wordKey(
          context,
          'server-connect',
          words('instance.connect'),
          variant: KeyVariant.primary,
          onPressed: ready ? connect : null,
        ),
      ),
    ],
  );
}
