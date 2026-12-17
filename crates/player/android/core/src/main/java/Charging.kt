// Whether the phone charges (RECORD/2026-12-15.song-classification.WIP.md, 1d): a phone classifies
// its folders' songs only while it charges, unless the person says otherwise, for the analysis keeps
// its cores busy. Read from the battery's sticky broadcast as it is registered, then told each time
// the phone is plugged in or out. Tauri's plugin and the Flutter app's channel both tell the engine's
// host (`charging`).

package es.germade.jackbird.player

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.os.BatteryManager

class Charging(private val context: Context, private val told: (Boolean) -> Unit) {
  /** How it is, once known. */
  @Volatile var now: Boolean? = null
    private set

  private val receiver = object : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
      tell(intent)
    }
  }

  /** Starts hearing it; told at once of how it is now. */
  fun start() {
    val filter = IntentFilter().apply {
      addAction(Intent.ACTION_BATTERY_CHANGED)
      addAction(Intent.ACTION_POWER_CONNECTED)
      addAction(Intent.ACTION_POWER_DISCONNECTED)
    }
    // The battery's broadcast is sticky: registering gives how it is now.
    context.registerReceiver(receiver, filter)?.let(::tell)
  }

  fun stop() {
    runCatching { context.unregisterReceiver(receiver) }
  }

  private fun tell(intent: Intent) {
    val charging = when (intent.action) {
      Intent.ACTION_POWER_CONNECTED -> true
      Intent.ACTION_POWER_DISCONNECTED -> false
      else -> {
        val status = intent.getIntExtra(BatteryManager.EXTRA_STATUS, -1)
        val plugged = intent.getIntExtra(BatteryManager.EXTRA_PLUGGED, 0)
        plugged != 0 || status == BatteryManager.BATTERY_STATUS_CHARGING || status == BatteryManager.BATTERY_STATUS_FULL
      }
    }
    // The battery's broadcast comes with every change of its level: told only when it changes.
    if (charging != now) {
      now = charging
      told(charging)
    }
  }
}
