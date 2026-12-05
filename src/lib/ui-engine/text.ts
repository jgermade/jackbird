// The JSON the engine reads (crates/ui-engine/src/tag_first.rs): its tagged objects are read
// `type` first, without buffering them, so every object that has a `type` is written with it
// first, whatever order it was built in. The desktop app passes this text as it is: a command's
// arguments read as a JSON value would sort their keys.

/** `value` as the engine's JSON text, each `type` first. */
export function engineText(value: unknown): string {
  return JSON.stringify(value, typeFirst);
}

function typeFirst(this: unknown, _key: string, value: unknown): unknown {
  if (typeof value !== "object" || value === null || Array.isArray(value) || !("type" in value)) return value;
  for (const first in value) {
    if (first === "type") return value;
    break;
  }
  // Assigned after it, the other keys keep their order and `type` its place.
  return Object.assign({ type: (value as { type: unknown }).type }, value);
}
