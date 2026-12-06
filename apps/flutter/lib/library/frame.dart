// The library's frame (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, P6 steps 1 to 3): the
// faceplate (`faceplate.dart`: the display, the transport, the queue's key), the roots as tabs,
// "open folder", what the library says, and under them the library's pane (`shelf.dart`) beside
// Details (`sheet.dart`); on a phone the keys in a footer. Everything drawn is the engine's (`LibraryModel`);
// what the person does goes back as intents. On a phone (720px and less) the tabs are one, with a
// drop-down, and the library and Details two panes a swipe apart.

import 'package:material_ui/material_ui.dart';

import '../deck/deck.dart';
import '../engine/library.dart';
import '../engine/player.dart';
import '../src/rust/api/library.dart' as engine;
import '../src/rust/api/library_wire.dart' as wire_lib show Pane;
import '../src/rust/api/texts.dart' as texts;
import '../src/rust/api/wire.dart' as wire;
import 'dialogs.dart';
import 'faceplate.dart';
import 'preferences.dart';
import 'queue.dart';
import 'sheet.dart';
import 'shelf.dart';

/// The person's language, of those the catalogues have (locales/*.json): the one chosen in
/// Preferences, else the system's if Spanish, else English.
String language() => switch (chosenLanguage) {
  'en' || 'es' => chosenLanguage,
  _ => WidgetsBinding.instance.platformDispatcher.locale.languageCode == 'es' ? 'es' : 'en',
};

/// A text the engine sent, in the person's language.
String say(wire.Text text) => texts.say(text: text, language: language());

/// One of the catalogues' texts by its key (the web's own words, `locales/*.json`).
String words(String key, [Map<String, String> params = const {}]) =>
    say(wire.Text(key: key, params: params, texts: const {}));

/// A counted text (its `.one` and `.other` forms), `{count}` filled with `n`.
String counted(String key, int n, [Map<String, String> params = const {}]) =>
    say(wire.Text(key: key, n: n, params: {'count': '$n', ...params}, texts: const {}));

/// The open roots as tabs: each with its songs read of all while it is read.
List<TabItem> tabItems(LibraryModel model) => [
  for (final root in model.roots)
    TabItem(
      id: root.id,
      label: root.label,
      meta: root.loading ? '${root.loaded}/${root.total ?? '…'}' : '${model.tracks[root.id]?.length ?? root.loaded}',
    ),
];

/// The library: its tabs, its notice, the active root's rows; "open folder" when none is open.
class LibraryFrame extends StatefulWidget {
  const LibraryFrame({super.key, required this.model, required this.player, required this.onOpen});
  final LibraryModel model;
  final PlayerModel player;

  /// "Open folder": the system's dialog, then the folder as a tab.
  final VoidCallback onOpen;

  @override
  State<LibraryFrame> createState() => _LibraryFrameState();
}

class _LibraryFrameState extends State<LibraryFrame> {
  /// A phone's two panes, the library and Details, a swipe apart.
  final panes = PageController();

  /// The queue is open.
  bool queueOpen = false;

  /// The queue's key: opens the queue (closed by its own means).
  Future<void> openQueue(BuildContext context, bool phone) async {
    if (queueOpen) return;
    setState(() => queueOpen = true);
    await showQueue(context, model: widget.model, player: widget.player, phone: phone);
    if (mounted) setState(() => queueOpen = false);
  }

  @override
  void dispose() {
    panes.dispose();
    super.dispose();
  }

  /// On a phone, Details slides in.
  void showDetails() {
    if (panes.hasClients) {
      panes.animateToPage(1, duration: DeckMotion.durationSlow, curve: DeckMotion.ease);
    }
  }

  /// On a phone, the tabs' drop-down: every tab, the open one ticked.
  Future<void> pickTab(BuildContext context) async {
    final model = widget.model;
    final box = context.findRenderObject() as RenderBox;
    final at = box.localToGlobal(Offset.zero);
    final chosen = await showMenu<String>(
      context: context,
      color: context.tone.surface,
      position: RelativeRect.fromLTRB(at.dx, at.dy + box.size.height, at.dx, 0),
      items: [
        for (final root in model.roots)
          PopupMenuItem(
            value: root.id,
            child: Text(
              '${root.active ? '✓ ' : ''}${root.label}',
              style: DeckText.sans(context, weight: DeckType.weightMedium),
            ),
          ),
      ],
    );
    if (chosen != null) {
      await model.send(engine.LibraryIntent.selectRoot(root: chosen));
    }
  }

  @override
  Widget build(BuildContext context) {
    final model = widget.model;
    final tone = context.tone;
    final phone = MediaQuery.sizeOf(context).width <= 720;
    final notice = model.notice.error ?? model.notice.info;
    final tabs = Builder(
      builder: (context) => Tabs(
        items: tabItems(model),
        active: model.active?.id,
        compact: phone,
        onPicker: () => pickTab(context),
        onSelect: (root) => model.send(engine.LibraryIntent.selectRoot(root: root)),
        onClose: (root) => model.send(engine.LibraryIntent.closeRoot(root: root)),
        end: [
          OpenKey(id: 'open-server', label: words('sources.serverTab'), onOpen: model.openServer),
          OpenKey(onOpen: widget.onOpen),
          // On a phone, in the footer.
          if (!phone)
            OpenKey(
              id: 'open-preferences',
              label: words('preferences.title'),
              onOpen: () => showPreferences(context, model: model, phone: phone),
            ),
        ],
      ),
    );
    final player = widget.player;
    return DialogHost(
      model: model,
      onPane: (pane) {
        if (phone && panes.hasClients) {
          panes.animateToPage(
            pane == wire_lib.Pane.details ? 1 : 0,
            duration: DeckMotion.durationSlow,
            curve: DeckMotion.ease,
          );
        }
      },
      child: SafeArea(
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Faceplate(
              model: model,
              player: player,
              phone: phone,
              queueOpen: queueOpen,
              onQueue: () => openQueue(context, phone),
            ),
            tabs,
            if (notice != null)
              Padding(
                padding: EdgeInsets.all(context.rem(DeckRem.space2)),
                child: Text(
                  say(notice),
                  key: const ValueKey('notice'),
                  style: DeckText.sans(context, color: model.notice.error != null ? tone.bad : tone.fgMuted),
                ),
              ),
            Expanded(
              child: ColoredBox(
                color: tone.surface,
                child: model.roots.isEmpty
                    ? Nothing(onOpen: widget.onOpen, onServer: model.openServer)
                    : phone
                    ? PageView(
                        key: const ValueKey('panes'),
                        controller: panes,
                        children: [
                          LibraryPane(model: model, phone: true, onShown: showDetails),
                          Sheet(model: model, phone: true),
                        ],
                      )
                    : Row(
                        crossAxisAlignment: CrossAxisAlignment.stretch,
                        children: [
                          SizedBox(
                            width: context.rem(22),
                            child: LibraryPane(model: model, phone: false),
                          ),
                          DecoratedBox(
                            decoration: BoxDecoration(
                              border: Border(left: BorderSide(color: tone.border)),
                            ),
                            child: const SizedBox(height: double.infinity),
                          ),
                          Expanded(
                            child: ColoredBox(
                              color: tone.bg,
                              child: Sheet(model: model, phone: false),
                            ),
                          ),
                        ],
                      ),
              ),
            ),
            if (phone)
              FooterKeys(
                model: model,
                player: player,
                queueOpen: queueOpen,
                onQueue: () => openQueue(context, phone),
                onPreferences: () => showPreferences(context, model: model, phone: phone),
              ),
          ],
        ),
      ),
    );
  }
}

/// The key that opens a folder (or, `open-server`, a server's dialog), as the Deck's keys look
/// (key.html's small one).
class OpenKey extends StatelessWidget {
  const OpenKey({super.key, required this.onOpen, this.id = 'open-folder', this.label});
  final VoidCallback onOpen;
  final String id;

  /// Its words; "open folder" when none.
  final String? label;

  @override
  Widget build(BuildContext context) {
    final tone = context.tone;
    final label = this.label ?? words('landing.open');
    return Semantics(
      button: true,
      label: label,
      child: GestureDetector(
        key: ValueKey(id),
        onTap: onOpen,
        child: DeckBox(
          height: context.rem(DeckRem.controlSm),
          gradient: LinearGradient(
            begin: Alignment.topCenter,
            end: Alignment.bottomCenter,
            colors: [tone.keyTop, tone.keyBottom],
          ),
          radius: BorderRadius.circular(context.rem(DeckRem.radiusKey)),
          border: Border.all(color: tone.borderStrong),
          shadows: tone.keyShadow,
          padding: EdgeInsets.symmetric(horizontal: context.rem(DeckRem.space3)),
          child: Center(
            child: Text(label.toUpperCase(), style: DeckText.label(context, color: tone.fg)),
          ),
        ),
      ),
    );
  }
}

/// No folder open: what the library is for, and the key that opens one.
class Nothing extends StatelessWidget {
  const Nothing({super.key, required this.onOpen, this.onServer});
  final VoidCallback onOpen;

  /// A jackbird server's music instead.
  final VoidCallback? onServer;

  @override
  Widget build(BuildContext context) => Center(
    child: ConstrainedBox(
      constraints: BoxConstraints(maxWidth: context.rem(28)),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          Text(
            words('landing.body'),
            textAlign: TextAlign.center,
            style: DeckText.sans(context, color: context.tone.fgMuted),
          ),
          SizedBox(height: context.rem(DeckRem.space4)),
          Wrap(
            spacing: context.rem(DeckRem.space2),
            children: [
              OpenKey(onOpen: onOpen),
              if (onServer case final server?)
                OpenKey(id: 'open-server', label: words('sources.serverTab'), onOpen: server),
            ],
          ),
        ],
      ),
    ),
  );
}
