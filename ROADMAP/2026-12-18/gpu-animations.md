# Animations drawn by the GPU, in the whole web app

Every animation of the web page (Deck and Colibrí, the browser, the desktop app, Tauri's Android)
moving `transform` and `opacity`, which the compositor runs on the GPU, and not heights, widths,
positions or grid tracks, which lay the page out on the main thread in every frame.

- **The plan and its reasons.** [RECORD/2026-12-18.gpu-animations.WIP.md](../../RECORD/2026-12-18.gpu-animations.WIP.md).
- **Status (2026-12-18).** Planned, awaiting the owner's approval.
- **Not in it.** The Flutter app (it draws its own); colour transitions on small elements.
- **Dates are estimates**, each step shown to the owner before the next.

```mermaid
gantt
  title Animations drawn by the GPU
  dateFormat YYYY-MM-DD
  axisFormat %d %b
  section The check
    G1 Layout properties refused in transitions :g1, 2026-12-19, 1d
  section The animations
    G2 The phone's player, the compact window   :g2, after g1, 2d
    G3 Switch, folds, progress fills, demo      :g3, after g2, 1d
    G4 Large surfaces, meters                   :g4, after g3, 1d
```
