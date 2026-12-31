// Copies that go on with their dialog closed (the owner, 2026-12-31): songs sent to an iPod
// (lib/ipod.ts), landing in a folder or a server
// (lib/dropping.ts), or added to the tab in front (lib/importing.ts). Closing the dialog while they
// go only puts it away: a toast that stays (views/toast.html) says how far each is, and opens it again.

import { $reactive } from "jq79";

/** Which copies' dialogs were put away while they go. */
export const putAway = $reactive({ ipod: false, drop: false, import: false });

/** Asks the browser to confirm leaving the page, held while songs are written. */
const hold = (event: BeforeUnloadEvent): void => event.preventDefault();
let holds = 0;

/** Holds the page while `run` writes songs: leaving it is asked about. */
export async function holdingPage<T>(run: () => Promise<T>): Promise<T> {
  if (holds++ === 0) addEventListener("beforeunload", hold);
  try {
    return await run();
  } finally {
    if (--holds === 0) removeEventListener("beforeunload", hold);
  }
}
