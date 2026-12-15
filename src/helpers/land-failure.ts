/**
 * Why a song could not land, as the drop's report says it (views/drop-dialog.html): a disk with no
 * room left told apart, the song's own path not said twice, and the songs that failed alike grouped
 * under their reason once. See RECORD/2026-11-03.deck-design-system.WIP.md (2026-12-15 17:30 UTC).
 */

/** Whether `message` says a disk had no room left (macOS, Linux and Windows' words, a browser's quota). */
export function isNoSpace(message: string): boolean {
  return /os error 28\b|os error 112\b|no space left|enospc|not enough space on the disk|quotaexceeded|disk (is )?full/i.test(message);
}

/** `message` without a leading `<path>: ` (an absolute one too) naming the song's own `path`. */
export function withoutPath(message: string, path: string): string {
  if (!path) return message.trim();
  const at = message.indexOf(`${path}: `);
  if (at < 0 || message.slice(0, at).includes(": ")) return message.trim();
  return message.slice(at + path.length + 2).trim();
}

/** A reason, and the songs (their paths in what was dropped or in their tab) that failed for it. */
export type FailureGroup = { why: string; from: string[] };

/** The songs that failed, grouped by their reason, in the order each reason first came. */
export function failuresByWhy(failed: readonly { from: string; why: string }[]): FailureGroup[] {
  const groups = new Map<string, string[]>();
  for (const one of failed) {
    const why = one.why.trim();
    const from = groups.get(why);
    if (from) from.push(one.from);
    else groups.set(why, [one.from]);
  }
  return [...groups].map(([why, from]) => ({ why, from }));
}
