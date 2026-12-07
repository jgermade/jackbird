// The phone's player through the bridge (P7 step 9c): on a computer, a library whose phone's calls
// Dart listens to before it starts plays through the phone's player, as Android's app does, so what
// the player is sent is seen here. Run with the library's path in JACKBIRD_RUST_LIB (as
// library_native_test.dart); skipped without it.

import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:jackbird/engine/library.dart';
import 'package:jackbird/src/rust/api/library.dart';
import 'package:jackbird/src/rust/api/library_wire.dart' show PreferencesChange;
import 'package:jackbird/src/rust/api/phone.dart';
import 'package:jackbird/src/rust/api/player.dart';
import 'package:jackbird/src/rust/frb_generated.dart';

/// What `found` gives once it gives something, asked every 50 ms, for up to 30 s.
Future<T> until<T>(T? Function() found) async {
  for (var wait = 0; wait < 600; wait++) {
    final got = found();
    if (got != null) return got;
    await Future<void>.delayed(const Duration(milliseconds: 50));
  }
  throw TimeoutException('never there');
}

void main() {
  final lib = Platform.environment['JACKBIRD_RUST_LIB'];
  test("a song is sent to the phone's player with its tags and its cover", () async {
    await RustLib.init(externalLibrary: ExternalLibrary.open(lib!));
    final calls = <PhoneCall>[];
    phoneCalls().listen(calls.add);
    // The bridge's call to listen reaches Rust before the library starts (it decides then which
    // player plays).
    await Future<void>.delayed(const Duration(milliseconds: 300));
    final folder = Directory.systemTemp.createTempSync('jackbird-phone-');
    addTearDown(() => folder.deleteSync(recursive: true));
    // Titled "Before", by "One", from "Album", with a JPEG cover (fixtures/tags/cases.json).
    File('../../fixtures/tags/flac-full.flac').copySync('${folder.path}/flac-full.flac');
    final model = LibraryModel()..start();
    await model.started;
    // As the app does at start (main.dart): the preferences kept, none here, the defaults.
    final data = Directory.systemTemp.createTempSync('jackbird-phone-data-');
    addTearDown(() => data.deleteSync(recursive: true));
    await model.restorePreferences(File('${data.path}/preferences.json'));
    final id = await model.open(folder.path);
    // Its tags first, its cover after: played once it has both.
    final track = await until(
      () => model.tracks[id]?.values.where((track) => track.metadata.coverDataUrl != null).firstOrNull,
    );
    await model.send(
      LibraryIntent.playTracks(root: id, tracks: [track.id], at: 0, label: '', toggle: false, shuffle: false),
    );
    final queued = await until(() => calls.whereType<PhoneCall_SetQueue>().firstOrNull);
    final song = queued.songs.single;
    expect(song.key, '$id:${track.id}');
    expect(song.url, '${folder.path}/flac-full.flac');
    expect((song.title, song.artist, song.album), ('Before', 'One', 'Album'));
    // The cover the library keeps by reference, sent whole as a data URL.
    final kept = coverFile(root: id, cover: track.metadata.coverDataUrl!);
    expect(kept, isNotNull, reason: "kept in the folder's .meta/covers/");
    expect(song.cover, startsWith('data:image/jpeg;base64,'));
    expect(base64Decode(song.cover!.split(',').last), File(kept!).readAsBytesSync());

    // Its spectrum (P7 step 9c): none until the plugin gives one; then the display's bands made from
    // the bins given; none again once nothing is heard.
    expect(playerHasSpectrum(), isTrue);
    expect(playerSpectrum(bands: 24), isNull);
    phoneSpectrum(bins: Uint8List(4096)..fillRange(0, 4096, 200), rate: 48000);
    final bands = playerSpectrum(bands: 24)!;
    expect(bands, hasLength(24));
    expect(bands.every((level) => level > 0), isTrue, reason: '$bands');
    phoneSpectrum(bins: null, rate: 0);
    expect(playerSpectrum(bands: 24), isNull);

    // Bit-perfect to a USB DAC (P7 step 9c): told as the preferences came (off), then as chosen.
    List<bool> outputs() => [for (final call in calls.whereType<PhoneCall_SetOutput>()) call.bitPerfect];
    await until(() => outputs().isEmpty ? null : true);
    expect(outputs(), [false]);
    await model.prefer(const PreferencesChange(bitPerfect: true));
    await until(() => outputs().length == 2 ? true : null);
    expect(outputs(), [false, true]);
    // How the song reaches the DAC, as the player says it: Preferences' "Now: …", and what the DAC
    // takes.
    await phoneHeard(event: PhoneEvent.state(key: song.key, playing: true, position: 0, duration: 1));
    await phoneHeard(
      event: PhoneEvent.sounding(
        key: song.key,
        codec: 'FLAC',
        rate: 44100,
        bits: 16,
        route: const PhoneRoute(device: 'USB Audio DAC', rate: 44100, fidelity: 'volume'),
        offered: '16/24 bit · 44.1–192 kHz',
      ),
    );
    final now = playerSounding()!;
    expect(
      (now.format, now.device, now.rate, now.fidelity, now.dac),
      ('FLAC 16 bit · 44.1 kHz', 'USB Audio DAC', '44.1 kHz', 'volume', true),
    );
    expect(phoneOffered(), '16/24 bit · 44.1–192 kHz');
  }, skip: lib == null ? 'JACKBIRD_RUST_LIB not set' : false);
}
