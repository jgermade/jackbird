// P0's spike (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md): the UI engine's first slice drawn
// with jq79, over the engine as WebAssembly in a browser, or in the app's Rust process in Tauri. Not
// part of the app: served by `npm run dev` at /spike/ui-engine/ and built beside it.

import "../../theme/default/fonts.css";
import "../../theme/default/tokens.css";
import "../../theme/default/content.css";
import "../../theme/default/base.css";
import { startEngine } from "../../src/lib/ui-engine";
import Spike from "./spike.html";

const started = performance.now();
Spike.mount("#spike");
void startEngine().then(() => {
  // For the measures (Playwright reads it): when the engine answered its first snapshot.
  (window as unknown as { engineReady: number }).engineReady = performance.now() - started;
  document.documentElement.dataset.engine = "ready";
});
