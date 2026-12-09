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

## History

- **2026-12-08**: TZ-VI removed from the repository (moved to `D:\tzvi-archive`). The launcher
  rewritten around PortWatch's builds and larpcity/larp: stats, install from releases, build
  from source, play. Version 0.2.0.
- **2026-12-08, later**: the frontend moved to Svelte 5 + TypeScript + Tailwind 4 + Bits UI.
  Library page with per-build settings (`options.ini`, start script), mods per build and a Mods
  page, sessions, update marks, least-privilege permissions. Builds and settings now survive a
  restart (the old page drew before they had loaded).
- **2026-12-08, later still**: the Library as a grid with cover art, the build page with the
  PortWatch panel and the README tab, clearer settings (advanced options folded away, scripts
  that repeat Play hidden), mods offered only for larp-family builds, saves kept on uninstall.
- **2026-12-08, evening**: PortWatch's build pictures (owner avatars, effort images) on every
  cover, the PortWatch strip above the build page's tabs, score chips in the Library, the Library
  at full width. Builds: `BUILDS\TZ-VI Launcher.exe`
  `bb9c2d8f6d659c4f7e090c5df880ff869a77ff19e3b8627fcbd77f156b9fdb98`,
  `BUILDS\TZ-VI Launcher_0.2.0_x64-setup.exe`
  `82c8ad4a4719a60a6208e7cd76ac19e83625de965e0339212cbbf25ef586e856`.
- **2026-12-08, night**: Using a save also writes the profile folder beside the slots, so the
  game loads that save on the next start. Builds: `BUILDS\TZ-VI Launcher.exe`
  `1c3711228a661cc587cfba181c3ef46dff2407df74edee2eeb552e4787f91238`,
  `BUILDS\TZ-VI Launcher_0.2.0_x64-setup.exe`
  `a71f49293bcf65f96040923e563935c0d9999ef4ce82591a00fcc3c7f82ff7a2`.
- **2026-12-08, night, later**: The window stays open when a game starts (minimize is off unless
  turned on). Coloured console, session cards, glassy panels, a PortWatch page under System,
  mod folders and per-mod settings, and a prompt for the official Rust and C++ downloads when
  those tools are missing. Builds: `BUILDS\TZ-VI Launcher.exe`
  `33d4bcabe3f038bb753309772603399c8ed490034152c3fa6d4eb8c49f6a9c1f`,
  `BUILDS\TZ-VI Launcher_0.2.0_x64-setup.exe`
  `b6268a80b0a58807c635f5e73923a170035d0e177cc2b1731cab11df3c683468`.
- **2026-12-08, night, later still**: A build's Settings tab also edits the game's own
  `settings.ini` (resolution, upscaler, texture detail, and the rest of the F10 list). The
  starter's `options.ini` stays the two keys it reads. Builds: `BUILDS\TZ-VI Launcher.exe`
  `450cd2fea59b034d06097979344906b790d899e2f5739ac80307d8681071dc74`,
  `BUILDS\TZ-VI Launcher_0.2.0_x64-setup.exe`
  `a835bb0a9aabe6a387ba798de73209173a2407f777c93c6dd721e9733726e6df`.
- **2026-12-08, morning**: A LarpCity build will not start without the compiled
  `bin\shader-replace` from its FULL zip (the built form of `shaders/replace`). A source build
  borrows that folder from a release install. The SDL3.dll warning is no longer shown as a
  crash: that file is optional and is not in the package. Builds: `BUILDS\TZ-VI Launcher.exe`
  `d4bbdce4729af1da292014fb83ec48a9ccbfebffb6c27384cbc3abef0be0f750`,
  `BUILDS\TZ-VI Launcher_0.2.0_x64-setup.exe`
  `c493ee71efb2cd62d3e51d4d9eee7f9a811f7edb9adc277db25e0be3c5770a87`.
- **2026-12-08, morning, later**: The NVIDIA shader-heap button follows LarpCity's own split:
  1 GB when the card is under 11.5 GB, 2 GB from there up. 2 GB on an 8 GB card is what
  filled the card and crashed the shadow copies after a few minutes. Builds:
  `BUILDS\TZ-VI Launcher.exe`
  `6bf4954d4477b5ac72aa6ea53ef19f2d84f93561126a4fb68f44233d7f7be222`,
  `BUILDS\TZ-VI Launcher_0.2.0_x64-setup.exe`
  `e51a600b6faab96bbded68cffb1ca422ef57aa36faf8779e3b002ff0b8c27636`.
- **2026-12-08, morning, later still**: On a card under 11.5 GB, a LarpCity start fills picture
  keys that are still `default`: textures two levels down, shadows and ray tracing at the low
  end, and DLSS performance on NVIDIA. A full texture pool on an 8 GB card is what the shadow
  copies crash on. A value the game's menu already wrote is left alone. Builds:
  `BUILDS\TZ-VI Launcher.exe`
  `64de5c0d6d7b9182f067f3a58255a34a39f88797de450b0b5033ad3db7ec89b6`,
  `BUILDS\TZ-VI Launcher_0.2.0_x64-setup.exe`
  `a322a165f7b556f71c8de57182666561ba91e68c2e4eebd057d5c6c4024c21ef`.
- **2026-12-09**: Built-in saves and a shared save folder (Saves page). The game's settings
  now take effect: changes made while it runs wait until it closes, the tab follows F10,
  defaults show the game's own value, fixed keys are locked, decimal value lists parse right,
  and the small-card easing no longer undoes a reset. Eight presets including PortWatch Lab,
  and reset to the build's defaults. PortWatch's mods on the Mods page. The title bar drags
  the window itself. The installer is about 21 MB because of the saves. Builds:
  `BUILDS\TZ-VI Launcher.exe`
  `0aed5b97270b6a47c954f1de9995413cac512513de10e717cf4f5cee549e4b42`,
  `BUILDS\TZ-VI Launcher_0.2.0_x64-setup.exe`
  `0140dd96afd9d4816285bccc33bfe9a00c334fbfc658d190422c8b06d6051c28`.
- **2026-12-09, later**: The Mods page is one list, PortWatch's, with the launcher's install
  controls in the cards of the mods it installs (Menyoo DX12, Kerosene). Builds:
  `BUILDS\TZ-VI Launcher.exe`
  `e9458972096896c3837452a002a8e0bd001809cdd42d92e7ad088f4d09a18946`,
  `BUILDS\TZ-VI Launcher_0.2.0_x64-setup.exe`
  `fd4a1290cc759387155bc3b3f5b3fe585aa9467fcb84cc2c852c77931df11b73`.
- **2026-12-09, evening**: Session fps were wrong: every LarpCity session showed 60, read from
  `desired_fps=60` on the settings line. LarpCity writes its frame lines ("15.4 fps, 64.9
  ms/frame … 4773 draws/frame", every 5 s) to `play.log.err`. Now only measured rates count,
  samples under 500 draws a frame (loading, menus) are left out, and the 1 % / 5 % lows come
  from its frame-time percentiles. Old sessions lost their numbers (the newest of each build
  was read again). The release-file picker took LarpCity's AMD zip on NVIDIA (its NVIDIA zip
  names no vendor); fixed. Square art shows as a tile in banners; the Library has your numbers
  and recent sessions. Update check on Okaf6/TZ-VI-Launcher. Builds:
  `BUILDS\TZ-VI Launcher.exe`
  `9f4d1062c6435d564bcdc7f438d644d83b2c8ea19468b476e7ac2a64aecd0f5e`,
  `BUILDS\TZ-VI Launcher_0.2.0_x64-setup.exe`
  `22050dc14d8f74e509139484ea4476e1958007ee90640328c1049e74724cb344`.
- **2026-12-09, night**: Frame rates read the same way for every PortWatch build (`fps.rs`):
  both report-line formats, frame-time lows, the families' log folders, the window title
  once a second (also live fps), time in other windows left out. Launcher updates by version
  tag, checked every 6 hours, with a sidebar pill and "Update now". Version 0.3.0. Builds:
  `BUILDS\TZ-VI Launcher.exe`
  `bef8c9f923c1568066af6328e39cadd45fa216a80e3ad988ae0f31ea84d4f23c`,
  `BUILDS\TZ-VI Launcher_0.3.0_x64-setup.exe`
  `8fdd6d3997e8b8b92eb7da7c7526e00faf53f0bcd17799c4fa5ebb7ca9532858`.
