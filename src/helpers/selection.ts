
/** How many of `trackIds` are selected: all of them, some, or none (also when there are none). */
export function chosenState(selected: readonly string[], trackIds: readonly string[]): "all" | "some" | "none" {
  const chosen = new Set(selected);
  const count = trackIds.filter((id) => chosen.has(id)).length;
  return count === 0 ? "none" : count === trackIds.length ? "all" : "some";
}

/** The tracks the selection dialog works on: its own targets (from a track's menu), else the selection. */
export function dialogTrackIds(selected: readonly string[], targets: readonly string[] | null): readonly string[] {
  return targets ?? selected;
}
