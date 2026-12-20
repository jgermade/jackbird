// The library's dialogs and menus (lib/library/dialogs.dart, selection.dart, lookup.dart; P6 step 4)
// over a model fed with patches, as the bridge gives them: no engine runs, and what they send is
// heard. Their words are the catalogues', said by the built library: run with its path in
// JACKBIRD_RUST_LIB; skipped without.

import 'dart:async';
import 'dart:convert' show base64Encode;
import 'dart:io';
import 'dart:ui' as ui;

import 'package:flutter/gestures.dart' show kSecondaryButton;
import 'package:flutter/widgets.dart' show Canvas, Color, Paint, Rect, Size, ValueKey;
import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:jackbird/main.dart';
import 'package:jackbird/src/rust/api/library.dart';
import 'package:jackbird/src/rust/api/library_wire.dart';
import 'package:jackbird/src/rust/api/wire.dart' as wire;
import 'package:jackbird/src/rust/frb_generated.dart';

import 'library_fixtures.dart';

wire.Text say(String key, [Map<String, String> params = const {}]) =>
    wire.Text(key: key, params: params, texts: const {});

const metadata = TrackMetadata(
  title: 'First song',
  artist: 'Someone',
  album: 'Album A',
  year: '2001',
  genre: 'Rock',
  trackNumber: '1',
  discNumber: '1',
  albumArtist: '',
  compilation: '',
  composer: '',
  comment: '',
  lyrics: '',
  bpm: '',
);

/// The form with another artist.
TrackMetadata withArtist(String artist) => TrackMetadata(
  title: metadata.title,
  artist: artist,
  album: metadata.album,
  year: metadata.year,
  genre: metadata.genre,
  trackNumber: metadata.trackNumber,
  discNumber: metadata.discNumber,
  albumArtist: '',
  compilation: '',
  composer: '',
  comment: '',
  lyrics: '',
  bpm: '',
);

/// The form with a cover.
TrackMetadata withCover(String cover) => TrackMetadata(
  title: metadata.title,
  artist: metadata.artist,
  album: metadata.album,
  year: metadata.year,
  genre: metadata.genre,
  trackNumber: metadata.trackNumber,
  discNumber: metadata.discNumber,
  albumArtist: '',
  compilation: '',
  composer: '',
  comment: '',
  lyrics: '',
  bpm: '',
  coverDataUrl: cover,
);

LibraryPatch dialog({
  bool open = true,
  DialogTab tab = DialogTab.edit,
  List<String> varied = const [],
  DeleteWay way = DeleteWay.quarantine,
}) => LibraryPatch.dialog(
  open: open,
  tab: tab,
  confirmed: const [],
  scope: Scope.family,
  bpms: const {},
  varied: varied,
  way: way,
);

void main() {
  final lib = Platform.environment['JACKBIRD_RUST_LIB'];
  setUpAll(() async {
    if (lib != null) await RustLib.init(externalLibrary: ExternalLibrary.open(lib));
  });

  /// The frame over a root with two songs, both selected, at a computer's size.
  Future<Heard> draw(WidgetTester tester, {List<LibraryPatch> patches = const []}) async {
    final model = Heard()
      ..apply([
        LibraryPatch.roots(
          roots: [
            root('a', active: true, selected: const ['a/1.mp3', 'a/2.mp3']),
            root('b'),
          ],
        ),
        LibraryPatch.tracks(
          root: 'a',
          reset: true,
          put: [song('a/1.mp3', 'First song', 1), song('a/2.mp3', 'Second song', 1)],
          removed: const [],
        ),
        const LibraryPatch.shelf(ShelfPatch(root: 'a', rows: rows)),
        ...patches,
      ]);
    tester.view.physicalSize = const Size(1280, 800);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(JackbirdApp(model: model, onOpen: () {}));
    await tester.pump();
    return model;
  }

  /// The patches applied, and the dialogs drawn as they change.
  Future<void> give(WidgetTester tester, Heard model, List<LibraryPatch> patches) async {
    model.apply(patches);
    await tester.pumpAndSettle();
  }

  T last<T>(Heard model) => model.sent.whereType<T>().last;

  testWidgets("a row's menu: opened by a right click, its items the engine's, one chosen", (tester) async {
    final model = await draw(tester);
    final row = find.byKey(const ValueKey('row:a/1.mp3'));
    await tester.tap(row, buttons: kSecondaryButton);
    await tester.pump();
    expect((last<LibraryIntent_OpenMenu>(model).target as MenuFor_Row).key, 'a/1.mp3');
    await give(tester, model, [
      LibraryPatch.menu(
        items: [
          MenuItem(id: 'play', label: say('menu.play'), danger: false, rule: false, disabled: false),
          MenuItem(id: 'edit', label: say('menu.edit'), danger: false, rule: true, disabled: false),
          MenuItem(id: 'remove', label: say('menu.remove', {'count': '1'}), danger: true, rule: true, disabled: false),
        ],
      ),
    ]);
    expect(find.text('Play'), findsOneWidget);
    await tester.tap(find.text('Edit tags…'));
    await tester.pumpAndSettle();
    expect(last<LibraryIntent_ChooseMenu>(model).id, 'edit');
  }, skip: lib == null);

  testWidgets('the selection dialog: its form typed and overridden, saved as a job, closed by the engine', (
    tester,
  ) async {
    final model = await draw(tester);
    await give(tester, model, [
      dialog(varied: const ['title']),
      const LibraryPatch.dialogForm(metadata),
    ]);
    expect(find.byKey(const ValueKey('selection-dialog')), findsOneWidget);
    expect(find.text('2 tracks selected'), findsWidgets, reason: 'the selection, counted');
    expect(find.byKey(const ValueKey('override:title')), findsOneWidget, reason: 'a field the tracks differ in');
    expect(find.byKey(const ValueKey('override:artist')), findsNothing);
    await tester.enterText(find.byKey(const ValueKey('field:artist')), 'Another');
    final edit = last<LibraryIntent_EditField>(model);
    expect((edit.field, edit.value), ('artist', 'Another'));
    await tester.tap(find.byKey(const ValueKey('override:title')));
    expect(last<LibraryIntent_ConfirmField>(model).field, 'title');
    await tester.tap(find.byKey(const ValueKey('compilation')));
    expect(last<LibraryIntent_SetCompilation>(model).on_, isTrue);
    // What the engine sends again shows; what was typed stays until it does.
    await give(tester, model, [LibraryPatch.dialogForm(withArtist('From the engine'))]);
    expect(find.text('From the engine'), findsWidgets);
    await tester.tap(find.byKey(const ValueKey('dialog-save')));
    await tester.pump();
    final job = last<LibraryIntent_SaveDialog>(model).job;
    expect(find.text('Saving…'), findsOneWidget);
    await give(tester, model, [LibraryPatch.jobDone(job: job, ok: true, stale: false), dialog(open: false)]);
    expect(find.byKey(const ValueKey('selection-dialog')), findsNothing);
  }, skip: lib == null);

  /// "Calculate", brought into view (the edit tab is longer than the window).
  Future<void> calculate(WidgetTester tester) async {
    final key = find.byKey(const ValueKey('bpm-calculate'));
    await tester.ensureVisible(key);
    await tester.pumpAndSettle();
    await tester.tap(key);
  }

  testWidgets("the BPM worked out from the audio: each track in turn, stopped, the ones not told said", (tester) async {
    final model = await draw(tester);
    final first = Completer<String>();
    model.measure = (root, path) => path == 'a/1.mp3' ? first.future : Future.value('');
    await give(tester, model, [dialog(), const LibraryPatch.dialogForm(metadata)]);
    await calculate(tester);
    await tester.pump();
    // Several tracks: theirs afresh, each its own; the file at the foot, and "Stop" in its place.
    expect(model.sent.whereType<LibraryIntent_ClearBpms>(), hasLength(1));
    expect(find.text('BPM 1 of 2 · 1.mp3'), findsOneWidget);
    expect(find.text('Stop'), findsOneWidget);
    first.complete('128');
    await tester.pumpAndSettle();
    final found = last<LibraryIntent_BpmFound>(model);
    expect((found.track, found.bpm), ('a/1.mp3', '128'));
    expect(
      model.sent.whereType<LibraryIntent_BpmFound>(),
      hasLength(1),
      reason: 'none for a track whose beat was not told',
    );
    expect(find.text('The BPM of 1 track could not be worked out.'), findsOneWidget);
    expect(find.text('Calculate'), findsOneWidget);
    // Stopped: the track it is on is not sent, and no other is measured.
    model.sent.clear();
    final slow = Completer<String>();
    var asked = 0;
    model.measure = (root, path) {
      asked++;
      return slow.future;
    };
    await calculate(tester);
    await tester.pump();
    await calculate(tester);
    slow.complete('90');
    await tester.pumpAndSettle();
    expect(asked, 1);
    expect(model.sent.whereType<LibraryIntent_BpmFound>(), isEmpty);
    expect(find.text('Calculate'), findsOneWidget);
  }, skip: lib == null);

  /// A wait for the engine's own work (a picture decoded, drawn, read back), then the frames.
  Future<void> settle(WidgetTester tester) async {
    for (var i = 0; i < 3; i++) {
      await tester.runAsync(() => Future<void>.delayed(const Duration(milliseconds: 50)));
      await tester.pumpAndSettle();
    }
  }

  testWidgets("the cover: framed in the crop and saved as a JPEG, removed, and left alone across albums until asked", (
    tester,
  ) async {
    final model = await draw(tester);
    final written = <(int, int)>[];
    model.jpeg = (rgba, width, height) async {
      expect(rgba, hasLength(width * height * 4));
      written.add((width, height));
      return Uint8List.fromList(const [1, 2, 3]);
    };
    // A 4 × 2 picture as the cover there is.
    final png = await tester.runAsync(() async {
      final recorder = ui.PictureRecorder();
      Canvas(recorder).drawRect(const Rect.fromLTWH(0, 0, 4, 2), Paint()..color = const Color(0xFF336699));
      final image = await recorder.endRecording().toImage(4, 2);
      final data = await image.toByteData(format: ui.ImageByteFormat.png);
      image.dispose();
      return data!.buffer.asUint8List();
    });
    await give(tester, model, [
      dialog(),
      LibraryPatch.dialogForm(withCover('data:image/png;base64,${base64Encode(png!)}')),
    ]);
    expect(find.text('Album A'), findsWidgets, reason: "the album's chip beside the title");
    await tester.tap(find.byKey(const ValueKey('cover-edit')));
    await settle(tester);
    // The crop, over the edit dialog, from the cover there is.
    expect(find.byKey(const ValueKey('picture-dialog')), findsOneWidget);
    expect(find.byKey(const ValueKey('picture-stage')), findsOneWidget);
    expect(find.byKey(const ValueKey('selection-dialog')), findsOneWidget);
    await tester.tap(find.byKey(const ValueKey('picture-save')));
    await settle(tester);
    // What the frame shows of it, its shorter side square, no larger than that.
    expect(written, [(2, 2)]);
    expect(last<LibraryIntent_SetCover>(model).cover, 'data:image/jpeg;base64,AQID');
    expect(find.byKey(const ValueKey('picture-dialog')), findsNothing);
    // Removed: none for every track.
    await tester.tap(find.byKey(const ValueKey('cover-edit')));
    await settle(tester);
    await tester.tap(find.byKey(const ValueKey('picture-remove')));
    await settle(tester);
    expect(last<LibraryIntent_SetCover>(model).cover, isNull);
    // Tracks of several albums: not to be changed until asked; closed, nothing is sent.
    await give(tester, model, [
      dialog(varied: const ['album']),
      const LibraryPatch.dialogForm(metadata),
    ]);
    model.sent.clear();
    await tester.tap(find.byKey(const ValueKey('cover-edit')));
    await settle(tester);
    expect(find.byKey(const ValueKey('picture-dialog')), findsNothing);
    await tester.tap(find.byKey(const ValueKey('cover-all')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const ValueKey('cover-edit')));
    await settle(tester);
    // None there yet: where one is chosen, and nothing to remove.
    expect(find.byKey(const ValueKey('picture-choose')), findsOneWidget);
    expect(find.byKey(const ValueKey('picture-remove')), findsNothing);
    await tester.tap(find.byKey(const ValueKey('picture-cancel')));
    await settle(tester);
    expect(find.byKey(const ValueKey('picture-dialog')), findsNothing);
    expect(model.sent.whereType<LibraryIntent_SetCover>(), isEmpty);
  }, skip: lib == null);

  testWidgets("an artist's picture: Details' ⋮ while it shows them, the round crop, kept and drawn by their name", (
    tester,
  ) async {
    final model = await draw(tester);
    final kept = <(String, int)>[];
    model.jpeg = (rgba, width, height) async => Uint8List.fromList(const [1, 2, 3]);
    model.keep = (root, jpeg) async {
      kept.add((root, jpeg.length));
      return 'jackbird-cover:face.jpg';
    };
    final png = await tester.runAsync(() async {
      final recorder = ui.PictureRecorder();
      Canvas(recorder).drawRect(const Rect.fromLTWH(0, 0, 4, 4), Paint()..color = const Color(0xFF996633));
      final image = await recorder.endRecording().toImage(4, 4);
      final data = await image.toByteData(format: ui.ImageByteFormat.png);
      image.dispose();
      return data!.buffer.asUint8List();
    });
    await give(tester, model, [
      const LibraryPatch.shelf(
        ShelfPatch(
          root: 'a',
          rows: rows,
          crumbs: [
            Crumb(label: 'Artists'),
            Crumb(key: '@artist:someone', label: 'Someone'),
          ],
        ),
      ),
    ]);
    expect(find.byKey(const ValueKey('crumb-picture')), findsNothing, reason: 'none yet');
    await tester.tap(find.byKey(const ValueKey('shown-menu')));
    await tester.pump();
    expect((last<LibraryIntent_OpenMenu>(model).target as MenuFor_Shown).artist, 'Someone');
    // The engine's act: the crop, round, for them; nothing to remove yet.
    await give(tester, model, [const LibraryPatch.menuAct(MenuAct.artistPicture(artist: 'Someone'))]);
    await settle(tester);
    expect(find.byKey(const ValueKey('picture-dialog')), findsOneWidget);
    expect(find.text('Artist picture'.toUpperCase()), findsOneWidget);
    expect(find.byKey(const ValueKey('picture-remove')), findsNothing);
    await tester.tap(find.byKey(const ValueKey('picture-cancel')));
    await settle(tester);
    expect(model.sent.whereType<LibraryIntent_ArtistPicture>(), isEmpty);
    // One they have: drawn by their name; the crop starts from it, saved it is kept, then `.meta/`.
    await give(tester, model, [
      LibraryPatch.artists(root: 'a', artists: {'someone': 'data:image/png;base64,${base64Encode(png!)}'}),
    ]);
    expect(find.byKey(const ValueKey('crumb-picture')), findsOneWidget);
    await give(tester, model, [const LibraryPatch.menuAct(MenuAct.artistPicture(artist: 'Someone'))]);
    await settle(tester);
    expect(find.byKey(const ValueKey('picture-stage')), findsOneWidget);
    await tester.tap(find.byKey(const ValueKey('picture-save')));
    await settle(tester);
    expect(kept, [('a', 3)]);
    final set = last<LibraryIntent_ArtistPicture>(model);
    expect((set.root, set.artist, set.picture), ('a', 'someone', 'jackbird-cover:face.jpg'));
    expect(model.sent.last, isA<LibraryIntent_FlushMeta>());
    // Removed: none, and `.meta/` written again.
    await give(tester, model, [const LibraryPatch.menuAct(MenuAct.artistPicture(artist: 'Someone'))]);
    await settle(tester);
    await tester.tap(find.byKey(const ValueKey('picture-remove')));
    await settle(tester);
    expect(last<LibraryIntent_ArtistPicture>(model).picture, isNull);
    expect(model.sent.last, isA<LibraryIntent_FlushMeta>());
    // Not kept (the bridge could not write it): said.
    model.keep = (root, jpeg) async => throw 'no room';
    await give(tester, model, [const LibraryPatch.menuAct(MenuAct.artistPicture(artist: 'Someone'))]);
    await settle(tester);
    await tester.tap(find.byKey(const ValueKey('picture-save')));
    await settle(tester);
    expect(find.text('The picture shows, but could not be kept in the folder.'), findsOneWidget);
  }, skip: lib == null);

  testWidgets("whose tags a save changes: chosen by an editor in the family library, one's own in someone's music", (
    tester,
  ) async {
    final model = await draw(tester);
    await give(tester, model, [dialog(), const LibraryPatch.dialogForm(metadata)]);
    expect(find.byKey(const ValueKey('scope:mine')), findsNothing, reason: "a folder's file is everyone's");
    await give(tester, model, [
      LibraryPatch.roots(
        roots: [
          root('a', active: true, family: true, selected: const ['a/1.mp3', 'a/2.mp3']),
        ],
      ),
    ]);
    expect(find.text('For everyone'), findsOneWidget);
    await tester.tap(find.byKey(const ValueKey('scope:mine')));
    expect(last<LibraryIntent_SetScope>(model).scope, Scope.mine);
    await give(tester, model, [
      LibraryPatch.roots(
        roots: [
          root('a', active: true, family: true, shared: true, selected: const ['a/1.mp3', 'a/2.mp3']),
        ],
      ),
    ]);
    expect(find.byKey(const ValueKey('scope:mine')), findsNothing);
    expect(find.text('Saved for you only'), findsOneWidget);
  }, skip: lib == null);

  testWidgets('its tabs: Info, Rename by a pattern, and Delete into the quarantine', (tester) async {
    final model = await draw(tester);
    await give(tester, model, [dialog(tab: DialogTab.info), const LibraryPatch.dialogForm(metadata)]);
    expect(find.byKey(const ValueKey('info-many')), findsOneWidget);
    await tester.tap(find.byKey(const ValueKey('tab:rename')));
    expect(last<LibraryIntent_DialogTab>(model).tab, DialogTab.rename);
    await give(tester, model, [
      dialog(tab: DialogTab.rename),
      const LibraryPatch.rename(
        plans: [
          RenamePlan(
            trackId: 'a/1.mp3',
            from: 'a/1.mp3',
            to: 'a/1 - First song.mp3',
            name: '1 - First song.mp3',
            shownFrom: '1.mp3',
            shown: '1 - First song.mp3',
            status: RenameStatus.ok,
          ),
          RenamePlan(
            trackId: 'a/2.mp3',
            from: 'a/2.mp3',
            to: 'a/2.mp3',
            name: '2.mp3',
            shownFrom: '2.mp3',
            shown: '2.mp3',
            status: RenameStatus.same,
          ),
        ],
        reads: [],
        fields: [],
        runnable: true,
        count: 1,
        readCount: 0,
      ),
    ]);
    expect(find.text('1 - First song.mp3'), findsOneWidget);
    expect(find.text('Unchanged'), findsOneWidget);
    await tester.enterText(find.byKey(const ValueKey('field:rename-pattern')), '%title%');
    expect(last<LibraryIntent_RenamePattern>(model).pattern, '%title%');
    await tester.tap(find.byKey(const ValueKey('dialog-rename')));
    await tester.pump();
    final renamed = last<LibraryIntent_RenameTracks>(model).job;
    await give(tester, model, [LibraryPatch.jobDone(job: renamed, ok: true, stale: false)]);
    expect(model.sent.last, isA<LibraryIntent_CloseDialog>(), reason: 'renamed, the dialog closes');
    await give(tester, model, [dialog(tab: DialogTab.danger)]);
    expect(find.text('Delete from the folder'), findsOneWidget);
    await tester.tap(find.byKey(const ValueKey('dialog-delete')));
    await tester.pump();
    expect(model.sent.whereType<LibraryIntent_DeleteTracks>(), hasLength(1));
  }, skip: lib == null);

  testWidgets("the rename tab's lookup: the releases found, one chosen, its fields ticked", (tester) async {
    final model = await draw(tester);
    const release = Release(
      source: LookupSource.musicbrainz,
      id: 'r1',
      title: 'Album A',
      artist: 'Someone',
      year: '2001',
      country: 'GB',
      format: 'CD',
      discCount: 1,
      genre: '',
      tracks: [],
    );
    LookupView lookupOf({ChosenView? chosen}) => LookupView(
      album: 'Album A',
      artist: 'Someone',
      sources: [LookupSource.musicbrainz],
      token: false,
      errors: [],
      searched: true,
      candidates: [Candidate(release: release, fit: 90)],
      fields: [LookupField.title],
      chosen: chosen,
      cover: const LookupCover(dataUrl: '', on_: false),
      count: 2,
    );
    final lookup = lookupOf();
    model.renameDirection = Direction.lookup;
    await give(tester, model, [dialog(tab: DialogTab.rename), LibraryPatch.lookup(lookup)]);
    expect(find.text('MusicBrainz · Album A'), findsOneWidget);
    await tester.tap(find.byKey(const ValueKey('lookup-search')));
    expect(model.sent.last, isA<LibraryIntent_SearchReleases>());
    await tester.tap(find.byKey(const ValueKey('release:musicbrainz:r1')));
    expect(last<LibraryIntent_ChooseRelease>(model).id, 'r1');
    await give(tester, model, [
      LibraryPatch.lookup(
        lookupOf(
          chosen: const ChosenView(
            release: release,
            fit: 90,
            plans: [
              PlanView(
                trackId: 'a/1.mp3',
                name: '1.mp3',
                changes: [LookupChange(field: LookupField.title, from: 'First song', to: 'Song One')],
              ),
            ],
            columns: [LookupField.title],
            ids: [],
            unpaired: 1,
          ),
        ),
      ),
    ]);
    expect(find.text('Title: Song One'), findsOneWidget);
    await tester.tap(find.byKey(const ValueKey('lookup-field:title')));
    final toggled = last<LibraryIntent_ToggleLookupField>(model);
    expect((toggled.field, toggled.on_), (LookupField.title, false));
    await tester.tap(find.byKey(const ValueKey('dialog-rename')));
    await tester.pump();
    expect(model.sent.whereType<LibraryIntent_ApplyLookup>(), hasLength(1));
  }, skip: lib == null);

  testWidgets('the playlist dialog: one of the root\'s chosen, or a new one named and made', (tester) async {
    final model = await draw(tester);
    PlaylistDialogView view({bool ready = false, wire.Text? problem, bool open = true}) => PlaylistDialogView(
      open: open,
      mode: PlaylistMode.add,
      root: 'a',
      name: '',
      label: say('selection.count.other', {'count': '2'}),
      sub: false,
      choices: const [PlaylistChoice(path: 'Playlists/Road.m3u8', name: 'Road', count: 3)],
      problem: problem,
      title: say('playlist.addTitle'),
      busy: false,
      ready: ready,
    );
    await give(tester, model, [LibraryPatch.playlistDialog(view())]);
    expect(find.text('Add to playlist'), findsOneWidget);
    await tester.tap(find.byKey(const ValueKey('playlist:Playlists/Road.m3u8')));
    expect(last<LibraryIntent_AddToChosenPlaylist>(model).path, 'Playlists/Road.m3u8');
    await tester.enterText(find.byKey(const ValueKey('field:playlist-name')), 'Road');
    expect(last<LibraryIntent_PlaylistName>(model).name, 'Road');
    await give(tester, model, [LibraryPatch.playlistDialog(view(problem: say('playlist.nameTaken')))]);
    expect(find.text('There is already a playlist with that name.'), findsOneWidget);
    await give(tester, model, [LibraryPatch.playlistDialog(view(ready: true))]);
    await tester.tap(find.byKey(const ValueKey('playlist-submit')));
    expect(model.sent.whereType<LibraryIntent_SubmitPlaylist>(), hasLength(1));
    await give(tester, model, [LibraryPatch.playlistDialog(view(open: false))]);
    expect(find.byKey(const ValueKey('playlist-dialog')), findsNothing);
  }, skip: lib == null);

  testWidgets('a disc played over songs queued on purpose: asked whether it replaces them', (tester) async {
    final model = await draw(tester);
    QueueView queue({required bool asking}) => QueueView(
      queue: const PlaybackQueue(
        items: [
          QueueItem(rootId: 'a', trackId: 'a/1.mp3'),
          QueueItem(rootId: 'a', trackId: 'a/2.mp3', queued: true),
        ],
        sourceLabel: '',
      ),
      index: 0,
      repeat: Repeat.off,
      upcoming: Uint32List.fromList([1]),
      hasNext: true,
      hasPrevious: false,
      asking: asking,
      sound: const Sound(transition: Transition.gapless, crossfadeSeconds: 6),
    );
    await give(tester, model, [LibraryPatch.queue(queue(asking: true))]);
    expect(find.text('Replace the queue?'), findsOneWidget);
    await tester.tap(find.byKey(const ValueKey('replace-queue-keep')));
    expect(last<LibraryIntent_AnswerReplace>(model).choice, Replace.keep);
    await give(tester, model, [LibraryPatch.queue(queue(asking: false))]);
    expect(find.byKey(const ValueKey('replace-queue-dialog')), findsNothing);
    // Saved first: answered so, then the playlist dialog asked for, of the queue's root.
    await give(tester, model, [LibraryPatch.queue(queue(asking: true))]);
    await tester.tap(find.byKey(const ValueKey('replace-queue-save')));
    await tester.pump();
    expect(last<LibraryIntent_AnswerReplace>(model).choice, Replace.save);
    final asked = last<LibraryIntent_OpenPlaylistDialog>(model);
    expect((asked.mode, asked.root), (PlaylistMode.queue, 'a'));
    await give(tester, model, [LibraryPatch.queue(queue(asking: false))]);
    expect(find.byKey(const ValueKey('replace-queue-dialog')), findsNothing);
  }, skip: lib == null);

  testWidgets('"Copy to…": the other tabs, one that cannot take songs off; the drop\'s dialog then', (tester) async {
    final model = await draw(tester);
    await give(tester, model, [
      LibraryPatch.copy(
        CopyView(
          open: true,
          label: say('selection.count.other', {'count': '2'}),
          tabs: [
            const CopyTab(id: 'b', label: 'B', kind: TargetKind.folder),
            CopyTab(id: 'c', label: 'C', why: say('drop.readOnly')),
          ],
        ),
      ),
    ]);
    expect(find.text('Copy to which tab?'), findsOneWidget);
    expect(find.text('A folder'), findsOneWidget);
    await tester.tap(find.byKey(const ValueKey('copy-to:c')));
    expect(model.sent.whereType<LibraryIntent_CopyTo>(), isEmpty, reason: 'it cannot take songs');
    await tester.tap(find.byKey(const ValueKey('copy-to:b')));
    expect(last<LibraryIntent_CopyTo>(model).root, 'b');
    const target = DropTarget(root: 'b', kind: TargetKind.folder, label: 'B');
    DropView drop({List<DropSongView> songs = const [], int lacking = 0, DropReport? report, bool busy = false}) =>
        DropView(
          open: true,
          copied: true,
          reading: false,
          target: target,
          songs: songs,
          lacking: lacking,
          leftOut: 0,
          compilations: false,
          busy: busy,
          done: 0,
          current: '',
          bytesDone: 0,
          bytesTotal: 0,
          report: report,
        );
    final songs = [
      const DropSongView(from: '1.mp3', to: 'Someone/2001 - Album A/1 First song.mp3', missing: [], tags: metadata),
      const DropSongView(from: '2.mp3', to: 'Someone/2.mp3', missing: [TextField.album], tags: metadata),
    ];
    await give(tester, model, [
      LibraryPatch.copy(CopyView(open: false, label: say('common.none'), tabs: const [])),
      LibraryPatch.drop(drop(songs: songs, lacking: 1)),
    ]);
    expect(find.byKey(const ValueKey('copy-dialog')), findsNothing);
    expect(find.text('2 songs to copy'), findsOneWidget);
    expect(find.text('Someone/2001 - Album A/1 First song.mp3'), findsOneWidget);
    await tester.enterText(find.byKey(const ValueKey('field:drop-tag:1:album')), 'Album A');
    final tag = last<LibraryIntent_DropTag>(model);
    expect((tag.index, tag.tag, tag.value), (1, TextField.album, 'Album A'));
    await tester.enterText(find.byKey(const ValueKey('field:drop-pattern')), '%title%');
    expect(last<LibraryIntent_DropPatterns>(model).pattern, '%title%');
    await tester.tap(find.byKey(const ValueKey('drop-anyway')));
    await tester.pump();
    final landed = last<LibraryIntent_ConfirmDrop>(model).job;
    await give(tester, model, [
      LibraryPatch.drop(
        drop(
          songs: songs,
          report: const DropReport(added: 2, existing: 0, failed: [], leftOut: 0),
        ),
      ),
      LibraryPatch.jobDone(job: landed, ok: true, stale: false),
    ]);
    expect(find.text('2 songs added.'), findsOneWidget);
    await tester.tap(find.byKey(const ValueKey('drop-close')));
    expect(model.sent.last, isA<LibraryIntent_CloseDrop>());
  }, skip: lib == null);

  testWidgets(
    "the duplicates: asked for while their dialog is open, marked by hand or the extra ones, deleted or shown",
    (tester) async {
      final model = await draw(tester);
      const exact = DuplicateSet(
        key: 'audio:same',
        title: 'First song',
        artist: 'Someone',
        copies: [
          DuplicateCopy(
            id: 'a/1.mp3',
            path: 'a/1.mp3',
            facts: 'MP3 · 320 kbps · 44.1 kHz · 3:17 · 7.52 MB',
            cover: true,
          ),
          DuplicateCopy(id: 'a/2.mp3', path: 'a/2.mp3', facts: 'MP3 · 7.52 MB', cover: false),
        ],
        chosen: 'a/1.mp3',
      );
      const probable = DuplicateSet(
        key: 'song:other',
        title: 'Other',
        artist: '',
        copies: [
          DuplicateCopy(id: 'c/other.flac', path: 'c/other.flac', facts: 'FLAC · 25.10 MB', cover: false),
          DuplicateCopy(id: 'd/other.mp3', path: 'd/other.mp3', facts: 'MP3 · 4.02 MB', cover: false),
        ],
        chosen: 'c/other.flac',
      );
      const found = LibraryPatch.duplicates(
        DuplicatesView(root: 'a', exact: [exact], probable: [probable], unchecked: 1),
      );
      Future<void> press(String key) async {
        await tester.tap(find.byKey(ValueKey(key)));
        await tester.pumpAndSettle();
      }

      await press('duplicates-find');
      expect(last<LibraryIntent_Duplicates>(model).root, 'a');
      expect(find.byKey(const ValueKey('duplicates-dialog')), findsOneWidget);
      await give(tester, model, [found]);
      expect(find.text('In A'), findsOneWidget);
      expect(find.text('1 song has no audio fingerprint yet: it is left out of the exact copies.'), findsOneWidget);
      expect(find.text('EXACT COPIES · 1'), findsOneWidget);
      expect(find.text('MAYBE THE SAME SONG · 1'), findsOneWidget);
      expect(find.text('MP3 · 320 kbps · 44.1 kHz · 3:17 · 7.52 MB · cover'), findsOneWidget);
      expect(find.text('Kept'), findsOneWidget);
      expect(find.text('Best quality'), findsOneWidget);
      expect(find.text('Delete 0 marked…'), findsOneWidget);
      await press('duplicates-delete');
      expect(model.sent.whereType<LibraryIntent_PickMany>(), isEmpty, reason: 'nothing is marked');
      await press('duplicates-extra');
      expect(find.text('Delete 1 marked…'), findsOneWidget);
      await press('dup-p:d/other.mp3');
      expect(find.text('Delete 2 marked…'), findsOneWidget);
      await press('dup-p:d/other.mp3');
      expect(find.text('Delete 1 marked…'), findsOneWidget);
      final asked = model.sent.length;
      await press('duplicates-delete');
      expect(find.byKey(const ValueKey('duplicates-dialog')), findsNothing);
      final after = model.sent.sublist(asked);
      expect(after.whereType<LibraryIntent_Duplicates>().single.root, isNull, reason: 'no longer asked for');
      expect(after.whereType<LibraryIntent_ClearSelection>(), hasLength(1));
      final picked = after.whereType<LibraryIntent_PickMany>().single;
      expect(picked.tracks, ['a/2.mp3']);
      expect(picked.on_, isTrue);
      expect(after.whereType<LibraryIntent_OpenDialog>().single.tab, DialogTab.danger);
      expect(model.duplicates, isNull);

      // Opened again, nothing marked; a copy shown in the tree.
      await press('duplicates-find');
      await give(tester, model, [found]);
      expect(find.text('Delete 0 marked…'), findsOneWidget);
      await press('dup-show:a/2.mp3');
      expect(find.byKey(const ValueKey('duplicates-dialog')), findsNothing);
      final shown = last<LibraryIntent_ShowTrack>(model);
      expect((shown.root, shown.track, shown.details), ('a', 'a/2.mp3', false));

      // The folder scanned again; neither key while its tags are read.
      await press('rescan');
      expect(last<LibraryIntent_RescanRoot>(model).root, 'a');
      await give(tester, model, [
        LibraryPatch.roots(roots: [root('a', active: true, loading: true), root('b')]),
      ]);
      final sent = model.sent.length;
      await press('rescan');
      await press('duplicates-find');
      expect(model.sent.length, sent);
    },
    skip: lib == null,
  );

  testWidgets('a toast comes and goes', (tester) async {
    final model = await draw(tester);
    await give(tester, model, [LibraryPatch.toast(say('menu.play'))]);
    expect(find.byKey(const ValueKey('toast')), findsOneWidget);
    await tester.pump(const Duration(seconds: 4));
    expect(find.byKey(const ValueKey('toast')), findsNothing);
  }, skip: lib == null);
}
