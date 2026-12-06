// The app's player as Flutter sees it (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, P6 step 3):
// it follows the engine's queue by itself, natively (`rust/src/playing.rs`); this asks where it is a
// few times a second, for the display, and sends what the engine does not decide: the play key
// and the meter's seconds. The queue's own keys (next, previous, repeat, shuffle, a row played) are
// the library's intents.

import 'dart:async';

import 'package:flutter/foundation.dart';

import '../src/rust/api/player.dart' as native;

/// Where the player is, as last asked.
class PlayerModel extends ChangeNotifier {
  /// The native player's (`read`, `toggle`, `seek` replaced in the tests).
  PlayerModel({
    native.PlayerStatus? Function()? read,
    Future<void> Function()? toggle,
    Future<void> Function(double seconds)? seek,
  }) : _read = read ?? native.playerStatus,
       _toggle = toggle ?? native.playerToggle,
       _seek = seek ?? ((seconds) => native.playerSeek(seconds: seconds));

  final native.PlayerStatus? Function() _read;
  final Future<void> Function() _toggle;
  final Future<void> Function(double seconds) _seek;
  Timer? _timer;

  /// Where it is; null before the library starts.
  native.PlayerStatus? status;

  bool get playing => status?.playing ?? false;
  double get position => status?.position ?? 0;
  double get duration => status?.duration ?? 0;

  /// Asks where it is every `every` from now on.
  void start({Duration every = const Duration(milliseconds: 200)}) {
    _timer?.cancel();
    refresh();
    _timer = Timer.periodic(every, (_) => refresh());
  }

  /// Asks where it is now; the display is drawn again when anything changed.
  void refresh() {
    final now = _read();
    if (now == status) return;
    status = now;
    notifyListeners();
  }

  /// The play key: pauses or resumes.
  Future<void> toggle() async {
    await _toggle();
    refresh();
  }

  /// The meter: moved to `seconds`.
  Future<void> seek(double seconds) async {
    await _seek(seconds);
    refresh();
  }

  @override
  void dispose() {
    _timer?.cancel();
    super.dispose();
  }
}
