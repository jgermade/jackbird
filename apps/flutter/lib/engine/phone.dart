// The phone's player and folders (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, P6 step 6): on
// Android the engine's player (rust/src/phone.rs) plays in Media3's, and a folder chosen in
// Android's picker is read and written (rust/src/tree.rs), through the app's plugin
// (android/app/src/main/kotlin/…/PlayerChannel.kt, over crates/player/android/core, which Tauri's
// plugin drives too). The player's calls are handed to the plugin's channel here, in order, and
// what the plugin says goes back; a folder's calls go at once, each answer given back to the
// thread waiting for it. The player's spectrum is asked as the display draws it (P7 step 9c).
// jackbird's own player (rust/src/own.rs, M0) asks the plugin for the USB DAC's mixer as a folder's
// calls go, and hears the phone's volume (the `gain` event).

import 'dart:async';
import 'dart:io' show Platform;

import 'package:flutter/foundation.dart' show debugPrint;
import 'package:flutter/services.dart';

import '../src/rust/api/phone.dart';
import '../src/rust/api/library.dart' show libraryCharging;

/// A call as the plugin's channel takes it: its method and arguments.
(String, Map<String, Object?>?) phoneMethod(PhoneCall call) {
  if (call case PhoneCall_Folder(:final ask)) {
    return (
      'folder',
      {'method': ask.method, 'tree': ask.tree, 'path': ask.path, 'to': ask.to, 'data': ask.data, 'write': ask.write},
    );
  }
  if (call case PhoneCall_Mixer(:final rate, :final channels, :final samples)) {
    return ('mixer', {'rate': rate, 'channels': channels, 'samples': samples});
  }
  // What the notification and the lock screen show, as the page sends it (PhonePlayer's Song).
  Map<String, Object?> song(PhoneSong song) => {
    'key': song.key,
    'url': song.url,
    'title': song.title,
    'artist': song.artist,
    'album': song.album,
    'cover': song.cover,
  };
  return switch (call) {
    PhoneCall_SetQueue(:final songs, :final at, :final play) => (
      'setQueue',
      {'songs': songs.map(song).toList(), 'at': at, 'play': play},
    ),
    PhoneCall_SetUpcoming(:final songs) => ('setUpcoming', {'songs': songs.map(song).toList()}),
    PhoneCall_Play() => ('play', null),
    PhoneCall_Pause() => ('pause', null),
    PhoneCall_Seek(:final seconds) => ('seek', {'seconds': seconds}),
    PhoneCall_Stop() => ('stop', null),
    PhoneCall_SetTransition(:final crossfade) => ('setTransition', {'crossfade': crossfade}),
    PhoneCall_SetOutput(:final bitPerfect) => ('setOutput', {'bitPerfect': bitPerfect}),
    PhoneCall_Folder() || PhoneCall_Mixer() => throw StateError('answered above'),
  };
}

double _seconds(Object? value) => value is num ? value.toDouble() : 0;

/// What the plugin said (`{ event, …fields }`, PhonePlayer's events), as the engine's player hears
/// it; none for what it does not hear (`insets`, the page's alone).
PhoneEvent? phoneEventOf(Object? said) {
  if (said is! Map) return null;
  final key = said['key'] as String?;
  return switch (said['event']) {
    'state' => PhoneEvent.state(
      key: key,
      playing: said['playing'] == true,
      position: _seconds(said['position']),
      duration: said['duration'] is num ? _seconds(said['duration']) : null,
    ),
    'advance' => PhoneEvent.advance(key: key),
    'ended' => PhoneEvent.ended(key: key),
    'failed' => PhoneEvent.failed(key: key, message: '${said['message'] ?? ''}'),
    'sounding' when key != null => PhoneEvent.sounding(
      key: key,
      codec: '${said['codec'] ?? ''}',
      rate: ((said['format'] as Map?)?['rate'] as num?)?.toInt() ?? 0,
      bits: ((said['format'] as Map?)?['bits'] as num?)?.toInt() ?? 0,
      route: switch (said['route']) {
        final Map route => PhoneRoute(
          device: '${route['device'] ?? ''}',
          rate: (route['rate'] as num?)?.toInt() ?? 0,
          fidelity: '${route['fidelity'] ?? ''}',
        ),
        _ => null,
      },
      offered: '${said['offered'] ?? ''}',
    ),
    _ => null,
  };
}

BigInt _big(Object? value) => BigInt.from(value is num ? value.toInt() : 0);

/// A folder's answer, as the plugin gives it (`{ error, missing, entries, data, text, fd }`).
FolderAnswer folderAnswerOf(Object? said) {
  if (said is! Map) return const FolderAnswer(error: 'no answer', missing: false, entries: [], fd: -1);
  final data = said['data'];
  return FolderAnswer(
    error: said['error'] as String?,
    missing: said['missing'] == true,
    entries: [
      for (final found in (said['entries'] as List?) ?? const [])
        if (found is Map)
          FolderEntry(
            path: '${found['path']}',
            name: '${found['name']}',
            folder: found['folder'] == true,
            size: _big(found['size']),
            mtime: _big(found['mtime']),
          ),
    ],
    data: data is Uint8List ? data : null,
    text: said['text'] as String?,
    fd: (said['fd'] as num?)?.toInt() ?? -1,
  );
}

/// The mixer's answer for jackbird's own player, as the plugin gives it (`{ taken, device,
/// deviceId, usb, offered }`); none, or not one: through Android's mixer.
PhoneMixer phoneMixerOf(Object? said) {
  if (said is! Map) return const PhoneMixer(device: 'Android', deviceId: -1, usb: false, offered: '');
  final device = '${said['device'] ?? ''}';
  return PhoneMixer(
    taken: said['taken'] as String?,
    device: device.isEmpty ? 'Android' : device,
    deviceId: (said['deviceId'] as num?)?.toInt() ?? -1,
    usb: said['usb'] == true,
    offered: '${said['offered'] ?? ''}',
  );
}

/// The gain the phone's volume asks for, from the plugin's `gain` event (0–1); none for another.
double? phoneGainOf(Object? said) =>
    said is Map && said['event'] == 'gain' && said['gain'] is num ? (said['gain'] as num).toDouble() : null;

/// What the phone's player says, as the engine hears it, for whoever else listens (the phone's
/// check, lib/phone_check.dart): the channel's stream has one listener, the engine's.
final StreamController<PhoneEvent> _heard = StreamController<PhoneEvent>.broadcast();
Stream<PhoneEvent> get phoneEvents => _heard.stream;

/// The phone's player's spectrum (`Spectrum.kt`'s bins, as bytes, and its rate), asked of the
/// plugin as the page asks it (src/lib/phone-audio.ts): when the display reads the spectrum (on its
/// frames, while the music plays and the app is seen), at most every 25 ms, one call at a time
/// (an answer can take longer than 25 ms, and calls asked meanwhile would each be answered later
/// than the one before), outside the player's calls (it changes nothing). Each answer is handed to
/// the engine's player (`give`), whose spectrum the display draws: the last answer.
class PhoneSpectrum {
  PhoneSpectrum({required this.ask, required this.give, Duration Function()? now}) : _now = now ?? _sinceStart;

  /// The plugin's answer (`{ bins, rate }`).
  final Future<Object?> Function() ask;

  /// The bins (none: nothing heard) and the rate (0: not given).
  final void Function(Uint8List? bins, int rate) give;
  final Duration Function() _now;
  bool _asking = false;
  Duration? _asked;

  static const every = Duration(milliseconds: 25);

  /// The next answer asked for, unless one is on its way or the last was asked under 25 ms ago.
  void call() {
    final now = _now();
    if (_asking || (_asked != null && now - _asked! < every)) return;
    _asking = true;
    _asked = now;
    unawaited(
      ask()
          .then(
            (said) {
              if (said is! Map) return;
              final bins = said['bins'];
              give(bins is Uint8List ? bins : null, (said['rate'] as num?)?.toInt() ?? 0);
            },
            onError: (Object _) {
              // The spectrum is the display's decoration: one not given leaves the last one.
            },
          )
          .whenComplete(() => _asking = false),
    );
  }
}

final Stopwatch _clock = Stopwatch()..start();
Duration _sinceStart() => _clock.elapsed;

/// On Android, the phone's player's spectrum asked (`PhoneSpectrum`); nothing elsewhere.
final PhoneSpectrum? phoneSpectrumAsker = Platform.isAndroid
    ? PhoneSpectrum(
        ask: () => const MethodChannel('jackbird/player').invokeMethod<Object?>('spectrum'),
        give: (bins, rate) => phoneSpectrum(bins: bins, rate: rate),
      )
    : null;

/// What the phone's player can do (PhonePlayer's `outputInfo`): play bit-perfect to a USB DAC
/// (Android 14 and later), and the DAC connected, if any.
typedef PhoneOutput = ({bool possible, String? usb});

/// The plugin's answer as a `PhoneOutput` (none, or not one: it cannot).
PhoneOutput phoneOutputOf(Object? said) =>
    said is Map ? (possible: said['bitPerfect'] == true, usb: said['usb'] as String?) : (possible: false, usb: null);

/// What the phone's player can do now (Preferences asks it as it opens, as the page does).
Future<PhoneOutput> phoneOutputInfo() =>
    const MethodChannel('jackbird/player')
        .invokeMethod<Object?>('outputInfo')
        .then(phoneOutputOf, onError: (Object _) => phoneOutputOf(null));

/// Android's folder picker, opened at `initial` (a `content://` address) if given: the folder
/// chosen (kept for good), its `content://` address; none if the person chose none.
Future<String?> pickPhoneFolder({String? initial}) =>
    const MethodChannel('jackbird/player').invokeMethod<String>('pickFolder', {'initial': initial});

/// The check the app was started with (scripts/dac-check.mjs: the launch intent's `jackbird.check`,
/// base64 JSON), once; none elsewhere than Android, or without the key `adb` set.
Future<String?> phoneCheckAsked() async {
  if (!Platform.isAndroid) return null;
  try {
    return await const MethodChannel('jackbird/player').invokeMethod<String>('checkAsked');
  } catch (_) {
    return null;
  }
}

/// On Android, the engine's player's calls handed to the plugin, one after the other, and what the
/// plugin says handed back; elsewhere, nothing (the desktop's player plays). Before the library
/// starts, so its first call is heard.
void startPhone() {
  if (!Platform.isAndroid) return;
  const channel = MethodChannel('jackbird/player');
  const events = EventChannel('jackbird/player/events');
  events.receiveBroadcastStream().listen((said) {
    // Whether the phone charges: the host classifies a folder's songs only while it does, unless
    // the person says otherwise (RECORD/2026-12-15.song-classification.WIP.md, 1d).
    if (said is Map && said['event'] == 'charging') {
      unawaited(libraryCharging(charging: said['charging'] as bool?));
      return;
    }
    if (phoneGainOf(said) case final gain?) {
      phoneGain(gain: gain);
      return;
    }
    final event = phoneEventOf(said);
    if (event == null) return;
    unawaited(phoneHeard(event: event));
    _heard.add(event);
  });
  // How it is now (its first event may have gone before this listened).
  unawaited(
    channel
        .invokeMethod<bool>('charging')
        .then((charging) => libraryCharging(charging: charging), onError: (Object _) {}),
  );
  var last = Future<void>.value();
  phoneCalls().listen((call) {
    final (method, arguments) = phoneMethod(call);
    if (call case PhoneCall_Folder(:final id)) {
      // At once, not behind the player's calls; the thread that asked waits for it.
      unawaited(
        channel
            .invokeMethod<Object?>(method, arguments)
            .then(folderAnswerOf, onError: (Object error) => folderAnswerOf({'error': '$error'}))
            .then((answer) => phoneAnswered(id: id, answer: answer)),
      );
      return;
    }
    if (call case PhoneCall_Mixer(:final id)) {
      // At once too: the own player's thread waits for it (past a few seconds, it goes on through
      // Android's mixer). Asked and answered in the log, with how long it took.
      final asked = Stopwatch()..start();
      debugPrint('jackbird/player mixer $id asked: $arguments');
      unawaited(
        channel
            .invokeMethod<Object?>(method, arguments)
            .then(phoneMixerOf, onError: (Object _) => phoneMixerOf(null))
            .then((answer) {
              debugPrint(
                'jackbird/player mixer $id answered in ${asked.elapsedMilliseconds} ms: '
                '${answer.taken ?? 'through the mixer'} on ${answer.device}',
              );
              return phoneMixerAnswered(id: id, answer: answer);
            }),
      );
      return;
    }
    last = last.then((_) async {
      try {
        await channel.invokeMethod<Object?>(method, arguments);
      } on PlatformException catch (error) {
        // The player says why it failed in its events; the call's failure is only noted.
        debugPrint('jackbird/player $method: ${error.message}');
      } catch (error) {
        // Any other failure noted too: one left to fail the chain would drop every call after it.
        debugPrint('jackbird/player $method: $error');
      }
    });
  });
}
