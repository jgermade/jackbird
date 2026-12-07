// "Add music" (P7 steps 5 and 6d), as the page draws it (`src/views/import-dialog.html`, over
// `src/lib/importing.ts`): the songs picked, or a folder's (on a computer), added to the tab in
// front where they were in what was picked. Into a folder (of this device, or of a server's
// machine), copied, a file of that name there left as it is; to one's own music on a server,
// uploaded, and for its owners a folder of the server's machine imported there (6c's dialog). Its
// progress, the one going and a bar; then what became of them. The adding is the bridge's
// (`add_music`, `import_server_folder`); the tab is read again after.

import 'dart:io' show Platform;

import 'package:file_selector/file_selector.dart';
import 'package:material_ui/material_ui.dart';

import '../deck/deck.dart';
import '../engine/library.dart';
import '../src/rust/api/library.dart' as engine;
import '../src/rust/api/library_wire.dart';
import 'form.dart';
import 'frame.dart' show words;
import 'machine_folder.dart';

/// The key's glyphs (`faceplate.html`): a plus beside two notes.
abstract final class AddGlyphs {
  static const plus = '<path d="M8 3v10M3 8h10" fill="none" stroke="#000" stroke-width="1.8" stroke-linecap="round"/>';
  static const notes =
      '<path d="M6 12.5V3.75l7.25-1.5v8.75" fill="none" stroke="#000" stroke-width="1.4" stroke-linejoin="round"/><circle cx="4.5" cy="12.5" r="1.6"/><circle cx="11.75" cy="11" r="1.6"/>';
}

/// Whether the person can add to what is open (`can('editor')`): anyone, unless they are in on a
/// server as a listener.
bool mayEdit(LibraryModel model) {
  final account = model.account;
  if (account == null || !account.active) return true;
  final role = account.me?.role;
  return role != null && role.index >= Role.editor.index;
}

/// The tab "Add music" adds to (the page's `addTarget`): the one in front, when it is one's own
/// music on a server (uploaded) or a folder that can be written, of this device or of a server's
/// machine (copied into); none else (someone's music shared with one, a folder only read, an
/// iPod), and the key is not shown.
RootView? addTarget(LibraryModel model) {
  final root = model.active;
  if (root == null || !mayEdit(model)) return null;
  final caps = root.caps;
  if (caps.family) return caps.shared ? null : root;
  return caps.listed || caps.readOnly || caps.ipod ? null : root;
}

/// Whether the person is an owner of the server they are in (`can('owner')`).
bool isOwner(LibraryModel model) {
  final account = model.account;
  return account != null && account.active && account.me?.role == Role.owner;
}

/// The key beside the search: "Add music" (its glyphs alone), where there is a folder to add to.
class AddMusicKey extends StatelessWidget {
  const AddMusicKey({super.key, required this.model});
  final LibraryModel model;

  @override
  Widget build(BuildContext context) {
    final root = addTarget(model);
    if (root == null) return const SizedBox.shrink();
    return DeckKey(
      key: const ValueKey('add-music'),
      label: words('import.open'),
      size: KeySize.sm,
      onPressed: () => showAddMusic(context, model, root),
      child: const Row(
        mainAxisSize: MainAxisSize.min,
        children: [Glyph(AddGlyphs.plus, size: .625), Glyph(AddGlyphs.notes)],
      ),
    );
  }
}

/// The dialog, over the tab `root`; the system's dialogs pick, unless `pickFiles` and
/// `pickFolder` are given (the checks).
Future<void> showAddMusic(
  BuildContext context,
  LibraryModel model,
  RootView root, {
  Future<List<String>> Function()? pickFiles,
  Future<String?> Function()? pickFolder,
}) {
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
          child: AddMusicDialog(model: model, root: root, pickFiles: pickFiles, pickFolder: pickFolder),
        ),
      ),
    ),
  );
}

class AddMusicDialog extends StatefulWidget {
  const AddMusicDialog({super.key, required this.model, required this.root, this.pickFiles, this.pickFolder});
  final LibraryModel model;
  final RootView root;

  /// The songs picked, in place of the system's dialog (the checks).
  final Future<List<String>> Function()? pickFiles;

  /// A folder picked, in place of the system's dialog (the checks).
  final Future<String?> Function()? pickFolder;

  @override
  State<AddMusicDialog> createState() => _AddMusicDialogState();
}

class _AddMusicDialogState extends State<AddMusicDialog> {
  bool busy = false;
  engine.AddProgress? progress;
  String error = '';

  /// A folder is copied on a computer; a phone picks songs (the page's way: no folder input there).
  bool get folders => !(Platform.isAndroid || Platform.isIOS);

  /// One's own music on a server: uploaded to it (not copied into a folder).
  bool get toLibrary => widget.root.caps.family;

  Future<void> pickFiles() async {
    final List<String> paths;
    if (widget.pickFiles case final pick?) {
      paths = await pick();
    } else {
      const songs = XTypeGroup(
        label: 'songs',
        extensions: ['mp3', 'flac'],
        mimeTypes: ['audio/mpeg', 'audio/flac'],
        uniformTypeIdentifiers: ['public.mp3', 'org.xiph.flac'],
      );
      paths = [
        for (final file in await openFiles(acceptedTypeGroups: const [songs])) file.path,
      ];
    }
    if (paths.isNotEmpty) await add(paths);
  }

  Future<void> pickFolder() async {
    final path = widget.pickFolder != null ? await widget.pickFolder!() : await getDirectoryPath();
    if (path != null) await add([path]);
  }

  Future<void> add(List<String> paths) => follow(() => widget.model.addMusic(widget.root.id, paths));

  /// A folder of the server's machine, chosen in its dialog, imported into one's music (owners).
  Future<void> importFromMachine() async {
    String? chosen;
    await showMachineFolder(context, list: widget.model.machineFolder, chosen: (path) async => chosen = path);
    if (chosen case final path?) await follow(() => widget.model.importServerFolder(widget.root.id, path));
  }

  /// How far the adding `start`s is, as it goes; its report, or why it stopped.
  Future<void> follow(Stream<engine.AddProgress> Function() start) async {
    setState(() {
      busy = true;
      progress = null;
      error = '';
    });
    try {
      await for (final now in start()) {
        if (mounted) {
          setState(() {
            progress = now;
            if (now.error case final why?) error = why;
          });
        }
      }
    } catch (failed) {
      if (mounted) setState(() => error = '$failed');
    } finally {
      if (mounted) setState(() => busy = false);
    }
  }

  /// How much is done, 0 to 100: by the bytes when they are known, else by the songs.
  int share(engine.AddProgress now) {
    final part = now.bytesTotal > BigInt.zero
        ? now.bytesDone.toDouble() / now.bytesTotal.toDouble()
        : now.total > 0
        ? now.done / now.total
        : 0.0;
    return (part * 100).round().clamp(0, 100);
  }

  @override
  Widget build(BuildContext context) {
    final tone = context.tone;
    final name = widget.root.label;
    final library = toLibrary;
    final now = progress;
    final report = now?.report;
    Widget pick(String id, String label, VoidCallback onPressed) => DeckKey(
      key: ValueKey(id),
      label: label,
      onPressed: busy ? null : onPressed,
      child: Text(label.toUpperCase(), style: DeckText.label(context, color: busy ? tone.fgSubtle : tone.fg)),
    );
    final gap = SizedBox(height: context.rem(DeckRem.space3));
    return DialogFrame(
      key: const ValueKey('add-music-dialog'),
      eyebrow: library ? words('import.eyebrow') : name,
      title: words('import.title'),
      onClose: busy ? null : () => Navigator.of(context).pop(),
      closeLabel: words('people.close'),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Text(
            library ? words('import.about') : words('import.aboutFolder', {'name': name}),
            style: DeckText.sans(context, color: tone.fgMuted),
          ),
          gap,
          Wrap(
            spacing: context.rem(DeckRem.space2),
            runSpacing: context.rem(DeckRem.space2),
            children: [
              pick('add-files', words(library ? 'import.files' : 'import.filesCopy'), pickFiles),
              if (folders) pick('add-folder', words(library ? 'import.folder' : 'import.folderCopy'), pickFolder),
              if (library && isOwner(widget.model))
                wordKey(
                  context,
                  'add-machine',
                  words('import.machine'),
                  variant: KeyVariant.ghost,
                  onPressed: busy ? null : importFromMachine,
                ),
            ],
          ),
          if (busy && now != null && report == null) ...[
            gap,
            Text(
              words('import.progress', {'done': '${now.done}', 'total': '${now.total}', 'percent': '${share(now)}'}),
              key: const ValueKey('add-progress'),
              style: DeckText.sans(context, color: tone.fgMuted),
            ),
            if (now.current.isNotEmpty)
              Text(
                now.current,
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: DeckText.mono(context, color: tone.fgSubtle),
              ),
            SizedBox(height: context.rem(DeckRem.space1)),
            ShareBar(share: share(now) / 100, label: words('drop.progress')),
          ],
          if (error.isNotEmpty) ...[gap, failure(context, error)],
          if (report != null) ...[
            gap,
            Text(
              words('import.report', {
                'added': '${report.added}',
                'existing': '${report.existing}',
                'suggested': '${report.suggested}',
                'left': '${report.leftOut.length}',
              }),
              key: const ValueKey('add-report'),
              style: DeckText.sans(context),
            ),
            for (final left in report.leftOut)
              Padding(
                padding: EdgeInsets.only(left: context.rem(DeckRem.space4), top: context.rem(DeckRem.space1)),
                child: Text.rich(
                  TextSpan(
                    children: [
                      TextSpan(
                        text: left.name,
                        style: DeckText.mono(context, color: tone.fgMuted),
                      ),
                      TextSpan(text: ' · ${left.overQuota ? words('import.overQuota') : left.why}'),
                    ],
                  ),
                  style: DeckText.sans(context, size: DeckRem.textXs, color: tone.fgMuted),
                ),
              ),
          ],
        ],
      ),
    );
  }
}

/// What went wrong, as the page's `.failure`: a bad tint, a bar at its left.
Widget failure(BuildContext context, String said) {
  final tone = context.tone;
  return Container(
    key: const ValueKey('add-failure'),
    padding: EdgeInsets.symmetric(vertical: context.rem(DeckRem.space2), horizontal: context.rem(DeckRem.space3)),
    decoration: BoxDecoration(
      color: tone.badSoft,
      borderRadius: BorderRadius.circular(context.rem(DeckRem.radiusKey)),
      border: Border(left: BorderSide(color: tone.badLed, width: 3)),
    ),
    child: Text(said, style: DeckText.sans(context, color: tone.bad)),
  );
}

/// A bar of how much is done, as the drop's (`drop-dialog.html`): the accent on a sunken track.
class ShareBar extends StatelessWidget {
  const ShareBar({super.key, required this.share, required this.label});
  final double share;
  final String label;

  @override
  Widget build(BuildContext context) {
    final tone = context.tone;
    final height = context.rem(.375);
    return Semantics(
      label: label,
      value: '${(share * 100).round()}%',
      child: Container(
        key: const ValueKey('add-bar'),
        height: height,
        decoration: BoxDecoration(
          color: tone.sunken,
          borderRadius: BorderRadius.circular(height),
          border: Border.all(color: tone.border, width: .5),
        ),
        clipBehavior: Clip.antiAlias,
        alignment: Alignment.centerLeft,
        child: FractionallySizedBox(
          widthFactor: share.clamp(0, 1),
          heightFactor: 1,
          child: DecoratedBox(
            decoration: BoxDecoration(color: tone.accent, borderRadius: BorderRadius.circular(height)),
          ),
        ),
      ),
    );
  }
}
