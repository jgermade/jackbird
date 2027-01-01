# A shared queue for the family

One list that everyone on the instance can add songs to and listen to, each person on their own
device, the songs in step: a radio of the house. Its creator chooses what the others may do. The
first user of a live channel from the service, which suggestions between people and "what each one
is listening to" can use later.

- **The plan and its reasons.** [RECORD/2026-12-24.shared-queue.WIP.md](../../RECORD/2026-12-24.shared-queue.WIP.md).
- **Status (2026-12-24).** Approved by the owner. Q0 to Q3 done; Q4's part in the code done (reconnecting
  and fetching again as soon as the network is back, a late song started at the second it is at,
  the lock screen), tried in Chrome. Left for the owner: an evening with the family on their own
  devices, through each way to the instance (home network, private network, intergate).
- **Q5 (2027-01-01)**: the Android app in the background, by the phone's native player. In the
  code; to be tried on a phone.
- **Dates are estimates**, each step shown to the owner before the next.

```mermaid
gantt
  title A shared queue
  dateFormat YYYY-MM-DD
  axisFormat %d %b
  section Service
    Q0 Live events (/api/events)                  :done, q0, 2026-12-24, 1d
    Q1 The queue, its permissions and its clock   :done, q1, 2026-12-24, 1d
  section Page
    Q2 The list, adding and moving                :done, q2, 2026-12-24, 1d
    Q3 Listening in step, muting                  :done, q3, 2026-12-24, 1d
    Q4 Phones and slow networks                   :q4, after q3, 1d
    Q5 The Android app in the background          :q5, 2027-01-01, 1d
```

| Step | Scope | Done when |
| --- | --- | --- |
| **Q0 Live events** (**done**, 2026-12-24) | `GET /api/events` for listeners and up: server-sent events, each with an id; what a page missed told when it comes back, else `reset`; `hello` with the service's clock; events for everyone or one person; a comment every 15 s. The page reads it with `fetch` (the apps send a bearer) and follows it again after it breaks. | two pages hear the same event; one that comes back gets what it missed; it holds through each way to the instance |
| **Q1 The queue in the service** (**done**, 2026-12-24) | SQLite: its songs (who added each, their place), what plays and since when by the service's clock, paused or not; its creator's permissions and the limit of songs in a row; a version. Routes to add, remove, move, pause, go on, skip, change the permissions; each change carries the version it read. The service moves to the next song when one ends, and tells it. | every action with every permission, tested; the next song told on time |
| **Q2 The list in the page** | "Shared queue" in the queue's menu, shown in place of one's own, and back (a tab at first); "Add to the shared queue" in each song's menu; who added each song; the creator's settings; buttons one may not use not shown; kept up to date by Q0. | two people add and move songs and each sees the other's at once |
| **Q3 Listening in step** | Joining and leaving; a device jumps to the new song when told the song changed (from its start when told within 5 s, else at the second it is at), goes on to the next by itself when ahead, never stops to wait; muting one's own device; pausing and skipping for everyone where allowed. | two devices sound nearly together; one cut off the network for 30 s plays on and catches up at the next song |
| **Q4 Phones and slow networks** | Tried through intergate and with a device that loses the network and comes back. | the owner's family uses it for an evening |
| **Q5 The Android app in the background** | The phone's native player plays the queue, handed the song and up to 50 after it, so it goes on with the screen off; what others change meanwhile is applied when the page hears of it, at the latest back on screen. Hearing it at once in the background (the native side following the events) is left for later. | with the phone's screen off, song follows song; back on screen it is in step |

**Not in it**: suggestions between people and "what each one is listening to" (plans of their own,
on Q0); the Flutter app; OpenSubsonic's clients.
