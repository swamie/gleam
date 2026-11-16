<p align="center">
  <img src="static/gleam.svg" width="96" alt="Gleam logo" />
</p>

<h1 align="center">Gleam</h1>

<p align="center">One library for every game on your PC, whichever launcher it came from.</p>

Gleam is a lightweight universal game launcher for Windows, written primarily in Rust. It finds the games you already have installed through Steam, Epic Games, Battle.net and Riot Games, plus any standalone games you point it at, and shows them in a single library on any drive.

> **Gleam never moves, edits or deletes your game files.** It reads launcher manifests, opens folders, and runs a game (or the game's own uninstaller) only when you ask it to. The one launcher setting it ever changes is which remembered account Steam signs in as, and only when you ask it to switch accounts.

## Features

- **One library** – a list of every game with splash art, grouped under its real name.
- **Import from launchers** – Steam, Epic Games, Battle.net, Riot Games, Ubisoft Connect, GOG, Rockstar Games and the Xbox app / Microsoft Store, across all library folders and drives.
- **Sees launches through** – starts Battle.net first when it is closed, and keeps nudging the Riot Client until the game is actually running.
- **Stop a running game** – asks it to close, then ends it if it does not.
- **Updates pending** – shows which Steam and Battle.net games need an update before they can be played (read from the launchers' own local records).
- **Right Steam account** – each Steam game remembers which account it is installed under; Gleam checks who is signed in before launching and can switch Steam to another remembered account. No passwords are stored or typed.
- **Launcher out of the way** – minimises the store client once the game is running.
- **Self-updating** – "Check for updates" downloads a signed installer from this repository's releases, installs it and restarts.
- **Standalone games** – add a single executable, or scan whole folders of games.
- **Playtime and last played** – tracked by watching the game's process, so it also counts sessions started outside Gleam (while Gleam is open). Existing Steam playtime is imported.
- **Epic playtime import** – a one-time import of the playtime Epic has on record. You sign in on Epic's own website and paste a single-use code; Gleam never sees your password and keeps nothing from the sign-in. This uses Epic's launcher service, which is not an official public API and may change.
- **Launches through the right client** – store games start through their own launcher so DRM, online sign-in and cloud saves keep working.
- **Right-click menu** – play, open the game's files, change or reset splash art, change the executable, rename, uninstall (runs the game's own uninstaller), remove from Gleam.
- **Search and filter** – collapsible search, filter by launcher tag, sort by name, last played, most played or recently added.
- **Artwork** – uses the art Steam already has on disk, Steam's public artwork servers (can be turned off), icons from the game's executable, or any image you choose.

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
