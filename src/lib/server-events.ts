// A server's events, followed (Q0 of ROADMAP/2026-12-24/shared-queue.md): `GET /api/events` read
// with `fetch` (so that the apps send their session's `Authorization`), cut into events by
// helpers/server-events.ts, and followed again after it breaks, from the last event seen. The server
// tells what was missed, or `reset` when it cannot: whoever listens reads again what it shows.

import { clockOffset, EventReader, retryDelay } from "../helpers/server-events.ts";
import type { ServiceClient } from "./sources/service.ts";

/** What a page hears of a server's events. */
export type EventListener = {
  /** Each event but `hello` and `reset`, by name, with its data (JSON). */
  event(name: string, data: unknown): void;
  /** What was missed cannot be told: read again what is shown. */
  reset?(): void;
  /** Followed again: how far this machine's clock is behind the server's, in milliseconds. */
  connected?(offset: number): void;
  /** The stream broke; it is followed again after a while. */
  lost?(): void;
};

/**
 * How long a stream may say nothing before it is taken for lost: the service says something every
 * 15 s (crates/service/src/events.rs KEEP_ALIVE), but a proxy in front may keep the page's end
 * open after the service behind it went away, and the page would wait for ever.
 */
const SILENT_FOR = 40_000;

/** Follows `client`'s events until the function it gives is called. */
export function followEvents(client: ServiceClient, listener: EventListener): () => void {
  let stopped = false;
  let last = "";
  let failures = 0;
  let controller: AbortController | null = null;
  let timer: ReturnType<typeof setTimeout> | null = null;

  const once = async (): Promise<void> => {
    controller = new AbortController();
    const path = last ? `events?last=${encodeURIComponent(last)}` : "events";
    const response = await client.api(path, { signal: controller.signal, headers: { accept: "text/event-stream" } });
    const body = response.body?.getReader();
    if (!body) throw new Error("the server's events have no body");
    const asked = controller;
    let heard = Date.now();
    const watch = setInterval(() => {
      if (Date.now() - heard > SILENT_FOR) asked.abort();
    }, SILENT_FOR / 4);
    try {
      await listen(body, () => (heard = Date.now()));
    } finally {
      clearInterval(watch);
    }
  };

  const listen = async (body: ReadableStreamDefaultReader<Uint8Array>, alive: () => void): Promise<void> => {
    const reader = new EventReader();
    const decoder = new TextDecoder();
    for (;;) {
      const { done, value } = await body.read();
      if (done) return;
      alive();
      for (const event of reader.read(decoder.decode(value, { stream: true }))) {
        if (event.id) last = event.id;
        let data: unknown = null;
        try {
          data = event.data ? JSON.parse(event.data) : null;
        } catch {
          continue;
        }
        if (event.name === "hello") {
          failures = 0;
          listener.connected?.(clockOffset(Number((data as { at?: number } | null)?.at ?? Date.now()), Date.now()));
        } else if (event.name === "reset") listener.reset?.();
        else listener.event(event.name, data);
      }
    }
  };

  const run = (): void => {
    if (stopped) return;
    timer = null;
    once()
      .catch(() => undefined)
      .then(() => {
        if (stopped) return;
        listener.lost?.();
        failures += 1;
        timer = setTimeout(run, retryDelay(failures));
      });
  };
  run();

  // Waiting to try again when the network comes back, or the page is shown again (a phone that
  // slept): tried at once, not after the wait, which may have grown to 30 s.
  const wake = (): void => {
    if (stopped || !timer || (typeof document !== "undefined" && document.visibilityState === "hidden")) return;
    clearTimeout(timer);
    run();
  };
  const events: [EventTarget | undefined, string][] = [
    [typeof window === "undefined" ? undefined : window, "online"],
    [typeof document === "undefined" ? undefined : document, "visibilitychange"]
  ];
  for (const [target, name] of events) target?.addEventListener(name, wake);

  return () => {
    stopped = true;
    if (timer) clearTimeout(timer);
    controller?.abort();
    for (const [target, name] of events) target?.removeEventListener(name, wake);
  };
}
