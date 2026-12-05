package es.germade.jackbird.flutter

import io.flutter.embedding.android.FlutterActivity
import io.flutter.embedding.engine.FlutterEngine

class MainActivity : FlutterActivity() {
  override fun configureFlutterEngine(flutterEngine: FlutterEngine) {
    super.configureFlutterEngine(flutterEngine)
    // The phone's player (PlayerChannel.kt, over crates/player/android/core).
    flutterEngine.plugins.add(PlayerChannel())
  }
}
