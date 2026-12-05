// The interface's texts in English, the source every translation follows and the fallback for any
// text a translation lacks: `locales/en.json`, which the UI engine and the Flutter app read too
// (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, D6). Keys group by screen. A counted text has
// `.one` and `.other` forms and is read with `t.n(key, count)`; `{name}` marks a value filled in at
// runtime. `crates/ui-engine`'s tests check the catalogues (the same keys, the same placeholders).

import catalogue from "../../../locales/en.json" with { type: "json" };

export const en = catalogue;

export type MessageKey = keyof typeof en;

/** The base of every counted key: `tracks.count` for `tracks.count.one` / `.other`. */
export type PluralKey = { [K in MessageKey]: K extends `${infer Base}.other` ? Base : never }[MessageKey];
