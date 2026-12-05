// The UI engine as the jq79 interface sees it (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, P0):
// one store that mirrors the engine's view models, and `dispatch` for what the person does. Where
// the engine runs is the transport's business: in this page as WebAssembly, its effects run by
// ./browser.ts (the browser); or in the app's Rust process (D2), reached through two commands and
// one event (the desktop app and Tauri's phones). Nothing here decides anything: every patch is
// copied into the store as it comes, in one batch.

import { $batch, $reactive } from "jq79";
import { t, tn, type MessageKey, type PluralKey } from "../i18n";
import { isDesktop } from "../platform";
import { engineText } from "./text";
import type { Details, Input, Intent, Output, Patch, RowsView, Tab, Text } from "./wire";

/** The view models, as the engine last sent them. */
export const engineView = $reactive({
  tabs: [] as Tab[],
  rows: { count: 0, start: 0, rows: [] } as RowsView,
  details: null as Details | null,
  notice: null as Text | null,
  /** Where the engine runs, for the spike's own display. */
  runtime: "" as "" | "wasm" | "native"
});

/** A text the engine sent, in the person's language (locales/*.json, the catalogues it was written for). */
export function say(text: Text): string {
  const params: Record<string, string> = { ...text.params };
  for (const [name, inner] of Object.entries(text.texts ?? {})) if (inner) params[name] = say(inner);
  return text.n == null ? t(text.key as MessageKey, params) : tn(text.key as PluralKey, text.n, params);
}

/** Copies patches into the store, in one batch. */
export function apply(patches: Patch[]): void {
  if (patches.length === 0) return;
  $batch(() => {
    for (const patch of patches) {
      switch (patch.part) {
        case "tabs":
          engineView.tabs = patch.value;
          break;
        case "rows":
          engineView.rows = patch.value;
          break;
        case "details":
          engineView.details = patch.value;
          break;
        case "notice":
          engineView.notice = patch.value;
          break;
      }
    }
  });
}

type Transport = { dispatch(intent: Intent): void };
let transport: Promise<Transport> | null = null;

/** The engine in this page, its effects run by the browser. */
async function inPage(): Promise<Transport> {
  const [{ load }, { runInBrowser }] = await Promise.all([import("./wasm"), import("./browser")]);
  const engine = await load();
  engineView.runtime = "wasm";
  const take = (input: Input): void => {
    const output: Output = engine.input(input);
    apply(output.patches);
    for (const request of output.requests) {
      void runInBrowser(request.effect).then((outcome) => take({ done: { id: request.id, outcome } }));
    }
  };
  apply(engine.snapshot());
  return { dispatch: (intent) => take({ intent }) };
}

/** The engine in the app's Rust process (src-tauri's `engine_dispatch`, `ui-engine://patch`). */
async function inApp(): Promise<Transport> {
  const [{ invoke }, { listen }] = await Promise.all([import("@tauri-apps/api/core"), import("@tauri-apps/api/event")]);
  engineView.runtime = "native";
  await listen<Patch[]>("ui-engine://patch", (event) => apply(event.payload));
  apply(await invoke<Patch[]>("engine_snapshot"));
  return { dispatch: (intent) => void invoke("engine_dispatch", { intent: engineText(intent) }) };
}

/** Starts the engine (once): its view models are in `engineView` from then on. */
export function startEngine(): Promise<void> {
  transport ??= isDesktop ? inApp() : inPage();
  return transport.then(() => undefined);
}

/** Something the person did. */
export function dispatch(intent: Intent): void {
  void startEngine().then(() => transport?.then((ready) => ready.dispatch(intent)));
}
