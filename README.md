<p align="center"><img src="docs/screens/Play.png" alt="The Play page: the build you last played, with Play" width="100%"></p>

<p align="center"><img src="docs/tzvi-logo-purple.png" alt="TZ-VI" width="84"></p>

<h1 align="center">TZ-VI Launcher</h1>

<p align="center"><strong>One window for the PC builds of the Xbox Series game.</strong> It lists the community builds from <a href="https://portwatch-vi.xyz/#top">PortWatch</a> with their measured stats. It installs a build from the host PortWatch names, or builds it from its source. Then it starts the build on your own copy of the game.</p>

<p align="center">Nothing from the game is in this repository or in a release. You supply the game folder (the one with <code>game_scarlett_master.exe</code>). GPL-3.0-or-later.</p>

## Download

> Get `TZ-VI.Launcher_<version>_x64-setup.exe` (installer) or `TZ-VI.Launcher.exe` (runs as is)
> from [Releases](https://github.com/Okaf6/TZ-VI-Launcher/releases). The launcher checks this
> page for newer versions and can update itself from the sidebar or Settings.

## The window

<p align="center">
<img src="docs/screens/NavBar.png" alt="The sidebar, with the installed builds" width="48%">
<img src="docs/screens/Builds.png" alt="Every build PortWatch tracks" width="48%">
</p>
<p align="center">
<img src="docs/screens/Mods.png" alt="Mods for the selected build" width="48%">
<img src="docs/screens/Sessions.png" alt="Sessions and their frame rates" width="48%">
</p>
<p align="center">
<img src="docs/screens/SessionsOverview.png" alt="A build's overview" width="48%">
<img src="docs/screens/TZ-VI%20Settings.png" alt="TZ-VI Settings" width="48%">
</p>

## Requirements

- Windows 10 or 11, 64-bit, with Microsoft Edge WebView2 (built into Windows 11; the installer
  adds it on Windows 10 if it is missing).
- Your own copy of the Xbox Series game: the folder with `game_scarlett_master.exe`.
- A card and driver the build you pick supports. The Builds page suggests the right file for
  NVIDIA, AMD or Intel.
- Only for building a build from source: [Rust](https://rustup.rs/) and Visual Studio's C++
  build tools. The System page checks both.

## What it does

- **Builds**: PortWatch's top list: score, fps and fps range, how often it works, crashes an
  hour, video memory, testers, picture scores, and fps by card, with ray tracing off or on.
  Builds taken down and repositories flagged as malware are shown but never offered.
- **Install**: the files from a build's own releases on the host PortWatch names (GitHub,
  Codefloe, GitLab, Radicle, or GTA Hub). The full Windows zip that fits your card is
  suggested. The sha256 is checked against the value that release lists. Updates unpack
  over the old files and keep the build's shader cache and data.
- **Build from source**: for builds with no release, the launcher downloads the source and
  runs `cargo build --release`. You need [Rust](https://rustup.rs/) and Visual Studio's C++
  build tools. The System page checks both.
- **Play**: larp and its forks start like their own start scripts (Series S or X, keyboard and
  mouse or a pad). Other builds get an editable command line, or run their own scripts.
  Live fps and the log are in the window.
- **Game settings**: the game's own picture settings, with presets from ultra low to max and
  PortWatch's Lab rule, and a reset to the build's defaults. Changes made while the game runs
  are written when it closes.
- **Sessions**: average, median and 1 % / 5 % lows of every play, read from the build's own
  frame reports or its window title. Loading screens, menus and time in other windows are
  left out.
- **Saves**: built-in saves to start from any chapter, a shared save folder for every build,
  and backups before each change.
- **Mods**: PortWatch's mods list (`/api/mods`), with likes, stars and the builds players say
  each works on; some install in one click from the mod's own release.
- **Servers**: the public servers of [AmericasM](https://americasm.tech), a multiplayer
  program of its own. Join opens the installed AmericasM on that server; the launcher does not
  ship or download it. The list is read from americasm.tech when the page is open.

## Builds it knows

Everything on PortWatch's list, for example
[LarpCity](https://github.com/larpcity/larp),
[larp-amd](https://github.com/iceboerg00/larp-amd) (iceboerg00),
[larp](https://github.com/gamingwithhomie/larp) (gamingwithhomie) and
[victory-bogdy](https://github.com/ByBogdy/victory-bogdy). Each is its own project with its own license and
authors; the launcher only downloads what they publish.

Stats are PortWatch's, from players' reports, refreshed every 3 hours.

## Building the launcher

```
cd launcher
npm install
npm run release
```

The exe is `launcher\target\release\TZ-VI Launcher.exe`, and the setup is under
`launcher\target\release\bundle\nsis\`. `npm run release` is `tauri build` with your own folders
(user name, Cargo's folder) left out of the exe. Built-in saves come from `launcher\saves\`,
which is not in the repository; without it the launcher builds with none.

## Where it keeps things

`%LOCALAPPDATA%\tzvi-launcher`: `launcher.json` (your choices), `cache\` (PortWatch and release
answers), and `builds\<build>\`. Each build has `app\` (what runs, with its own cache, data and
logs) and, if made here, `src\` and `target\`.