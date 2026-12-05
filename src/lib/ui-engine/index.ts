// The UI engine's texts as the jq79 interface says them (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md,
// D4, D6): a key and its parameters, in the person's language. The library's engine and its mirror
// are ./library.ts.

import { t, tn, type MessageKey, type PluralKey } from "../i18n";
import type { Text } from "./wire";

/** A text the engine sent, in the person's language (locales/*.json, the catalogues it was written for). */
export function say(text: Text): string {
  const params: Record<string, string> = { ...text.params };
  for (const [name, inner] of Object.entries(text.texts ?? {})) if (inner) params[name] = say(inner);
  return text.n == null ? t(text.key as MessageKey, params) : tn(text.key as PluralKey, text.n, params);
}
