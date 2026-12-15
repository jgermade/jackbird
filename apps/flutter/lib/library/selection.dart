// The selection's dialog (P6 step 4), as `src/views/selection-dialog.html` draws it: one dialog with
// its tabs, Info, Edit, Rename and Delete, on the tracks a menu opened it for or the selection.
// **Info**: one track's file and tags, or the tracks' totals. **Edit**: the tags, a field the tracks
// differ in saying "(Multiple values)" with its "Override" box, the "Compilation" box. **Rename**:
// the way (tags → name, name → tags, a database → tags), the pattern and what it would do.
// **Delete**: what deleting does here, and its key. Everything shown is the engine's (`dialog`,
// `dialogForm`, `rename`, `lookup`); what is typed goes back as intents, and the keys start its
// jobs. Saved, renamed or deleted, the engine closes it.

import 'dart:convert' show base64Encode;
import 'dart:typed_data';

import 'package:desktop_drop/desktop_drop.dart';
import 'package:flutter/foundation.dart' show listEquals;
import 'package:material_ui/material_ui.dart';

import '../deck/deck.dart';
import '../engine/library.dart';
import '../src/rust/api/library.dart' as engine;
import '../src/rust/api/library_wire.dart' hide DropTarget, TextField;
import '../src/rust/api/texts.dart' as texts show soundFacts;
import 'cover.dart';
import 'form.dart';
import 'frame.dart' show counted, language, say, words;
import 'lookup.dart';
import 'picture.dart';
import 'sheet.dart' show minutes, codecOf;

/// The rename tab's patterns ready to use (src/helpers/rename.ts).
const renamePresets = [
  '%track% - %title%',
  '%artist% - %title%',
  '%track%. %artist% - %title%',
  '%disc%-%track% %title%',
];

/// A size in bytes, as people read it.
String sizeOf(double bytes) {
  const units = ['B', 'KB', 'MB', 'GB'];
  var value = bytes;
  var unit = 0;
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024;
    unit++;
  }
  return unit == 0 ? '${value.round()} ${units[0]}' : '${value.toStringAsFixed(1)} ${units[unit]}';
}

/// The editor's fields, in its grid's order: their keys, labels and examples.
const editFields = [
  ('title', 'field.title', 'Bohemian Rhapsody'),
  ('artist', 'field.artist', 'Queen'),
  ('albumArtist', 'field.albumArtist', 'Queen'),
  ('album', 'field.album', 'A Night at the Opera'),
  ('year', 'field.year', '1975'),
  ('trackNumber', 'field.track', '1/12'),
  ('discNumber', 'field.disc', '1/2'),
  ('genre', 'field.genre', 'Rock'),
  ('composer', 'field.composer', 'Freddie Mercury'),
  ('bpm', 'field.bpm', '120'),
];

/// A field of the form by its key.
String formValue(TrackMetadata form, String field) => switch (field) {
  'title' => form.title,
  'artist' => form.artist,
  'album' => form.album,
  'year' => form.year,
  'genre' => form.genre,
  'trackNumber' => form.trackNumber,
  'discNumber' => form.discNumber,
  'albumArtist' => form.albumArtist,
  'compilation' => form.compilation,
  'composer' => form.composer,
  'comment' => form.comment,
  'lyrics' => form.lyrics,
  'bpm' => form.bpm,
  _ => '',
};

/// The dialog's tracks: those a menu opened it for, else the selection, as the root holds them.
List<Track> dialogTracks(LibraryModel model) {
  final root = model.active;
  if (root == null) return const [];
  final held = model.tracks[root.id] ?? const {};
  final ids = model.dialog?.targets ?? root.selected;
  return [for (final id in ids) ?held[id]];
}

/// Shows the selection's dialog while the engine holds it open (closed by the engine, or here).
Future<void> showSelection(BuildContext context, LibraryModel model) {
  final deck = Deck.of(context);
  return showDialog<void>(
    context: context,
    barrierDismissible: false,
    builder: (context) => Dialog(
      backgroundColor: Colors.transparent,
      insetPadding: EdgeInsets.all(deck.root),
      child: ConstrainedBox(
        constraints: BoxConstraints(maxWidth: deck.root * 48, maxHeight: MediaQuery.sizeOf(context).height * .9),
        child: Deck(
          tone: deck.tone,
          root: deck.root,
          rows: deck.rows,
          child: ListenableBuilder(
            listenable: model,
            builder: (context, _) => SelectionDialog(model: model),
          ),
        ),
      ),
    ),
  );
}

class SelectionDialog extends StatefulWidget {
  const SelectionDialog({super.key, required this.model});
  final LibraryModel model;

  @override
  State<SelectionDialog> createState() => _SelectionDialogState();
}

class _SelectionDialogState extends State<SelectionDialog> {
  /// A job of this dialog running (a save, a rename, a deletion).
  bool busy = false;

  /// How many tracks' BPM could not be told, after "Calculate" (0: none).
  int bpmFailed = 0;

  /// Tracks of several albums get one cover only when asked, afresh for each selection.
  bool coverForAll = false;
  List<String> coverTracks = const [];

  LibraryModel get model => widget.model;

  Future<void> run(engine.LibraryIntent Function(BigInt id) intent) async {
    if (busy) return;
    setState(() => busy = true);
    try {
      await model.job(intent);
    } finally {
      if (mounted) setState(() => busy = false);
    }
  }

  void close() => model.send(const engine.LibraryIntent.closeDialog());

  /// The cover changed in the crop, from the one there is or a file dropped on it: into the form
  /// as a data URL, or none when removed (every track then loses it, as the web's).
  Future<void> editCover({Uint8List? dropped}) async {
    final form = model.dialogForm;
    if (form == null) return;
    final several = model.dialog?.varied.contains('album') ?? false;
    if (several && !coverForAll) return;
    final current = form.coverDataUrl;
    final from = dropped ?? await coverBytes(model.active?.id, current);
    if (!mounted) return;
    final chosen = await showPicture(
      context,
      PictureAsk(
        eyebrow: words('cover.dialogEyebrow'),
        title: words('cover.dialogEyebrow'),
        round: false,
        removable: current != null && current.isNotEmpty,
        max: 1000,
      ),
      from: from,
      jpeg: model.jpegOf,
    );
    if (chosen == null) return;
    final jpeg = chosen.jpeg;
    await model.send(
      engine.LibraryIntent.setCover(cover: jpeg == null ? null : 'data:image/jpeg;base64,${base64Encode(jpeg)}'),
    );
  }

  /// "Calculate": the dialog's tracks' BPM worked out natively, one at a time.
  Future<void> calculateBpm(List<Track> tracks) async {
    final root = model.active?.id;
    if (root == null) return;
    setState(() => bpmFailed = 0);
    final failed = await model.calculateBpm(root, tracks);
    if (mounted) setState(() => bpmFailed = failed);
  }

  @override
  Widget build(BuildContext context) {
    final dialog = model.dialog;
    final tracks = dialogTracks(model);
    final tab = dialog?.tab ?? DialogTab.edit;
    final single = tracks.length == 1 ? tracks.first : null;
    final ids = [for (final track in tracks) track.id];
    if (!listEquals(ids, coverTracks)) {
      coverTracks = ids;
      coverForAll = false;
    }
    final title = single != null
        ? (single.metadata.title.isEmpty ? single.name : single.metadata.title)
        : counted('selection.count', tracks.length);
    final tabs = Padding(
      padding: EdgeInsets.fromLTRB(
        context.rem(DeckRem.space4),
        0,
        context.rem(DeckRem.space4),
        context.rem(DeckRem.space2),
      ),
      child: DeckChoice<DialogTab>(
        id: 'tab',
        value: tab,
        options: [
          (DialogTab.info, words('selection.tab.info')),
          (DialogTab.edit, words('actions.edit')),
          (DialogTab.rename, words('selection.tab.rename')),
          (DialogTab.danger, words('selection.tab.danger')),
        ],
        onChanged: (tab) => model.send(engine.LibraryIntent.dialogTab(tab: tab)),
      ),
    );
    final writing = model.writing;
    final bpm = model.bpmJob;
    // The file being written, else the one whose BPM is being worked out (as the web's foot).
    final status = writing.total > 1
        ? words('editor.progress', {'at': '${writing.at}', 'total': '${writing.total}', 'name': writing.name})
        : writing.total == 1
        ? writing.name
        : bpm.total > 0
        ? words('bpm.working', {'at': '${bpm.at}', 'total': '${bpm.total}', 'name': bpm.name})
        : '';
    final error = model.notice.error;
    final failure = error != null
        ? note(context, say(error), bad: true, id: 'dialog-error')
        : bpmFailed > 0
        ? note(context, counted('bpm.failed', bpmFailed), bad: true, id: 'bpm-failed')
        : null;
    final cancel = wordKey(
      context,
      'dialog-cancel',
      words('editor.cancel'),
      variant: KeyVariant.ghost,
      onPressed: busy ? null : close,
    );
    final (Widget body, List<Widget> keys) = tracks.isEmpty
        ? (note(context, words('selection.none')), [cancel])
        : switch (tab) {
            DialogTab.info => (
              InfoTab(tracks: tracks),
              [wordKey(context, 'dialog-done', words('selection.close'), variant: KeyVariant.ghost, onPressed: close)],
            ),
            DialogTab.edit => (
              EditTab(
                model: model,
                single: single,
                count: tracks.length,
                failure: failure,
                onCalculateBpm: busy ? null : () => calculateBpm(tracks),
                coverForAll: coverForAll,
                onCoverForAll: (on) => setState(() => coverForAll = on),
                onEditCover: busy ? null : (dropped) => editCover(dropped: dropped),
              ),
              [
                ?scopeOf(context, dialog),
                cancel,
                wordKey(
                  context,
                  'dialog-save',
                  busy ? words('editor.saving') : words('editor.save'),
                  variant: KeyVariant.primary,
                  onPressed: busy ? null : () => run((id) => engine.LibraryIntent.saveDialog(job: id)),
                ),
              ],
            ),
            DialogTab.rename => renameTab(context, tracks, failure, cancel),
            DialogTab.danger => (
              DangerTab(way: dialog?.way ?? DeleteWay.list, count: tracks.length, failure: failure),
              [
                cancel,
                wordKey(
                  context,
                  'dialog-delete',
                  busy ? words('danger.deleting') : counted(dangerTexts(dialog?.way).$3, tracks.length),
                  danger: true,
                  onPressed: busy ? null : () => run((id) => engine.LibraryIntent.deleteTracks(job: id)),
                ),
              ],
            ),
          };
    return DialogFrame(
      key: const ValueKey('selection-dialog'),
      eyebrow: words('selection.eyebrow'),
      title: title,
      tabs: tabs,
      status: status,
      onClose: busy ? null : close,
      closeLabel: words('selection.close'),
      keys: keys,
      child: body,
    );
  }

  (Widget, List<Widget>) renameTab(BuildContext context, List<Track> tracks, Widget? failure, Widget cancel) {
    final rename = model.rename;
    final direction = model.renameDirection;
    final reading = model.active?.loading ?? false;
    final body = RenameTab(model: model, direction: direction, failure: failure, reading: reading);
    final Widget run = switch (direction) {
      Direction.lookup => wordKey(
        context,
        'dialog-rename',
        busy ? words('editor.saving') : counted('rename.read', model.lookup?.count ?? 0),
        variant: KeyVariant.primary,
        onPressed: busy || reading || model.lookup?.busy != null || (model.lookup?.count ?? 0) == 0
            ? null
            : () async {
                setState(() => busy = true);
                final end = await model.job((id) => engine.LibraryIntent.applyLookup(job: id));
                if (mounted) setState(() => busy = false);
                // Written: the tab turns to "Tags → name", the new names shown.
                if (end.ok) model.setRenameDirection(Direction.toName);
              },
      ),
      Direction.fromName => wordKey(
        context,
        'dialog-rename',
        busy ? words('editor.saving') : counted('rename.read', rename?.readCount ?? 0),
        variant: KeyVariant.primary,
        onPressed: busy || reading || (rename?.readCount ?? 0) == 0
            ? null
            : () => runAndClose((id) => engine.LibraryIntent.readNames(job: id)),
      ),
      Direction.toName => wordKey(
        context,
        'dialog-rename',
        busy ? words('rename.renaming') : counted('rename.run', rename?.count ?? 0),
        variant: KeyVariant.primary,
        onPressed: busy || reading || !(rename?.runnable ?? false)
            ? null
            : () => runAndClose((id) => engine.LibraryIntent.renameTracks(job: id)),
      ),
    };
    return (body, [cancel, run]);
  }

  /// Whose tags a save changes, in the family library (the web's foot): for an editor, one's own
  /// version or everyone's; anyone else, and in someone's music shared with one, saves their own.
  /// Nothing elsewhere: a folder's file is everyone's.
  Widget? scopeOf(BuildContext context, engine.LibraryPatch_Dialog? dialog) {
    final caps = model.active?.caps;
    if (caps == null || !caps.family) return null;
    if (caps.shared || !canEdit(model)) {
      return Padding(
        padding: EdgeInsets.only(top: context.rem(DeckRem.space1)),
        child: Text(
          words('editor.forMeOnly'),
          key: const ValueKey('scope-note'),
          style: DeckText.sans(context, size: DeckRem.textSm, color: context.tone.fgMuted),
        ),
      );
    }
    return DeckChoice<Scope>(
      id: 'scope',
      value: dialog?.scope ?? Scope.family,
      options: [(Scope.family, words('editor.forEveryone')), (Scope.mine, words('editor.forMe'))],
      onChanged: (scope) => model.send(engine.LibraryIntent.setScope(scope: scope)),
    );
  }

  /// A job that closes the dialog when it all went (the rename tab's).
  Future<void> runAndClose(engine.LibraryIntent Function(BigInt id) intent) async {
    if (busy) return;
    setState(() => busy = true);
    try {
      final end = await model.job(intent);
      if (end.ok) close();
    } finally {
      if (mounted) setState(() => busy = false);
    }
  }
}

/// Whether the person may do what an editor may (the engine's `can`): always, with no server
/// behind the app; else as their role there says.
bool canEdit(LibraryModel model) {
  final account = model.account;
  if (account == null || !account.active) return true;
  final role = account.me?.role;
  return role != null && role.index >= Role.editor.index;
}

/// What the Delete tab says, by the way its root deletes: its title, its text and its key.
(String, String, String) dangerTexts(DeleteWay? way) => switch (way) {
  DeleteWay.trash => ('danger.trashTitle', 'danger.trashBody', 'danger.trash'),
  DeleteWay.quarantine => ('danger.quarantineTitle', 'danger.quarantineBody', 'danger.quarantine'),
  _ => ('danger.title', 'danger.body', 'danger.remove'),
};

/// Info: one track's file and tags, or the tracks' totals and each one.
class InfoTab extends StatelessWidget {
  const InfoTab({super.key, required this.tracks});
  final List<Track> tracks;

  @override
  Widget build(BuildContext context) {
    final tone = context.tone;
    Widget fact(String label, String value, {bool mono = false}) => Padding(
      padding: EdgeInsets.symmetric(vertical: context.rem(DeckRem.space1)),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          SizedBox(
            width: context.rem(10),
            child: Text(label, style: DeckText.sans(context, color: tone.fgMuted)),
          ),
          Expanded(
            child: SelectableText(
              value,
              style: mono ? DeckText.mono(context, size: DeckRem.textSm, color: tone.fg) : DeckText.sans(context),
            ),
          ),
        ],
      ),
    );
    if (tracks.length == 1) {
      final track = tracks.first;
      final tags = track.metadata;
      final audio = track.audio;
      return Column(
        key: const ValueKey('info-one'),
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          fact(words('field.title'), tags.title.isEmpty ? words('common.none') : tags.title),
          fact(words('field.artist'), tags.artist.isEmpty ? words('album.unknownArtist') : tags.artist),
          fact(words('field.album'), tags.album.isEmpty ? words('common.none') : tags.album),
          if (tags.year.isNotEmpty) fact(words('field.year'), tags.year),
          if (tags.genre.isNotEmpty) fact(words('field.genre'), tags.genre),
          if (tags.trackNumber.isNotEmpty) fact(words('field.track'), tags.trackNumber),
          fact(words('info.fileName'), track.name, mono: true),
          fact(words('info.relativePath'), track.relativePath, mono: true),
          fact(words('info.format'), codecOf(track)),
          if (audio?.durationMs case final length? when length > 0) fact(words('info.duration'), minutes(length)),
          // How it sounds, once classified (the engine's `sound_facts`, as the page's).
          if (track.classification case final found?)
            for (final one in texts.soundFacts(classification: found, language: language())) fact(one.label, one.text),
          fact(words('editor.size'), sizeOf(track.size)),
          if (track.fullChecksum case final sum?) fact(words('info.fullChecksum'), sum, mono: true),
          if (track.audioChecksum case final sum?) fact(words('info.audioChecksum'), sum, mono: true),
        ],
      );
    }
    final total = tracks.fold<double>(0, (sum, track) => sum + track.size);
    return Column(
      key: const ValueKey('info-many'),
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        fact(words('info.totalFiles'), '${tracks.length}'),
        fact(words('info.totalSize'), sizeOf(total)),
        SizedBox(height: context.rem(DeckRem.space2)),
        for (final track in tracks)
          Padding(
            padding: EdgeInsets.symmetric(vertical: context.rem(DeckRem.space1)),
            child: Text(
              '${track.metadata.title.isEmpty ? track.name : track.metadata.title} · ${track.relativePath}',
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
              style: DeckText.sans(context),
            ),
          ),
      ],
    );
  }
}

/// Edit: the tags of the form, as the engine holds it.
class EditTab extends StatelessWidget {
  const EditTab({
    super.key,
    required this.model,
    required this.single,
    required this.count,
    this.failure,
    this.onCalculateBpm,
    this.coverForAll = false,
    this.onCoverForAll,
    this.onEditCover,
  });
  final LibraryModel model;
  final Track? single;
  final int count;
  final Widget? failure;

  /// "Calculate" in the BPM field (none while a save runs).
  final VoidCallback? onCalculateBpm;

  /// Tracks of several albums given one cover (asked for); the box that asks it.
  final bool coverForAll;
  final ValueChanged<bool>? onCoverForAll;

  /// The cover to be changed (with a file dropped on it, or none); none while a save runs.
  final void Function(Uint8List? dropped)? onEditCover;

  @override
  Widget build(BuildContext context) {
    final form = model.dialogForm;
    final dialog = model.dialog;
    if (form == null || dialog == null) return const SizedBox.shrink();
    final varied = dialog.varied.toSet();
    bool confirmed(String field) => formValue(form, field).isNotEmpty || dialog.confirmed.contains(field);
    void edit(String field, String value) => model.send(engine.LibraryIntent.editField(field: field, value: value));
    final compilationOn = form.compilation.trim() == '1';
    final compilationMixed =
        varied.contains('compilation') && !compilationOn && !dialog.confirmed.contains('compilation');
    final bpms = dialog.bpms;
    String placeholder(String field, String example) => field == 'bpm' && bpms.isNotEmpty
        ? words('bpm.each')
        : varied.contains(field)
        ? words('editor.multipleValues')
        : ['year', 'trackNumber', 'discNumber', 'genre', 'composer', 'bpm'].contains(field)
        ? example
        : words('editor.example', {'value': example});
    Widget? end(String field) {
      final override = varied.contains(field)
          ? DeckCheck(
              key: ValueKey('override:$field'),
              label: words('editor.override'),
              tooltip: words('editor.overrideTitle'),
              on: confirmed(field),
              onChanged: (on) => model.send(engine.LibraryIntent.confirmField(field: field, on_: on)),
            )
          : null;
      final compilation = field == 'albumArtist'
          ? DeckCheck(
              key: const ValueKey('compilation'),
              label: words('field.compilation'),
              tooltip: words('field.compilationTitle'),
              on: compilationOn,
              mixed: compilationMixed,
              onChanged: (on) => model.send(engine.LibraryIntent.setCompilation(on_: on)),
            )
          : null;
      // "Calculate" works the BPM out from the audio; "Stop" while it does.
      final working = model.bpmJob.total > 0;
      final calculate = field == 'bpm'
          ? DeckKey(
              key: const ValueKey('bpm-calculate'),
              label: working ? words('bpm.stop') : words('bpm.calculateTitle'),
              size: KeySize.sm,
              variant: KeyVariant.ghost,
              onPressed: working ? model.stopBpm : onCalculateBpm,
              child: Text(
                working ? words('bpm.stop') : words('bpm.calculate'),
                style: DeckText.sans(context, weight: DeckType.weightMedium),
              ),
            )
          : null;
      final parts = [?compilation, ?override, ?calculate];
      if (parts.isEmpty) return null;
      return Row(mainAxisSize: MainAxisSize.min, spacing: context.rem(DeckRem.space2), children: parts);
    }

    final wide = MediaQuery.sizeOf(context).width > 720;
    Widget field(String key, String label, String example) => DeckField(
      id: key,
      label: words(label),
      value: formValue(form, key),
      placeholder: placeholder(key, example),
      numeric: ['year', 'trackNumber', 'discNumber', 'bpm'].contains(key),
      end: end(key),
      onChanged: (value) => edit(key, value),
    );
    Widget long(String key, String label, int lines) => Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        DeckField(
          id: key,
          label: words(label),
          value: formValue(form, key),
          lines: lines,
          placeholder: varied.contains(key) ? words('editor.multipleValues') : '',
          onChanged: (value) => edit(key, value),
        ),
        if (varied.contains(key))
          Padding(
            padding: EdgeInsets.only(top: context.rem(DeckRem.space1)),
            child: DeckCheck(
              key: ValueKey('override:$key'),
              label: words('editor.override'),
              on: confirmed(key),
              onChanged: (on) => model.send(engine.LibraryIntent.confirmField(field: key, on_: on)),
            ),
          ),
      ],
    );
    final subtitle = single != null
        ? (form.artist.isEmpty ? words('album.unknownArtist') : form.artist)
        : varied.contains('artist')
        ? words('editor.variousArtists')
        : (form.artist.isEmpty ? words('editor.sharedArtist') : form.artist);
    final title = single != null ? (form.title.isEmpty ? single!.name : form.title) : counted('selection.count', count);
    final gap = context.rem(DeckRem.space3);
    // Tracks of several albums: the cover is left alone unless asked to give them all one.
    final severalAlbums = varied.contains('album');
    final coverOn = (!severalAlbums || coverForAll) && onEditCover != null;
    return Column(
      key: const ValueKey('edit-tab'),
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        // The cover beside the title, as the web's hero.
        Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            SizedBox(
              width: context.rem(9),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  CoverSleeve(
                    root: model.active?.id,
                    cover: form.coverDataUrl,
                    enabled: coverOn,
                    onEdit: (dropped) => onEditCover?.call(dropped),
                  ),
                  if (severalAlbums) ...[
                    SizedBox(height: context.rem(DeckRem.space2)),
                    DeckCheck(
                      key: const ValueKey('cover-all'),
                      label: words('cover.forAll'),
                      on: coverForAll,
                      onChanged: onCoverForAll,
                    ),
                  ],
                ],
              ),
            ),
            SizedBox(width: context.rem(DeckRem.space5)),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                spacing: context.rem(DeckRem.space2),
                children: [
                  Text(
                    title,
                    style: DeckText.label(
                      context,
                      size: DeckRem.textXl,
                      weight: 700,
                      stretch: DeckType.stretchHeading,
                      tracking: 0,
                      color: context.tone.fg,
                    ),
                  ),
                  Text(
                    subtitle,
                    style: DeckText.sans(context, size: DeckRem.textLg, color: context.tone.fgMuted),
                  ),
                  if (form.album.isNotEmpty || form.year.isNotEmpty)
                    Wrap(
                      spacing: context.rem(DeckRem.space2),
                      runSpacing: context.rem(DeckRem.space2),
                      children: [
                        for (final tag in [form.album, form.year])
                          if (tag.isNotEmpty)
                            DeckBox(
                              key: ValueKey('tag-chip-$tag'),
                              color: context.tone.sunken,
                              radius: BorderRadius.circular(DeckPx.radiusFull),
                              padding: EdgeInsets.symmetric(horizontal: context.rem(DeckRem.space2), vertical: 1),
                              child: Text(tag, style: DeckText.mono(context, color: context.tone.fgMuted)),
                            ),
                      ],
                    ),
                ],
              ),
            ),
          ],
        ),
        // The web's editor: its parts space-5 apart.
        SizedBox(height: context.rem(DeckRem.space5)),
        if (failure != null) ...[failure!, SizedBox(height: context.rem(DeckRem.space5))],
        DeckText.legend(context, words('editor.metadata')),
        SizedBox(height: context.rem(DeckRem.space2)),
        // Two columns on a computer, the title across both; one on a phone.
        if (wide) ...[
          field(editFields[0].$1, editFields[0].$2, editFields[0].$3),
          for (var at = 1; at < editFields.length; at += 2) ...[
            SizedBox(height: gap),
            Row(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Expanded(child: field(editFields[at].$1, editFields[at].$2, editFields[at].$3)),
                SizedBox(width: gap),
                Expanded(
                  child: at + 1 < editFields.length
                      ? field(editFields[at + 1].$1, editFields[at + 1].$2, editFields[at + 1].$3)
                      : const SizedBox.shrink(),
                ),
              ],
            ),
          ],
        ] else
          for (final (key, label, example) in editFields) ...[field(key, label, example), SizedBox(height: gap)],
        SizedBox(height: gap),
        long('comment', 'field.comment', 3),
        SizedBox(height: gap),
        long('lyrics', 'field.lyrics', 6),
      ],
    );
  }
}

/// Rename: which way, and what the pattern would do (or the lookup).
class RenameTab extends StatelessWidget {
  const RenameTab({super.key, required this.model, required this.direction, required this.reading, this.failure});
  final LibraryModel model;
  final Direction direction;
  final bool reading;
  final Widget? failure;

  @override
  Widget build(BuildContext context) {
    final tone = context.tone;
    final rename = model.rename;
    final gap = context.rem(DeckRem.space3);
    final ways = DeckChoice<Direction>(
      id: 'direction',
      value: direction,
      options: [
        (Direction.toName, words('rename.toName')),
        (Direction.fromName, words('rename.fromName')),
        (Direction.lookup, words('rename.lookup')),
      ],
      onChanged: model.setRenameDirection,
    );
    if (direction == Direction.lookup) {
      return Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          ways,
          SizedBox(height: gap),
          ?failure,
          LookupPanel(model: model),
        ],
      );
    }
    final presets = DeckChoice<String>(
      id: 'preset',
      value: renamePresets.contains(model.renamePattern) ? model.renamePattern : '',
      options: [for (final preset in renamePresets) (preset, preset)],
      onChanged: model.setRenamePattern,
    );
    Widget flag(String text) => Text(text, style: DeckText.label(context, color: tone.warn));
    final rows = direction == Direction.fromName
        ? [
            for (final read in rename?.reads ?? const <engine.LibraryRead>[])
              _PreviewRow(
                key: ValueKey('read:${read.trackId}'),
                from: read.from,
                to: [for (final MapEntry(:key, :value) in read.tags.entries) '${words(fieldLabel(key))}: $value']
                    .join(' · '),
                flag: switch (read.status) {
                  ReadStatus.same => flag(words('rename.same')),
                  ReadStatus.nomatch => flag(words('rename.nomatch')),
                  _ => null,
                },
                muted: read.status != ReadStatus.ok,
              ),
          ]
        : [
            for (final plan in rename?.plans ?? const <RenamePlan>[])
              _PreviewRow(
                key: ValueKey('plan:${plan.trackId}'),
                from: plan.shownFrom,
                to: plan.shown.isEmpty ? '—' : plan.shown,
                flag: switch (plan.status) {
                  RenameStatus.same => flag(words('rename.same')),
                  RenameStatus.clash => flag(words('rename.clash')),
                  RenameStatus.empty => flag(words('rename.empty')),
                  _ => null,
                },
                muted: plan.status != RenameStatus.ok,
              ),
          ];
    return Column(
      key: const ValueKey('rename-tab'),
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        ways,
        SizedBox(height: gap),
        DeckField(
          id: 'rename-pattern',
          label: words('rename.pattern'),
          value: model.renamePattern,
          onChanged: model.setRenamePattern,
        ),
        SizedBox(height: context.rem(DeckRem.space2)),
        DeckText.legend(context, words('rename.presets')),
        SizedBox(height: context.rem(DeckRem.space1)),
        presets,
        if (rename?.example case final example?) note(context, say(example)),
        if (reading) note(context, words('rename.loading'), bad: true),
        ?failure,
        SizedBox(height: gap),
        ...rows,
      ],
    );
  }
}

/// A field's label by its tag (a name's pattern reads them).
String fieldLabel(String tag) => switch (tag) {
  'trackNumber' => 'field.track',
  'discNumber' => 'field.disc',
  final other => 'field.$other',
};

class _PreviewRow extends StatelessWidget {
  const _PreviewRow({super.key, required this.from, required this.to, this.flag, this.muted = false});
  final String from;
  final String to;
  final Widget? flag;
  final bool muted;

  @override
  Widget build(BuildContext context) {
    final tone = context.tone;
    return Padding(
      padding: EdgeInsets.symmetric(vertical: context.rem(DeckRem.space1)),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Expanded(
            child: Text(
              from,
              style: DeckText.mono(context, size: DeckRem.textSm, color: tone.fgMuted),
            ),
          ),
          SizedBox(width: context.rem(DeckRem.space2)),
          Expanded(
            child: Text(
              to,
              style: DeckText.mono(context, size: DeckRem.textSm, color: muted ? tone.fgSubtle : tone.fg),
            ),
          ),
          ?flag,
        ],
      ),
    );
  }
}

/// Delete: what deleting does here.
class DangerTab extends StatelessWidget {
  const DangerTab({super.key, required this.way, required this.count, this.failure});
  final DeleteWay way;
  final int count;
  final Widget? failure;

  @override
  Widget build(BuildContext context) {
    final (title, body, _) = dangerTexts(way);
    return Column(
      key: const ValueKey('danger-tab'),
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Text(
          words(title),
          style: DeckText.sans(context, size: DeckRem.textLg, weight: DeckType.weightBold, color: context.tone.bad),
        ),
        SizedBox(height: context.rem(DeckRem.space2)),
        Text(counted(body, count), style: DeckText.sans(context, height: DeckType.leading)),
        ?failure,
      ],
    );
  }
}

/// The cover being edited (the web's `cover-drop`): the picture, or the empty sleeve; a tap asks
/// for it to be changed, and so does a picture dropped on it on a computer (with that file). A
/// pencil on its corner says it can be; dimmed, with none, while it cannot (tracks of several
/// albums, until asked).
class CoverSleeve extends StatefulWidget {
  const CoverSleeve({super.key, required this.root, required this.cover, required this.enabled, required this.onEdit});
  final String? root;
  final String? cover;
  final bool enabled;
  final void Function(Uint8List? dropped) onEdit;

  @override
  State<CoverSleeve> createState() => _CoverSleeveState();
}

class _CoverSleeveState extends State<CoverSleeve> {
  bool over = false;

  @override
  Widget build(BuildContext context) {
    final tone = context.tone;
    final found = coverImage(widget.root, widget.cover);
    final radius = BorderRadius.circular(context.rem(DeckRem.radiusKey));
    final side = context.rem(9);
    final sleeve = Semantics(
      button: true,
      enabled: widget.enabled,
      label: words('cover.edit'),
      child: GestureDetector(
        key: const ValueKey('cover-edit'),
        onTap: widget.enabled ? () => widget.onEdit(null) : null,
        child: MouseRegion(
          cursor: widget.enabled ? SystemMouseCursors.click : MouseCursor.defer,
          child: Opacity(
            opacity: widget.enabled ? 1 : .55,
            child: Stack(
              clipBehavior: Clip.none,
              children: [
                DeckBox(
                  width: side,
                  height: side,
                  color: tone.displayBezel,
                  radius: radius,
                  shadows: tone.shadowMd,
                  child: ClipRRect(
                    borderRadius: radius,
                    child: Stack(
                      fit: StackFit.expand,
                      children: [
                        if (found != null)
                          Image(
                            image: ResizeImage(found, width: (side * MediaQuery.devicePixelRatioOf(context)).ceil()),
                            fit: BoxFit.cover,
                            errorBuilder: (_, _, _) => const SizedBox.shrink(),
                          )
                        else
                          // The empty sleeve's band, as the web's Stripes.
                          Positioned(
                            top: side * .3,
                            left: 0,
                            right: 0,
                            child: SizedBox(
                              height: side * .14,
                              child: Row(
                                crossAxisAlignment: CrossAxisAlignment.stretch,
                                children: [
                                  for (final colour in [tone.stripe1, tone.stripe2, tone.stripe3])
                                    Expanded(child: ColoredBox(color: colour)),
                                ],
                              ),
                            ),
                          ),
                        if (over)
                          // What a file dragged over it may do, along its foot.
                          Positioned(
                            left: 0,
                            right: 0,
                            bottom: 0,
                            child: ColoredBox(
                              color: tone.overlay,
                              child: Padding(
                                padding: EdgeInsets.all(context.rem(DeckRem.space2)),
                                child: Center(
                                  child: DeckText.legend(context, words('cover.dropHere'), color: tone.chassisHi),
                                ),
                              ),
                            ),
                          )
                        else if (widget.enabled)
                          // The pencil: a small round key on the cover's corner (a touch screen has no hover).
                          Positioned(
                            right: context.rem(DeckRem.space2),
                            bottom: context.rem(DeckRem.space2),
                            child: Opacity(
                              opacity: .9,
                              child: DeckBox(
                                width: context.rem(1.75),
                                height: context.rem(1.75),
                                gradient: LinearGradient(
                                  begin: Alignment.topCenter,
                                  end: Alignment.bottomCenter,
                                  colors: [tone.keyTop, tone.keyBottom],
                                ),
                                radius: BorderRadius.circular(DeckPx.radiusFull),
                                border: Border.all(color: tone.borderStrong, width: DeckPx.borderWidth),
                                shadows: tone.shadowMd,
                                child: Center(child: Glyph(_pencil, size: .875, color: tone.fg)),
                              ),
                            ),
                          ),
                      ],
                    ),
                  ),
                ),
                // A file dragged over it: its outline, 2px outside it.
                if (over)
                  Positioned(
                    left: -4,
                    top: -4,
                    right: -4,
                    bottom: -4,
                    child: IgnorePointer(
                      child: DecoratedBox(
                        decoration: BoxDecoration(
                          border: Border.all(color: tone.accent, width: 2),
                          borderRadius: BorderRadius.circular(context.rem(DeckRem.radiusKey) + 4),
                        ),
                      ),
                    ),
                  ),
              ],
            ),
          ),
        ),
      ),
    );
    if (!canDrop) return sleeve;
    return DropTarget(
      onDragEntered: (_) {
        if (widget.enabled) setState(() => over = true);
      },
      onDragExited: (_) => setState(() => over = false),
      onDragDone: (details) async {
        setState(() => over = false);
        if (!widget.enabled || details.files.isEmpty) return;
        widget.onEdit(await details.files.first.readAsBytes());
      },
      child: sleeve,
    );
  }
}

const _pencil =
    '<path d="M10.75 2.75l2.5 2.5-7.5 7.5-3.25.75.75-3.25z M9.25 4.25l2.5 2.5" fill="none" stroke="#000" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/>';
