// The library through the bridge (P2 step 8): the engine built natively (`cargo build --release
// -p rust_lib_jackbird`), a folder opened, read and its `.meta/` written. Run with the library's
// path in JACKBIRD_RUST_LIB and a folder of songs (written into) in JACKBIRD_LIBRARY_FOLDER;
// skipped without them.

import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:ui' as ui;

import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:jackbird/engine/library.dart';
import 'package:jackbird/src/rust/api/ipod.dart';
import 'package:jackbird/src/rust/api/library.dart';
import 'package:jackbird/src/rust/api/library_wire.dart';
import 'package:jackbird/src/rust/api/player.dart';
import 'package:jackbird/src/rust/frb_generated.dart';

void main() {
  final lib = Platform.environment['JACKBIRD_RUST_LIB'];
  final folder = Platform.environment['JACKBIRD_LIBRARY_FOLDER'];
  // The library is loaded once, for every test.
  Future<void>? loaded;
  Future<void> load() => loaded ??= RustLib.init(externalLibrary: ExternalLibrary.open(lib!));
  // The bridge starts the library once: one model hears it.
  LibraryModel? shared;
  LibraryModel library() => shared ??= LibraryModel()..start();
  test('a folder opened is read natively, its view models sent typed', () async {
    await load();
    final model = library();
    // Opened once the library answers (its first batch).
    await model.started;
    final id = await model.open(folder!);
    final read = Completer<void>();
    void check() {
      final root = model.active;
      if (root?.id == id && !root!.loading && model.rows.isNotEmpty && !read.isCompleted) read.complete();
    }

    model.addListener(check);
    await read.future.timeout(const Duration(seconds: 30));
    final songs = Directory(folder).listSync().whereType<File>().where((file) => !file.path.contains('/.')).length;
    expect(model.tracks[id]!.length, songs);
    expect(model.tracks[id]!.values.every((track) => track.pending != true), true);
    // Written on a thread of its own, after the reading's last patches: waited for.
    final meta = File('$folder/.meta/mp3-manager.json');
    for (var wait = 0; wait < 100 && !meta.existsSync(); wait++) {
      await Future<void>.delayed(const Duration(milliseconds: 50));
    }
    expect(meta.existsSync(), true);

    await model.send(const LibraryIntent.setView(view: LibraryView.albums));
    await Future<void>.delayed(const Duration(milliseconds: 200));
    expect(model.active?.view, LibraryView.albums);
    expect(model.rows.first.inView, LibraryView.albums, reason: 'the Albums view laid out');
  }, skip: lib == null || folder == null ? 'JACKBIRD_RUST_LIB and JACKBIRD_LIBRARY_FOLDER not set' : false);

  // P5 step 5: the account's requests asked natively, of a service at JACKBIRD_SERVICE_ADDRESS that
  // has one person and sign-in off (a fresh one): they are in at once.
  final service = Platform.environment['JACKBIRD_SERVICE_ADDRESS'];
  test('the account asks a server natively, and who is in comes typed', () async {
    await load();
    final model = library();
    final someone = Completer<void>();
    void check() {
      if (model.account?.me != null && !someone.isCompleted) someone.complete();
    }

    model.addListener(check);
    await model.startAccount(service!);
    await someone.future.timeout(const Duration(seconds: 10), onTimeout: () => fail('no one in: ${model.account}'));
    expect(model.account?.active, true);
    expect(model.account?.signin, false);
    expect(model.account?.me?.role, Role.owner);
  }, skip: lib == null || service == null ? 'JACKBIRD_RUST_LIB and JACKBIRD_SERVICE_ADDRESS not set' : false);

  // P6 step 5: the music on that server opened as a tab, its effects asked there natively (every
  // song listed at once), and a song of it played: downloaded, then played by the app's player
  // (`JACKBIRD_AUDIO=capture` where there is no sound card). The service's library needs songs
  // (uploaded before the run).
  test("a server's music opens as a tab, and a song of it plays", () async {
    await load();
    final model = library();
    if (model.account?.me == null) {
      final someone = Completer<void>();
      void check() {
        if (model.account?.me != null && !someone.isCompleted) someone.complete();
      }

      model.addListener(check);
      await model.startAccount(service!);
      await someone.future.timeout(const Duration(seconds: 10));
      model.removeListener(check);
    }
    model.home = service;
    final id = await model.openServerMusic(label: 'My music');
    final read = Completer<void>();
    void listed() {
      final root = model.roots.where((root) => root.id == id).firstOrNull;
      if (root != null && !root.loading && (model.tracks[id]?.isNotEmpty ?? false) && !read.isCompleted) {
        read.complete();
      }
    }

    model.addListener(listed);
    listed();
    await read.future.timeout(const Duration(seconds: 30), onTimeout: () => fail('not listed: ${model.notice}'));
    model.removeListener(listed);
    final root = model.roots.firstWhere((root) => root.id == id);
    expect(root.active, true);
    expect(root.caps.listed && root.caps.family, true);
    final songs = model.tracks[id]!.values.toList();
    expect(songs.every((track) => track.pending != true), true, reason: 'listed whole, none read alone');

    // The longest, so it is caught playing.
    final song = (songs.toList()..sort((a, b) => b.size.compareTo(a.size))).first;
    await model.send(
      LibraryIntent.playTracks(root: id!, tracks: [song.id], at: 0, label: '', toggle: false, shuffle: false),
    );
    PlayerStatus? now;
    for (var wait = 0; wait < 200; wait++) {
      now = playerStatus();
      if (now?.failed != null || (now?.position ?? 0) > 0) break;
      await Future<void>.delayed(const Duration(milliseconds: 50));
    }
    expect(now?.failed, isNull);
    expect(now?.key, '$id:${song.id}');
    expect(now?.position, greaterThan(0), reason: 'it sounds: $now');
    expect(now?.codec, isNotNull);
    await playerToggle();
    // Its tab closed: the tests after it find the folder in front again.
    await model.send(LibraryIntent.closeRoot(root: id, sure: true));
    for (var wait = 0; wait < 100 && model.roots.any((root) => root.id == id); wait++) {
      await Future<void>.delayed(const Duration(milliseconds: 20));
    }
  }, skip: lib == null || service == null ? 'JACKBIRD_RUST_LIB and JACKBIRD_SERVICE_ADDRESS not set' : false);

  // P7 step 2: a list exported comes to the app as a file to save (an `Export` patch).
  test('a list exported is handed to the app', () async {
    await load();
    final model = library();
    final root = model.active!.id;
    final tracks = model.tracks[root]!.keys.take(2).toList();
    final exported = Completer<(String, String)>();
    model.onExport = (name, text) => exported.complete((name, text));
    await model.send(LibraryIntent.exportList(root: root, name: 'Road', tracks: tracks));
    final (name, text) = await exported.future.timeout(const Duration(seconds: 10));
    expect(name, 'Road.m3u8');
    expect(text, startsWith('#EXTM3U'));
    for (final track in tracks) {
      expect(text, contains(track.split('/').last));
    }
  }, skip: lib == null || folder == null ? 'JACKBIRD_RUST_LIB and JACKBIRD_LIBRARY_FOLDER not set' : false);

  // P6 step 2: a cover the library holds by reference is found as a file (in the folder's
  // `.meta/covers/`); a folder whose songs have none has nothing to check.
  test("a cover by reference is its folder's file", () async {
    await load();
    final model = library();
    final root = model.active!.id;
    final refs = {
      for (final track in model.tracks[root]!.values)
        if (track.metadata.coverDataUrl case final cover? when cover.startsWith('jackbird-cover:')) cover,
    };
    if (refs.isEmpty) {
      markTestSkipped('no song of $folder has a cover');
      return;
    }
    for (final cover in refs) {
      final file = coverFile(root: root, cover: cover);
      expect(file, isNotNull, reason: cover);
      expect(file, startsWith('$folder/.meta/covers/'));
      expect(File(file!).existsSync(), true);
    }
    expect(
      coverFile(root: root, cover: 'jackbird-cover:../../etc/passwd'),
      isNull,
      reason: 'a name, not a path',
    );
    expect(
      coverFile(root: 'nowhere', cover: refs.first),
      isNull,
      reason: 'a root not open has no folder',
    );
  }, skip: lib == null || folder == null ? 'JACKBIRD_RUST_LIB and JACKBIRD_LIBRARY_FOLDER not set' : false);

  // P6 step 1: the session kept in a file once the app names it, and reopened from it.
  test('the session is kept in a file, and a kept one reopened', () async {
    await load();
    final model = library();
    final id = model.active?.id ?? await model.open(folder!);
    final data = Directory.systemTemp.createTempSync('jackbird-session-');
    final file = File('${data.path}/session.json');
    expect(await model.restore(file.path), isEmpty, reason: 'nothing kept yet');
    // The engine keeps the session once it is restored, and whenever it changes after.
    await model.send(const LibraryIntent.setView(view: LibraryView.files));
    Map<String, dynamic>? kept;
    for (var wait = 0; wait < 100 && kept == null; wait++) {
      await Future<void>.delayed(const Duration(milliseconds: 50));
      if (file.existsSync()) kept = jsonDecode(file.readAsStringSync()) as Map<String, dynamic>;
    }
    final roots = (kept?['roots'] as List?) ?? const [];
    expect(roots.map((root) => (root as Map)['path']), contains(folder), reason: '$kept');
    expect(roots.map((root) => ((root as Map)['root'] as Map)['id']), contains(id));

    // A session kept elsewhere: its folder reopened under its id and label, behind the others.
    final other = File('${data.path}/other.json')
      ..writeAsStringSync(
        jsonEncode({
          'roots': [
            {
              'root': {
                'id': 'kept-1',
                'label': 'Kept',
                'view': 'albums',
                'expandedAlbums': <String>[],
                'activeRowKey': null,
              },
              'path': folder,
            },
            {
              'root': {
                'id': 'gone-1',
                'label': 'Gone',
                'view': 'files',
                'expandedAlbums': <String>[],
                'activeRowKey': null,
              },
              'path': '${data.path}/not-there',
            },
          ],
          'activeRootId': null,
        }),
      );
    expect(await model.restore(other.path), ['kept-1'], reason: 'a folder gone is not reopened');
    await Future<void>.delayed(const Duration(milliseconds: 300));
    final reopened = model.roots.firstWhere((root) => root.id == 'kept-1');
    expect(reopened.label, 'Kept');
    expect(reopened.view, LibraryView.albums);
    data.deleteSync(recursive: true);
  }, skip: lib == null || folder == null ? 'JACKBIRD_RUST_LIB and JACKBIRD_LIBRARY_FOLDER not set' : false);

  // P7 step 3: a song's tempo measured natively, as the page measures it in a browser: one of
  // jackbird's samples (120 BPM on the page), in a folder of its own opened for it.
  test("a song's BPM is measured natively, as the page measures it", () async {
    await load();
    final model = library();
    await model.started;
    final data = Directory.systemTemp.createTempSync('jackbird-bpm');
    const name = 'The Bench at the Fountain.mp3';
    File('../../samples/$name').copySync('${data.path}/$name');
    final id = await model.open(data.path);
    expect(await model.measureBpm(id, name), '120');
    await expectLater(model.measureBpm(id, 'missing.mp3'), throwsA(anything), reason: 'no such file');
    await expectLater(model.measureBpm('nowhere', name), throwsA(anything), reason: 'a root not open');
    await model.send(LibraryIntent.closeRoot(root: id, sure: true));
    data.deleteSync(recursive: true);
  }, skip: lib == null ? 'JACKBIRD_RUST_LIB not set' : false);

  // P7 step 3: a crop's pixels written as a JPEG by the bridge, as the page's canvas writes one, and
  // read back by Flutter at their size.
  test('pixels drawn by the app are written as a JPEG natively', () async {
    await load();
    final model = library();
    // 3 × 2, every pixel a blue.
    final rgba = Uint8List.fromList([for (var i = 0; i < 6; i++) ...[0x33, 0x66, 0x99, 0xFF]]);
    final jpeg = await model.jpegOf(rgba, 3, 2);
    expect(jpeg.sublist(0, 2), [0xFF, 0xD8], reason: "a JPEG's mark");
    final codec = await ui.instantiateImageCodec(jpeg);
    final image = (await codec.getNextFrame()).image;
    expect((image.width, image.height), (3, 2));
    image.dispose();
    await expectLater(model.jpegOf(Uint8List(5), 3, 2), throwsA(anything), reason: 'too few pixels');
  }, skip: lib == null ? 'JACKBIRD_RUST_LIB not set' : false);

  // P7 step 3: an artist's picture kept by the bridge in the folder's `.meta/covers/`, given to the
  // artist (the engine sends the root's pictures back) and written into `.meta/`; taken away again.
  // Not written into the folder while `.meta/` may not be.
  test("an artist's picture is kept in the folder's .meta/ natively", () async {
    await load();
    final model = library();
    await model.started;
    final data = Directory.systemTemp.createTempSync('jackbird-artist');
    const name = 'The Bench at the Fountain.mp3';
    File('../../samples/$name').copySync('${data.path}/$name');
    final id = await model.open(data.path);
    final jpeg = await model.jpegOf(Uint8List.fromList([for (var i = 0; i < 4; i++) ...[0x99, 0x66, 0x33, 0xFF]]), 2, 2);
    final ref = await model.keepPicture(id, jpeg);
    expect(ref, startsWith('jackbird-cover:'));
    final file = coverFile(root: id, cover: ref);
    expect(file, '${data.path}/.meta/covers/${ref.substring('jackbird-cover:'.length)}');
    expect(File(file!).readAsBytesSync(), jpeg);
    Future<void> until(bool Function() done) async {
      for (var wait = 0; wait < 100 && !done(); wait++) {
        await Future<void>.delayed(const Duration(milliseconds: 50));
      }
      expect(done(), isTrue);
    }

    await model.setArtistPicture(id, 'Someone ', jpeg);
    await until(() => model.artistPicture(id, 'someone') == ref);
    final meta = File('${data.path}/.meta/mp3-manager.json');
    await until(() => meta.existsSync() && meta.readAsStringSync().contains(ref));
    await model.setArtistPicture(id, 'Someone', null);
    await until(() => model.artistPicture(id, 'Someone') == null);
    await until(() => !meta.readAsStringSync().contains(ref));
    // `.meta/` may not be written: another picture is not written into the folder.
    await libraryMayWrite(may: false);
    final other = await model.jpegOf(Uint8List.fromList([for (var i = 0; i < 4; i++) ...[0x11, 0x22, 0x33, 0xFF]]), 2, 2);
    final otherRef = await model.keepPicture(id, other).catchError((_) => '');
    expect(File('${data.path}/.meta/covers/${otherRef.replaceFirst('jackbird-cover:', '')}').existsSync(), isFalse);
    await libraryMayWrite(may: true);
    await model.send(LibraryIntent.closeRoot(root: id, sure: true));
    data.deleteSync(recursive: true);
  }, skip: lib == null ? 'JACKBIRD_RUST_LIB not set' : false);

  // P7 step 4: a song copied twice in a folder, found as exact copies by the engine while they are
  // asked for, the one kept said; worked out again when the folder is scanned again and a third
  // copy is there; not said once no longer asked for.
  test("a folder's duplicates are found natively while asked for", () async {
    await load();
    final model = library();
    await model.started;
    final data = Directory.systemTemp.createTempSync('jackbird-duplicates');
    const name = 'The Bench at the Fountain.mp3';
    for (final (to, from) in [('A/$name', name), ('B/copy.mp3', name), ('other.mp3', 'Kuroi Shin Kikan.mp3')]) {
      File('${data.path}/$to').parent.createSync();
      File('../../samples/$from').copySync('${data.path}/$to');
    }
    Future<void> until(bool Function() done) async {
      for (var wait = 0; wait < 200 && !done(); wait++) {
        await Future<void>.delayed(const Duration(milliseconds: 50));
      }
      expect(done(), isTrue);
    }

    final id = await model.open(data.path);
    await until(() => model.active?.id == id && !model.active!.loading && (model.tracks[id]?.length ?? 0) == 3);
    await model.askDuplicates(id);
    await until(() => model.duplicates?.root == id);
    // Read first, then summed by the verifier: the copies are found once their audio is.
    await until(() => model.duplicates!.unchecked == 0);
    final found = model.duplicates!;
    final copies = found.exact.single.copies;
    expect(copies.map((copy) => copy.path), ['A/$name', 'B/copy.mp3']);
    expect(copies.map((copy) => copy.id), contains(found.exact.single.chosen));
    expect(copies.first.facts, startsWith('MP3 · '));
    expect(found.probable, isEmpty);

    File('../../samples/$name').copySync('${data.path}/C.mp3');
    await model.send(LibraryIntent.rescanRoot(root: id));
    // None for a moment, while they are worked out again.
    await until(() => model.duplicates?.exact.firstOrNull?.copies.length == 3);
    await model.askDuplicates(null);
    expect(model.duplicates, isNull);
    await model.send(LibraryIntent.closeRoot(root: id, sure: true));
    data.deleteSync(recursive: true);
  }, skip: lib == null ? 'JACKBIRD_RUST_LIB not set' : false);

  // P7 step 5: songs and a folder added to a folder tab, copied in where they were, the one already
  // there left as it is, and the folder read again; then the tab closed, remembered beside the
  // session (`recent.json`) under its name, and opened again from there, no longer offered.
  test('music added to a folder is copied in; the folder closed is offered again and reopened', () async {
    await load();
    final model = library();
    await model.started;
    final data = Directory.systemTemp.createTempSync('jackbird-sources');
    Future<void> until(bool Function() done) async {
      for (var wait = 0; wait < 200 && !done(); wait++) {
        await Future<void>.delayed(const Duration(milliseconds: 50));
      }
      expect(done(), isTrue);
    }

    await model.restore('${data.path}/session.json');
    final into = Directory('${data.path}/into')..createSync();
    final from = Directory('${data.path}/from')..createSync();
    const name = 'The Bench at the Fountain.mp3';
    File('../../samples/$name').copySync('${into.path}/$name');
    File('../../samples/$name').copySync('${from.path}/$name');
    Directory('${from.path}/Album').createSync();
    File('../../samples/Kuroi Shin Kikan.mp3').copySync('${from.path}/Album/Kuroi.mp3');
    File('${from.path}/notes.txt').writeAsStringSync('not a song');
    final id = await model.open(into.path);
    await until(() => model.active?.id == id && !model.active!.loading && (model.tracks[id]?.length ?? 0) == 1);

    final told = await model.addMusic(id, [
      '${from.path}/$name',
      '${from.path}/Album',
      '${from.path}/notes.txt',
    ]).toList();
    final last = told.last;
    expect(last.done, 2, reason: 'songs only');
    expect(last.total, 2);
    expect(last.bytesDone, last.bytesTotal);
    expect(last.report?.added, 1);
    expect(last.report?.existing, 1);
    expect(last.report?.leftOut, isEmpty);
    expect(File('${into.path}/Album/Kuroi.mp3').lengthSync(), File('${from.path}/Album/Kuroi.mp3').lengthSync());
    expect(File('${into.path}/notes.txt').existsSync(), isFalse);
    // Read again: the song added is in the tab.
    await until(() => model.tracks[id]?.containsKey('Album/Kuroi.mp3') ?? false);

    final label = model.active!.label;
    await model.send(LibraryIntent.closeRoot(root: id, sure: true));
    await until(() => model.recent.any((closed) => closed.saved == into.path));
    final closed = model.recent.firstWhere((closed) => closed.saved == into.path);
    expect(closed.label, label);
    expect(model.recent.first, closed, reason: 'newest first');
    expect(File('${data.path}/recent.json').readAsStringSync(), contains(label));
    await model.reopenRecent(closed);
    await until(() => model.roots.any((root) => root.label == label));
    await until(() => model.recent.every((one) => one.saved != into.path));
    await model.send(LibraryIntent.closeRoot(root: model.roots.firstWhere((root) => root.label == label).id, sure: true));
    await until(() => model.roots.every((root) => root.label != label));
    // What the closed tab still writes beside it (its folder's .meta/, the session) can land as it
    // is deleted: tried again a moment later (CI, 2026-12-20: "Directory not empty").
    for (var tries = 0; ; tries++) {
      try {
        data.deleteSync(recursive: true);
        break;
      } on FileSystemException {
        if (tries == 20) rethrow;
        await Future<void>.delayed(const Duration(milliseconds: 100));
      }
    }
  }, skip: lib == null ? 'JACKBIRD_RUST_LIB not set' : false);

  // P7 step 7a: an iPod opened as a tab, its songs as its database lists them, their covers made
  // once among the app's; nothing written on the iPod; closed, it is not offered among the folders
  // closed lately. The fixture iPod (three songs, one cover) copied to a drive of its own.
  test("an iPod opens as a tab of its database's songs, their covers kept with the app's", () async {
    await load();
    final model = library();
    await model.started;
    final data = Directory.systemTemp.createTempSync('jackbird-ipod');
    Future<void> until(bool Function() done) async {
      for (var wait = 0; wait < 200 && !done(); wait++) {
        await Future<void>.delayed(const Duration(milliseconds: 50));
      }
      expect(done(), isTrue);
    }

    await model.restore('${data.path}/session.json');
    final drive = Directory('${data.path}/NANO');
    void copy(Directory from, Directory to) {
      to.createSync(recursive: true);
      for (final entry in from.listSync()) {
        final name = entry.uri.pathSegments.lastWhere((part) => part.isNotEmpty);
        if (entry is Directory) {
          copy(entry, Directory('${to.path}/$name'));
        } else if (entry is File) {
          entry.copySync('${to.path}/$name');
        }
      }
    }

    copy(Directory('../../fixtures/ipod/web'), drive);
    String listing() =>
        (drive.listSync(recursive: true).whereType<File>().map((file) => '${file.path} ${file.lengthSync()}').toList()
              ..sort())
            .join('\n');
    final before = listing();
    expect(ipodsHere(), isTrue, reason: 'a computer');
    final id = await openIpod(path: drive.path);
    bool covered() => model.tracks[id]?.values.any((track) => track.metadata.coverDataUrl != null) ?? false;
    await until(() => model.active?.id == id && !model.active!.loading && (model.tracks[id]?.length ?? 0) == 3);
    await until(covered);
    final root = model.active!;
    expect(root.caps.ipod && root.caps.ipodApple && root.caps.readOnly && root.caps.allTracks, isTrue);
    final tracks = model.tracks[id]!.values;
    expect(tracks.map((track) => track.metadata.title), contains('First song'));
    expect(tracks.every((track) => track.relativePath.startsWith('iPod_Control/Music/')), isTrue);
    final cover = tracks.firstWhere((track) => track.metadata.coverDataUrl != null).metadata.coverDataUrl!;
    expect(coverFile(root: id, cover: cover), startsWith('${data.path}/covers/'));
    // Opened again: its tab shown, not a second one.
    expect(await openIpod(path: drive.path), id);
    expect(model.roots.where((one) => one.id == id), hasLength(1));
    // Nothing written on the iPod.
    expect(listing(), before);

    // What its foot and its sheet show: its songs counted as the tab holds them, its drive's space,
    // and why songs cannot be sent to it yet (no SysInfoExtended).
    final shown = await ipodShown(root: id, again: false);
    expect(shown.drive, drive.path);
    expect(shown.songs, 3);
    expect(shown.albums, greaterThan(0));
    expect(shown.artists, greaterThan(0));
    expect(shown.music, tracks.fold<double>(0, (sum, track) => sum + track.size));
    expect(shown.space?.total, greaterThan(0));
    expect(shown.space!.parts.first.kind, 'music');
    expect(shown.rockbox, isNull);
    expect(shown.writing, 'ipod.sheet.needsSysinfo');
    await expectLater(ipodShown(root: 'nothing', again: false), throwsA(anything));

    // Ejected: its tab closed first; a folder that is no mount point is not let go.
    await expectLater(ejectIpod(root: id), throwsA(anything));
    await until(() => model.roots.every((one) => one.id != id));
    await Future<void>.delayed(const Duration(milliseconds: 200));
    expect(model.recent.where((closed) => closed.saved.contains('NANO')), isEmpty);
    // Not an iPod: refused.
    await expectLater(openIpod(path: data.path), throwsA(anything));
    data.deleteSync(recursive: true);
  }, skip: lib == null ? 'JACKBIRD_RUST_LIB not set' : false);

  test("an iPod's Rockbox library shows in its tab, and it opens again on the library last shown", () async {
    await load();
    final model = library();
    await model.started;
    final data = Directory.systemTemp.createTempSync('jackbird-rockbox');
    Future<void> until(bool Function() done) async {
      for (var wait = 0; wait < 200 && !done(); wait++) {
        await Future<void>.delayed(const Duration(milliseconds: 50));
      }
      expect(done(), isTrue);
    }

    await model.restore('${data.path}/session.json');
    final drive = Directory('${data.path}/NANO');
    void copy(Directory from, Directory to) {
      to.createSync(recursive: true);
      for (final entry in from.listSync()) {
        final name = entry.uri.pathSegments.lastWhere((part) => part.isNotEmpty);
        if (entry is Directory) {
          copy(entry, Directory('${to.path}/$name'));
        } else if (entry is File) {
          entry.copySync('${to.path}/$name');
        }
      }
    }

    copy(Directory('../../fixtures/ipod/web'), drive);
    Directory('${drive.path}/.rockbox').createSync();
    final music = Directory('${drive.path}/Music/Someone')..createSync(recursive: true);
    var songs = 0;
    for (final file in Directory('../../fixtures/tags').listSync().whereType<File>()) {
      if (['.mp3', '.flac', '.m4a'].any(file.path.endsWith)) {
        file.copySync('${music.path}/${file.uri.pathSegments.last}');
        songs++;
      }
    }
    bool shows(String id, {required bool rockbox}) {
      final root = model.roots.where((one) => one.id == id).firstOrNull;
      final tracks = model.tracks[id]?.values ?? const <Track>[];
      return root != null &&
          !root.loading &&
          root.caps.ipodApple == !rockbox &&
          tracks.length == (rockbox ? songs : 3) &&
          tracks.every((track) => track.relativePath.startsWith(rockbox ? 'Music/' : 'iPod_Control/Music/'));
    }

    final kept = File('${data.path}/ipod-libraries.json');
    final id = await openIpod(path: drive.path);
    await until(() => shows(id, rockbox: false));
    expect((await ipodShown(root: id, again: false)).rockbox, '', reason: 'installed, naming no version');

    // Its Rockbox library, in the same tab: the drive's music files; kept as the one shown.
    await showIpodLibrary(root: id, rockbox: true);
    await until(() => shows(id, rockbox: true));
    expect(model.roots.where((one) => one.id == id), hasLength(1));
    expect((await ipodShown(root: id, again: false)).songs, songs);
    expect(jsonDecode(kept.readAsStringSync()), {'NANO': 'rockbox'});
    await until(() => File('${drive.path}/iPod_Control/jackbird/mp3-manager.json').existsSync());

    // Closed and opened again: on its Rockbox library.
    await model.send(LibraryIntent.closeRoot(root: id, sure: true));
    await until(() => model.roots.every((one) => one.id != id));
    final again = await openIpod(path: drive.path);
    await until(() => shows(again, rockbox: true));

    // Apple's again, kept so; and Rockbox's refused once Rockbox is gone from the drive.
    await showIpodLibrary(root: again, rockbox: false);
    await until(() => shows(again, rockbox: false));
    expect(jsonDecode(kept.readAsStringSync()), {'NANO': 'apple'});
    Directory('${drive.path}/.rockbox').deleteSync();
    await expectLater(showIpodLibrary(root: again, rockbox: true), throwsA(anything));
    await model.send(LibraryIntent.closeRoot(root: again, sure: true));
    await until(() => model.roots.every((one) => one.id != again));
    data.deleteSync(recursive: true);
  }, skip: lib == null ? 'JACKBIRD_RUST_LIB not set' : false);

  // P7 step 7d: songs of a folder of this computer sent to an iPod. Its Rockbox library takes them
  // (copied where its layout says, the layout kept, its tab read again); the one it seems to have
  // already is left out unless kept. Its Apple library refuses them (the fixture lacks its
  // SysInfoExtended), and refuses to have songs taken off.
  test("songs are sent to an iPod's Rockbox library; its Apple library refuses without SysInfoExtended", () async {
    await load();
    final model = library();
    await model.started;
    final data = Directory.systemTemp.createTempSync('jackbird-send');
    Future<void> until(bool Function() done) async {
      for (var wait = 0; wait < 200 && !done(); wait++) {
        await Future<void>.delayed(const Duration(milliseconds: 50));
      }
      expect(done(), isTrue);
    }

    await model.restore('${data.path}/session.json');
    final drive = Directory('${data.path}/NANO');
    void copy(Directory from, Directory to) {
      to.createSync(recursive: true);
      for (final entry in from.listSync()) {
        final name = entry.uri.pathSegments.lastWhere((part) => part.isNotEmpty);
        if (entry is Directory) {
          copy(entry, Directory('${to.path}/$name'));
        } else if (entry is File) {
          entry.copySync('${to.path}/$name');
        }
      }
    }

    copy(Directory('../../fixtures/ipod/web'), drive);
    Directory('${drive.path}/.rockbox').createSync();
    const bench = 'The Bench at the Fountain.mp3';
    Directory('${drive.path}/Music/Someone').createSync(recursive: true);
    File('../../samples/$bench').copySync('${drive.path}/Music/Someone/$bench');
    final from = Directory('${data.path}/from')..createSync();
    File('../../samples/$bench').copySync('${from.path}/$bench');
    File('../../samples/Kuroi Shin Kikan.mp3').copySync('${from.path}/Kuroi.mp3');
    File('../../fixtures/tags/flac-full.flac').copySync('${from.path}/full.flac');

    final folderId = await model.open(from.path);
    await until(() => !model.roots.firstWhere((one) => one.id == folderId).loading);
    await until(() => (model.tracks[folderId]?.length ?? 0) == 3);
    final tracks = model.tracks[folderId]!.keys.toList()..sort();
    expect(ipodCanSendFrom(root: folderId), isTrue);
    final layout = await rockboxLayout();
    expect(layout.root, 'Music/%format%', reason: 'its default, none kept yet');

    // Its Apple library: jackbird cannot write it without its SysInfoExtended.
    final ipodId = await openIpod(path: drive.path);
    await until(() => !model.roots.firstWhere((one) => one.id == ipodId).loading);
    expect(ipodCanSendFrom(root: ipodId), isFalse, reason: "an iPod's songs are sent from no tab of it");
    await expectLater(
      ipodSendPlan(root: folderId, tracks: tracks, target: drive.path, layout: layout),
      throwsA(anything),
    );
    final appleSong = model.tracks[ipodId]!.keys.first;
    await expectLater(removeFromIpod(root: ipodId, tracks: [appleSong]), throwsA(anything));
    expect(model.tracks[ipodId], contains(appleSong), reason: 'nothing taken off');

    // Its Rockbox library shown: songs go there.
    await showIpodLibrary(root: ipodId, rockbox: true);
    await until(() {
      final root = model.roots.firstWhere((one) => one.id == ipodId);
      return !root.caps.ipodApple && !root.loading && (model.tracks[ipodId]?.length ?? 0) == 1;
    });
    final plan = await ipodSendPlan(root: folderId, tracks: tracks, target: drive.path, layout: layout);
    expect(plan.rockbox, isTrue);
    expect(plan.skipped, 0, reason: 'MP3, FLAC and M4A all go to Rockbox');
    expect(plan.songs, hasLength(3));
    final duplicate = plan.songs.singleWhere((song) => song.duplicate);
    expect(duplicate.path, bench, reason: 'its tab lists one by its title and artist');
    expect(plan.songs.every((song) => !song.refused), isTrue);
    final mp3 = plan.songs.singleWhere((song) => song.path == 'Kuroi.mp3');
    expect(mp3.place, startsWith('Music/mp3/'));
    expect(plan.songs.singleWhere((song) => song.path == 'full.flac').place, startsWith('Music/flac/'));

    // A root folder none of Rockbox's: refused, nothing sent.
    final hidden = IpodLayout(
      root: 'iPod_Control',
      pattern: layout.pattern,
      compilationRoot: layout.compilationRoot,
      compilationPattern: layout.compilationPattern,
    );
    final refused = await ipodSendPlan(root: folderId, tracks: tracks, target: drive.path, layout: hidden);
    expect(refused.songs.every((song) => song.refused), isTrue);
    await expectLater(
      sendToIpod(root: folderId, tracks: [mp3.track], target: drive.path, layout: hidden),
      throwsA(anything),
    );

    // Sent, the duplicate left out: copied where they go, the layout kept, its tab read again.
    final sending = [
      for (final song in plan.songs)
        if (!song.duplicate) song.track,
    ];
    final sent = await sendToIpod(root: folderId, tracks: sending, target: drive.path, layout: layout);
    expect(sent.count, 2);
    expect(sent.rockbox, isTrue);
    expect(File('${drive.path}/${mp3.place}').existsSync(), isTrue);
    expect(jsonDecode(File('${data.path}/rockbox-layout.json').readAsStringSync())['root'], 'Music/%format%');
    await until(() => (model.tracks[ipodId]?.length ?? 0) == 3);
    // Asked again: all three look like songs it has now.
    final again = await ipodSendPlan(root: folderId, tracks: tracks, target: drive.path, layout: layout);
    expect(again.songs.where((song) => song.duplicate), hasLength(3));

    await model.send(LibraryIntent.closeRoot(root: ipodId, sure: true));
    await model.send(LibraryIntent.closeRoot(root: folderId, sure: true));
    await until(() => model.roots.every((one) => one.id != ipodId && one.id != folderId));
    data.deleteSync(recursive: true);
  }, skip: lib == null ? 'JACKBIRD_RUST_LIB not set' : false);
}
