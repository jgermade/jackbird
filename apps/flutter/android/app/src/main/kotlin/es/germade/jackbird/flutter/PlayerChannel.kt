// The phone's player and folders for the Flutter app (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md,
// P6 step 6): a Flutter plugin over PhonePlayer and Folders (crates/player/android/core, which
// Tauri's plugin drives too). The engine's player (rust/src/phone.rs) and its phone's folders
// (rust/src/tree.rs) send their calls through Dart (lib/engine/phone.dart) on the `jackbird/player`
// channel; what the player says goes back on `jackbird/player/events` as `{ event, …fields }`.
// `pickFolder` is Android's folder picker: the folder chosen is kept (its permission taken for
// good), and its `content://` address given. `mixer` is jackbird's own player's (M0: crates/audio
// through AAudio, rust/src/own.rs): the USB DAC's mixer asked for a song's format, without Media3;
// the phone's volume goes back as the `gain` event while a song goes bit-perfect. `checkAsked` is
// the check scripts/dac-check.mjs starts the app with (`--es jackbird.check`), given once, and only
// with the key that `adb` alone could have left in a system property. Whether the phone charges goes
// back as the `charging` event (core/Charging.kt), and `charging` says how it is now: a phone
// classifies its folders' songs only while it charges, unless the person says otherwise.

package es.germade.jackbird.flutter

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.provider.DocumentsContract
import android.os.Handler
import android.os.Looper
import es.germade.jackbird.player.BitPerfect
import es.germade.jackbird.player.Charging
import es.germade.jackbird.player.Folders
import es.germade.jackbird.player.Found
import es.germade.jackbird.player.PhonePlayer
import es.germade.jackbird.player.Song
import es.germade.jackbird.player.Volume
import io.flutter.embedding.engine.plugins.FlutterPlugin
import io.flutter.embedding.engine.plugins.activity.ActivityAware
import io.flutter.embedding.engine.plugins.activity.ActivityPluginBinding
import io.flutter.plugin.common.PluginRegistry
import java.io.FileNotFoundException
import java.util.concurrent.Executors
import io.flutter.plugin.common.EventChannel
import io.flutter.plugin.common.MethodCall
import io.flutter.plugin.common.MethodChannel

class PlayerChannel :
  FlutterPlugin,
  ActivityAware,
  PluginRegistry.ActivityResultListener,
  MethodChannel.MethodCallHandler,
  EventChannel.StreamHandler {
  private val main = Handler(Looper.getMainLooper())
  /** The phone's folders, worked on one call at a time off the main thread. */
  private var folders: Folders? = null
  private val worker = Executors.newSingleThreadExecutor()
  /** The own player's mixer requests, apart from the folders' (a long walk does not hold them). */
  private val mixing = Executors.newSingleThreadExecutor()
  private var context: Context? = null
  private var activity: ActivityPluginBinding? = null
  /** The picker's call, answered when the person has chosen (or not). */
  private var picking: MethodChannel.Result? = null
  private var calls: MethodChannel? = null
  private var events: EventChannel? = null
  private var sink: EventChannel.EventSink? = null
  private var player: PhonePlayer? = null
  private var charging: Charging? = null

  override fun onAttachedToEngine(binding: FlutterPlugin.FlutterPluginBinding) {
    context = binding.applicationContext
    folders = Folders(binding.applicationContext.contentResolver)
    Volume.onGain = { gain -> main.post { sink?.success(mapOf("event" to "gain", "gain" to gain.toDouble())) } }
    player = PhonePlayer(binding.applicationContext) { event, fields ->
      // Told on whatever thread the player says it; the channel is the main thread's.
      main.post { sink?.success(fields + ("event" to event)) }
    }
    calls = MethodChannel(binding.binaryMessenger, "jackbird/player").also { it.setMethodCallHandler(this) }
    events = EventChannel(binding.binaryMessenger, "jackbird/player/events").also { it.setStreamHandler(this) }
    charging = Charging(binding.applicationContext) { on ->
      main.post { sink?.success(mapOf("event" to "charging", "charging" to on)) }
    }.also { it.start() }
  }

  override fun onDetachedFromEngine(binding: FlutterPlugin.FlutterPluginBinding) {
    Volume.onGain = null
    charging?.stop()
    charging = null
    calls?.setMethodCallHandler(null)
    events?.setStreamHandler(null)
    calls = null
    events = null
    sink = null
  }

  override fun onAttachedToActivity(binding: ActivityPluginBinding) {
    activity = binding
    binding.addActivityResultListener(this)
  }

  override fun onDetachedFromActivityForConfigChanges() = onDetachedFromActivity()

  override fun onReattachedToActivityForConfigChanges(binding: ActivityPluginBinding) = onAttachedToActivity(binding)

  override fun onDetachedFromActivity() {
    activity?.removeActivityResultListener(this)
    activity = null
  }

  /**
   * Android's folder picker, opened at `initial` (a `content://` address) when one is given, as
   * Tauri's is; the folder chosen is kept for good (read and write).
   */
  private fun pickFolder(initial: String?, result: MethodChannel.Result) {
    val activity = activity?.activity ?: return result.error("gone", "no activity to pick from", null)
    picking?.success(null)
    picking = result
    val intent = Intent(Intent.ACTION_OPEN_DOCUMENT_TREE).addFlags(
      Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION or Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION
    )
    initial?.let { intent.putExtra(DocumentsContract.EXTRA_INITIAL_URI, Uri.parse(it)) }
    activity.startActivityForResult(intent, PICK)
  }

  override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?): Boolean {
    if (requestCode != PICK) return false
    val result = picking ?: return true
    picking = null
    val tree = data?.data
    if (resultCode != Activity.RESULT_OK || tree == null) {
      result.success(null)
      return true
    }
    val resolver = activity?.activity?.contentResolver
    worker.execute {
      try {
        resolver?.takePersistableUriPermission(tree, Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION)
        main.post { result.success(tree.toString()) }
      } catch (error: Exception) {
        main.post { result.error("folder", error.message ?: error.toString(), null) }
      }
    }
    return true
  }

  private fun entry(found: Found): Map<String, Any?> = mapOf(
    "path" to found.path,
    "name" to found.name,
    "folder" to found.folder,
    "size" to found.size,
    "mtime" to found.mtime,
  )

  /**
   * Something asked of a folder (rust/src/tree.rs): `{ method, tree, path, to, data, write }`,
   * answered `{ error, missing, entries, data, text, fd }`. A descriptor opened is detached for Rust,
   * which owns it from then on (jackbird-phone-fd).
   */
  private fun folder(call: MethodCall, result: MethodChannel.Result) {
    val folders = folders ?: return result.error("gone", "the folders are not attached", null)
    val method = call.argument<String>("method") ?: ""
    val tree = Uri.parse(call.argument<String>("tree") ?: "")
    val path = call.argument<String>("path") ?: ""
    val to = call.argument<String>("to") ?: ""
    worker.execute {
      val answer: Map<String, Any?> = try {
        when (method) {
          "check" -> {
            if (!folders.granted(tree)) throw FileNotFoundException("no permission for $tree")
            mapOf("text" to folders.name(tree))
          }
          "walk" -> mapOf("entries" to folders.walk(tree).map(::entry))
          "list" -> mapOf("entries" to folders.list(tree, path).map(::entry))
          "stat" -> mapOf("entries" to listOfNotNull(folders.stat(tree, path)?.let(::entry)))
          "read" -> mapOf("data" to folders.read(tree, path))
          "write" -> {
            folders.write(tree, path, call.argument<ByteArray>("data") ?: ByteArray(0))
            emptyMap()
          }
          "delete" -> {
            folders.delete(tree, path)
            emptyMap()
          }
          "rename" -> {
            folders.rename(tree, path, to)
            emptyMap()
          }
          "mkdir" -> {
            folders.mkdir(tree, path)
            emptyMap()
          }
          "open" -> mapOf("fd" to folders.detachFile(tree, path, call.argument<Boolean>("write") ?: false))
          "beside" -> folders.detachBeside(tree, path).let { (beside, fd) -> mapOf("text" to beside, "fd" to fd) }
          "replace" -> {
            folders.replace(tree, path, to)
            emptyMap()
          }
          "address" -> mapOf("text" to folders.address(tree, path))
          // A song's file by its `content://` address (`path`), for jackbird's own player.
          "media" -> mapOf("fd" to folders.detachAddress(path))
          else -> mapOf("error" to "$method is not a folder's call")
        }
      } catch (error: Exception) {
        mapOf("error" to (error.message ?: error.toString()), "missing" to (error is FileNotFoundException))
      }
      main.post { result.success(answer) }
    }
  }

  /**
   * jackbird's own player's mixer (rust/src/own.rs): `{ rate, channels, samples }` (the samples by
   * name, best first; none: Android's own mixer), answered `{ taken, device, deviceId, usb, offered }`.
   */
  private fun mixer(call: MethodCall, result: MethodChannel.Result) {
    val context = context ?: return result.error("gone", "the plugin is not attached", null)
    val rate = call.argument<Int>("rate") ?: 0
    val channels = call.argument<Int>("channels") ?: 0
    val samples = call.argument<List<String>>("samples").orEmpty()
    mixing.execute {
      val answer: Map<String, Any?> = try {
        val mixed = BitPerfect.mixerFor(context, rate, channels, samples)
        mapOf(
          "taken" to mixed.taken,
          "device" to mixed.device,
          "deviceId" to mixed.deviceId,
          "usb" to mixed.usb,
          "offered" to mixed.offered,
        )
      } catch (error: Exception) {
        // The mixer's preference is a nicety: the song goes through Android's mixer.
        android.util.Log.w("jackbird", "bit-perfect (own player): could not set the mixer's format", error)
        mapOf("device" to "Android", "deviceId" to -1, "usb" to false, "offered" to "")
      }
      main.post { result.success(answer) }
    }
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
        cover = song["cover"] as String?,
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
      // The bins as bytes (a Uint8List in Dart), not a list of 4096 numbers each boxed and coded on
      // its own, many times a second; made so on the analyser's thread, not the main one.
      "spectrum" -> player.spectrum { answer -> done(answer.map { fields -> fields?.let { binsAsBytes(it) } }) }
      "outputInfo" -> result.success(player.outputInfo())
      "folder" -> folder(call, result)
      "mixer" -> mixer(call, result)
      "pickFolder" -> pickFolder(call.argument<String>("initial"), result)
      "checkAsked" -> result.success(checkAsked())
      "charging" -> result.success(charging?.now)
      else -> result.notImplemented()
    }
  }

  /**
   * The check the app was started with (`jackbird.check`, scripts/dac-check.mjs), given once; none
   * unless the intent's key is the one in the system property `debug.jackbird.check`, which `adb`'s
   * shell may write and an app may not: otherwise any app could start jackbird with a check that
   * connects it to a server of its choosing. (Whether debugging is on cannot be asked: since
   * Android 17 an app reads it as off.)
   */
  private fun checkAsked(): String? {
    val intent = activity?.activity?.intent ?: return null
    val asked = intent.getStringExtra(CHECK) ?: return null
    intent.removeExtra(CHECK)
    val key = intent.getStringExtra(CHECK_KEY)
    intent.removeExtra(CHECK_KEY)
    if (key.isNullOrEmpty() || key != property(CHECK_PROPERTY)) {
      // Its words are read by scripts/dac-check.mjs.
      android.util.Log.w("jackbird", "check: refused, its key is not the one adb set")
      return null
    }
    return asked
  }

  /** A system property's value, by the system's own `getprop` (an app has no public call for it). */
  private fun property(name: String): String? =
    try {
      ProcessBuilder("/system/bin/getprop", name).start().inputStream.bufferedReader().use { it.readText().trim() }
    } catch (_: java.io.IOException) {
      null
    }

  private companion object {
    /** The launch intent's extra with the check to run (base64 JSON). */
    const val CHECK = "jackbird.check"

    /** The extra with the check's key, and the property `adb` leaves the same key in. */
    const val CHECK_KEY = "jackbird.check.key"
    const val CHECK_PROPERTY = "debug.jackbird.check"

    /** The folder picker's request. */
    const val PICK = 0x6a62

    /** The spectrum's answer with its bins (0-255) as bytes. */
    fun binsAsBytes(fields: Map<String, Any?>): Map<String, Any?> {
      val bins = fields["bins"] as? List<*> ?: return fields
      return fields + ("bins" to ByteArray(bins.size) { ((bins[it] as? Int) ?: 0).toByte() })
    }
  }
}
