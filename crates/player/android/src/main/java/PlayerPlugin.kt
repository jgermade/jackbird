// The page's side of the phone's player (E6b): Tauri's plugin, whose commands the page calls
// (src/lib/phone-audio.ts) and whose events it hears. The player itself is PhonePlayer (core/,
// shared with the Flutter app's plugin since P6 step 6); this hands it the page's calls and hands
// the page what it says, and answers the folders' calls (E6b-D9) and the page's edges.

package es.germade.jackbird.player

import android.app.Activity
import android.content.Intent
import android.net.Uri
import android.provider.DocumentsContract
import androidx.activity.result.ActivityResult
import app.tauri.annotation.ActivityCallback
import app.tauri.plugin.JSArray
import java.util.concurrent.Executors
import android.util.Base64
import android.webkit.WebView
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Channel
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin

/** A song: the page's key for it, its media URL, and what the lock screen shows (PhonePlayer's Song). */
@InvokeArg
class SongArg {
  lateinit var key: String
  lateinit var url: String
  var title: String? = null
  var artist: String? = null
  var album: String? = null
  /** The cover, as a data: URL. */
  var cover: String? = null
}

@InvokeArg
class QueueArgs {
  /** The song to play, then the ones ahead of it. */
  lateinit var songs: Array<SongArg>
  /** Where in the first song, in seconds, and whether it plays at once. */
  var at: Double = 0.0
  var play: Boolean = false
}

@InvokeArg
class UpcomingArgs {
  lateinit var songs: Array<SongArg>
}

@InvokeArg
class PickArgs {
  /** Where the picker opens (a folder's `content://` address), if anywhere in particular. */
  var initial: String? = null
  /**
   * Whether the app keeps the folder's permission across restarts (a folder opened as a root); not
   * for an upload, whose grant lasts while the app runs, so uploads do not pile up kept grants.
   */
  var keep: Boolean = true
}

@InvokeArg
class TreeArgs {
  lateinit var tree: String
}

@InvokeArg
class TreePathArgs {
  lateinit var tree: String
  var path: String = ""
}

@InvokeArg
class TreeWriteArgs {
  lateinit var tree: String
  var path: String = ""
  /** The bytes, in base64. */
  var data: String = ""
}

@InvokeArg
class TreeRenameArgs {
  lateinit var tree: String
  var from: String = ""
  var to: String = ""
}

@InvokeArg
class TreeUploadArgs {
  lateinit var tree: String
  var path: String = ""
  /** Where it goes: the service's `…/api/library/upload?path=…` address. */
  var url: String = ""
  /** The session's `Authorization` header, if there is one. */
  var authorization: String? = null
  /** Hears `{ sent }`, the bytes sent so far, as they go (now and then, not at every piece). */
  var progress: Channel? = null
}

@InvokeArg
class TreeOpenArgs {
  lateinit var tree: String
  var path: String = ""
  var write: Boolean = false
}

@InvokeArg
class OutputArgs {
  var bitPerfect: Boolean = false
}

@InvokeArg
class MixerArgs {
  var rate: Int = 0
  var channels: Int = 0
  /** The samples by name, best first (BitPerfect.encodingOf); none: Android's own mixer again. */
  var samples: List<String> = listOf()
}

@InvokeArg
class TransitionArgs {
  /** The crossfade's length in seconds (0: none, as it always was, or gapless). */
  var crossfade: Double = 0.0
}

@InvokeArg
class MutedArgs {
  var muted: Boolean = false
}

@InvokeArg
class SeekArgs {
  var seconds: Double = 0.0
}

@TauriPlugin
class PlayerPlugin(private val activity: Activity) : Plugin(activity) {
  /** The phone's folders (E6b-D9), worked on one call at a time off the main thread. */
  private val folders = Folders(activity.contentResolver)
  private val worker = Executors.newSingleThreadExecutor()
  /** Uploads, one at a time, on their own thread: a long one does not hold up the folders' work. */
  private val uploader = Executors.newSingleThreadExecutor()
  /** jackbird's own player's mixer requests, apart from the folders' (a long walk does not hold them). */
  private val mixing = Executors.newSingleThreadExecutor()
  /** The player (PhonePlayer, core/); what it says, the page hears as the plugin's events. */
  private val player = PhonePlayer(activity) { event, fields -> trigger(event, json(fields)) }
  /** Whether the phone charges (core/Charging.kt): the page tells the engine's host (lib/charging.ts). */
  private val charging = Charging(activity) { on -> trigger("charging", JSObject().apply { put("charging", on) }) }

  /**
   * The system's bars and the camera's cutout over the page, in CSS pixels (Android draws apps edge
   * to edge); and `keyboard`, how much of the page's bottom the on-screen keyboard covers (0 while
   * it is down).
   */
  @Volatile private var safe = JSObject().apply {
    put("top", 0.0)
    put("right", 0.0)
    put("bottom", 0.0)
    put("left", 0.0)
    put("keyboard", 0.0)
  }

  override fun load(webView: WebView) {
    super.load(webView)
    // What covers the page's edges: the status bar, the camera's cutout, the navigation bar. The page
    // keeps clear of them (src/lib/safe-area.ts); the webview's own reading of them is not relied on.
    // And the keyboard: edge to edge, the webview keeps its size and the keyboard lies over it, so
    // the page is told how much of the webview it covers (none, if the window was made smaller).
    ViewCompat.setOnApplyWindowInsetsListener(webView) { view, insets ->
      val edges = insets.getInsets(WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout())
      val ime = insets.getInsets(WindowInsetsCompat.Type.ime()).bottom
      val place = IntArray(2)
      view.getLocationInWindow(place)
      val covered = maxOf(0, place[1] + view.height - (view.rootView.height - ime))
      val density = view.resources.displayMetrics.density
      safe = JSObject().apply {
        put("top", edges.top / density)
        put("right", edges.right / density)
        put("bottom", edges.bottom / density)
        put("left", edges.left / density)
        put("keyboard", (if (ime > 0) covered else 0) / density)
      }
      trigger("insets", safe)
      insets
    }
    ViewCompat.requestApplyInsets(webView)
    charging.start()
  }

  /** Whether the phone charges now (`charging` absent: not known yet); then the `charging` event. */
  @Command
  fun charging(invoke: Invoke) = invoke.resolve(JSObject().apply { charging.now?.let { put("charging", it) } })

  /** A call answered as PhonePlayer answers it. */
  private fun done(invoke: Invoke): Done = { result ->
    result.fold(
      { fields -> if (fields == null) invoke.resolve() else invoke.resolve(json(fields)) },
      { error -> invoke.reject(error.message ?: error.toString()) },
    )
  }

  @Command
  fun spectrum(invoke: Invoke) = player.spectrum(done(invoke))

  /** What covers the page's edges now (`insets` events follow each change). */
  @Command
  fun safeArea(invoke: Invoke) {
    invoke.resolve(safe)
  }

  // ─── The phone's folders (E6b-D9) ───────────────────────────────────────────

  /** Runs folder work off the main thread; an exception rejects the call with its message. */
  private fun work(invoke: Invoke, job: () -> Unit) = work(invoke, worker, job)

  private fun work(invoke: Invoke, thread: java.util.concurrent.Executor, job: () -> Unit) {
    thread.execute {
      try {
        job()
      } catch (error: Exception) {
        invoke.reject(error.message ?: error.toString(), if (error is java.io.FileNotFoundException) "missing" else "io")
      }
    }
  }

  private fun statJson(found: Found): JSObject = JSObject().apply {
    put("kind", if (found.folder) "directory" else "file")
    put("size", found.size)
    put("mtime", found.mtime)
  }

  private fun entryJson(found: Found): JSObject = JSObject().apply {
    put("name", found.name)
    put("path", found.path)
    put("kind", if (found.folder) "directory" else "file")
    put("stat", statJson(found))
  }

  /**
   * Android's folder picker: the person chooses a folder, and the app keeps the permission for that
   * folder alone (read and write), across restarts. `{ tree, name }`, or `{ tree: null }` when cancelled.
   */
  @Command
  fun pickFolder(invoke: Invoke) {
    val args = invoke.parseArgs(PickArgs::class.java)
    val intent = Intent(Intent.ACTION_OPEN_DOCUMENT_TREE).addFlags(
      Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION or Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION
    )
    args.initial?.let { intent.putExtra(DocumentsContract.EXTRA_INITIAL_URI, Uri.parse(it)) }
    startActivityForResult(invoke, intent, "folderPicked")
  }

  @ActivityCallback
  fun folderPicked(invoke: Invoke, result: ActivityResult) {
    val tree = result.data?.data
    if (result.resultCode != Activity.RESULT_OK || tree == null) {
      invoke.resolve(JSObject().apply { put("tree", null as String?) })
      return
    }
    val keep = invoke.parseArgs(PickArgs::class.java).keep
    work(invoke) {
      if (keep) activity.contentResolver.takePersistableUriPermission(tree, Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION)
      invoke.resolve(JSObject().apply {
        put("tree", tree.toString())
        put("name", folders.name(tree))
      })
    }
  }

  /** A folder kept from before: its name while the permission lasts; refused once it is gone. */
  @Command
  fun folderCheck(invoke: Invoke) {
    val args = invoke.parseArgs(TreeArgs::class.java)
    work(invoke) {
      val tree = Uri.parse(args.tree)
      if (!folders.granted(tree)) throw java.io.FileNotFoundException("no permission for ${args.tree}")
      invoke.resolve(JSObject().apply { put("name", folders.name(tree)) })
    }
  }

  @Command
  fun folderWalk(invoke: Invoke) {
    val args = invoke.parseArgs(TreeArgs::class.java)
    work(invoke) {
      val files = JSArray()
      for (found in folders.walk(Uri.parse(args.tree))) files.put(JSObject().apply {
        put("path", found.path)
        put("stat", statJson(found))
      })
      invoke.resolve(JSObject().apply { put("files", files) })
    }
  }

  @Command
  fun folderList(invoke: Invoke) {
    val args = invoke.parseArgs(TreePathArgs::class.java)
    work(invoke) {
      val entries = JSArray()
      for (found in folders.list(Uri.parse(args.tree), args.path)) entries.put(entryJson(found))
      invoke.resolve(JSObject().apply { put("entries", entries) })
    }
  }

  @Command
  fun folderStat(invoke: Invoke) {
    val args = invoke.parseArgs(TreePathArgs::class.java)
    work(invoke) {
      val found = folders.stat(Uri.parse(args.tree), args.path)
      invoke.resolve(JSObject().apply { put("stat", found?.let { statJson(it) }) })
    }
  }

  @Command
  fun folderRead(invoke: Invoke) {
    val args = invoke.parseArgs(TreePathArgs::class.java)
    work(invoke) {
      val bytes = folders.read(Uri.parse(args.tree), args.path)
      invoke.resolve(JSObject().apply { put("data", Base64.encodeToString(bytes, Base64.NO_WRAP)) })
    }
  }

  @Command
  fun folderWrite(invoke: Invoke) {
    val args = invoke.parseArgs(TreeWriteArgs::class.java)
    work(invoke) {
      folders.write(Uri.parse(args.tree), args.path, Base64.decode(args.data, Base64.DEFAULT))
      invoke.resolve()
    }
  }

  @Command
  fun folderDelete(invoke: Invoke) {
    val args = invoke.parseArgs(TreePathArgs::class.java)
    work(invoke) {
      folders.delete(Uri.parse(args.tree), args.path)
      invoke.resolve()
    }
  }

  @Command
  fun folderRename(invoke: Invoke) {
    val args = invoke.parseArgs(TreeRenameArgs::class.java)
    work(invoke) {
      folders.rename(Uri.parse(args.tree), args.from, args.to)
      invoke.resolve()
    }
  }

  @Command
  fun folderMkdir(invoke: Invoke) {
    val args = invoke.parseArgs(TreePathArgs::class.java)
    work(invoke) {
      folders.mkdir(Uri.parse(args.tree), args.path)
      invoke.resolve()
    }
  }

  /**
   * Sends one of the folder's files to the service (an upload to the family library): `POST`, its
   * bytes as they are read, never all at once in memory, with the session's `Authorization`; the
   * bytes sent told on `progress` as they go.
   * Resolves with the service's answer, whatever it is (`{ status, body }`); rejects when the
   * service could not be reached or the file not sent, so the page can try another address.
   */
  @Command
  fun folderUpload(invoke: Invoke) {
    val args = invoke.parseArgs(TreeUploadArgs::class.java)
    work(invoke, uploader) {
      val tree = Uri.parse(args.tree)
      val size = folders.stat(tree, args.path)?.size ?: throw java.io.FileNotFoundException(args.path)
      val connection = java.net.URL(args.url).openConnection() as java.net.HttpURLConnection
      try {
        connection.requestMethod = "POST"
        connection.doOutput = true
        connection.connectTimeout = 5_000
        connection.readTimeout = 120_000
        connection.setRequestProperty("Content-Type", "application/octet-stream")
        args.authorization?.let { connection.setRequestProperty("Authorization", it) }
        // Its length when the provider knows it; in pieces when it does not.
        if (size > 0) connection.setFixedLengthStreamingMode(size) else connection.setChunkedStreamingMode(64 * 1024)
        folders.input(tree, args.path).use { input ->
          connection.outputStream.use { output ->
            // Told to the page every 256 KB or so and at the end, not at every 64 KB piece.
            val buffer = ByteArray(64 * 1024)
            var sent = 0L
            var told = 0L
            while (true) {
              val read = input.read(buffer)
              if (read < 0) break
              output.write(buffer, 0, read)
              sent += read
              if (sent - told >= 256 * 1024) {
                told = sent
                args.progress?.send(JSObject().apply { put("sent", sent) })
              }
            }
            output.flush()
            if (sent != told) args.progress?.send(JSObject().apply { put("sent", sent) })
          }
        }
        val status = connection.responseCode
        val body = (if (status >= 400) connection.errorStream else connection.inputStream)
          ?.use { it.readBytes().toString(Charsets.UTF_8) } ?: ""
        invoke.resolve(JSObject().apply {
          put("status", status)
          put("body", body)
        })
      } finally {
        connection.disconnect()
      }
    }
  }

  /**
   * The picture the clipboard holds (an image copied in another app: Android hands it over as a
   * `content://` address the app may read while it has the focus), for the picture crop's Paste key:
   * `{ type, data }` (base64), or nulls when it holds none. The webview itself has no clipboard to read.
   */
  @Command
  fun clipboardImage(invoke: Invoke) {
    work(invoke) {
      val clipboard = activity.getSystemService(android.content.Context.CLIPBOARD_SERVICE) as android.content.ClipboardManager
      val clip = clipboard.primaryClip
      var found: Pair<String, ByteArray>? = null
      if (clip != null) {
        val described = (0 until clip.description.mimeTypeCount).map { clip.description.getMimeType(it) }.firstOrNull { it.startsWith("image/") }
        for (index in 0 until clip.itemCount) {
          val uri = clip.getItemAt(index).uri ?: continue
          val type = activity.contentResolver.getType(uri)?.takeIf { it.startsWith("image/") } ?: described ?: continue
          val bytes = activity.contentResolver.openInputStream(uri)?.use { it.readBytes() } ?: continue
          found = type to bytes
          break
        }
      }
      invoke.resolve(JSObject().apply {
        put("type", found?.first)
        put("data", found?.second?.let { Base64.encodeToString(it, Base64.NO_WRAP) })
      })
    }
  }

  /** A file's `content://` address, which the player plays. */
  @Command
  fun folderAddress(invoke: Invoke) {
    val args = invoke.parseArgs(TreePathArgs::class.java)
    work(invoke) {
      invoke.resolve(JSObject().apply { put("address", folders.address(Uri.parse(args.tree), args.path)) })
    }
  }

  /**
   * Opens a file for Rust's tag engine, and gives up the descriptor to it: Rust owns it and closes it.
   * Called by Rust alone (`tauri_plugin_jackbird_player::open_file`), never by the page: it is not
   * among the plugin's permissions, so a descriptor's number never comes from the page.
   */
  @Command
  fun folderDetach(invoke: Invoke) {
    val args = invoke.parseArgs(TreeOpenArgs::class.java)
    work(invoke) {
      invoke.resolve(JSObject().apply { put("fd", folders.detachFile(Uri.parse(args.tree), args.path, args.write)) })
    }
  }

  /**
   * A new file beside one of the folder's, for a save whose tags no longer fit (E6b-D9's second
   * part), opened for Rust and its descriptor given up: `{ path, fd }`. Rust alone calls it, as
   * `folderDetach`; it is not among the plugin's permissions.
   */
  @Command
  fun folderBeside(invoke: Invoke) {
    val args = invoke.parseArgs(TreePathArgs::class.java)
    work(invoke) {
      val (path, fd) = folders.detachBeside(Uri.parse(args.tree), args.path)
      invoke.resolve(JSObject().apply {
        put("path", path)
        put("fd", fd)
      })
    }
  }

  /** The file written beside one put in its place (`from` over `to`). Rust alone calls it, after checking the new file. */
  @Command
  fun folderReplace(invoke: Invoke) {
    val args = invoke.parseArgs(TreeRenameArgs::class.java)
    work(invoke) {
      folders.replace(Uri.parse(args.tree), args.from, args.to)
      invoke.resolve()
    }
  }

  /**
   * jackbird's own player's mixer (crates/audio's phone output, through src-tauri/src/own.rs): the
   * USB DAC's mixer set for a song's format, `{ rate, channels, samples }`, answered `{ taken,
   * device, deviceId, usb, offered }` (BitPerfect.mixerFor, as the Flutter app's PlayerChannel).
   * Called by Rust alone, as `folderDetach`; not among the plugin's permissions.
   */
  @Command
  fun mixer(invoke: Invoke) {
    val args = invoke.parseArgs(MixerArgs::class.java)
    work(invoke, mixing) {
      val answer = JSObject()
      try {
        val mixed = BitPerfect.mixerFor(activity, args.rate, args.channels, args.samples)
        if (mixed.taken != null) answer.put("taken", mixed.taken)
        answer.put("device", mixed.device)
        answer.put("deviceId", mixed.deviceId)
        answer.put("usb", mixed.usb)
        answer.put("offered", mixed.offered)
      } catch (error: Exception) {
        // The mixer's preference is a nicety: the song goes through Android's mixer.
        android.util.Log.w("jackbird", "bit-perfect (own player): could not set the mixer's format", error)
        answer.put("device", "Android")
        answer.put("deviceId", -1)
        answer.put("usb", false)
        answer.put("offered", "")
      }
      invoke.resolve(answer)
    }
  }

  /**
   * The gain jackbird's own player applies while a song goes bit-perfect: the phone's media volume
   * on the DAC, as Volume.kt follows it (1 at its top, and when it follows nothing). Rust alone
   * calls it.
   */
  @Command
  fun gain(invoke: Invoke) = invoke.resolve(JSObject().apply { put("gain", Volume.gain.toDouble()) })

  @Command
  fun setOutput(invoke: Invoke) = player.setOutput(invoke.parseArgs(OutputArgs::class.java).bitPerfect, done(invoke))

  @Command
  fun setTransition(invoke: Invoke) = player.setTransition(invoke.parseArgs(TransitionArgs::class.java).crossfade, done(invoke))

  @Command
  fun setMuted(invoke: Invoke) = player.setMuted(invoke.parseArgs(MutedArgs::class.java).muted, done(invoke))

  @Command
  fun outputInfo(invoke: Invoke) = invoke.resolve(json(player.outputInfo()))

  @Command
  fun setQueue(invoke: Invoke) {
    val args = invoke.parseArgs(QueueArgs::class.java)
    player.setQueue(args.songs.map(::songOf), args.at, args.play, done(invoke))
  }

  @Command
  fun setUpcoming(invoke: Invoke) = player.setUpcoming(invoke.parseArgs(UpcomingArgs::class.java).songs.map(::songOf), done(invoke))

  @Command
  fun play(invoke: Invoke) = player.play(done(invoke))

  @Command
  fun pause(invoke: Invoke) = player.pause(done(invoke))

  @Command
  fun seek(invoke: Invoke) = player.seek(invoke.parseArgs(SeekArgs::class.java).seconds, done(invoke))

  @Command
  fun stop(invoke: Invoke) = player.stop(done(invoke))

  @Command
  fun status(invoke: Invoke) = player.status(done(invoke))
}

private fun songOf(song: SongArg) = Song(song.key, song.url, song.title, song.artist, song.album, song.cover)

/** PhonePlayer's fields as the page's JSON: maps and lists within, and no key for a value that is none. */
private fun json(fields: Map<String, Any?>): JSObject = JSObject().apply {
  for ((key, value) in fields) if (value != null) put(key, jsonValue(value))
}

private fun jsonValue(value: Any): Any = when (value) {
  is Map<*, *> -> json(value.entries.associate { (key, inner) -> key.toString() to inner })
  is List<*> -> JSArray().apply { value.forEach { if (it == null) put(null as Any?) else put(jsonValue(it)) } }
  else -> value
}
