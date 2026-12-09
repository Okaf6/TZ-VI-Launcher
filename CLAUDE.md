# Claude Code

NOTE FROM THE OWNER to agents. Don't run long test or build runs unless they are really
needed. They drain tokens and take time.

# TZ-VI Launcher

This repository is now **only the launcher**. The TZ-VI emulator (apps, crates, shaders,
trainer, xtask, docs, the old `AGENTS.md`, this file's old findings) was moved out on
2026-12-08 to `D:\tzvi-archive` on the owner's PC, nothing deleted. Its old CLAUDE.md is
`D:\tzvi-archive\CLAUDE-tzvi.md`. The launcher's earlier frontends are there too
(`launcher-old\`, `launcher-v0.2\`).

The launcher installs and starts **other people's builds** of the Xbox Series game for PC, the
ones on PortWatch's top list (https://portwatch-vi.xyz/#top), plus larpcity/larp.

## What it does

- **Library**: a big card for the build you play (running, else last played) and a grid of the
  others, each with PortWatch's picture for the build and its PortWatch score. A card opens the
  **build page**: a banner with the picture and Play / Stop, a PortWatch strip under it (score
  and rank, fps against 30, works %, crashes an hour, VRAM against this card's), the side panel
  (PortWatch's summary, fps by card, picture, good and bad), and the tabs:
  - **Overview**: live fps from the build's log, your numbers with a per-session chart, recent
    sessions, and a "before the first start" checklist until the build has been played.
- **Settings**: how it starts (the build's own `bin\launch.ps1`, or the exe with arguments),
  intro, ViceX, the build's own `options.ini` (the keys `launch.ps1` reads), and the game's
  `settings.ini` (the picture list its F10 menu writes: resolution, upscaler, texture detail,
  and the rest). Keys and allowed values come from those files.
  - The game reads `settings.ini` at start only and rewrites it from F10 while it runs. So a
    change made while the game runs is kept in `builds\<id>\pending-settings.json` and written
    when the game closes (and before the next start). The tab polls the file while the game
    runs, so F10 changes show up.
  - "Default (X)" shows the game's own value, read from the play.log line "ours put in:" and
    kept in `title-defaults.json`. Keys the starter or `options.ini` sets at start (the frame
    rate) are shown locked, with what sets them.
  - Presets: ultra low, low, medium, high, very high, ultra high, max, and **PortWatch Lab**
    (3840x2160 output, DLSS or FSR on Quality, no frame generation, the rest default; needs a
    4K output, e.g. DSR/VSR). Presets leave language and the like alone.
  - "Reset all to the build's defaults" puts every key back to `default`; the game options
    have their own reset. The small-card easing runs once per build (`small-card-eased`).
  - **Read me**: the build's own README (`build_readme`: `app\` first, then `bin`, `docs`,
    `src`), drawn by `services/readme.ts` (Markdown, or plain text with ====/---- headings). It is
    never put into the page as HTML.
  - **Mods**: the mods the launcher installed (update, remove), and every `.asi` / `.dll` in
    `mods\` and `data\shvi\scripts` with an on/off switch (`.off` rename, or `scripts-off\`).
- **Builds**: PortWatch's `data/community.json` and `data/tracker.json` (score, fps, works %,
  crashes, video memory, testers, picture, by card, RT off/on; taken-down and flagged repos).
  A build's sheet lists its GitHub releases (Windows files; the suggested one matches the PC's
  card) or **builds it from source** (`cargo build --release`; needs Rust and the C++ tools).
- **Mods page**: one list, PortWatch's Mods page (`data/mods.json`): likes, stars, release,
  and the builds players say each works on (installed ones marked). Flagged, stale and
  archived repos are left out. A mod in the launcher's own catalog (`mods.rs` `CATALOG`, matched
  by GitHub repo) gets the install controls in its card: Menyoo DX12 (`dxgi.dll` beside the
  exe, an existing one chained as `dxgi_chain.dll`) and Kerosene (its `bin\` and `mods\`).
  Files come only from each mod's own releases and are checked against the release's digest
  or `SHA256SUMS.txt`. The others open their GitHub page or releases. Script Hook VI and ViceX
  are still in `CATALOG` but not on PortWatch, so the page no longer shows them.
- **Saves page**: built-in saves (chapter starts, missions, 70 % / 100 % story), baked into the
  exe from `launcher/saves/` by `build.rs` (gitignored: game data). A full save replaces the
  slots, a slots pack only its own. Each apply backs up the build's saves to `save-backups\`,
  which can be restored. A custom save folder is shared by every build through a junction
  from `app\data\7952987A\saves`; unsetting it copies the saves back.
- **Title bar**: moves the window itself (`startDragging` on mouse down), so a dialog that
  leaves pointer events off no longer stops the window from being moved.
- **Update marks**: a build whose repository has a newer release (or a newer commit, for source
  builds), or whose mods have one, shows an arrow in the sidebar, on Builds and in the Library.
- **Sessions**: every play: average, median, 1 % and 5 % lows, length, how it ended. Kept in
  `sessions.json` (newest 300). How the frame rate is read (`fps.rs`), the same for every
  build PortWatch lists (all descend from VIctory):
  - The build's report lines: "15.4 fps, 64.9 ms/frame (…), 4773 draws/frame" (larp,
    LarpCity, Darner, NVIctory, longroad, victory-rx580, victory-bogdy, JustCity …) or
    "15.4 fps | 64.9ms (…) | focused=true | draws=4773" (ReVIctory). The lows come from the
    frame-time lines next to them ("times between presents … 95th percentile, 99th" or
    "frame pacing: … p95= p99="). Logs looked in: what the launcher captured, the `.err`
    beside it (LarpCity's script sends the report lines there), and `.log` files written
    during the run in the build's folders and in `%LOCALAPPDATA%\{victory,darner,larp,
    longroad,tzvi,…,<exe name>}\logs`. Only lines inside the run's own time count.
  - The game's window title, once a second (`fps::Watch`): every family shows its rate
    there, including forks that log none (VIctory-xmem). It also says whether the game was
    in front. Used when the logs have under 3 reports while playing; live fps reads it first.
  - Left out: under 500 draws a frame (loading, menus, movies), time with another window in
    front, settings lines such as `desired_fps=60`. A session's `fps.from` says "log" or
    "window".
- **Console** (the newest log, filtered, with the category coloured), **System** (the PC, the
  build tools, and a prompt for the official Rust and C++ downloads when they are missing),
  **PortWatch** (the same scores, under System), **Settings** (game folder, default console,
  controls, stay open while playing, accent, launcher update). The window stays open when a
  game starts unless Minimize while playing is on. A mod's own text settings can be edited
  before launch, and the mods and Script Hook folders can be opened to drop files in.

Uninstall moves the build's `app\data` (larp keeps saves there) to `saves\<id>-<time>` first,
and installing the same build again puts the newest back.

Everything is saved on the Rust side (`launcher.json`, each build's `install.json`), so it is
the same after a restart; the window loads both before it draws anything.

## Code

`launcher/` is a Tauri 2 app with its own Cargo workspace.

Frontend: **Svelte 5 (runes) + TypeScript strict + Vite + Tailwind CSS 4 + Bits UI + Lucide**.
No SvelteKit, no `any`.

- `src/main.ts` mounts `src/App.svelte` (title bar, sidebar, the page for `app.route`).
- `src/app.css`: the design tokens (colours, accents, radii, fonts) and Tailwind's theme.
- `src/lib/types.ts`: every shape the Rust commands return.
- `src/lib/api/commands.ts`: one typed function per command; nothing else calls `invoke`.
  `events.ts`: the `job` and `run` events.
- `src/lib/stores/*.svelte.ts`: `app` (status, installs, updates, route), `jobs`, `portwatch`,
  `system`, `toast`.
- `src/lib/services/`: formatting, and reading PortWatch's data (`blocked`, `bestAsset`, …).
- `src/lib/components/ui/` (Button, Select, Switch, Sheet, Confirm, Segmented, Progress, …),
  `layout/` (TitleBar, Sidebar), `builds/` (BuildSheet, JobCard), `library/` (BuildHero and the
  tabs). `src/pages/`: one component per page.

Backend (`src-tauri/src`):

- `lib.rs`: the commands, `root()` = `%LOCALAPPDATA%\tzvi-launcher`.
- `net.rs`: curl.exe GETs, the PortWatch, GitHub and git.gtahub.st caches, repo/branch checks.
- `install.rs`: jobs (`job` events), download, sha256, unpack with `tar.exe`, source builds,
  the launch choice and per-build prefs.
- `options.rs` (`options.ini`), `mods.rs`, `sessions.rs`, `updates.rs`.
- `play.rs`: `launcher.json`, start and stop, the watch thread that records the session.
- `images.rs`: `build_image(key)`, PortWatch's picture for a build, picked the way its site does:
  the effort's own `assets/img/...`, else the repository owner's avatar (`github.com/<owner>.png`,
  or `<host>/<owner>.png` on Codeberg-style hosts). Rust builds the URL from the key, keeps the
  file in `cache\img` (a week; a missing one is asked again after a day) and returns a `data:`
  URL, so the CSP still allows nothing remote. `Cover.svelte` takes it as `art`; the art made
  from the name stays as the fallback.
- `system.rs`, `update.rs` (newer launcher on Okaf6/TZ-VI-Launcher; the `open_url` allowlist).
  The check compares the newest release's tag with the launcher's own version (bump
  `version` in `Cargo.toml`, `tauri.conf.json` and `package.json` for every release, and tag
  it `vX.Y.Z`); a tag that is not a version falls back to the exe's sha256. It runs at start
  and every 6 hours, shows a sidebar pill and a one-time notice. "Update now" downloads the
  release's `…setup.exe` (only from that repository's release downloads), checks it against
  the sha256 GitHub lists for it, starts it and closes the launcher. A release needs the
  setup exe attached for that.

Security: `build.rs` lists the commands, so Tauri makes a permission for each, and
`capabilities/default.json` allows only those plus listening to events and moving, sizing and
closing the window. The CSP allows nothing remote. Paths from the window are checked (build ids,
relative mod paths, scripts that are part of the build); nothing runs a command line the window
sends.

Layout of a build: `%LOCALAPPDATA%\tzvi-launcher\builds\<id>\` with `app\` (what runs, plus its
`cache\`, `data\`, `logs\`), `src\` and `target\` for source builds, and `install.json`.

Build: in `launcher`, `npm install`, then `npm run release` (`scripts/release.mjs`: `tauri build` with
`--remap-path-prefix`, so the exe holds no `C:Users<name>` paths; plain `npx tauri build` leaves them in).
`npm run check` is svelte-check, strict, warnings fail. `npm run tauri dev` uses Vite on port
1420. The exe is `launcher\target\release\TZ-VI Launcher.exe`; copy it and the setup from
`target\release\bundle\nsis\` into `BUILDS\`.

## Working rules

- No commits or pushes unless the owner says so. Pushes go to the `TZ-VI` branch.
- Nothing from the game (bytes, dumps, logs, screenshots, shaders) is ever committed.
- No `cargo fmt` over the tree.
- No personal paths or names in committed files: write `%LOCALAPPDATA%` and `<game folder>`.
- No backup copies of builds: replace them in `BUILDS` and note the sha256 here.
- The launcher only downloads from a build's or mod's own releases or source, never from a link
  in a README, and never offers flagged or taken-down repositories.
- Crash reports are never sent anywhere.


  `bef8c9f923c1568066af6328e39cadd45fa216a80e3ad988ae0f31ea84d4f23c`,
  `BUILDS\TZ-VI Launcher_0.3.0_x64-setup.exe`
  `8fdd6d3997e8b8b92eb7da7c7526e00faf53f0bcd17799c4fa5ebb7ca9532858`.
