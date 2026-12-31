// The library's dialogs and menus (P6 step 4), as the web's views draw them: a row's menu (a right
// click, or a long press on a phone: `showLibraryMenu`), the toasts (`toast.html`), and the dialogs
// the engine opens and closes: the selection's (`selection.dart`), the playlist dialog
// (`playlist-dialog.html`), "Copy to…" (`copy-dialog.html`) and the drop's (`drop-dialog.html`).
// `DialogHost` watches the engine's views and shows each while the engine holds it open; files
// dropped from the system on the window land through the drop's dialog.

import 'dart:async';

import 'package:desktop_drop/desktop_drop.dart';
import 'package:material_ui/material_ui.dart';

import '../deck/deck.dart';
import '../engine/library.dart';
import '../src/rust/api/library.dart' as engine;
import '../src/rust/api/library_wire.dart' hide DropTarget, TextField;
import '../src/rust/api/library_wire.dart' as wire show TextField;
import '../src/rust/api/wire.dart' as text;
import 'account.dart';
import 'artists.dart';
import 'form.dart';
import 'frame.dart' show counted, say, words;
import 'ipod_dialog.dart';
import 'selection.dart';

/// Opens the engine's menu for `target` at `at` (a point on the screen), and does the item chosen.
Future<void> showLibraryMenu(BuildContext context, LibraryModel model, MenuFor target, Offset at) async {
  final items = await model.openMenu(target);
  if (items.isEmpty || !context.mounted) return;
  final tone = context.tone;
  final chosen = await showMenu<String>(
    context: context,
    color: tone.surface,
    position: RelativeRect.fromLTRB(at.dx, at.dy, at.dx, at.dy),
    items: [
      for (final item in items) ...[
        if (item.rule) const PopupMenuDivider(),
        PopupMenuItem(
          key: ValueKey('menu:${item.id}'),
          value: item.id,
          enabled: !item.disabled,
          child: Text(
            say(item.label),
            style: DeckText.sans(
              context,
              weight: DeckType.weightMedium,
              color: item.danger ? tone.bad : (item.disabled ? tone.fgSubtle : tone.fg),
            ),
          ),
        ),
      ],
    ],
  );
  if (chosen != null) await model.send(engine.LibraryIntent.chooseMenu(id: chosen));
}

/// What a row's press and hold (or right click) opens: its menu, at the pointer.
class MenuArea extends StatelessWidget {
  const MenuArea({super.key, required this.model, required this.target, required this.child});
  final LibraryModel model;
  final MenuFor target;
  final Widget child;

  @override
  Widget build(BuildContext context) => GestureDetector(
    behavior: HitTestBehavior.translucent,
    onSecondaryTapDown: (press) => showLibraryMenu(context, model, target, press.globalPosition),
    onLongPressStart: (press) => showLibraryMenu(context, model, target, press.globalPosition),
    child: child,
  );
}

/// Shows the dialogs the engine holds open, and the toasts it says; files dropped on it land
/// through the drop's dialog.
class DialogHost extends StatefulWidget {
  const DialogHost({super.key, required this.model, required this.child, this.onPane});
  final LibraryModel model;
  final Widget child;

  /// A pane in view (a phone's), as a menu's item asks.
  final void Function(Pane pane)? onPane;

  @override
  State<DialogHost> createState() => _DialogHostState();
}

class _DialogHostState extends State<DialogHost> {
  bool selectionShown = false;
  bool playlistShown = false;
  bool copyShown = false;
  bool dropShown = false;
  bool closingShown = false;
  bool replaceShown = false;
  bool serverShown = false;

  /// Files dragged over the window.
  bool over = false;

  /// The toast shown, and when it goes.
  String? toast;
  Timer? toastTimer;

  LibraryModel get model => widget.model;

  @override
  void initState() {
    super.initState();
    model.addListener(watch);
    model.onToast = showToast;
    model.onMenuAct = (act) {
      switch (act) {
        case MenuAct_Pane(:final pane):
          widget.onPane?.call(pane);
        case MenuAct_Revealed(:final track):
          widget.onPane?.call(Pane.library_);
          model.reveal(track);
        case MenuAct_CopyAsked():
          // Whether an iPod's tab can take songs is known once the iPods are looked for.
          unawaited(model.lookForIpods());
        case MenuAct_SendToIpod(:final root, :final tracks):
          unawaited(showIpodSend(context, model, root, tracks, to: model.takeChosenIpod()));
        case MenuAct_RemoveFromIpod(:final root, :final tracks):
          unawaited(showIpodRemove(context, model, root, tracks));
        case MenuAct_Adopt():
          // Done by the native side (rust/src/api/library.rs, `adopt`): the service asked, a word said.
          break;
        case MenuAct_SharedQueue():
          // Not offered here (`openMenu` gives `sharedQueue: false`).
          break;
        case MenuAct_ArtistPicture(:final artist):
          editArtistPicture(context, model, artist).then((kept) {
            if (!kept && mounted) {
              showToast(const text.Text(key: 'artist.pictureNotKept', params: {}, texts: {}));
            }
          });
      }
    };
  }

  @override
  void dispose() {
    model.removeListener(watch);
    toastTimer?.cancel();
    super.dispose();
  }

  void showToast(text.Text said) {
    toastTimer?.cancel();
    setState(() => toast = say(said));
    toastTimer = Timer(const Duration(milliseconds: 3200), () {
      if (mounted) setState(() => toast = null);
    });
  }

  /// Each dialog shown while the engine holds it open, and closed when it no longer does.
  void watch() {
    // First: answered "save", it closes before the playlist dialog it opens is shown.
    final asking = model.queue?.asking ?? false;
    if (asking && !replaceShown) {
      replaceShown = true;
      show(() => ReplaceQueueDialog(model: model), maxWidth: 28).whenComplete(() => replaceShown = false);
    } else if (!asking && replaceShown) {
      replaceShown = false;
      Navigator.of(context).pop();
    }
    final selection = model.dialog?.open ?? false;
    if (selection && !selectionShown) {
      selectionShown = true;
      showSelection(context, model).whenComplete(() => selectionShown = false);
    } else if (!selection && selectionShown) {
      selectionShown = false;
      Navigator.of(context).pop();
    }
    final playlist = model.playlistDialog?.open ?? false;
    if (playlist && !playlistShown) {
      playlistShown = true;
      show(() => PlaylistDialog(model: model), maxWidth: 28).whenComplete(() => playlistShown = false);
    } else if (!playlist && playlistShown) {
      playlistShown = false;
      Navigator.of(context).pop();
    }
    final copy = model.copy?.open ?? false;
    if (copy && !copyShown) {
      copyShown = true;
      show(() => CopyDialog(model: model), maxWidth: 28).whenComplete(() => copyShown = false);
    } else if (!copy && copyShown) {
      copyShown = false;
      Navigator.of(context).pop();
    }
    // Connected from "Open": once someone is in, their music and the folders the server has open
    // open as tabs, and the dialog closes.
    if (model.openWhenIn && model.account?.me != null) {
      model.openWhenIn = false;
      model.signInEmail = null;
      Future.microtask(() {
        model.openServerTabs(words('roots.myMusic'));
        model.closeServer();
      });
    }
    final server = model.serverOpen;
    if (server && !serverShown) {
      serverShown = true;
      show(() => ServerDialog(model: model), maxWidth: 36).whenComplete(() => serverShown = false);
    } else if (!server && serverShown) {
      serverShown = false;
      Navigator.of(context).pop();
    }
    final closing = model.queue?.closing != null;
    if (closing && !closingShown) {
      closingShown = true;
      show(() => CloseTabDialog(model: model), maxWidth: 24).whenComplete(() => closingShown = false);
    } else if (!closing && closingShown) {
      closingShown = false;
      Navigator.of(context).pop();
    }
    final drop = model.drop?.open ?? false;
    if (drop && !dropShown) {
      dropShown = true;
      show(() => DropDialog(model: model), maxWidth: 48).whenComplete(() => dropShown = false);
    } else if (!drop && dropShown) {
      dropShown = false;
      Navigator.of(context).pop();
    }
  }

  /// A dialog drawn with the page's Deck (a route is not under it), redrawn as the model changes.
  Future<void> show(Widget Function() dialog, {required double maxWidth}) {
    final deck = Deck.of(context);
    return showDialog<void>(
      context: context,
      barrierDismissible: false,
      builder: (context) => Dialog(
        backgroundColor: Colors.transparent,
        insetPadding: EdgeInsets.all(deck.root),
        child: ConstrainedBox(
          constraints: BoxConstraints(
            maxWidth: deck.root * maxWidth,
            maxHeight: MediaQuery.sizeOf(context).height * .9,
          ),
          child: Deck(
            tone: deck.tone,
            root: deck.root,
            rows: deck.rows,
            child: ListenableBuilder(listenable: model, builder: (context, _) => dialog()),
          ),
        ),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final tone = context.tone;
    final here = model.drop?.here;
    final refusal = model.drop?.refusal;
    return DropTarget(
      // While a dialog is over the library (the crop takes a picture dropped), files are not its.
      onDragEntered: (_) {
        if (ModalRoute.isCurrentOf(context) ?? true) setState(() => over = true);
      },
      onDragExited: (_) => setState(() => over = false),
      onDragDone: (details) {
        setState(() => over = false);
        if (here == null || !(ModalRoute.isCurrentOf(context) ?? true)) return;
        model.dropFiles([for (final file in details.files) file.path]);
      },
      child: Stack(
        children: [
          widget.child,
          // Where a drop would go, or why it cannot (drop-zone.html).
          if (over)
            Positioned.fill(
              child: IgnorePointer(
                child: ColoredBox(
                  color: tone.bg.withValues(alpha: .85),
                  child: Center(
                    child: Text(
                      here != null
                          ? words('drop.here', {'name': here.label})
                          : (refusal == null ? words('drop.cannot') : say(refusal)),
                      key: const ValueKey('drop-zone'),
                      style: DeckText.sans(context, size: DeckRem.textLg, weight: DeckType.weightBold),
                    ),
                  ),
                ),
              ),
            ),
          if (toast case final shown?)
            Positioned(
              left: 0,
              right: 0,
              bottom: context.rem(DeckRem.space6),
              child: Center(
                child: DeckBox(
                  key: const ValueKey('toast'),
                  color: tone.fg,
                  radius: BorderRadius.circular(context.rem(DeckRem.radiusMd)),
                  padding: EdgeInsets.symmetric(
                    horizontal: context.rem(DeckRem.space4),
                    vertical: context.rem(DeckRem.space2),
                  ),
                  child: Text(shown, style: DeckText.sans(context, color: tone.bg)),
                ),
              ),
            ),
        ],
      ),
    );
  }
}

/// The playlist dialog: adding to one of the root's playlists or a new one, saving the queue,
/// renaming or deleting one.
class PlaylistDialog extends StatelessWidget {
  const PlaylistDialog({super.key, required this.model});
  final LibraryModel model;

  @override
  Widget build(BuildContext context) {
    final view = model.playlistDialog;
    if (view == null) return const SizedBox.shrink();
    final gap = context.rem(DeckRem.space3);
    final folder = model.roots.where((root) => root.id == view.root).firstOrNull?.label ?? '';
    void close() => model.send(const engine.LibraryIntent.closePlaylistDialog());
    void submit() {
      if (view.ready) model.job((id) => engine.LibraryIntent.submitPlaylist(job: id));
    }

    final named = view.mode != PlaylistMode.delete;
    final body = Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (view.mode == PlaylistMode.add) ...[
          DeckText.legend(context, words('playlist.existing', {'folder': folder})),
          SizedBox(height: context.rem(DeckRem.space1)),
          if (view.choices.isEmpty)
            note(context, words('playlist.none', {'folder': folder}))
          else
            for (final choice in view.choices)
              GestureDetector(
                key: ValueKey('playlist:${choice.path}'),
                behavior: HitTestBehavior.opaque,
                onTap: view.busy
                    ? null
                    : () => model.job((id) => engine.LibraryIntent.addToChosenPlaylist(job: id, path: choice.path)),
                child: Padding(
                  padding: EdgeInsets.symmetric(vertical: context.rem(DeckRem.space2)),
                  child: Row(
                    children: [
                      Expanded(
                        child: Text(choice.name, style: DeckText.sans(context, weight: DeckType.weightMedium)),
                      ),
                      Text(counted('tracks.count', choice.count), style: DeckText.mono(context)),
                    ],
                  ),
                ),
              ),
          SizedBox(height: gap),
        ],
        if (named) ...[
          DeckField(
            id: 'playlist-name',
            label: words(view.mode == PlaylistMode.add ? 'playlist.newName' : 'playlist.name'),
            value: view.name,
            placeholder: words('playlist.namePlaceholder'),
            onChanged: (name) => model.send(engine.LibraryIntent.playlistName(name: name)),
            onSubmitted: (_) => submit(),
          ),
          if (view.problem ?? view.error case final wrong?)
            note(context, say(wrong), bad: true, id: 'playlist-problem')
          else if (view.mode != PlaylistMode.rename && view.hint != null)
            note(context, say(view.hint!), id: 'playlist-hint'),
        ] else ...[
          Text(
            words('playlist.deleteText', {'path': view.path ?? ''}),
            style: DeckText.sans(context, height: DeckType.leading),
          ),
          if (view.error case final wrong?) note(context, say(wrong), bad: true),
        ],
        if (view.mode == PlaylistMode.queue && model.roots.length > 1) ...[
          SizedBox(height: gap),
          DeckText.legend(context, words('playlist.folder')),
          SizedBox(height: context.rem(DeckRem.space1)),
          DeckChoice<String>(
            id: 'playlist-root',
            value: view.root ?? '',
            options: [for (final root in model.roots) (root.id, root.label)],
            onChanged: (root) => model.send(engine.LibraryIntent.playlistRoot(root: root)),
          ),
        ],
      ],
    );
    final mainKey = switch (view.mode) {
      PlaylistMode.delete => wordKey(
        context,
        'playlist-submit',
        words('playlist.delete'),
        danger: true,
        onPressed: view.ready ? submit : null,
      ),
      PlaylistMode.queue => wordKey(
        context,
        'playlist-submit',
        words('playlist.save'),
        variant: KeyVariant.primary,
        onPressed: view.ready ? submit : null,
      ),
      PlaylistMode.rename => wordKey(
        context,
        'playlist-submit',
        words('playlist.rename'),
        variant: KeyVariant.primary,
        onPressed: view.ready ? submit : null,
      ),
      PlaylistMode.add => wordKey(
        context,
        'playlist-submit',
        words('playlist.create'),
        variant: KeyVariant.primary,
        onPressed: view.ready ? submit : null,
      ),
    };
    return DialogFrame(
      key: const ValueKey('playlist-dialog'),
      eyebrow: view.mode == PlaylistMode.add
          ? say(view.label)
          : words(view.mode == PlaylistMode.queue ? 'queue.title' : 'playlist.eyebrow'),
      title: view.title == null ? '' : say(view.title!),
      onClose: view.busy ? null : close,
      closeLabel: words('playlist.close'),
      keys: [
        wordKey(
          context,
          'playlist-cancel',
          words('editor.cancel'),
          variant: KeyVariant.ghost,
          onPressed: view.busy ? null : close,
        ),
        mainKey,
      ],
      child: body,
    );
  }
}

/// "Copy to…": the other tabs, each with what it is, or why it cannot take songs; and the iPods
/// plugged in that take the tab's songs, open or not (the page's `copyPlaces`), whose own dialog
/// sends them.
class CopyDialog extends StatelessWidget {
  const CopyDialog({super.key, required this.model});
  final LibraryModel model;

  @override
  Widget build(BuildContext context) {
    final view = model.copy;
    if (view == null) return const SizedBox.shrink();
    final tone = context.tone;
    void close() => model.send(const engine.LibraryIntent.closeCopy());
    final ipods = model.sendTargets;
    final places = [
      for (final tab in view.tabs)
        // An iPod's tab goes as the iPod it is, below.
        if (ipods.isEmpty || tab.kind != TargetKind.ipod)
          (
            id: tab.id,
            label: tab.label,
            open: tab.kind != null,
            what: tab.kind != null ? words('copy.kind.${tab.kind!.name}') : (tab.why == null ? '' : say(tab.why!)),
          ),
      for (final one in ipods) (id: 'ipod:${one.path}', label: one.name, open: true, what: words('copy.kind.ipod')),
    ];
    return DialogFrame(
      key: const ValueKey('copy-dialog'),
      eyebrow: words('copy.eyebrow', {'name': say(view.label)}),
      title: words('copy.title'),
      onClose: close,
      closeLabel: words('copy.close'),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          for (final place in places)
            Opacity(
              opacity: place.open ? 1 : .55,
              child: GestureDetector(
                key: ValueKey('copy-to:${place.id}'),
                behavior: HitTestBehavior.opaque,
                onTap: place.open ? () => model.copyTo(place.id) : null,
                child: Padding(
                  padding: EdgeInsets.symmetric(vertical: context.rem(DeckRem.space2)),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Text(place.label, style: DeckText.sans(context, weight: DeckType.weightBold)),
                      Text(place.what, style: DeckText.sans(context, color: tone.fgMuted)),
                    ],
                  ),
                ),
              ),
            ),
        ],
      ),
    );
  }
}

/// Asked before a tab whose songs are in the queue is closed (`QueueView.closing`): its songs
/// would leave the queue.
class CloseTabDialog extends StatelessWidget {
  const CloseTabDialog({super.key, required this.model});
  final LibraryModel model;

  @override
  Widget build(BuildContext context) {
    final closing = model.queue?.closing;
    if (closing == null) return const SizedBox.shrink();
    final name = model.roots.where((root) => root.id == closing.root).firstOrNull?.label ?? '';
    void answer(bool close) => model.send(engine.LibraryIntent.answerClose(close: close));
    return DialogFrame(
      key: const ValueKey('close-tab-dialog'),
      eyebrow: words('queue.title'),
      title: words('closeTab.title', {'name': name}),
      onClose: () => answer(false),
      closeLabel: words('closeTab.keep'),
      keys: [
        DeckKey(
          key: const ValueKey('close-tab-keep'),
          label: words('closeTab.keep'),
          onPressed: () => answer(false),
          child: Text(words('closeTab.keep')),
        ),
        DeckKey(
          key: const ValueKey('close-tab-close'),
          label: words('closeTab.close'),
          variant: KeyVariant.primary,
          onPressed: () => answer(true),
          child: Text(words('closeTab.close')),
        ),
      ],
      child: Text(
        counted(closing.playing ? 'closeTab.playing' : 'closeTab.text', closing.songs),
        style: DeckText.sans(context, color: context.tone.fgMuted),
      ),
    );
  }
}

/// Asked when a disc (a folder, a playlist) starts playing while the queue holds songs put there
/// on purpose (`QueueView.asking`), as `replace-queue-dialog.html` asks: keep them, save the queue
/// as a playlist and then replace it (the playlist dialog, the disc playing once it is saved), or
/// replace it now. Closed, nothing changes.
class ReplaceQueueDialog extends StatelessWidget {
  const ReplaceQueueDialog({super.key, required this.model});
  final LibraryModel model;

  @override
  Widget build(BuildContext context) {
    void answer(Replace? choice) => model.send(engine.LibraryIntent.answerReplace(choice: choice));
    Future<void> save() async {
      final queue = model.queue;
      final items = queue?.queue?.items ?? const [];
      await model.send(const engine.LibraryIntent.answerReplace(choice: Replace.save));
      if (items.isEmpty) return;
      await model.send(
        engine.LibraryIntent.openPlaylistDialog(
          mode: PlaylistMode.queue,
          root: items[(queue?.index ?? 0).clamp(0, items.length - 1)].rootId,
          tracks: const [],
          name: '',
          label: '',
          sub: true,
        ),
      );
    }

    Widget key(String id, String label, VoidCallback onPressed, {bool primary = false}) => DeckKey(
      key: ValueKey('replace-queue-$id'),
      label: words(label),
      variant: primary ? KeyVariant.primary : KeyVariant.ghost,
      onPressed: onPressed,
      child: Text(words(label)),
    );
    return DialogFrame(
      key: const ValueKey('replace-queue-dialog'),
      eyebrow: words('queue.title'),
      title: words('replaceQueue.title'),
      onClose: () => answer(null),
      closeLabel: words('queue.close'),
      keys: [
        key('replace', 'replaceQueue.replace', () => answer(Replace.replace)),
        key('save', 'replaceQueue.save', save),
        key('keep', 'replaceQueue.keep', () => answer(Replace.keep), primary: true),
      ],
      child: Text(words('replaceQueue.text'), style: DeckText.sans(context, color: context.tone.fgMuted)),
    );
  }
}

/// A dropped song's tag's label.
String dropTagLabel(wire.TextField tag) => words('drop.tag.${tag.name}');

/// The drop's dialog: where the songs go, by the patterns, what each lacks, then what was done.
class DropDialog extends StatelessWidget {
  const DropDialog({super.key, required this.model});
  final LibraryModel model;

  @override
  Widget build(BuildContext context) {
    final view = model.drop;
    if (view == null) return const SizedBox.shrink();
    final tone = context.tone;
    final gap = context.rem(DeckRem.space3);
    void close() => model.send(const engine.LibraryIntent.closeDrop());
    void land() => model.job((id) => engine.LibraryIntent.confirmDrop(job: id));
    final songs = view.songs;
    final report = view.report;
    String leftOut(int count) => counted(view.copied ? 'drop.copyLeftOut' : 'drop.leftOut', count);
    Widget song(DropSongView song, int index) => Padding(
      key: ValueKey('drop-song:${song.from}'),
      padding: EdgeInsets.symmetric(vertical: context.rem(DeckRem.space1)),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Text(
            song.from,
            style: DeckText.mono(context, size: DeckRem.textSm, color: tone.fgMuted),
          ),
          Text(
            song.to,
            key: ValueKey('drop-to:$index'),
            style: DeckText.mono(context, size: DeckRem.textSm, color: tone.fg),
          ),
          if (song.missing.isNotEmpty)
            Wrap(
              spacing: gap,
              runSpacing: context.rem(DeckRem.space1),
              children: [
                for (final tag in song.missing)
                  SizedBox(
                    width: context.rem(12),
                    child: DeckField(
                      id: 'drop-tag:$index:${tag.name}',
                      label: dropTagLabel(tag),
                      value: '',
                      onChanged: (value) =>
                          model.send(engine.LibraryIntent.dropTag(index: index, tag: tag, value: value)),
                    ),
                  ),
              ],
            ),
        ],
      ),
    );
    final Widget body;
    if (report != null) {
      body = Column(
        key: const ValueKey('drop-report'),
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Text(
            [
              counted('drop.added', report.added),
              if (report.existing > 0) counted('drop.existing', report.existing),
            ].join(' '),
            style: DeckText.sans(context, weight: DeckType.weightMedium),
          ),
          if (report.leftOut > 0) note(context, leftOut(report.leftOut)),
          if (report.failed.isNotEmpty) ...[
            note(context, words('drop.failed'), bad: true),
            for (final failed in report.failed) note(context, '${failed.from} — ${failed.why}', bad: true),
          ],
        ],
      );
    } else if (view.reading) {
      body = note(context, words('drop.reading'));
    } else {
      final indexed = songs.indexed.toList();
      body = Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          if (view.error case final error?) note(context, say(error), bad: true),
          if (songs.isEmpty) note(context, words(view.copied ? 'drop.copyNone' : 'drop.none')),
          if (view.leftOut > 0) note(context, leftOut(view.leftOut)),
          if (songs.isNotEmpty) ...[
            DeckField(
              id: 'drop-pattern',
              label: words('drop.pattern'),
              value: model.dropPattern,
              onChanged: (pattern) => model.setDropPatterns(pattern: pattern),
            ),
            note(context, words('drop.patternHint')),
            if (view.compilations) ...[
              DeckField(
                id: 'drop-compilation-pattern',
                label: words('drop.compilationPattern'),
                value: model.dropCompilationPattern,
                onChanged: (pattern) => model.setDropPatterns(compilationPattern: pattern),
              ),
              note(context, words('drop.compilationPatternHint')),
            ],
            SizedBox(height: gap),
          ],
          for (final (index, one) in indexed)
            if (one.missing.isEmpty) song(one, index),
          if (view.lacking > 0) ...[
            SizedBox(height: gap),
            note(context, counted('drop.missing', view.lacking), bad: true),
            DeckField(
              id: 'drop-read',
              label: words('drop.readPattern'),
              value: model.dropReadPattern,
              onChanged: (pattern) => model.setDropPatterns(readPattern: pattern),
            ),
            SizedBox(height: context.rem(DeckRem.space1)),
            Row(
              children: [
                wordKey(
                  context,
                  'drop-read-names',
                  words('drop.read'),
                  onPressed: view.busy ? null : () => model.send(const engine.LibraryIntent.readDropNames()),
                ),
                if (view.readNote case final read?) ...[
                  SizedBox(width: gap),
                  Expanded(child: note(context, say(read))),
                ],
              ],
            ),
            for (final (index, one) in indexed)
              if (one.missing.isNotEmpty) song(one, index),
          ],
        ],
      );
    }
    final finished = report != null || songs.isEmpty && !view.reading;
    final status = view.busy ? words('drop.adding', {'done': '${view.done}', 'total': '${songs.length}'}) : '';
    return DialogFrame(
      key: const ValueKey('drop-dialog'),
      eyebrow: words(view.copied ? 'drop.copyEyebrow' : 'drop.eyebrow', {'name': view.target?.label ?? ''}),
      title: view.reading
          ? words('drop.reading')
          : counted(view.copied ? 'drop.copyTitle' : 'drop.title', songs.length),
      onClose: view.busy ? null : close,
      closeLabel: words('drop.close'),
      status: status,
      keys: finished
          ? [wordKey(context, 'drop-close', words('drop.close'), variant: KeyVariant.primary, onPressed: close)]
          : [
              if (view.lacking > 0)
                wordKey(
                  context,
                  'drop-anyway',
                  words('drop.addAnyway'),
                  onPressed: view.busy || view.reading ? null : land,
                ),
              wordKey(
                context,
                'drop-add',
                counted('drop.add', songs.length),
                variant: KeyVariant.primary,
                onPressed: view.busy || view.reading || view.lacking > 0 ? null : land,
              ),
            ],
      child: body,
    );
  }
}
