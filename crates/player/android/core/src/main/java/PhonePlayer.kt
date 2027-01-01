// The phone's player for whichever app holds it (P6 step 6): what Tauri's plugin did with
// PlayerService's player (E6b), without Tauri, so the Flutter app's plugin drives the same player
// the same way. It hands the player the song to play and the songs ahead of it, all at once, since
// the app may not be able to ask for the next one in the background (E6-D1 c); the player goes
// through them by itself and says so. What it says goes to `told` as an event's name and its
// fields (maps, lists, strings, numbers, booleans: what both hosts' messages carry).

package es.germade.jackbird.player

import android.content.Context
import android.os.Handler
import android.os.Looper
import android.util.Base64
import androidx.media3.common.C
import androidx.media3.common.Format
import androidx.media3.common.MediaItem
import androidx.media3.common.MediaMetadata
import androidx.media3.common.MimeTypes
import androidx.media3.common.PlaybackException
import androidx.media3.common.Player
import androidx.media3.common.Tracks
import java.util.concurrent.Executors

/** A song: the app's key for it, its address (a file's path, a `content://` or an `http` one), and what the lock screen shows. */
class Song(
  val key: String,
  val url: String,
  val title: String? = null,
  val artist: String? = null,
  val album: String? = null,
  /** The cover, as a data: URL. */
  val cover: String? = null,
)

/** How a call ends: its answer (fields, or none), or why it failed. */
typealias Done = (Result<Map<String, Any?>?>) -> Unit

class PhonePlayer(private val context: Context, private val told: (String, Map<String, Any?>) -> Unit) {
  private val main = Handler(Looper.getMainLooper())
  /** The spectrum's bins, off the main thread (see `spectrum`). */
  private val analyser = Executors.newSingleThreadExecutor()
  private var player: Player? = null

  /** The player's queue, where it was in it and at what time (ms): what a player made anew gets back. */
  private class Kept(val items: List<MediaItem>, val index: Int, val position: Long)

  /**
   * The queue as the player last had it. Paused, the service is no longer in the foreground, and
   * Android stops it a minute or so after the app leaves the screen: its player is released with its
   * queue, and the next play (the person back in the app) starts a service with an empty player,
   * which played nothing while the app thought it played (the owner's report, 2026-11-23). The
   * new player is given this queue back, paused where it was (`withPlayer`).
   */
  private var kept: Kept? = null

  private fun keep(player: Player) {
    kept = if (player.mediaItemCount == 0) null else Kept(
      (0 until player.mediaItemCount).map { player.getMediaItemAt(it) },
      player.currentMediaItemIndex,
      player.currentPosition
    )
  }

  private val listener = object : Player.Listener {
    override fun onIsPlayingChanged(isPlaying: Boolean) {
      player?.let { keep(it) }
      send("state")
    }

    override fun onPlayWhenReadyChanged(playWhenReady: Boolean, reason: Int) {
      player?.let { keep(it) }
      send("state")
    }

    override fun onPlaybackStateChanged(playbackState: Int) {
      if (playbackState == Player.STATE_READY) send("state")
      if (playbackState == Player.STATE_ENDED) send("ended")
    }

    // The next song started: by itself, or from the notification's or the lock screen's ⏭.
    override fun onMediaItemTransition(mediaItem: MediaItem?, reason: Int) {
      player?.let { keep(it) }
      if (mediaItem != null && reason != Player.MEDIA_ITEM_TRANSITION_REASON_PLAYLIST_CHANGED) send("advance")
    }

    // A song's tracks are known: its codec, depth and rate, for what sounds (E6b-D10).
    override fun onTracksChanged(tracks: Tracks) = sendSounding()

    override fun onPlayerError(error: PlaybackException) {
      told("failed", snapshot() + ("message" to "${error.errorCodeName}: ${error.message ?: ""}"))
    }
  }

  init {
    BitPerfect.listener = { main.post { sendSounding() } }
    // A crossfade moved the session to another player (PlayerService): its events are the ones
    // heard now, and the app moves on to its song.
    PlayerService.switched = { next ->
      if (player !== next) {
        player?.removeListener(listener)
        next.addListener(listener)
        player = next
      }
      keep(next)
      send("advance")
    }
  }

  /** What plays: its key, whether it plays (and is meant to), where it is and how long it is (seconds). */
  fun snapshot(): Map<String, Any?> {
    val player = player ?: return mapOf("playing" to false, "playWhenReady" to false, "position" to 0.0)
    val duration = player.duration
    return mapOf(
      "key" to player.currentMediaItem?.mediaId,
      "playing" to player.isPlaying,
      // Whether it is meant to play (false once paused, from the app or the notification).
      "playWhenReady" to player.playWhenReady,
      "position" to player.currentPosition / 1000.0,
      "duration" to if (duration > 0) duration / 1000.0 else null,
    )
  }

  private fun send(event: String) = told(event, snapshot())

  /** The audio format of the song playing, as its track says. */
  private fun songFormat(): Format? =
    player?.currentTracks?.groups?.firstOrNull { it.type == C.TRACK_TYPE_AUDIO && it.isSelected }?.let { group ->
      (0 until group.length).firstOrNull { group.isTrackSelected(it) }?.let { group.getTrackFormat(it) }
    }

  /**
   * What sounds (E6b-D10), as the desktop's output says it (src/lib/native-audio.ts' `started`): the
   * song's codec, depth and rate, and its way to the device: bit-perfect, bit-perfect but for the
   * phone's volume (below its top, applied by the sink: Volume.kt), or through Android's mixer.
   */
  private fun sendSounding() {
    val player = player ?: return
    val key = player.currentMediaItem?.mediaId ?: return
    val format = songFormat() ?: return
    val way = BitPerfect.way
    val codec = when (format.sampleMimeType) {
      MimeTypes.AUDIO_FLAC -> "FLAC"
      MimeTypes.AUDIO_MPEG -> "MP3"
      MimeTypes.AUDIO_AAC -> "AAC"
      MimeTypes.AUDIO_OPUS -> "Opus"
      MimeTypes.AUDIO_VORBIS -> "Vorbis"
      MimeTypes.AUDIO_ALAC -> "ALAC"
      MimeTypes.AUDIO_RAW, MimeTypes.AUDIO_WAV -> "WAV"
      else -> format.sampleMimeType?.substringAfter('/')?.uppercase() ?: "?"
    }
    val bits = when (format.pcmEncoding) {
      C.ENCODING_PCM_16BIT -> 16
      C.ENCODING_PCM_24BIT -> 24
      C.ENCODING_PCM_32BIT, C.ENCODING_PCM_FLOAT -> 32
      C.ENCODING_PCM_8BIT -> 8
      else -> 0
    }
    val rate = if (format.sampleRate > 0) format.sampleRate else way?.rate ?: 0
    told("sounding", mapOf(
      "key" to key,
      "codec" to codec,
      "format" to mapOf("rate" to rate, "channels" to format.channelCount, "bits" to bits),
      "route" to mapOf(
        "device" to (way?.device ?: "Android"),
        "mode" to if (way?.bitPerfect == true) "exclusive" else "shared",
        "rate" to (way?.rate ?: rate),
        "sample" to (way?.sample ?: ""),
        "fidelity" to if (way?.bitPerfect != true) "mixer" else if (Volume.atTop) "bit-perfect" else "volume",
      ),
      "offered" to (way?.offered ?: ""),
    ))
  }

  /**
   * The spectrum of what plays (Spectrum.kt): bins as Web Audio's analyser gives them, and the rate.
   * Worked out on a thread of its own: an 8192-sample FFT and its 4096 bins on the main thread,
   * many times a second, held the drawing back.
   */
  fun spectrum(done: Done) {
    analyser.execute {
      try {
        val bins = Spectrum.bins()
        done(Result.success(if (bins == null) mapOf("bins" to null) else mapOf("bins" to bins.toList(), "rate" to Spectrum.rate)))
      } catch (error: Exception) {
        done(Result.failure(error))
      }
    }
  }

  /**
   * The person's output setting (E6b-D10): bit-perfect to a USB DAC, at once. The playing track's
   * AudioTrack keeps the mixer it was made with (and the player reuses it for songs of the same
   * format), so a seek makes a new one, for which BitPerfectSink asks again. Media3 ignores a seek
   * to the millisecond the player is at (always while paused): the seek goes one back (one forward
   * at the very start). Ended or idle, the next play makes a new AudioTrack anyway.
   */
  fun setOutput(bitPerfect: Boolean, done: Done) {
    val changed = BitPerfect.wanted != bitPerfect
    BitPerfect.wanted = bitPerfect
    if (!changed || BitPerfect.lastFormat == null) {
      done(Result.success(null))
      return
    }
    BitPerfect.pending = true
    withPlayer(done) { player ->
      val ready = player.playbackState == Player.STATE_READY || player.playbackState == Player.STATE_BUFFERING
      if (player.mediaItemCount > 0 && ready) {
        val at = player.currentPosition
        player.seekTo(if (at > 0) at - 1 else 1)
      }
      done(Result.success(null))
    }
  }

  /**
   * How one song follows another: the crossfade's length (PlayerService fades a second player in);
   * none, as it always was, the player's own playlist (no pause between songs, as gapless).
   */
  fun setTransition(crossfade: Double, done: Done) {
    main.post {
      PlayerService.crossfadeMs = (crossfade * 1000).toLong().coerceAtLeast(0L)
      done(Result.success(null))
    }
  }

  /**
   * Silences what plays, or not, the songs going on (the shared queue's Mute): Android's mixer by
   * the player's volume; bit-perfect, where no mixer applies it, by the sink's gain (Volume.kt). A
   * player made anew is told again (`withPlayer`), and none is made for this alone.
   */
  fun setMuted(muted: Boolean, done: Done) {
    main.post {
      if (Volume.silenced != muted) {
        Volume.silenced = muted
        player?.volume = if (muted) 0f else 1f
      }
      done(Result.success(null))
    }
  }

  /** Whether this Android can play bit-perfect to a USB DAC (14 and later), and the DAC connected, if any. */
  fun outputInfo(): Map<String, Any?> =
    mapOf("bitPerfect" to BitPerfect.possible, "usb" to BitPerfect.usbDevice(context)?.productName?.toString())

  /**
   * Runs `work` with the player on the main thread, the player's own; an exception fails the call,
   * as does a service that could not start (the call never waits for ever: the app's calls go one
   * after the other, and one left waiting would hold up every one after it). A player made anew
   * (the service stopped and started again) gets the queue back first, paused where it was.
   */
  private fun withPlayer(done: Done, work: (Player) -> Unit) {
    main.post {
      PlayerService.withPlayer(context, { found ->
        try {
          if (player !== found) {
            player?.removeListener(listener)
            val back = kept
            if (found.mediaItemCount == 0 && back != null) {
              found.setMediaItems(back.items, back.index.coerceIn(0, back.items.size - 1), back.position)
              found.playWhenReady = false
              found.prepare()
            }
            if (Volume.silenced) found.volume = 0f
            found.addListener(listener)
            player = found
          }
          work(found)
        } catch (error: Exception) {
          done(Result.failure(error))
        }
      }, { error -> done(Result.failure(error)) })
    }
  }

  private fun itemOf(song: Song): MediaItem {
    val metadata = MediaMetadata.Builder().setTitle(song.title).setArtist(song.artist).setAlbumTitle(song.album)
    song.cover?.substringAfter("base64,", "")?.takeIf { it.isNotEmpty() }?.let { data ->
      try {
        metadata.setArtworkData(Base64.decode(data, Base64.DEFAULT), MediaMetadata.PICTURE_TYPE_FRONT_COVER)
      } catch (_: IllegalArgumentException) {
        // Not base64: no cover.
      }
    }
    return MediaItem.Builder().setMediaId(song.key).setUri(song.url).setMediaMetadata(metadata.build()).build()
  }

  /** The queue anew: the first song loaded at `at` (seconds), playing or not, and the ones ahead of it. */
  fun setQueue(songs: List<Song>, at: Double, play: Boolean, done: Done) {
    withPlayer(done) { player ->
      player.setMediaItems(songs.map(::itemOf), 0, (at * 1000).toLong())
      player.playWhenReady = play
      player.prepare()
      keep(player)
      done(Result.success(null))
    }
  }

  /** The songs after the one playing, in place of those it had; the one playing goes on. */
  fun setUpcoming(songs: List<Song>, done: Done) {
    withPlayer(done) { player ->
      val at = player.currentMediaItemIndex
      if (player.mediaItemCount > at + 1) player.removeMediaItems(at + 1, player.mediaItemCount)
      // The songs before it are done with: the one playing becomes the first.
      if (at > 0) player.removeMediaItems(0, at)
      player.addMediaItems(songs.map(::itemOf))
      keep(player)
      done(Result.success(null))
    }
  }

  fun play(done: Done) {
    withPlayer(done) { player ->
      if (player.playbackState == Player.STATE_ENDED) player.seekTo(0)
      if (player.playbackState == Player.STATE_IDLE) player.prepare()
      player.play()
      done(Result.success(null))
    }
  }

  fun pause(done: Done) {
    withPlayer(done) { player ->
      player.pause()
      keep(player)
      done(Result.success(null))
    }
  }

  fun seek(seconds: Double, done: Done) {
    withPlayer(done) { player ->
      player.seekTo((seconds * 1000).toLong())
      keep(player)
      done(Result.success(null))
    }
  }

  /** Stops and empties the queue: the notification goes, and the service may end. */
  fun stop(done: Done) {
    withPlayer(done) { player ->
      player.stop()
      player.clearMediaItems()
      kept = null
      done(Result.success(null))
    }
  }

  fun status(done: Done) {
    withPlayer(done) { done(Result.success(snapshot())) }
  }
}
