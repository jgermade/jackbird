// P0's spike (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md): the UI engine's first slice drawn
// with jq79, over the engine as WebAssembly in a browser, or in the app's Rust process in Tauri. Not
// part of the app: served by `npm run dev` at /spike/ui-engine/ and built beside it.
//
// `?measure` opens a folder by itself and times it (in the app, with `JACKBIRD_SPIKE_FOLDER`): the
// first rows, every tag read, and round trips of the rows on screen (an intent in, its patch drawn),
// reported to the app's `check_report` (or the console in a browser).

import "../../theme/default/fonts.css";
import "../../theme/default/tokens.css";
import "../../theme/default/content.css";
import "../../theme/default/base.css";
import { dispatch, engineView, startEngine } from "../../src/lib/ui-engine";
import { isDesktop } from "../../src/lib/platform";
import Spike from "./spike.html";

const started = performance.now();
Spike.mount("#spike");
void startEngine().then(() => {
  // For the measures (Playwright reads it): when the engine answered its first snapshot.
  (window as unknown as { engineReady: number }).engineReady = performance.now() - started;
  document.documentElement.dataset.engine = "ready";
  if (new URLSearchParams(location.search).has("measure")) void measure();
});

/** Resolves on the first frame where `ready` holds; the time then. */
function until(ready: () => boolean): Promise<number> {
  return new Promise((resolve) => {
    const look = () => (ready() ? resolve(performance.now()) : requestAnimationFrame(look));
    look();
  });
}

async function measure(): Promise<void> {
  const report: Record<string, number | string> = { runtime: engineView.runtime, engineReadyMs: Math.round(performance.now() - started) };
  const opened = performance.now();
  dispatch({ type: "openFolder" });
  report.firstRowsMs = Math.round((await until(() => engineView.rows.rows.length > 0)) - opened);
  report.allTagsMs = Math.round((await until(() => engineView.tabs.some((tab) => !tab.loading && tab.total > 0))) - opened);
  report.tracks = engineView.tabs[0]?.total ?? 0;
  const trips: number[] = [];
  // Between the first and the second row, so a folder of few top rows changes too.
  for (let trip = 1; trip <= 100; trip++) {
    const start = trip % 2;
    const asked = performance.now();
    dispatch({ type: "showRows", start, count: 40 });
    trips.push((await until(() => engineView.rows.start === start)) - asked);
  }
  trips.sort((a, b) => a - b);
  report.rowsRoundTripMedianMs = Number(trips[50].toFixed(2));
  report.rowsRoundTripP95Ms = Number(trips[95].toFixed(2));
  const text = JSON.stringify(report);
  console.log(`JACKBIRD-SPIKE ${text}`);
  if (isDesktop) {
    const { invoke } = await import("@tauri-apps/api/core");
    await invoke("check_report", { report: text });
  }
}
