// The Deck's faces for the tests that draw (the specimen's goldens, the library's).

import 'dart:io';

import 'package:flutter/services.dart';

/// The faces pubspec.yaml declares, loaded: a test draws with a stand-in face otherwise.
Future<void> loadFaces() async {
  final faces = <String, List<String>>{};
  for (final file in Directory('fonts').listSync().whereType<File>()) {
    final name = file.uri.pathSegments.last;
    if (!name.endsWith('.ttf')) continue;
    final family = name.startsWith('ibm-plex-sans')
        ? 'IBM Plex Sans'
        : name.startsWith('ibm-plex-mono')
        ? 'IBM Plex Mono'
        : name.startsWith('archivo')
        ? 'Archivo'
        : 'Doto';
    faces.putIfAbsent(family, () => []).add(file.path);
  }
  for (final MapEntry(key: family, value: files) in faces.entries) {
    final loader = FontLoader(family);
    for (final file in files) {
      loader.addFont(
        Future.value(ByteData.sublistView(File(file).readAsBytesSync())),
      );
    }
    await loader.load();
  }
}
