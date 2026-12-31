<p align="center">
  <img src="src/assets/brand/jackbird-metal.svg" alt="" width="120">
</p>

<h1 align="center">jackbird</h1>

<p align="center"><strong>Your library, right where it is.</strong></p>

jackbird plays the MP3, FLAC and AAC you already have, puts their tags and covers right in the
files themselves, and shares them at home from a server of your own.

- **Your files stay yours.** Tags and covers are written into each song, so they go with it to any
  other player. The sound is left as it was, byte for byte.
- **Start with a folder.** The [web app](https://jgermade.github.io/jackbird/demo/) opens one in
  your browser: no account, nothing to install, nothing uploaded.
- **Go as far as you like.** There are apps for macOS, Windows, Linux and Android, and a server for
  a NAS, a Raspberry Pi or any computer at home.
- **Your iPod, too.** The desktop app sends songs to an iPod classic or an iPod nano (4th to 7th
  generation), with their covers, and takes them off; it also copies songs into Rockbox's library.
- **For everyone at home.** The server keeps one library for the house, with each person's own
  favourites, playlists and history, and a shared queue everyone adds to and hears in step.
- **Two looks.** **Deck** takes after old portable audio gear, with keys that travel and a
  dot-matrix display. **Colibrí** is flat, round and quiet. Each is light or dark.

See it playing at [jgermade.github.io/jackbird](https://jgermade.github.io/jackbird/).

## Screenshots

![The library in Deck, light, with a track playing](docs/screenshots/library-silver.png)

| Deck, dark | Colibrí |
| --- | --- |
| ![A two-disc album in Deck, dark, with a track playing](docs/screenshots/library-graphite.png) | ![An album in Colibrí, with a track playing](docs/screenshots/library-colibri.png) |

| Editing three tracks at once | On a phone |
| --- | --- |
| ![The edit dialog with three tracks selected](docs/screenshots/edit-dialog.png) | <img src="docs/screenshots/phone.png" alt="jackbird on a phone, playing a track" width="260"> |

<sub>The albums, artists and covers in the screenshots are made up.</sub>

## Get it

- **In the browser**: [open the web app](https://jgermade.github.io/jackbird/demo/). Chrome, Edge,
  Brave and Opera on a computer read and write your files. Firefox and Safari lack the File System
  Access API: there a folder opens read-only, and is not reopened after a reload.
- **On your devices**: the [latest release](https://github.com/jgermade/jackbird/releases/latest)
  has the apps for macOS (Apple silicon), Windows, Linux and Android. The computer ones are
  unsigned for now, so macOS and Windows warn when they are opened.
- **On a server at home**: with Docker, or on any Linux or macOS with

  ```bash
  curl -fsSL https://jgermade.github.io/jackbird/setup.sh | sh
  ```

  It serves the web app and the family library on <http://localhost:4646>, with people, roles and
  sign-in by email and passkeys. Other apps that speak OpenSubsonic can play its library too. See
  [Installing the service](docs/install.md). The desktop app can also install it, from its
  Preferences.

## Build it from source

You need [Node.js](https://nodejs.org/) 22.6 or later and [Rust](https://rustup.rs/) stable with
its WebAssembly target (`rustup target add wasm32-unknown-unknown`: jackbird's tag engine is
built from source into the web app).

```bash
make up
```

It installs the dependencies the first time, then starts the dev server on
<http://localhost:8666>. Choose **Open folder** and pick a folder with music. The browser asks for
permission to edit the files in it, which jackbird needs to save your changes.

| Command | What it does |
| --- | --- |
| `make test` | Runs the checks |
| `make build` | Builds the web app for production, into `dist/` |
| `make desktop` | Starts the desktop app (Tauri v2) in development mode |
| `make desktop-build` | Makes the desktop app's installers |
| `make service` | Builds `jackbird-service`, one binary with the web inside, and starts it on <http://localhost:4646> |

`make up`, `make test` and `make build` run npm scripts (`npm run dev`, `npm test`,
`npm run build`), which also work on their own after `npm install`. On Linux the desktop app needs
WebKitGTK (see [Development](docs/development.md)).

## Documentation

- [Using jackbird](docs/usage.md)
- [Installing the service](docs/install.md)
- [Apps that speak OpenSubsonic](docs/opensubsonic.md)
- [Architecture](docs/architecture.md)
- [Development](docs/development.md)
- [Releases and deployment](docs/releases.md)

## License

jackbird is free software, under the [GNU General Public License, version 3 or later](LICENSE)
(GPL-3.0-or-later): you may use, study, share and change it; whoever shares it, changed or not,
shares its source under the same license. Copyright © 2026 the jackbird authors.
