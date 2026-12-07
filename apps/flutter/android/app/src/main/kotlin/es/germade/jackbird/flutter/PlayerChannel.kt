// The phone's player and folders for the Flutter app (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md,
// P6 step 6): a Flutter plugin over PhonePlayer and Folders (crates/player/android/core, which
// Tauri's plugin drives too). The engine's player (rust/src/phone.rs) and its phone's folders
// (rust/src/tree.rs) send their calls through Dart (lib/engine/phone.dart) on the `jackbird/player`
// channel; what the player says goes back on `jackbird/player/events` as `{ event, …fields }`.
// `pickFolder` is Android's folder picker: the folder chosen is kept (its permission taken for
// good), and its `content://` address given.

package es.germade.jackbird.flutter

import android.app.Activity
import android.content.Intent
import android.net.Uri
import android.provider.DocumentsContract
import android.os.Handler
import android.os.Looper
import es.germade.jackbird.player.Folders
import es.germade.jackbird.player.Found
import es.germade.jackbird.player.PhonePlayer
import es.germade.jackbird.player.Song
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
  private var activity: ActivityPluginBinding? = null
  /** The picker's call, answered when the person has chosen (or not). */
  private var picking: MethodChannel.Result? = null
  private var calls: MethodChannel? = null
  private var events: EventChannel? = null
  private var sink: EventChannel.EventSink? = null
  private var player: PhonePlayer? = null

  override fun onAttachedToEngine(binding: FlutterPlugin.FlutterPluginBinding) {
    folders = Folders(binding.applicationContext.contentResolver)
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
          else -> mapOf("error" to "$method is not a folder's call")
        }
      } catch (error: Exception) {
        mapOf("error" to (error.message ?: error.toString()), "missing" to (error is FileNotFoundException))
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
      "pickFolder" -> pickFolder(call.argument<String>("initial"), result)
      else -> result.notImplemented()
    }
  }

  private companion object {
    /** The folder picker's request. */
    const val PICK = 0x6a62

    /** The spectrum's answer with its bins (0-255) as bytes. */
    fun binsAsBytes(fields: Map<String, Any?>): Map<String, Any?> {
      val bins = fields["bins"] as? List<*> ?: return fields
      return fields + ("bins" to ByteArray(bins.size) { ((bins[it] as? Int) ?: 0).toByte() })
    }
  }
}
