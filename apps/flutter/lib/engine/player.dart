// The app's player as Flutter sees it (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, P6 step 3):
// it follows the engine's queue by itself, natively (`rust/src/playing.rs`); this asks where it is a
// few times a second, for the display, and sends what the engine does not decide: the play key
// and the meter's seconds. The queue's own keys (next, previous, repeat, shuffle, a row played) are
// the library's intents. The display's spectrum is read from it on every frame while it plays
// (P7 step 8c): the levels of the bands it shows, made from the player's bins in Rust; on Android,
// the bins the phone's player gave when last asked, and the next asked for (P7 step 9c).

import 'dart:async';

import 'package:flutter/foundation.dart';

import '../src/rust/api/player.dart' as native;
import 'phone.dart' show phoneSpectrumAsker;

/// Where the player is, as last asked.
class PlayerModel extends ChangeNotifier {
  /// The native player's (`read`, `toggle`, `seek` replaced in the tests). Its spectrum is the
  /// native one where it gives one (all do: the phone's player's too); a player the tests give has
  /// one only if they give it.
  PlayerModel({
    native.PlayerStatus? Function()? read,
    Future<void> Function()? toggle,
    Future<void> Function(double seconds)? seek,
    List<double>? Function(int bands)? spectrum,
  }) : _read = read ?? native.playerStatus,
       _toggle = toggle ?? native.playerToggle,
       _seek = seek ?? ((seconds) => native.playerSeek(seconds: seconds)),
       _spectrum = spectrum ?? (read == null && native.playerHasSpectrum() ? _native : null);

  final native.PlayerStatus? Function() _read;
  final Future<void> Function() _toggle;
  final Future<void> Function(double seconds) _seek;
  final List<double>? Function(int bands)? _spectrum;
  Timer? _timer;

  static List<double>? _native(int bands) {
    // The phone's player works its bins out when asked: asked here, as the display draws.
    phoneSpectrumAsker?.call();
    return native.playerSpectrum(bands: bands);
  }

  /// Whether it gives a spectrum: the display shows it while the music plays (else the format).
  bool get spectral => _spectrum != null;

  /// The display's spectrum: `bands` levels from 0 to 1, low first; null while nothing sounds.
  List<double>? spectrum(int bands) => _spectrum?.call(bands);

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
