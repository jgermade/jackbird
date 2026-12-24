/**
 * Reading a server's events (`GET /api/events`, Q0 of ROADMAP/2026-12-24/shared-queue.md): the
 * stream's text, as `fetch` hands it over in pieces, cut into events by the rules of server-sent
 * events (a blank line ends one; `id:`, `event:` and `data:` fields; a line starting `:` is a
 * comment); and how long to wait before following it again after it broke. It is read with
 * `fetch`, not `EventSource`, so that the apps can send their session's `Authorization`.
 */

/** An event as the server told it: its id ("" for none), its name ("message" for none), its data. */
export type ServerEvent = { id: string; name: string; data: string };

/** Cuts a stream's text into events, a piece at a time; it keeps what an event left unfinished. */
export class EventReader {
  private rest = "";
  private id = "";
  private name = "";
  private data: string[] = [];

  /** The events that `piece` finished. */
  read(piece: string): ServerEvent[] {
    const events: ServerEvent[] = [];
    const lines = (this.rest + piece).split(/\r\n|\r|\n/);
    // The last line is not finished until a line break follows it.
    this.rest = lines.pop() ?? "";
    for (const line of lines) {
      if (line === "") {
        if (this.data.length > 0 || this.name) events.push({ id: this.id, name: this.name || "message", data: this.data.join("\n") });
        this.name = "";
        this.data = [];
        continue;
      }
      if (line.startsWith(":")) continue;
      const colon = line.indexOf(":");
      const field = colon < 0 ? line : line.slice(0, colon);
      let value = colon < 0 ? "" : line.slice(colon + 1);
      if (value.startsWith(" ")) value = value.slice(1);
      if (field === "data") this.data.push(value);
      else if (field === "event") this.name = value;
      // The last id seen is kept from one event to the next, as an `EventSource` keeps it.
      else if (field === "id" && !value.includes("\0")) this.id = value;
    }
    return events;
  }
}

/** How long to wait before following the events again after `failures` breaks in a row: from 1 s, doubled, up to 30 s. */
export const retryDelay = (failures: number): number => Math.min(30_000, 1000 * 2 ** Math.max(0, failures - 1));

/**
 * How far this machine's clock is behind the server's, in milliseconds, from the server's clock
 * (`at`) in a `hello` and this machine's when it came (`now`). The stream's delay counts against
 * the server: a page late by it is never ahead of the queue.
 */
export const clockOffset = (at: number, now: number): number => at - now;
