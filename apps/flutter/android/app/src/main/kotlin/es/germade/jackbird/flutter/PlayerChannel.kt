// The phone's player for the Flutter app (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, P6
// step 6): a Flutter plugin over PhonePlayer (crates/player/android/core, the player Tauri's plugin
// drives too). The engine's player (rust/src/phone.rs) sends its calls through Dart
// (lib/engine/phone.dart) on the `jackbird/player` channel; what the player says goes back on
// `jackbird/player/events` as `{ event, …fields }`.

package es.germade.jackbird.flutter

import android.os.Handler
import android.os.Looper
import es.germade.jackbird.player.PhonePlayer
import es.germade.jackbird.player.Song
import io.flutter.embedding.engine.plugins.FlutterPlugin
import io.flutter.plugin.common.EventChannel
import io.flutter.plugin.common.MethodCall
import io.flutter.plugin.common.MethodChannel

class PlayerChannel : FlutterPlugin, MethodChannel.MethodCallHandler, EventChannel.StreamHandler {
  private val main = Handler(Looper.getMainLooper())
  private var calls: MethodChannel? = null
  private var events: EventChannel? = null
  private var sink: EventChannel.EventSink? = null
  private var player: PhonePlayer? = null

  override fun onAttachedToEngine(binding: FlutterPlugin.FlutterPluginBinding) {
    player = PhonePlayer(binding.applicationContext) { event, fields ->
      // Told on whatever thread the player says it; the channel is the main thread's.
      main.post { sink?.success(fields + ("event" to event)) }
    }
    calls = MethodChannel(binding.binaryMessenger, "jackbird/player").also { it.setMethodCallHandler(this) }
    events = EventChannel(binding.binaryMessenger, "jackbird/player/events").also { it.setStreamHandler(this) }
  }

  override fun onDetachedFromEngine(binding: FlutterPlugin.FlutterPluginBinding) {
    calls?.setMethodCallHandler(null)
    events?.setStreamHandler(null)
    calls = null
    events = null
    sink = null
  }

  override fun onListen(arguments: Any?, events: EventChannel.EventSink) {
    sink = events
  }

  override fun onCancel(arguments: Any?) {
    sink = null
  }

  private fun songs(call: MethodCall): List<Song> =
    call.argument<List<Map<String, Any?>>>("songs").orEmpty().map { song ->
      Song(
        key = song["key"] as String,
        url = song["url"] as String,
        title = song["title"] as String?,
        artist = song["artist"] as String?,
        album = song["album"] as String?,
      )
    }

  override fun onMethodCall(call: MethodCall, result: MethodChannel.Result) {
    val player = player ?: return result.error("gone", "the player is not attached", null)
    val done: (Result<Map<String, Any?>?>) -> Unit = { answer ->
      main.post {
        answer.fold(
          { fields -> result.success(fields) },
          { error -> result.error("player", error.message ?: error.toString(), null) },
        )
      }
    }
    when (call.method) {
      "setQueue" -> player.setQueue(
        songs(call),
        call.argument<Double>("at") ?: 0.0,
        call.argument<Boolean>("play") ?: false,
        done,
      )
      "setUpcoming" -> player.setUpcoming(songs(call), done)
      "play" -> player.play(done)
      "pause" -> player.pause(done)
      "seek" -> player.seek(call.argument<Double>("seconds") ?: 0.0, done)
      "stop" -> player.stop(done)
      "status" -> player.status(done)
      "setTransition" -> player.setTransition(call.argument<Double>("crossfade") ?: 0.0, done)
      "setOutput" -> player.setOutput(call.argument<Boolean>("bitPerfect") ?: false, done)
      "outputInfo" -> result.success(player.outputInfo())
      else -> result.notImplemented()
    }
  }
}
