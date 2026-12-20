// The library's frame (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, P6 steps 1 to 3): the
// faceplate (`faceplate.dart`: the display, the transport, the queue's key), the roots as tabs,
// "Open" (`sources.dart`), at the bar's right end "Add music", the search's key and, while songs are
// chosen, the selection's; what the library says, and under them the library's pane (`shelf.dart`)
// beside Details (`sheet.dart`); while nothing is open, the welcome (P7 step 5), "Open"'s two tabs
// in the roots' place; on a phone the keys in a footer. Everything drawn is the engine's (`LibraryModel`);
// what the person does goes back as intents. On a phone (720px and less) the tabs are one, with a
// drop-down, the library and Details two panes a swipe apart, and the search a layer over them
// (`search.dart`; on a computer, a dialog).

import 'package:material_ui/material_ui.dart';

import '../deck/deck.dart';
import '../engine/library.dart';
import '../engine/player.dart';
import '../src/rust/api/library.dart' as engine;
import '../src/rust/api/library_wire.dart' show DialogTab;
import '../src/rust/api/library_wire.dart' as wire_lib show Pane;
import '../src/rust/api/texts.dart' as texts;
import '../src/rust/api/wire.dart' as wire;
import 'dialogs.dart';
import 'add_music.dart';
import 'faceplate.dart';
import 'preferences.dart';
import 'queue.dart';
import 'search.dart';
import 'sheet.dart';
import 'shelf.dart';
import 'sources.dart';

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

/// The library: its tabs, its notice, the active root's rows; the welcome when none is open.
class LibraryFrame extends StatefulWidget {
  const LibraryFrame({super.key, required this.model, required this.player, required this.onOpen});
  final LibraryModel model;
  final PlayerModel player;

  /// This device's folder chosen: the system's dialog, then the folder as a tab.
  final VoidCallback onOpen;

  @override
  State<LibraryFrame> createState() => _LibraryFrameState();
}

class _LibraryFrameState extends State<LibraryFrame> {
  /// A phone's two panes, the library and Details, a swipe apart.
  final panes = PageController();

  /// The queue is open.
  bool queueOpen = false;

  /// The welcome's tab (nothing open): a folder, or a server.
  SourceTab welcome = SourceTab.folder;

  /// The search is open: on a phone over the panes, on a computer in its dialog.
  bool searchOpen = false;

  /// The search's key: it opens the search, as it was left, and closes it while open (a phone's
  /// layer; a computer's dialog closes by its own means).
  Future<void> toggleSearch(BuildContext context, bool phone) async {
    if (searchOpen) {
      if (phone) setState(() => searchOpen = false);
      return;
    }
    setState(() => searchOpen = true);
    if (phone) return;
    await showSearchDialog(context, widget.model);
    if (mounted) setState(() => searchOpen = false);
  }

  /// Something chosen in a phone's search: it closes, Details comes.
  void searchChosen() {
    setState(() => searchOpen = false);
    showDetails();
  }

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
    final selected = model.active?.selected.length ?? 0;
    // Nothing open: no search.
    if (model.roots.isEmpty && searchOpen) searchOpen = false;
    // On a phone, in the footer.
    final preferences = Builder(
      builder: (context) => OpenKey(
        id: 'open-preferences',
        label: words('preferences.title'),
        onOpen: () => showPreferences(context, model: model, phone: phone),
      ),
    );
    final tabs = model.roots.isEmpty
        // Nothing open: "Open"'s tabs, the welcome under them.
        ? Tabs(
            items: [for (final tab in sourceTabs(model)) TabItem(id: tab.name, label: tabLabel(tab))],
            active: welcome.name,
            onSelect: (id) => setState(() => welcome = SourceTab.values.byName(id)),
            end: [if (!phone) preferences],
          )
        : Builder(
            builder: (context) => Tabs(
              items: tabItems(model),
              active: model.active?.id,
              compact: phone,
              onPicker: () => pickTab(context),
              onSelect: (root) => model.send(engine.LibraryIntent.selectRoot(root: root)),
              onClose: (root) => model.send(engine.LibraryIntent.closeRoot(root: root, sure: false)),
              end: [
                // The server's dialog (who is in, its parts) once one is connected to.
                if (model.home != null)
                  Padding(
                    padding: EdgeInsets.only(right: context.rem(DeckRem.space1)),
                    child: OpenKey(id: 'open-server', label: words('sources.serverTab'), onOpen: model.openServer),
                  ),
                DeckKey(
                  key: const ValueKey('open-sources'),
                  label: words('picker.addRoot'),
                  size: KeySize.sm,
                  square: true,
                  onPressed: () => showSources(context, model, onFolder: widget.onOpen),
                  child: const Glyph(SourceGlyphs.open),
                ),
                if (!phone) ...[SizedBox(width: context.rem(DeckRem.space1)), preferences],
              ],
              aside: [
                // Adding music to the tab in front, beside the search, where it can add.
                if (addTarget(model) != null) AddMusicKey(model: model),
                DeckKey(
                  key: const ValueKey('search-key'),
                  label: words('search.open'),
                  size: KeySize.sm,
                  square: true,
                  pressed: searchOpen,
                  onPressed: () => toggleSearch(context, phone),
                  child: const Glyph(Glyphs.search),
                ),
                if (selected > 0)
                  Row(
                    mainAxisSize: MainAxisSize.min,
                    spacing: context.rem(DeckRem.space1),
                    children: [
                      // The selection's dialog, on Edit: on a phone its count alone.
                      DeckKey(
                        key: const ValueKey('selection-key'),
                        label: counted('selection.open', selected),
                        size: KeySize.sm,
                        variant: KeyVariant.primary,
                        onPressed: () => model.send(const engine.LibraryIntent.openDialog(tab: DialogTab.edit)),
                        child: Row(
                          mainAxisSize: MainAxisSize.min,
                          spacing: context.rem(DeckRem.space2),
                          children: [
                            const Glyph(Glyphs.edit),
                            // A small key's words, as the page's: upper case, bold, spaced.
                            Text(
                              phone ? '$selected' : counted('selection.count', selected).toUpperCase(),
                              style: DeckText.label(
                                context,
                                size: DeckRem.textLabelSm,
                                weight: 700,
                                tracking: .12,
                                color: tone.onAccentKey,
                              ),
                            ),
                          ],
                        ),
                      ),
                      DeckKey(
                        key: const ValueKey('selection-clear'),
                        label: words('actions.clearSelection'),
                        size: KeySize.sm,
                        variant: KeyVariant.ghost,
                        square: true,
                        onPressed: () => model.send(const engine.LibraryIntent.clearSelection()),
                        child: const Glyph(Glyphs.clear),
                      ),
                    ],
                  ),
              ],
            ),
          );
    final player = widget.player;
    // The keyboard up: the footer's keys go under it, not on it (the owner, 2026-12-15).
    final keyboardUp = MediaQuery.viewInsetsOf(context).bottom > 0;
    // Out of the keyboard's way.
    return KeyboardRoom(
      child: DialogHost(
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
              // A DAC that does not answer, as the player finds it: nothing is heard, and nothing
              // else would say so.
              ListenableBuilder(
                listenable: player,
                builder: (context, _) {
                  final sounding = model.outputNow();
                  if (sounding == null || sounding.fidelity != 'silent') return const SizedBox.shrink();
                  return Padding(
                    padding: EdgeInsets.all(context.rem(DeckRem.space2)),
                    child: Text(
                      words('output.silent', {'device': sounding.device}),
                      key: const ValueKey('output-silent'),
                      style: DeckText.sans(context, color: tone.bad),
                    ),
                  );
                },
              ),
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
                      ? Welcome(model: model, tab: welcome, onFolder: widget.onOpen)
                      : phone
                      ? Stack(
                          fit: StackFit.expand,
                          children: [
                            PageView(
                              key: const ValueKey('panes'),
                              controller: panes,
                              children: [
                                LibraryPane(model: model, phone: true, onShown: showDetails),
                                Sheet(model: model, phone: true),
                              ],
                            ),
                            if (searchOpen)
                              PopScope(
                                canPop: false,
                                onPopInvokedWithResult: (_, _) => setState(() => searchOpen = false),
                                child: SearchLayer(
                                  model: model,
                                  onChosen: searchChosen,
                                  onClose: () => setState(() => searchOpen = false),
                                ),
                              ),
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
              if (phone && !keyboardUp)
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
      ),
    );
  }
}

/// A key of words in the tabs' bar (the server's dialog, the preferences), as the Deck's keys look
/// (key.html's small one).
class OpenKey extends StatelessWidget {
  const OpenKey({super.key, required this.onOpen, required this.id, required this.label});
  final VoidCallback onOpen;
  final String id;
  final String label;

  @override
  Widget build(BuildContext context) {
    final tone = context.tone;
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

/// What the keyboard leaves (there is no Scaffold to keep out of its way): what it holds laid out
/// over the rest of the window, so a field in focus is scrolled into view above the keyboard.
class KeyboardRoom extends StatelessWidget {
  const KeyboardRoom({super.key, required this.child});
  final Widget child;

  @override
  Widget build(BuildContext context) => Padding(
    padding: EdgeInsets.only(bottom: MediaQuery.viewInsetsOf(context).bottom),
    child: MediaQuery.removeViewInsets(context: context, removeBottom: true, child: child),
  );
}
