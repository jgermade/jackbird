// The library through the bridge (P2 step 8): the engine built natively (`cargo build --release
// -p rust_lib_jackbird`), a folder opened, read and its `.meta/` written. Run with the library's
// path in JACKBIRD_RUST_LIB and a folder of songs (written into) in JACKBIRD_LIBRARY_FOLDER;
// skipped without them.

import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:jackbird/engine/library.dart';
import 'package:jackbird/src/rust/api/library.dart';
import 'package:jackbird/src/rust/api/library_wire.dart';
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
  test(
    'a folder opened is read natively, its view models sent typed',
    () async {
      await load();
      final model = library();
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
    },
    skip: lib == null || folder == null ? 'JACKBIRD_RUST_LIB and JACKBIRD_LIBRARY_FOLDER not set' : false,
  );

  // P5 step 5: the account's requests asked natively, of a service at JACKBIRD_SERVICE_ADDRESS that
  // has one person and sign-in off (a fresh one): they are in at once.
  final service = Platform.environment['JACKBIRD_SERVICE_ADDRESS'];
  test(
    'the account asks a server natively, and who is in comes typed',
    () async {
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
    },
    skip: lib == null || service == null ? 'JACKBIRD_RUST_LIB and JACKBIRD_SERVICE_ADDRESS not set' : false,
  );

  // P6 step 2: a cover the library holds by reference is found as a file (in the folder's
  // `.meta/covers/`); a folder whose songs have none has nothing to check.
  test(
    "a cover by reference is its folder's file",
    () async {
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
      expect(coverFile(root: root, cover: 'jackbird-cover:../../etc/passwd'), isNull, reason: 'a name, not a path');
      expect(coverFile(root: 'nowhere', cover: refs.first), isNull, reason: 'a root not open has no folder');
    },
    skip: lib == null || folder == null ? 'JACKBIRD_RUST_LIB and JACKBIRD_LIBRARY_FOLDER not set' : false,
  );

  // P6 step 1: the session kept in a file once the app names it, and reopened from it.
  test(
    'the session is kept in a file, and a kept one reopened',
    () async {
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
        ..writeAsStringSync(jsonEncode({
          'roots': [
            {
              'root': {'id': 'kept-1', 'label': 'Kept', 'view': 'albums', 'expandedAlbums': <String>[], 'activeRowKey': null},
              'path': folder,
            },
            {
              'root': {'id': 'gone-1', 'label': 'Gone', 'view': 'files', 'expandedAlbums': <String>[], 'activeRowKey': null},
              'path': '${data.path}/not-there',
            },
          ],
          'activeRootId': null,
        }));
      expect(await model.restore(other.path), ['kept-1'], reason: 'a folder gone is not reopened');
      await Future<void>.delayed(const Duration(milliseconds: 300));
      final reopened = model.roots.firstWhere((root) => root.id == 'kept-1');
      expect(reopened.label, 'Kept');
      expect(reopened.view, LibraryView.albums);
      data.deleteSync(recursive: true);
    },
    skip: lib == null || folder == null ? 'JACKBIRD_RUST_LIB and JACKBIRD_LIBRARY_FOLDER not set' : false,
  );
}
