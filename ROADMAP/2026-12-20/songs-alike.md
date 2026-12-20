# Songs alike: recommendations from the classification

Phase 2 of classifying songs: each song's likeness to the others, from what phase 1 measured and
the tags (genres, styles, tempo, key, energy, brightness, year, artist). From it, "More like this",
a radio that goes on by itself, smart lists by rules, and OpenSubsonic's similar songs.

- **The plan and its reasons.** [RECORD/2026-12-15.song-classification.WIP.md](../../RECORD/2026-12-15.song-classification.WIP.md),
  from "2026-12-20 03:20 UTC — Phase 2, songs alike".
- **Status (2026-12-20).** Approved. 2a done (`crates/alike`); 2e's first half done (a server's
  library sends each song's classification). Next: 2b, tried by ear on the owner's library.
- **Before phase 3** (how each person listens: plays, skips, "Rediscover", "For now") and phase 4
  (ListenBrainz, off by default).
- **Dates are estimates**, each step shown to the owner before the next.

```mermaid
gantt
  title Songs alike
  dateFormat YYYY-MM-DD
  axisFormat %d %b
  section Likeness
    2a crates/alike, the engine's songs            :done, a1, 2026-12-20, 1d
    2e The server sends the classification         :done, e1, 2026-12-20, 1d
  section Listening
    2b More like this, weights tuned by ear        :b1, after e1, 2d
    2c Radio, Discover, Mix, Background            :c1, after b1, 4d
  section Lists
    2d Smart lists, energy and year filters        :d1, after c1, 3d
  section Other players
    2e OpenSubsonic similar songs                  :e2, after d1, 2d
```
