<p align="center">
  <img src="static/gleam.svg" width="96" alt="Gleam logo" />
</p>

<h1 align="center">Gleam</h1>

<p align="center">One library for every game on your PC, whichever launcher it came from.</p>

Gleam is a lightweight universal game launcher for Windows, written primarily in Rust. It finds the games you already have installed through Steam, Epic Games, Battle.net and Riot Games, plus any standalone games you point it at, and shows them in a single library on any drive.

> **Gleam never moves, edits or deletes your game files.** It reads launcher manifests, opens folders, and runs a game (or the game's own uninstaller) only when you ask it to. The one launcher setting it ever changes is which remembered account Steam signs in as, and only when you ask it to switch accounts.

## Features

- **One library** – a cover-art grid of every game, with a list view one click away. Each game has its own page: splash art, a play bar, and tabs for details, artwork and management.
- **Import from launchers** – Steam, Epic Games, Battle.net, Riot Games, Ubisoft Connect, GOG, Rockstar Games and the Xbox app / Microsoft Store, across all library folders and drives.
- **Sees launches through** – starts Battle.net first when it is closed. Riot no longer lets other apps start its games, so for those Gleam opens the Riot Client on the game and tells you to press Play there. A launch that goes nowhere can be cancelled.
- **Stop a running game** – asks it to close, then ends it if it does not.
- **Updates** – shows which Steam and Battle.net games need an update (read from the launchers' own local records) and offers Update instead of Play. Steam games update in one click without starting; Battle.net is opened on the game's page.
- **Right Steam account** – each Steam game remembers which account it is installed under; Gleam checks who is signed in before launching and can switch Steam to another remembered account. No passwords are stored or typed.
- **Launcher out of the way** – minimises the store client once the game is running.
- **Self-updating** – "Check for updates" downloads a signed installer from this repository's releases, installs it and restarts.
- **Standalone games** – add a single executable, or scan whole folders of games.
- **Playtime and last played** – tracked by watching the game's process, so it also counts sessions started outside Gleam (while Gleam is open). Existing Steam playtime is imported.
- **Epic playtime import** – a one-time import of the playtime Epic has on record. You sign in on Epic's own website and paste a single-use code; Gleam never sees your password and keeps nothing from the sign-in. This uses Epic's launcher service, which is not an official public API and may change.
- **Launches through the right client** – store games start through their own launcher so DRM, online sign-in and cloud saves keep working.
- **Right-click menu** – play, open the game's files, change or reset splash art, change the executable, rename, uninstall (runs the game's own uninstaller), remove from Gleam.
- **Search and filter** – search (Ctrl+K), filter by launcher or by "needs update", sort by name, last played, most played or recently added.
- **Artwork** – uses the art launchers already have on disk, then official public sources (Steam's artwork servers, the links in Epic's own catalogue, Riot's theme files, the Microsoft Store catalogue; all can be turned off), icons from the game's executable, or any splash and cover you choose. A game with no art gets a generated cover.
- **Game logos** – a game's page shows its logo over the splash art. Steam games use the logo Steam keeps on disk, in the position and size Steam records for it; you can set your own logo and move or resize it.
- **Feedback buttons** – report a bug, rate Gleam and polls sit in the top bar. Sending is not switched on yet: nothing is transmitted, and the text can be copied instead.

## Install

Download `Gleam_x.y.z_x64-setup.exe` from the [Releases](../../releases) page and run it. It installs for the current user and does not need administrator rights.

Windows may warn that the installer is from an unknown publisher: the builds are not code-signed yet.

## Build from source

Requirements: [Rust](https://rustup.rs), [Node.js](https://nodejs.org) 20 or newer, the Microsoft C++ Build Tools, and WebView2 (preinstalled on Windows 11).

```
npm install
cargo install tauri-cli --version "^2"
cargo tauri dev      # run with hot reload
cargo tauri build    # produce the installer in src-tauri/target/release/bundle/nsis
```

`npm run dev` on its own serves the UI in a browser against a mock backend, which is handy for interface work.

## How it is put together

Gleam follows the architecture of [Gale](https://github.com/Kesomannen/gale), the Thunderstore mod manager: a Tauri 2 shell, a Rust backend, and a SvelteKit + Tailwind interface. No Gale code is included.

| Path | What it is |
| --- | --- |
| `src-tauri/crates/gleam-core` | Shared data model (`Game`, `Source`, `LaunchSpec`, …) |
| `src-tauri/crates/gleam-scanners` | Read-only discovery of installed games per launcher and in folders |
| `src-tauri/crates/gleam-runtime` | Launching, process monitoring for playtime, artwork |
| `src-tauri/src` | The app: SQLite library, Tauri commands, wiring |
| `src` | The SvelteKit interface |

Your library lives in `%APPDATA%\app.gleam.launcher` (`gleam.db` plus cached artwork). Deleting that folder resets Gleam; it contains nothing but Gleam's own data.

## License

MIT – see [LICENSE](LICENSE).
