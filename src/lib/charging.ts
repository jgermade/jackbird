// Whether an Android phone charges (RECORD/2026-12-15.song-classification.WIP.md, 1d): the app's
// plugin hears it (crates/player/android/core/Charging.kt) and the page tells the engine's native
// host, which classifies a folder's songs only while the phone charges, unless the person says
// otherwise (Preferences, `classifyOnlyCharging`). A computer never tells it, and classifies.

import { addPluginListener, invoke } from "@tauri-apps/api/core";

const PLUGIN = "jackbird-player";

type Said = { charging?: boolean };

function tell(said: Said): void {
  void invoke("library_charging", { charging: typeof said.charging === "boolean" ? said.charging : null }).catch(() => undefined);
}

/** Tells the host whether the phone charges, now and from now on. */
export function followCharging(): void {
  void invoke<Said>(`plugin:${PLUGIN}|charging`).then(tell, () => undefined);
  void addPluginListener<Said>(PLUGIN, "charging", tell).catch(() => undefined);
}
