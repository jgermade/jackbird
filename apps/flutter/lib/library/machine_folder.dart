// Choosing a folder of the server's machine (P7 step 6c), as the page's `folder-dialog.html` over
// `src/lib/folders.ts`: the folder shown (its path, the way up), its folders to go into, and "Open
// this folder"; asked natively (`folders` on the server, its owners'). What the folder chosen is
// for (a tab, the library's export) is the caller's: a failure there is said in the dialog, which
// stays.

import 'package:material_ui/material_ui.dart';

import '../deck/deck.dart';
import '../src/rust/api/library.dart' as engine;
import 'form.dart';
import 'frame.dart' show words;
import 'people.dart' show failure, framedList;

/// The folders in a folder of the server's machine; its home there when none is given.
typedef MachineLister = Future<engine.MachineFolder> Function(String? path);

/// The dialog over the one in front: `chosen` is given the folder chosen, and the dialog closes
/// once it is done; cancelled, nothing.
Future<void> showMachineFolder(
  BuildContext context, {
  required MachineLister list,
  required Future<void> Function(String path) chosen,
}) {
  final deck = Deck.of(context);
  return showDialog<void>(
    context: context,
    barrierDismissible: false,
    builder: (context) => Dialog(
      backgroundColor: Colors.transparent,
      insetPadding: EdgeInsets.all(deck.root),
      child: ConstrainedBox(
        constraints: BoxConstraints(maxWidth: deck.root * 26, maxHeight: MediaQuery.sizeOf(context).height * .9),
        child: Deck(
          tone: deck.tone,
          root: deck.root,
          rows: deck.rows,
          child: MachineFolderDialog(list: list, chosen: chosen),
        ),
      ),
    ),
  );
}

class MachineFolderDialog extends StatefulWidget {
  const MachineFolderDialog({super.key, required this.list, required this.chosen});
  final MachineLister list;
  final Future<void> Function(String path) chosen;

  @override
  State<MachineFolderDialog> createState() => _MachineFolderDialogState();
}

class _MachineFolderDialogState extends State<MachineFolderDialog> {
  engine.MachineFolder? here;
  bool busy = false;
  String problem = '';

  @override
  void initState() {
    super.initState();
    enter(null);
  }

  /// A folder's folders shown; on failure, why, staying where it was.
  Future<void> enter(String? path) async {
    setState(() {
      busy = true;
      problem = '';
    });
    try {
      final found = await widget.list(path);
      if (mounted) setState(() => here = found);
    } catch (error) {
      if (mounted) setState(() => problem = '$error');
    } finally {
      if (mounted) setState(() => busy = false);
    }
  }

  Future<void> open() async {
    final path = here?.path;
    if (path == null) return;
    setState(() {
      busy = true;
      problem = '';
    });
    try {
      await widget.chosen(path);
      if (mounted) Navigator.of(context).pop();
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
    final tone = context.tone;
    final shown = here;
    final folders = shown?.folders ?? const <engine.ServerFolder>[];
    void cancel() => Navigator.of(context).pop();
    return DialogFrame(
      key: const ValueKey('machine-folder-dialog'),
      eyebrow: words('folders.eyebrow'),
      title: words('folders.title'),
      onClose: cancel,
      closeLabel: words('folders.close'),
      keys: [
        wordKey(context, 'machine-folder-cancel', words('editor.cancel'), variant: KeyVariant.ghost, onPressed: cancel),
        wordKey(
          context,
          'machine-folder-open',
          words('folders.open'),
          variant: KeyVariant.primary,
          onPressed: shown == null || busy ? null : open,
        ),
      ],
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        spacing: context.rem(DeckRem.space3),
        children: [
          // Where it is: the way up, and its path, its end shown where it does not fit.
          Row(
            spacing: context.rem(DeckRem.space2),
            children: [
              DeckKey(
                key: const ValueKey('machine-folder-up'),
                label: words('folders.up'),
                variant: KeyVariant.ghost,
                size: KeySize.sm,
                onPressed: shown?.parent == null || busy ? null : () => enter(shown!.parent),
                child: Text('↑', style: DeckText.sans(context, weight: DeckType.weightMedium)),
              ),
              Expanded(
                child: Semantics(
                  label: shown?.path ?? '',
                  child: ExcludeSemantics(
                    child: TailText(
                      shown?.path ?? '',
                      key: const ValueKey('machine-folder-path'),
                      style: DeckText.mono(context, size: DeckRem.textXs, color: tone.fgMuted),
                    ),
                  ),
                ),
              ),
            ],
          ),
          if (problem.isNotEmpty) failure(context, problem, id: 'machine-folder-problem'),
          if (shown != null && folders.isEmpty) note(context, words('folders.none')),
          if (folders.isNotEmpty)
            ConstrainedBox(
              constraints: BoxConstraints(maxHeight: context.rem(20)),
              child: SingleChildScrollView(
                child: framedList(context, [
                  for (final folder in folders)
                    Opacity(
                      opacity: busy ? .45 : 1,
                      child: Semantics(
                        button: true,
                        enabled: !busy,
                        child: GestureDetector(
                          key: ValueKey('machine-folder:${folder.path}'),
                          behavior: HitTestBehavior.opaque,
                          onTap: busy ? null : () => enter(folder.path),
                          child: ConstrainedBox(
                            constraints: BoxConstraints(minHeight: context.rem(2.5)),
                            child: Padding(
                              padding: EdgeInsets.symmetric(
                                vertical: context.rem(DeckRem.space2),
                                horizontal: context.rem(DeckRem.space3),
                              ),
                              child: Row(
                                spacing: context.rem(DeckRem.space3),
                                children: [
                                  Expanded(
                                    child: Text(
                                      folder.name,
                                      maxLines: 1,
                                      overflow: TextOverflow.ellipsis,
                                      style: DeckText.sans(context),
                                    ),
                                  ),
                                  Text('›', style: DeckText.sans(context, color: tone.fgSubtle)),
                                ],
                              ),
                            ),
                          ),
                        ),
                      ),
                    ),
                ]),
              ),
            ),
        ],
      ),
    );
  }
}

/// One line of text whose end is shown where it does not fit, "…" before it, as the page's path
/// written right to left.
class TailText extends StatelessWidget {
  const TailText(this.text, {super.key, required this.style});
  final String text;
  final TextStyle style;

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, room) => Text(
      tail(text, style, room.maxWidth, Directionality.of(context), MediaQuery.textScalerOf(context)),
      maxLines: 1,
      softWrap: false,
      style: style,
    ),
  );

  /// The most of `text`'s end that fits `width` after "…"; the whole where it fits.
  static String tail(String text, TextStyle style, double width, TextDirection direction, TextScaler scaler) {
    bool fits(String said) {
      final painter = TextPainter(
        text: TextSpan(text: said, style: style),
        textDirection: direction,
        textScaler: scaler,
        maxLines: 1,
      )..layout();
      final fit = painter.width <= width;
      painter.dispose();
      return fit;
    }

    if (!width.isFinite || fits(text)) return text;
    // The longest end that fits, found by halves.
    var (low, high) = (0, text.length);
    while (low < high) {
      final mid = (low + high + 1) ~/ 2;
      if (fits('…${text.substring(text.length - mid)}')) {
        low = mid;
      } else {
        high = mid - 1;
      }
    }
    return '…${text.substring(text.length - low)}';
  }
}
