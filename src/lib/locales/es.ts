// The interface's texts in Spanish (`locales/es.json`): one for every English key, with the same
// {placeholders}. The compiler rejects a missing key; `crates/ui-engine`'s tests reject an extra
// one and check the placeholders.

import catalogue from "../../../locales/es.json" with { type: "json" };
import type { MessageKey } from "./en";

export const es: Record<MessageKey, string> = catalogue;
