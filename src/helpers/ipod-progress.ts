// How far a write to an iPod has gone, for its dialog's bar (views/ipod-dialog.html). A write goes
// through steps of its own: which ones depends on the app and on the library written.

/** `read`, the songs fetched; `prepare`, worked out in memory; `copy`, onto the iPod; `finish`, its covers and databases. */
export type IpodStep = "read" | "prepare" | "copy" | "finish";

/** Where a write is: its step, the song at hand (the `at`-th, from 1; 0 for none), and how much of the step is done (0 to 1). */
export type IpodProgress = { step: IpodStep; at: number; total: number; name: string; done: number };

/** How long each step takes beside the others, roughly: the copy is most of it. */
const WEIGHTS: Record<IpodStep, number> = { read: 10, prepare: 10, copy: 75, finish: 5 };

/** How much of the whole write is done, in percent, given the steps it has; never 100 before it ends. */
export function ipodShare(steps: readonly IpodStep[], progress: Pick<IpodProgress, "step" | "done">): number {
  const whole = steps.reduce((sum, step) => sum + WEIGHTS[step], 0);
  const at = steps.indexOf(progress.step);
  if (at < 0 || whole === 0) return 0;
  const before = steps.slice(0, at).reduce((sum, step) => sum + WEIGHTS[step], 0);
  const done = Math.min(Math.max(progress.done, 0), 1);
  return Math.min(Math.floor(((before + WEIGHTS[progress.step] * done) / whole) * 100), 99);
}
