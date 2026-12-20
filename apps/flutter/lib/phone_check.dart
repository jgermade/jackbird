// The phone's unattended check (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, P7 step 9b), as
// the page's (src/lib/phone-check.ts), so scripts/phone-check.mjs judges either app by the same
// report. A build made with `--dart-define=JACKBIRD_PHONE_CHECK=<JSON>` (the server's address, a
// folder of its machine, where to post the report, and a folder of the phone) connects to the
// server as "Open" does, opens the folder as a tab, counts its songs and plays a FLAC a few
// seconds; opens Android's folder picker (the script taps it), plays a FLAC of the folder chosen
// and has the bridge check what is written there (`check_phone_folder`); and posts what it found.
// Then it plays the server's five 20 s silences through the app's queue while the script sends the
// app away and back, and posts what it heard: each change of song the phone's player made, and
// whether the app was hidden, and whether the display had the player's spectrum while it was
// seen; with how the FLAC reached the device and what the player can do for a USB DAC (P7 step
// 9c). Before the background's part, both FLACs are played again through jackbird's own player
// (M0: crates/audio over AAudio, rust/src/own.rs). Nothing happens in any other build.
//
// The same check may come from the launch intent instead (`--es jackbird.check`, base64 JSON, only
// with the key `adb` set: PlayerChannel.checkAsked), as scripts/dac-check.mjs starts it
// on a real phone with a USB DAC. One with `dac` runs the DAC's parts (`_Checking.runDac`): songs of
// several formats through jackbird's own player, bit-perfect asked, one by one, while the script
// works the phone's volume, then gapless, crossfaded and for minutes; the route each was heard by.
// One with `measure` times the app instead (lib/measure.dart's `measurePhone`,
// scripts/makepad-measure.mjs).

import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:flutter/foundation.dart' show debugPrint, visibleForTesting;
import 'package:flutter/widgets.dart' show AppLifecycleListener, AppLifecycleState;

import 'engine/library.dart';
import 'engine/phone.dart';
import 'engine/player.dart';
import 'measure.dart' show measurePhone;
import 'src/rust/api/check.dart' as check;
import 'src/rust/api/library.dart' as engine;
import 'src/rust/api/library_wire.dart' show PreferencesChange, Track, Transition;
import 'src/rust/api/phone.dart';
import 'src/rust/api/player.dart' show OutputNow;

/// What the build was made to check (`VITE_JACKBIRD_PHONE_CHECK`'s JSON, mobile.yml).
class PhoneCheck {
  const PhoneCheck({required this.address, required this.folder, required this.report, this.deviceFolder, this.dac});

  /// The server.
  final String address;

  /// A folder of the server's machine, with the audio fixtures in it.
  final String folder;

  /// Where the report goes (`?phase=` for the steps and the background's parts).
  final String report;

  /// A folder of the phone (its `content://` address), chosen in Android's picker.
  final String? deviceFolder;

  /// The DAC's check (scripts/dac-check.mjs): the songs of the server's folder to play, by their
  /// paths, and for how long; none: the emulator's check.
  final Map<String, dynamic>? dac;

  /// The check `text` says, or none: empty, or not one.
  static PhoneCheck? parse(String text) {
    if (text.isEmpty) return null;
    try {
      final said = jsonDecode(text) as Map<String, dynamic>;
      return PhoneCheck(
        address: said['address'] as String,
        folder: said['folder'] as String,
        report: said['report'] as String,
        deviceFolder: said['deviceFolder'] as String?,
        dac: said['dac'] as Map<String, dynamic>?,
      );
    } catch (_) {
      return null;
    }
  }

  /// Whether the launch intent's check (its JSON in base64) asks for the phone's measure instead
  /// (`{"measure": true}`, scripts/makepad-measure.mjs: lib/measure.dart's `measurePhone`).
  static bool measureAsked(String? base64) {
    if (base64 == null || base64.isEmpty) return false;
    try {
      final said = jsonDecode(utf8.decode(base64Decode(base64)));
      return said is Map<String, dynamic> && said['measure'] == true;
    } catch (_) {
      return false;
    }
  }

  /// The check the launch intent asked for (its JSON in base64), or none.
  static PhoneCheck? asked(String? base64) {
    if (base64 == null || base64.isEmpty) return null;
    try {
      return parse(utf8.decode(base64Decode(base64)));
    } catch (_) {
      return null;
    }
  }
}

/// The check this build was made for, if any.
final PhoneCheck? phoneCheck = PhoneCheck.parse(const String.fromEnvironment('JACKBIRD_PHONE_CHECK'));

/// Runs the check, once the library has started and the app is drawn, if the build was made for one
/// or the app was started with one (scripts/dac-check.mjs).
Future<void> runPhoneCheckIfBuilt(LibraryModel model, PlayerModel player) async {
  final asked = phoneCheck == null ? await phoneCheckAsked() : null;
  if (PhoneCheck.measureAsked(asked)) return measurePhone(model);
  final config = phoneCheck ?? PhoneCheck.asked(asked);
  if (config == null) return;
  final checking = _Checking(config, model, player);
  if (config.dac case final dac?) {
    await checking.runDac(dac);
  } else {
    await checking.run();
  }
}

/// The server's silences, in order: `silence-20s.flac` and its copies (`silence-20s-2.flac`…),
/// which scripts/phone-check.mjs puts in the server's folder for a queue of 20 s songs.
@visibleForTesting
List<Track> silencesOf(Iterable<Track> tracks) =>
    tracks.where((track) => RegExp(r'(^|/)silence-20s(-\d+)?\.flac$').hasMatch(track.relativePath)).toList()
      ..sort((a, b) => a.relativePath.compareTo(b.relativePath));

/// The FLAC played a moment: the first by its path that is not a silence.
@visibleForTesting
Track? flacOf(Iterable<Track> tracks) {
  final flacs =
      tracks
          .where(
            (track) => track.relativePath.toLowerCase().endsWith('.flac') && !track.relativePath.contains('silence'),
          )
          .toList()
        ..sort((a, b) => a.relativePath.compareTo(b.relativePath));
  return flacs.firstOrNull;
}

class _Checking {
  _Checking(this.config, this.model, this.player);

  final PhoneCheck config;
  final LibraryModel model;
  final PlayerModel player;
  final HttpClient _client = HttpClient()..connectionTimeout = const Duration(seconds: 10);

  /// The phone's folder's root and its FLAC, once played.
  (String, Track)? _device;

  /// Posts `body` to the receiver (`phase` none: the report); never fails the check.
  Future<void> post(String? phase, Object? body) async {
    try {
      final at = Uri.parse(phase == null ? config.report : '${config.report}?phase=$phase');
      final request = await _client.postUrl(at);
      request.headers.contentType = ContentType.json;
      request.write(jsonEncode(body));
      await (await request.close()).drain<void>();
    } catch (error) {
      debugPrint('JACKBIRD-POST $phase failed: $error');
    }
  }

  /// Tells the receiver how far the check got (each step, and any error), so one that hangs says
  /// where.
  void beacon(String step, [Object? detail]) {
    debugPrint('JACKBIRD-STEP $step ${jsonEncode(detail)}');
    unawaited(post('step', {'step': step, 'detail': detail}));
  }

  /// What `found` gives once it gives something, asked ten times a second; none after `within`.
  Future<T?> until<T>(T? Function() found, Duration within) async {
    final end = DateTime.now().add(within);
    while (true) {
      final got = found();
      if (got != null) return got;
      if (DateTime.now().isAfter(end)) return null;
      await Future<void>.delayed(const Duration(milliseconds: 100));
    }
  }

  /// A root's songs once the engine has listed them: as many as there were a second before (none
  /// after 30 s).
  Future<List<Track>> songsOf(String root) async {
    var seen = -1;
    var still = 0;
    final end = DateTime.now().add(const Duration(seconds: 30));
    while (DateTime.now().isBefore(end)) {
      final count = model.tracks[root]?.length ?? 0;
      still = count == seen && count > 0 ? still + 1 : 0;
      seen = count;
      if (still >= 10) break;
      await Future<void>.delayed(const Duration(milliseconds: 100));
    }
    return model.tracks[root]?.values.toList() ?? const [];
  }

  /// `track` of `root` played by the app's queue until it has played `enough` seconds (at most
  /// `within` from the start), then paused: how far it got, and why it did not start. How far is
  /// the furthest seen, and its way the one said while it was heard: a song shorter than `enough`
  /// ends, and jackbird's own player (M0), as the desktop's, says neither once it has (Media3 kept
  /// both: the check saw only the last).
  Future<Map<String, Object?>> play(
    String root,
    Track track, {
    double enough = 3,
    Duration within = const Duration(seconds: 20),
  }) async {
    await model.send(
      engine.LibraryIntent.playTracks(root: root, tracks: [track.id], at: 0, label: '', toggle: false, shuffle: false),
    );
    final key = '$root:${track.id}';
    final asked = Stopwatch()..start();
    final end = DateTime.now().add(within);
    var played = 0.0;
    int? heard;
    // How it reached the device, as the player said it (P7 step 9c): the phone's own output here.
    OutputNow? route;
    while (DateTime.now().isBefore(end)) {
      player.refresh();
      if (player.status?.key == key && player.position > played) {
        played = player.position;
        route = model.outputNow() ?? route;
      }
      if (played > 0) heard ??= asked.elapsedMilliseconds;
      if (played >= enough) break;
      await Future<void>.delayed(const Duration(milliseconds: 100));
    }
    route ??= model.outputNow();
    final now = player.status;
    if (player.playing) await player.toggle();
    return {
      'played': played,
      if (route != null) 'route': {'device': route.device, 'rate': route.rate, 'fidelity': route.fidelity},
      // When it was first heard (ms after it was asked for), and where the player was at the end.
      'heardAfter': heard,
      'now': {
        'key': now?.key,
        'playing': now?.playing,
        'position': now?.position,
        'duration': now?.duration,
        'failed': now?.failed,
      },
      if (played <= 0) 'error': 'it did not play (${now?.failed ?? 'no failure said'})',
    };
  }

  Future<void> run() async {
    beacon('started', {'os': Platform.operatingSystemVersion});
    final started = DateTime.now();
    final heartbeat = Timer.periodic(
      const Duration(seconds: 5),
      (_) => beacon('alive', DateTime.now().difference(started).inSeconds),
    );
    final report = <String, Object?>{
      'userAgent': 'jackbird (Flutter) on ${Platform.operatingSystem} ${Platform.operatingSystemVersion}',
      'drawn': true,
    };
    String? serverRoot;
    try {
      // The emulator's network may come up after the app starts (2026-12-08: "not connected" at
      // launch, and the server's sign-in lost): the server asked each second until it answers.
      var info = await _status('${config.address}/api/info');
      for (var tries = 0; info != 200 && tries < 30; tries++) {
        await Future<void>.delayed(const Duration(seconds: 1));
        info = await _status('${config.address}/api/info');
      }
      beacon('info', info);
      // The server connected to as "Open" does; the service is open, so its owner is in.
      await model.connect(config.address);
      beacon('server', model.home ?? 'not connected');
      final me = await until(() => model.account?.me, const Duration(seconds: 20));
      report['me'] = me == null ? null : {'name': me.name, 'role': me.role.name};
      beacon('account', {'me': report['me'], 'needed': model.account?.needed});
      beacon('opening', config.folder);
      serverRoot = await model.openServerFolder(config.folder).timeout(const Duration(seconds: 30));
      if (serverRoot == null) throw StateError('the server folder did not open');
      beacon('folder');
      final tracks = await songsOf(serverRoot);
      report['tracks'] = tracks.length;
      beacon('walked', tracks.length);
      final flac = flacOf(tracks);
      if (flac != null) {
        report['played'] = {'path': flac.relativePath, ...await play(serverRoot, flac)};
        beacon('played', report['played']);
      }
      // What the phone's player can do (Preferences' bit-perfect, P7 step 9c): a USB DAC, none here.
      final output = await model.phoneOutput();
      report['output'] = {'bitPerfectPossible': output.possible, 'usb': output.usb};
      if (config.deviceFolder case final folder?) {
        report['device'] = await _phoneFolder(folder).timeout(const Duration(minutes: 3));
        beacon('device', report['device']);
      }
      if (flac != null) {
        report['own'] = await _own(serverRoot, flac).timeout(const Duration(minutes: 2));
        beacon('own', report['own']);
      }
    } catch (error) {
      report['error'] = '$error';
    }
    heartbeat.cancel();
    debugPrint('JACKBIRD-CHECK ${jsonEncode(report)}');
    await post(null, report);
    if (serverRoot != null) {
      try {
        await _background(serverRoot);
      } catch (error) {
        debugPrint('JACKBIRD-BACKGROUND failed: $error');
      }
    }
  }

  /// `GET address`'s status, or why it failed.
  Future<Object> _status(String address) async {
    try {
      final request = await _client.getUrl(Uri.parse(address));
      final answer = await request.close();
      await answer.drain<void>();
      return answer.statusCode;
    } catch (error) {
      return '$error';
    }
  }

  /// A folder of the phone as a tab (E6b-D9): Android's picker opened at it (the script taps "Use
  /// this folder" and "Allow"), its FLAC played a moment from its `content://` address by the
  /// app's queue, then the bridge's check of it: the songs counted, the tagged FLAC's title, what
  /// is written there.
  Future<Map<String, Object?>> _phoneFolder(String folder) async {
    beacon('picking', folder);
    // Opened at the check's folder, as the page's is: the script taps "Use this folder".
    final path = await pickPhoneFolder(initial: folder);
    if (path == null) return {'picked': false};
    final root = await model.open(path);
    final tracks = await songsOf(root);
    final failures = <Object?>[];
    final listening = phoneEvents.listen((event) {
      if (event case PhoneEvent_Failed(:final key, :final message)) failures.add({'key': key, 'message': message});
    });
    final flac = flacOf(tracks);
    if (flac != null) _device = (root, flac);
    final played = flac == null ? null : await play(root, flac, enough: .2, within: const Duration(seconds: 10));
    await listening.cancel();
    final checked = jsonDecode(await check.checkPhoneFolder(root: root)) as Map<String, dynamic>;
    return {...checked, 'picked': true, 'played': played?['played'] ?? 0, 'failures': failures};
  }

  /// The FLACs played again through jackbird's own player (M0): the server's, and the phone's
  /// folder's from its `content://` address (the plugin opens it, Rust decodes it); through
  /// Android's mixer, no USB DAC being connected. From the queue emptied, which is left empty with
  /// Media3's player back, for the background's part.
  Future<Map<String, Object?>> _own(String root, Track flac) async {
    await model.send(const engine.LibraryIntent.clearQueue());
    await model.prefer(const PreferencesChange(ownPlayer: true));
    try {
      return {
        // Long enough to see one that comes late (a file read as it is downloaded gives up after 20 s).
        ...await play(root, flac, enough: .2, within: const Duration(seconds: 40)),
        if (_device case (final root, final flac))
          'device': await play(root, flac, enough: .2, within: const Duration(seconds: 10)),
      };
    } finally {
      await model.send(const engine.LibraryIntent.clearQueue());
      await model.prefer(const PreferencesChange(ownPlayer: false));
    }
  }

  /// Background playback through the phone's player (E6b-D7), through the app's own queue: the
  /// five silences played, while the script sends the app away for two minutes. The player goes
  /// through them by itself, each next song handed to it by the engine as the one before starts;
  /// each change of song it says is noted (when, and whether the app was hidden), and how far the
  /// queue got, a sample a second, and whether the display has the player's spectrum then (asked
  /// as the display asks it, while the app is seen and the music plays). It stops ten seconds after
  /// the app is shown again, or after 240 s.
  Future<void> _background(String root) async {
    final silences = silencesOf(model.tracks[root]?.values ?? const []);
    if (silences.isEmpty) return;
    final started = DateTime.now();
    int now() => DateTime.now().difference(started).inMilliseconds;
    var hidden = false;
    var wasHidden = false;
    final changes = <Map<String, Object?>>[];
    final failures = <Object?>[];
    int? ended;
    final listening = phoneEvents.listen((event) {
      switch (event) {
        case PhoneEvent_Advance(:final key):
          changes.add({'at': now(), 'hidden': hidden, 'key': key, 'started': true});
        case PhoneEvent_Ended():
          ended ??= now();
        case PhoneEvent_Failed(:final key, :final message):
          failures.add({'key': key, 'message': message});
        default:
      }
    });
    final lifecycle = AppLifecycleListener(
      onStateChange: (state) {
        hidden = state == AppLifecycleState.hidden || state == AppLifecycleState.paused;
        if (hidden && !wasHidden) unawaited(post('hidden', const <String, Object?>{}));
        wasHidden |= hidden;
      },
    );
    await model.send(
      engine.LibraryIntent.playTracks(
        root: root,
        tracks: [for (final silence in silences) silence.id],
        at: 0,
        label: '',
        toggle: false,
        shuffle: false,
      ),
    );
    await post('playing', {'native': true, 'muted': false, 'mediaSession': false});
    final samples = <Map<String, Object?>>[];
    var spectral = 0;
    DateTime? shownAgain;
    while (now() < 240000 &&
        (shownAgain == null || DateTime.now().difference(shownAgain) < const Duration(seconds: 10))) {
      player.refresh();
      // How far the queue got: 20 s for each song it left, and the current one's position.
      final played = ended != null ? silences.length * 20.0 : changes.length * 20 + player.position;
      samples.add({'at': now(), 'played': played, 'hidden': hidden, 'paused': !player.playing});
      // Asked now, given by the next sample's time: silence's spectrum, but one.
      if (!hidden && player.playing && player.spectrum(24) != null) spectral++;
      if (wasHidden && !hidden) shownAgain ??= DateTime.now();
      await Future<void>.delayed(const Duration(seconds: 1));
    }
    if (player.playing) await player.toggle();
    lifecycle.dispose();
    await listening.cancel();
    await post('background', {
      'native': true,
      'muted': false,
      'mediaSession': false,
      'samples': samples,
      'changes': changes,
      'ended': ended,
      'failures': failures,
      'spectrum': spectral,
    });
  }


  /// The DAC's check (scripts/dac-check.mjs), on a real phone with a USB DAC: the server's songs
  /// through jackbird's own player with bit-perfect asked, each alone (`each`), while the script
  /// works the phone's volume (`volume`), as a gapless queue and a crossfaded one (`queue`), and
  /// for minutes (`long`). Each song's route is noted, and the script told when one sounds (to read
  /// what Android opened then). The preferences it changes are put back.
  Future<void> runDac(Map<String, dynamic> dac) async {
    beacon('started', {'os': Platform.operatingSystemVersion, 'dac': true});
    final started = DateTime.now();
    final heartbeat = Timer.periodic(
      const Duration(seconds: 30),
      (_) => beacon('alive', DateTime.now().difference(started).inSeconds),
    );
    final report = <String, Object?>{
      'userAgent': 'jackbird (Flutter) on ${Platform.operatingSystem} ${Platform.operatingSystemVersion}',
    };
    final kept = model.preferences;
    final home = model.home;
    String? root;
    List<String> names(String part) => [for (final name in (dac[part] as List<dynamic>? ?? const [])) '$name'];
    final seconds = (dac['seconds'] as num?)?.toDouble() ?? 5;
    try {
      await model.connect(config.address);
      final me = await until(() => model.account?.me, const Duration(seconds: 20));
      report['me'] = me == null ? null : {'name': me.name, 'role': me.role.name};
      final opened = root = await model.openServerFolder(config.folder).timeout(const Duration(seconds: 30));
      if (opened == null) throw StateError('the server folder did not open');
      final tracks = {for (final track in await songsOf(opened)) track.relativePath: track};
      report['tracks'] = tracks.length;
      Track named(String name) => tracks[name] ?? (throw StateError('no $name in the server folder'));
      final output = await model.phoneOutput();
      report['output'] = {'bitPerfectPossible': output.possible, 'usb': output.usb};
      beacon('output', report['output']);
      await model.send(const engine.LibraryIntent.clearQueue());
      await model.prefer(const PreferencesChange(ownPlayer: true, bitPerfect: true, transition: Transition.normal));

      final each = <Object?>[];
      report['each'] = each;
      for (final name in names('each')) {
        each.add(await _observe(opened, [named(name)], part: 'each', seconds: seconds));
      }
      // The rest is about the DAC: without one, the songs above went through Android's mixer.
      if (output.usb == null) throw StateError('no USB DAC connected');

      if (dac['volume'] case final String volume) {
        report['volume'] = await _volume(opened, named(volume), (dac['volumeSeconds'] as num?)?.toDouble() ?? 30);
      }
      final queue = [for (final name in names('queue')) named(name)];
      if (queue.isNotEmpty) {
        await model.prefer(const PreferencesChange(transition: Transition.gapless));
        report['gapless'] = await _observe(opened, queue, part: 'gapless', seconds: seconds);
        final crossfade = (dac['crossfade'] as num?)?.toDouble() ?? 2;
        await model.prefer(PreferencesChange(transition: Transition.crossfade, crossfadeSeconds: crossfade));
        report['crossfade'] = await _observe(opened, queue, part: 'crossfade', seconds: seconds);
      }
      final long = [for (final name in names('long')) named(name)];
      if (long.isNotEmpty) {
        await model.prefer(const PreferencesChange(transition: Transition.gapless));
        // Each minute played through, the last too: the underruns are counted over all of them.
        report['long'] = await _observe(opened, long, part: 'long', seconds: 58);
      }
    } catch (error) {
      report['error'] = '$error';
    } finally {
      if (player.playing) await player.toggle();
      await model.send(const engine.LibraryIntent.clearQueue());
      // The check's server left: its folder's tab closed, and the server the app had put back.
      if (root case final root?) await model.send(engine.LibraryIntent.closeRoot(root: root, sure: true));
      if (home == null) {
        model.forgetServer();
      } else if (home != model.home) {
        await model.connect(home);
      }
      if (kept != null) {
        await model.prefer(
          PreferencesChange(
            ownPlayer: kept.ownPlayer,
            bitPerfect: kept.bitPerfect,
            transition: kept.transition,
            crossfadeSeconds: kept.crossfadeSeconds,
          ),
        );
      }
    }
    heartbeat.cancel();
    debugPrint('JACKBIRD-CHECK ${jsonEncode(report)}');
    await post(null, report);
  }

  /// `songs` of `root` played as the app's queue, each followed as it sounds: when it was first
  /// heard, how far it played, the routes the player said for it (the first once it has played
  /// half a second, when the script is told), and any failure. Until the last has played `seconds`
  /// (or stopped), at most each song's 20 s and a minute more; then paused.
  Future<Map<String, Object?>> _observe(
    String root,
    List<Track> songs, {
    required String part,
    required double seconds,
  }) async {
    await model.send(
      engine.LibraryIntent.playTracks(
        root: root,
        tracks: [for (final song in songs) song.id],
        at: 0,
        label: '',
        toggle: false,
        shuffle: false,
      ),
    );
    final names = {for (final song in songs) '$root:${song.id}': song.relativePath};
    final last = '$root:${songs.last.id}';
    final heard = <String, Map<String, Object?>>{};
    final failures = <String>{};
    final clock = Stopwatch()..start();
    final within = Duration(seconds: 60 + 20 * songs.length + (part == 'long' ? 90 * songs.length : 0));
    while (clock.elapsed < within) {
      player.refresh();
      final now = player.status;
      if (now?.failed case final failed?) failures.add(failed);
      final key = now?.key;
      final name = names[key];
      if (key != null && name != null) {
        final song = heard.putIfAbsent(
          key,
          () => {'name': name, 'played': 0.0, 'heardAfter': clock.elapsedMilliseconds, 'routes': <String>[]},
        );
        if (player.position > (song['played'] as double)) song['played'] = player.position;
        final route = model.outputNow();
        if (route != null && player.position > 0) {
          final said = '${route.format} → ${route.device} · ${route.rate} · ${route.fidelity}';
          final routes = song['routes'] as List<String>;
          if (!routes.contains(said)) routes.add(said);
          if (player.position >= .5 && !song.containsKey('route')) {
            song['route'] = {
              'format': route.format,
              'device': route.device,
              'rate': route.rate,
              'fidelity': route.fidelity,
              'dac': route.dac,
            };
            await post('sounding', {'part': part, 'name': name, 'route': song['route']});
          }
        }
      }
      final end = heard[last];
      if (end != null && ((end['played'] as double) >= seconds || (!player.playing && (end['played'] as double) > 0))) {
        break;
      }
      await Future<void>.delayed(const Duration(milliseconds: 100));
    }
    if (player.playing) await player.toggle();
    return {
      'part': part,
      'songs': [
        for (final MapEntry(:key, :value) in names.entries) heard[key] ?? {'name': value, 'error': 'not heard'},
      ],
      'failures': failures.toList(),
      'seconds': clock.elapsedMilliseconds / 1000,
    };
  }

  /// `song` played while the script works the phone's volume: once it sounds the script is told
  /// (`volume`), and each fidelity the player says after (`fidelity`: "bit-perfect" at the top of
  /// the volume, "volume" below it), for `seconds`; then paused.
  Future<Map<String, Object?>> _volume(String root, Track song, double seconds) async {
    await model.send(
      engine.LibraryIntent.playTracks(root: root, tracks: [song.id], at: 0, label: '', toggle: false, shuffle: false),
    );
    final key = '$root:${song.id}';
    final route = await until(() {
      player.refresh();
      return player.status?.key == key && player.position > .5 ? model.outputNow() : null;
    }, const Duration(seconds: 20));
    if (route == null) {
      if (player.playing) await player.toggle();
      return {'error': 'not heard (${player.status?.failed ?? 'no failure said'})'};
    }
    await post('volume', {'fidelity': route.fidelity});
    final said = <Map<String, Object?>>[];
    String? last;
    final clock = Stopwatch()..start();
    while (clock.elapsedMilliseconds < seconds * 1000) {
      player.refresh();
      final fidelity = model.outputNow()?.fidelity;
      if (fidelity != null && fidelity != last) {
        last = fidelity;
        said.add({'at': clock.elapsedMilliseconds, 'fidelity': fidelity});
        await post('fidelity', {'fidelity': fidelity});
      }
      await Future<void>.delayed(const Duration(milliseconds: 100));
    }
    if (player.playing) await player.toggle();
    return {'fidelities': said};
  }
}
