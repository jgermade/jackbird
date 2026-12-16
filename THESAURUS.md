# Project Thesaurus

This document defines the canonical terms and domain concepts used in the `mp3-manager`
project to reduce ambiguity when discussing specifications, writing code, and
collaborating.

---

## Domain & Hierarchy

### Root (Root Workspace)
A folder opened by the user via the File System Access API and mounted through the VFS.
Each root is shown as its own tab (`RootTabs`) and keeps independent state: its track
list, selected track, metadata draft, grouping mode, and wizard tree expansion. Modeled
in code as `RootWorkspace`.

### Track
A single audio file (MP3 or FLAC, `src/helpers/formats.ts`) inside a root, identified by `id`
(a VFS file id) and `relativePath`. Carries its `size`, a content `checksum`, and its parsed
`metadata`. Modeled as `Track` (`Mp3Track` until E3).

### Metadata (tags)
The editable tag fields of a track (ID3v2 frames in MP3, Vorbis comments in FLAC): `title`, `artist`, `album`, `year`, `genre`,
`trackNumber`, and `coverDataUrl`. Modeled as `TrackMetadata`; `EditableMetadata` is the
same shape used for the in-progress editor draft.

### Checksum
A content hash computed for a track, used to detect changes between scans and to key the
per-root metadata cache (`MetaRecord`). Not a cryptographic identity system like
rom-manager's DAT matching — here it only detects "has this file changed".

---

## VFS (Virtual File System)

### VfsAdapter
The interface (`src/vfs/types.ts`) all file access goes through: `mount`, `listFiles`,
`readFile`, `writeFile`, `getWriteOperations`. The UI and metadata engine depend only on
this contract, never on `FileSystemFileHandle` directly.

### BrowserVfs
The current `VfsAdapter` implementation (`src/vfs/browserVfs.ts`), backed by the
Chromium File System Access API.

### VfsFile
A lightweight file reference returned by `listFiles`: `id`, `name`, `relativePath`,
`size`.

### Write Operation
A record (`VfsWriteOperation`) of a completed write to a file, kept by the adapter for
auditing what has been persisted during the session.

---

## Explorer Modes (Grouping Mode)

### Flat mode
Raw listing of all tracks in a root, rendered by `TrackTable`, one row per track.

### Wizard mode
Tracks folded into an album/disc tree, rendered by `TrackWizardList`. Each node is a
`WizardTreeRow` of `kind` `"album"`, `"disc"`, or `"track"`, with `expanded` state kept
per album/disc.

---

## Persistence

### Root Session
The set of currently open roots and the active tab, persisted to IndexedDB
(`rootSessionStore.ts`) so they can be restored on reload if permission is still granted.
Modeled as `PersistedSession` / `PersistedRoot`.

### Meta Snapshot
The per-root cache of computed metadata and checksums, stored at
`.meta/mp3-manager.json` inside the root via the VFS. Modeled as `MetaSnapshot`
(a map of `relativePath` → `MetaRecord`).

### Meta Record
A single cached entry inside a `MetaSnapshot`: `checksum`, `metadata`, and `updatedAt`.

---

## People (the service, S3)

### Person
Someone with a place in an instance of jackbird's service: a name, a role, and, for sign-in, an
email. Every instance starts with one, its owner. Kept in `jackbird.db` (`crates/service/src/people.rs`).

### Profile
A person while sign-in is off: picked in the browser ("Who's listening?"), with no code or
passkey. Its role decides what is offered, not what is protected.

### Role
What a person may do, each including the ones before it: **listener** (plays), **editor**
(changes the folders), **admin** (adds editors and listeners, email, the log), **owner** (the
folders, the address, the network, sign-in, other owners and admins).

### Sign-in
The switch that makes people prove who they are: a one-time **code** sent by email, or a
**passkey**. Only an owner turns it on (by confirming their own address) or off. Sign-up is by
**invitation**: an owner or admin gives someone an address.

### Disabled
A person with sign-in on whose address is not confirmed yet: kept, with their role, but unable to
sign in until they type the code sent to it.

## The family library (F1)

### Library
The service's own store of songs, shared by its people, shown as a root (`Library`). Not a folder
to browse: a store (`crates/store`).

### Blob
A song as it was imported, whole and never changed, named by the SHA-256 of its audio region.
The same audio is kept once.

### Layer
A song's tags at one level: the **file's** (as imported) and the **family's** (what editors set).
What everyone sees is the family's over the file's; the song leaves with them.

### Suggestion
Other tags brought with audio the library already has, kept beside the song for editors to apply
for everyone; since F3 they are also the importer's own layer.

### Own version
A person's layer of a song, over the family's: what they set **only for me**. **My playlists** is
their own folder of the library: their playlists, **Favourites** and **Recently played**.

### Trash
Where deleted songs of the library wait for 30 days before they and their blobs go.

### Snapshot
A night's copy of the library's databases, in its `backups/` folder.

### Scrub
The weekly check of every blob against its name (the SHA-256 of its audio).

## Theming

### Theme
The light/dark visual mode of the app, managed by `ThemeService`. Defaults to the OS
`prefers-color-scheme` and is persisted (`localStorage`) once the user picks one
explicitly via `ThemeToggle`.

### Layout
One of the three arrangements every look (Deck, Colibrí) gives the same stores and
components: **desktop** (sidebar, main pane, player bar; in Colibrí a panel beside the
page for the queue or the song's details, opened from the player bar), **mobile** (screens
with a tab bar and the phone player above it) and the **mini player**.

### Mini player
The compact layout, also called PiP: song, transport and a bottom bar with the queue,
like and spectrum keys, the queue listed under it on demand (the played songs above,
half of the last peeking, as in the phone player's queue). The same view serves the
browser's Document Picture-in-Picture window, the desktop app's compact window (which
adds the always-on-top key) and a compact page; outside the browser's PiP it has a key
back to desktop. Not to be confused with the **phone player**, the mobile layout's
panel above the tab bar.

### Phone player
The mobile layout's panel above the tab bar, in three views whose song (cover, names, spectrum,
transport, progress) never changes: the **bar**; the **queue** (dropped up: the song near the
top, half of the last played song peeking over it, the rest above, the next ones below; from the
details the song stays put and the panel grows at the top); and the **song's details** (dropped
up, at least as tall as the queue: the song at the top, its facts and the artist under it,
swapped for the lyrics by the lyrics key; lyrics, ♥ and queue at the bottom, ♥ in the middle).
Not a full player: there is no second transport. Pulled down, from anywhere on it (the grip,
the song, the queue's rows, the details), the open panel follows the finger: the song moves with
it (the played songs, or the details, scrolling back to their top first) and the panel is
closed when the song is back in its place. A queue row's grip (⠿) drags it to another place, the
rows it passes making room for it (theme/colibri/reorder.ts); Alt with Up or Down moves it from
the keyboard.

### Switch
A setting that takes effect at once, on or off. In Colibrí a rounded track whose round thumb
slides right as the track fills with the accent (theme/colibri/components/switch.html); in
Deck the **slide switch**, a hold switch with printed legends either side.

### Choice
One value of a setting picked among a few side by side (Preferences' tone, look, density). In
Deck the **choice**, keys joined in a row, the chosen one down (theme/default/components/choice.html);
in Colibrí the segmented control with `choice` (theme/colibri/components/segmented.html), the
chosen value a raised pill. Either is a radio group. The same Segmented without `choice` is a row
of tabs (a server's views).

### Busy indicator
Says work is going on. In Colibrí eight square dots on a ring, the light running round them
(theme/colibri/components/busy.html); in Deck the **reel**, a turning cassette hub. Both run
`fast` for work the user waits on and `slow` for background work, and stop under reduced motion.
