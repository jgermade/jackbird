// The library through the bridge (P2 step 8): the engine built natively (`cargo build --release
// -p rust_lib_jackbird`), a folder opened, read and its `.meta/` written. Run with the library's
// path in JACKBIRD_RUST_LIB and a folder of songs (written into) in JACKBIRD_LIBRARY_FOLDER;
// skipped without them.

import 'dart:async';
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
  test(
    'a folder opened is read natively, its view models sent typed',
    () async {
      await RustLib.init(externalLibrary: ExternalLibrary.open(lib!));
      final model = LibraryModel()..start();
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
      expect(File('$folder/.meta/mp3-manager.json').existsSync(), true);

      await model.send(const LibraryIntent.setView(view: LibraryView.albums));
      await Future<void>.delayed(const Duration(milliseconds: 200));
      expect(model.active?.view, LibraryView.albums);
      expect(model.rows.first.inView, LibraryView.albums, reason: 'the Albums view laid out');
    },
    skip: lib == null || folder == null ? 'JACKBIRD_RUST_LIB and JACKBIRD_LIBRARY_FOLDER not set' : false,
  );
}
