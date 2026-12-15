# Colibrí: a second theme, and the layout it brings

A second look beside Deck, chosen in Preferences: neutral greys, frosted cards, an orange accent
and a pixelated hummingbird behind, with a layout of its own. On the desktop: a sidebar, the main
area and a player bar along the bottom. On a phone: one screen at a time, a mini player and a bottom
bar (Mi música, Buscar, Listas, Explorar). The web page first (the browser, the desktop app,
Tauri's Android); the Flutter app after, from the same tokens. Deck stays the default until
Colibrí is whole.

- **The plan and its reasons.** [RECORD/2026-12-15.colibri-theme.WIP.md](../../RECORD/2026-12-15.colibri-theme.WIP.md).
- **Status (2026-12-15).** T0 done (the look as a preference, its first tokens). T1 is now
  Colibrí's design system: its tokens whole, Deck's components drawn in Colibrí under
  `data-look`, its own components, and a demo of its own, shown to the owner before the layout.
- **Not in it.** UPnP/DLNA, a streaming service's numbers, artists' pictures without the online
  option, Flutter (a step of its own after).
- **Dates are estimates**, each step shown to the owner before the next.

```mermaid
gantt
  title Colibrí
  dateFormat YYYY-MM-DD
  axisFormat %d %b
  section The theme
    T0 The look's preference, its tokens      :done, t0, 2026-12-15, 1d
    T1 Tokens whole, its demo                 :active, t1a, 2026-12-16, 1d
    T1 Deck's components in Colibrí           :t1b, after t1a, 2d
    T1 Its own components, the hummingbird    :t1c, after t1b, 2d
    T1 The concept's screens, in its demo     :t1, after t1c, 1d
  section The layout
    T2 Desktop: sidebar, player bar           :t2a, after t1, 2d
    T2 Phone: bottom bar, mini player         :t2b, after t2a, 2d
    T2 Catálogos                              :t2c, after t2b, 1d
  section The views
    T3 Artist, album, folder, server          :t3, after t2c, 3d
    T4 Explorar (the classification's views)  :t4, after t3, 2d
  section After
    Flutter's Colibrí                         :f, after t4, 5d
```
