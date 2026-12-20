# Colibrí: a second theme, and the layout it brings

A second look beside Deck, chosen in Preferences: neutral greys, frosted cards, an orange accent
and a pixelated hummingbird behind, with a layout of its own. On the desktop: a sidebar, the main
area and a player bar along the bottom. On a phone: one screen at a time, a mini player and a bottom
bar (Mi música, Buscar, Listas, Explorar). The web page first (the browser, the desktop app,
Tauri's Android); the Flutter app after, from the same tokens. Deck stays the default until
Colibrí is whole.

- **The plan and its reasons.** [RECORD/2026-12-15.colibri-theme.WIP.md](../../RECORD/2026-12-15.colibri-theme.WIP.md).
- **Status (2026-12-15 22:15 UTC).** T0 done (the look as a preference). T1, Colibrí's design
  system, under way: its tokens whole and its demo at `/theme/colibri/` done; six of its components
  shown there (hummingbird, icon key, chip, segmented tabs, card, track row), eleven more written
  and still to be shown (cover, album card, catalogue card, folder row, slider, bottom bar, mini
  player, player bar, search field, screen header, sidebar row). Next: those in the demo, then the
  concept's screens put together from them, then screenshots to the owner. Details in the record's
  last entry.
- **Status (2026-12-17).** T0–T3 done, and on the way the owner's requests in both looks: names
  by a convention with each person's own names, export by them, the Artists view removed, Deck's
  floating selection, the tab's title while playing, and Deck's queue as a panel beside Details
  with songs dragged to it. Next, in a new session and branch: T4 (Explorar); Colibrí's desktop
  queue taking drops and its catalogue rows draggable; the owner's open questions (which "Ir al
  álbum" failure, the grey pill, the adopt defaults). Details in the record's last entries.
- **Status (2026-12-20).** PRs #104 and #105 merged (0.3.5, 0.3.6): the queue's drops and
  pulls, the suggested songs' order, the list-end bird, folder shares on the server with copies made
  by it, "Member" for editors. PR #106 open (Flutter asks the server to copy; "Add to my
  collection" there). Next, in a new session and branch: #106's CI and merge; the phone queue's menu
  on the first tap (the owner's device to ask); T4 (Explorar); passgate 0.3 in jackbird, as a plan of
  its own. Details in the record's last entry.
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
    T1 Tokens whole, its demo                 :done, t1a, 2026-12-15, 1d
    T1 Its own components, the hummingbird    :done, t1c, 2026-12-16, 3d
    T1 The concept's screens, in its demo     :done, t1, after t1c, 1d
  section The layout
    T2 Desktop: sidebar, player bar           :done, t2a, after t1, 2d
    T2 Phone: bottom bar, mini player         :done, t2b, after t2a, 2d
    T2 Catálogos                              :done, t2c, after t2b, 1d
  section The views
    T3 Artist, album, folder, server          :done, t3, after t2c, 3d
    T4 Explorar (the classification's views)  :t4, after t3, 2d
  section After
    Flutter's Colibrí                         :f, after t4, 5d
```
