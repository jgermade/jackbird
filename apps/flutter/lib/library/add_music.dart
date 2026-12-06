// "Add music" into a folder tab (P7 step 5), as the page draws it for a folder
// (`src/views/import-dialog.html`, over `src/lib/importing.ts`): the songs picked, or a folder's
// (on a computer), copied into the folder in front where they were in what was picked, a file of
// that name there left as it is; its progress, the one going and a bar; then what became of them.
// The copy is the bridge's (`add_music`); the folder is read again after. Uploads to a server's
// library, and a folder of its machine imported, come with step 6.

import 'dart:io' show Platform;

import 'package:file_selector/file_selector.dart';
import 'package:material_ui/material_ui.dart';

import '../deck/deck.dart';
import '../engine/library.dart';
import '../src/rust/api/library.dart' as engine;
import '../src/rust/api/library_wire.dart';
import 'form.dart';
import 'frame.dart' show words;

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

/// The tab "Add music" copies into: the one in front, when it is a folder that can be written (not
/// a server's music, not one only read, not an iPod); none, else, and the key is not shown.
RootView? addTarget(LibraryModel model) {
  final root = model.active;
  if (root == null || !mayEdit(model)) return null;
  final caps = root.caps;
  return caps.listed || caps.family || caps.readOnly || caps.ipod ? null : root;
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

/// The dialog, over the folder `root`; the system's dialogs pick, unless `pickFiles` and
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
    if (paths.isNotEmpty) await copy(paths);
  }

  Future<void> pickFolder() async {
    final path = widget.pickFolder != null ? await widget.pickFolder!() : await getDirectoryPath();
    if (path != null) await copy([path]);
  }

  Future<void> copy(List<String> paths) async {
    setState(() {
      busy = true;
      progress = null;
      error = '';
    });
    try {
      await for (final now in widget.model.addMusic(widget.root.id, paths)) {
        if (mounted) setState(() => progress = now);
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
      eyebrow: name,
      title: words('import.title'),
      onClose: busy ? null : () => Navigator.of(context).pop(),
      closeLabel: words('people.close'),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Text(words('import.aboutFolder', {'name': name}), style: DeckText.sans(context, color: tone.fgMuted)),
          gap,
          Wrap(
            spacing: context.rem(DeckRem.space2),
            runSpacing: context.rem(DeckRem.space2),
            children: [
              pick('add-files', words('import.filesCopy'), pickFiles),
              if (folders) pick('add-folder', words('import.folderCopy'), pickFolder),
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
                'suggested': '0',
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
                      TextSpan(text: ' · ${left.why}'),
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
