//! Starting an installed build, the way the build itself starts.
//!
//! - **script**: larp-family packages ship `bin\launch.ps1`, which their `series-s.cmd` and
//!   `series-x.cmd` run. It reads `game-dir.txt` and `options.ini`, sets its own `LARP_`
//!   switches and writes `logs\play.log`. The launcher runs that same script (`-SeriesS` for a
//!   Series S, `-Intro` to keep the intro), so the build's own settings apply.
//! - **exe**: the build's program with a command line (`{game_exe}`, `{game_dir}` and
//!   `{console}` filled in). larp programs also get the `LARP_` folders and controls that
//!   larp's start scripts set.
//!
//! A thread watches the game; when it ends, the session (time, how it ended, frame rate from
//! the log) is recorded and the window is told with a `run` event.

use std::io::{Read, Seek, SeekFrom};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex as StdMutex;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};

use crate::install::{self, build_dir};
use crate::{sessions, AppState, CREATE_NO_WINDOW};

pub const DEFAULT_ARGS: &str = r#"run "{game_exe}" --console {console} --execute"#;

/// One start from `--play`, consumed by `shortcut_play`. Console is applied for that start only.
static SHORTCUT: StdMutex<Option<(String, String, bool)>> = StdMutex::new(None);
static CONSOLE_ONCE: StdMutex<Option<String>> = StdMutex::new(None);
static EXIT_ON_CLOSE: AtomicBool = AtomicBool::new(false);

/// Reads `--play <id> [--console s|x] [--exit-on-close]` from this process. A Steam
/// non-Steam shortcut uses the same line. The saved console choice is left as it is.
pub fn read_shortcut_args() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    let mut play: Option<String> = None;
    let mut console = String::new();
    let mut exit = false;
    while i < args.len() {
        match args[i].as_str() {
            "--play" => {
                i += 1;
                if i < args.len() {
                    play = Some(args[i].clone());
                }
            }
            "--console" => {
                i += 1;
                if i < args.len() {
                    console = match args[i].to_ascii_lowercase().as_str() {
                        "s" | "ss" | "series-s" => "series-s".into(),
                        "x" | "sx" | "series-x" => "series-x".into(),
                        other => other.to_string(),
                    };
                }
            }
            "--exit-on-close" => exit = true,
            _ => {}
        }
        i += 1;
    }
    if let Some(id) = play {
        if let Ok(mut slot) = SHORTCUT.lock() {
            *slot = Some((id, console, exit));
        }
    }
}

fn resolve_install(raw: &str) -> Result<String, String> {
    let want = raw.trim();
    if want.is_empty() {
        return Err("the shortcut did not name a build".into());
    }
    if install::load(want).is_some() {
        return Ok(want.to_string());
    }
    let hit = install::installed().into_iter().find(|i| {
        i.id.eq_ignore_ascii_case(want)
            || i.name.eq_ignore_ascii_case(want)
            || i.repo.rsplit('/').next().is_some_and(|tail| tail.eq_ignore_ascii_case(want))
    });
    hit.map(|i| i.id).ok_or_else(|| format!("{want} is not installed. Install it on Builds, then use the shortcut."))
}
pub const TITLE_EXE: &str = "game_scarlett_master.exe";

pub struct Run {
    pub child: Child,
    pub id: String,
    /// What the launcher captured (the script's or the program's own output).
    pub log: PathBuf,
    /// The game's log: `logs\play.log` for the script, else the same as `log`.
    pub game_log: PathBuf,
    pub started: u64,
    pub name: String,
    pub version: String,
    pub console: String,
    pub launch: String,
    pub extra: Option<Child>,
    /// Reads the game's window title once a second (its frame rate, and whether it is in front).
    pub watch: Option<crate::fps::Watch>,
    pub app_dir: PathBuf,
    pub exe: String,
    /// Picture, mods and shaders as they were when the game started.
    pub setup: sessions::Setup,
    /// The simulation cap this launcher wrote, so turning the setting off can put the stock value back.
    pub sim_written: Option<f32>,
    /// The height cap this session raised, so turning it off can put the stock height back.
    pub sky: crate::sky::Hold,
    sim_try: std::time::Instant,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Config {
    #[serde(default)]
    pub game_dir: String,
    /// "series-s" or "series-x".
    #[serde(default = "series_s")]
    pub console: String,
    /// "auto", "mnk", "xbox" or "ps".
    #[serde(default = "auto_controls")]
    pub controls: String,
    #[serde(default)]
    pub selected: String,
    #[serde(default = "no")]
    pub minimize: bool,
    /// The window's accent colour.
    #[serde(default = "violet")]
    pub accent: String,
    /// The window's theme. Colours and layout only.
    #[serde(default = "night")]
    pub theme: String,
    /// The player's shared save folder (the game's `saves`), or "" for each build's own.
    #[serde(default)]
    pub save_dir: String,
    /// Release notes already shown (`launcher:<tag>`, `build:<id>:<tag>`).
    #[serde(default)]
    pub seen_notes: Vec<String>,
    /// Set once the notes present at the first check were marked seen without showing them.
    #[serde(default)]
    pub notes_ready: bool,
    /// Installed builds, in the order the player dragged them. Missing ids stay at the end.
    #[serde(default)]
    pub install_order: Vec<String>,
    /// Features that are still being tried. Off until the player turns them on in Settings.
    #[serde(default)]
    pub experimental: bool,
}

fn series_s() -> String {
    "series-s".into()
}

fn night() -> String {
    "night".into()
}

pub(crate) fn known_theme(name: &str) -> bool {
    matches!(
        name,
        "night" | "dusk" | "paper" | "harbor" | "signal" | "ember" | "terminal" | "poster" | "deck" | "compact"
            | "ink" | "slate" | "midnight" | "glacier" | "ocean" | "moss" | "olive" | "wine" | "plum" | "neon"
            | "blood" | "copper" | "rust" | "sunset" | "noir" | "sand" | "snow" | "rose" | "matcha" | "fog"
            | "lavender" | "newsprint" | "billboard" | "arcade" | "cockpit" | "shelf" | "gallery" | "studio"
            | "marquee" | "blueprint" | "carbon" | "pocket"
    )
}
fn auto_controls() -> String {
    "auto".into()
}
fn violet() -> String {
    "violet".into()
}
fn no() -> bool {
    false
}

impl Default for Config {
    fn default() -> Self {
        Config { game_dir: String::new(), console: series_s(), controls: auto_controls(), selected: String::new(), minimize: false, accent: violet(), theme: night(), save_dir: String::new(), seen_notes: Vec::new(), notes_ready: false, install_order: Vec::new(), experimental: false }
    }
}

fn config_path() -> PathBuf {
    crate::root().join("launcher.json")
}

pub fn config() -> Config {
    std::fs::read(config_path()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

/// Written to a new file first, then moved over the old one, so a crash mid-write never
/// leaves half a file.
pub(crate) fn save_config(c: &Config) -> Result<(), String> {
    std::fs::create_dir_all(crate::root()).map_err(|e| e.to_string())?;
    let tmp = config_path().with_extension("json.new");
    std::fs::write(&tmp, serde_json::to_vec_pretty(c).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, config_path()).map_err(|e| e.to_string())
}

pub fn running_id(state: &AppState) -> Option<String> {
    state.run.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map(|r| r.id.clone())
}

#[derive(Serialize)]
pub struct Status {
    version: String,
    config: Config,
    game_ok: bool,
    running: Option<String>,
    started: Option<u64>,
    root: String,
    /// Windows 11's Mica is under the window (see `look.rs`).
    mica: bool,
}

pub(crate) fn status_of(state: &AppState) -> Status {
    let config = config();
    let game_ok = !config.game_dir.is_empty() && Path::new(&config.game_dir).join(TITLE_EXE).exists();
    let (running, started) = {
        let guard = state.run.lock().unwrap_or_else(|e| e.into_inner());
        (guard.as_ref().map(|r| r.id.clone()), guard.as_ref().map(|r| r.started))
    };
    Status { version: env!("CARGO_PKG_VERSION").into(), game_ok, running, started, root: crate::root().display().to_string(), mica: crate::look::mica(), config }
}

#[tauri::command]
pub fn launcher_status(state: tauri::State<AppState>) -> Status {
    status_of(&state)
}

#[tauri::command]
pub async fn choose_game(app: AppHandle) -> Result<Status, String> {
    let picked = tauri::async_runtime::spawn_blocking(|| rfd::FileDialog::new().set_title("The folder with game_scarlett_master.exe").pick_folder())
        .await
        .map_err(|e| e.to_string())?;
    if let Some(dir) = picked {
        if !dir.join(TITLE_EXE).exists() {
            return Err(format!("{TITLE_EXE} is not in {}", dir.display()));
        }
        let mut c = config();
        c.game_dir = dir.display().to_string();
        save_config(&c)?;
    }
    let state = app.state::<AppState>();
    Ok(status_of(&state))
}

#[derive(Deserialize)]
pub struct Choices {
    console: Option<String>,
    controls: Option<String>,
    selected: Option<String>,
    minimize: Option<bool>,
    accent: Option<String>,
    theme: Option<String>,
    experimental: Option<bool>,
}

#[tauri::command]
pub fn set_choices(state: tauri::State<AppState>, choices: Choices) -> Result<Status, String> {
    let mut c = config();
    if let Some(v) = choices.console.filter(|v| v == "series-s" || v == "series-x") {
        c.console = v;
    }
    if let Some(v) = choices.controls.filter(|v| ["auto", "mnk", "xbox", "ps"].contains(&v.as_str())) {
        c.controls = v;
    }
    if let Some(v) = choices.selected.filter(|v| v.is_empty() || install::valid_id(v)) {
        c.selected = v;
    }
    if let Some(v) = choices.minimize {
        c.minimize = v;
    }
    if let Some(v) = choices.accent.filter(|v| ["violet", "pink", "cyan", "lime", "amber"].contains(&v.as_str())) {
        c.accent = v;
    }
    if let Some(v) = choices.theme.filter(|v| known_theme(v)) {
        c.theme = v;
    }
    if let Some(v) = choices.experimental {
        c.experimental = v;
    }
    save_config(&c)?;
    crate::experimental::sync_all();
    Ok(status_of(&state))
}

/// Splits a command line on spaces, keeping "quoted parts" whole.
pub(crate) fn split_args(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    let mut any = false;
    for ch in line.chars() {
        match ch {
            '"' => {
                quoted = !quoted;
                any = true;
            }
            c if c.is_whitespace() && !quoted => {
                if any {
                    out.push(std::mem::take(&mut cur));
                    any = false;
                }
            }
            c => {
                cur.push(c);
                any = true;
            }
        }
    }
    if any {
        out.push(cur);
    }
    out
}

pub fn is_larp(exe: &Path) -> bool {
    exe.file_stem().is_some_and(|s| s.to_string_lossy().to_ascii_lowercase().starts_with("larp"))
}

#[allow(dead_code)]
fn is_vodka(exe: &Path) -> bool {
    exe.file_stem().is_some_and(|s| s.eq_ignore_ascii_case("vodka"))
}

/// Vodka ships `scripts\get-runtimes.ps1` and does not start without the Direct3D runtime
/// (and the DLSS files it asks for). The script is the build's own: it checks each file
/// and downloads only what is missing. A finished run is remembered so Play does not
/// repeat it.
fn ensure_runtimes(dir: &Path) -> Result<(), String> {
    let script = dir.join("scripts").join("get-runtimes.ps1");
    if !script.is_file() {
        return Ok(());
    }
    let stamp = dir.join("runtimes.ok");
    let core = dir.join("D3D12").join("D3D12Core.dll");
    let script_m = std::fs::metadata(&script).and_then(|m| m.modified()).ok();
    let stamp_m = std::fs::metadata(&stamp).and_then(|m| m.modified()).ok();
    let text = std::fs::read_to_string(&script).unwrap_or_default();
    // vodka-rdna (and any script that says so) will not start without the replacement
    // shaders. Those are not in the zip: the script pulls them from that build's source.
    let wants_shaders = text.contains("Shaders = @{");
    let shaders_ok = !wants_shaders || crate::install::has_dxil(&dir.join("shader-replace"));
    if core.is_file() && shaders_ok && stamp_m.is_some_and(|t| script_m.is_none_or(|s| t >= s)) {
        return Ok(());
    }
    if core.is_file() && !shaders_ok {
        crate::runtimes::install_components(dir, &["Shaders".into()])?;
        return Ok(());
    }
    crate::runtimes::install_listed(dir)?;
    let _ = std::fs::write(&stamp, b"ok");
    Ok(())
}

/// Video memory from the last `play.log` (`vram_mb=`), else a fresh look at the
/// card. The bool is whether that card is NVIDIA.
pub(crate) fn card_vram(app_dir: &Path) -> (u32, bool) {
    if let Ok(log) = std::fs::read_to_string(app_dir.join("logs").join("play.log")) {
        let mut mb = None;
        let mut nvidia = false;
        for line in log.lines() {
            if let Some(rest) = line.split("vram_mb=").nth(1) {
                let n: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
                mb = n.parse().ok();
            }
            if line.contains("vendor=0x10de") {
                nvidia = true;
            }
        }
        if let Some(mb) = mb {
            return (mb, nvidia);
        }
    }
    let (gb, nvidia) = crate::system::card();
    ((gb * 1024.0) as u32, nvidia)
}

/// larp reads the game folder from `game-dir.txt` beside its scripts (UTF-8, no BOM).
fn write_game_dir(app_dir: &Path, game_dir: &str) {
    let _ = std::fs::write(app_dir.join("game-dir.txt"), format!("{game_dir}\r\n"));
}

fn powershell() -> PathBuf {
    let windows = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    let own = windows.join("System32").join("WindowsPowerShell").join("v1.0").join("powershell.exe");
    if own.exists() {
        own
    } else {
        PathBuf::from("powershell.exe")
    }
}

/// Off the window's thread: a command that is not async runs on it, and starting a build
/// reads files, makes links and may ask the system about the card.
#[tauri::command]
pub async fn play(app: AppHandle, id: String, no_mods: Option<bool>) -> Result<Status, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        play_now(app.clone(), &state, id, no_mods.unwrap_or(false))
    })
    .await
    .map_err(|e| e.to_string())?
}

fn play_now(app: AppHandle, state: &AppState, id: String, no_mods: bool) -> Result<Status, String> {
    if let Some(other) = running_id(&state) {
        return Err(format!("{other} is still running"));
    }
    // A run without mods that never finished here: its mods go back first.
    crate::mods::restore_paused(&id);
    let result = start(app, state, &id, no_mods);
    if result.is_err() {
        EXIT_ON_CLOSE.store(false, Ordering::Relaxed);
        if let Ok(mut slot) = CONSOLE_ONCE.lock() {
            *slot = None;
        }
        crate::mods::restore_paused(&id);
    }
    result
}

/// Starts the build named on the command line, if this process was opened with `--play`.
/// None when it was a normal open. `--exit-on-close` closes the launcher when that game ends.
#[tauri::command]
pub async fn shortcut_play(app: AppHandle) -> Result<Option<Status>, String> {
    let taken = SHORTCUT.lock().ok().and_then(|mut g| g.take());
    let Some((raw, console, exit)) = taken else {
        return Ok(None);
    };
    let id = resolve_install(&raw)?;
    if exit {
        EXIT_ON_CLOSE.store(true, Ordering::Relaxed);
    }
    if console == "series-s" || console == "series-x" {
        if let Ok(mut slot) = CONSOLE_ONCE.lock() {
            *slot = Some(console);
        }
    }
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        play_now(app.clone(), &state, id, false)
    })
    .await
    .map_err(|e| e.to_string())?
    .map(Some)
}

fn start(app: AppHandle, state: &AppState, id: &str, no_mods: bool) -> Result<Status, String> {
    let id = id.to_owned();
    let mut install = install::load(&id).ok_or("this build is not installed")?;
    let app_dir = build_dir(&id).join("app");
    let pkg = install::package_dir(&install);
    // An install that remembered the build's own launcher (vodka-launcher.exe) is pointed
    // at the port instead, once, before anything is started.
    if install::foreign_launcher(&install.exe) {
        install::survey(&mut install);
        let _ = install::save(&install);
    }
    let c = config();
    let game_exe = Path::new(&c.game_dir).join(TITLE_EXE);
    if c.game_dir.is_empty() || !game_exe.exists() {
        return Err("Choose the game folder first (Settings)".into());
    }
    let once = CONSOLE_ONCE.lock().ok().and_then(|mut g| g.take());
    let console = once
        .filter(|s| s == "series-s" || s == "series-x")
        .unwrap_or_else(|| if install.prefs.console.is_empty() { c.console.clone() } else { install.prefs.console.clone() });
    // The package is `app\`, or the one wrapper folder a release zip kept (`LarpNeo\`).
    // The script reads game-dir.txt and writes logs there, beside its own bin\.
    replacement_shaders(&pkg)?;
    // Changes made while the game last ran, if the launcher closed before it did.
    let _ = crate::options::apply_pending(&id);
    // An 8 GB card with the title's full textures sits on a full stream pool,
    // and the shadow copies then crash. Keys the menu already set are kept.
    // Small-card easing for any PortWatch package that ships the title settings.ini
    // (larp, vodka, forks). Neo keeps its own defaults until PortWatch lists a score.
    let settings_ini = [
        pkg.join("data").join("7952987A").join("settings.ini"),
        pkg.join("settings.ini"),
        app_dir.join("data").join("7952987A").join("settings.ini"),
    ]
    .into_iter()
    .any(|p| p.is_file());
    if settings_ini && !install.repo.eq_ignore_ascii_case("larpcity/larpcity-neo") {
        let (mb, nvidia) = card_vram(&pkg);
        if mb > 0 && mb < 11_776 {
            let _ = crate::options::ease_small_card(&id, nvidia);
        }
    }
    write_game_dir(&pkg, &c.game_dir);
    if crate::revive_cfg::is_revive(&install.exe) {
        let _ = crate::revive_cfg::apply(&game_exe, &console, &install.prefs);
    }
    let logs = pkg.join("logs");
    for sub in ["cache", "data", "logs"] {
        let _ = std::fs::create_dir_all(pkg.join(sub));
    }
    // The save folder: the build's own, or linked to the player's shared one.
    crate::saves::link_build(&id)?;
    let setup = sessions::capture(&id, no_mods);
    if no_mods {
        crate::mods::pause_all(&id)?;
    }
    let started = install::now();
    if let Some(rel) = crate::kelvaroq::engine_rel(&app_dir) {
        // Kelvaroq.exe and kelvaroq-cli open Kelvaroq's window. The game is the engine.
        if install.exe != rel || install.launch != "exe" {
            install.exe = rel;
            install.launch = "exe".into();
            install.args.clear();
            let _ = install::save(&install);
        }
    }
    if install.launch != "script" {
        crate::cli_help::align(&mut install);
    }
    let script = install.launch_script();
    let launch_args = install.args.clone();
    // Neo's playable package is the release zip. Its own series-x.cmd runs bin\launch.ps1,
    // which starts `larp.exe run <game> --execute`. A source build has no such package.
    if install.repo.eq_ignore_ascii_case("larpcity/larpcity-neo") && install.launch_script().is_none() {
        return Err("LarpCity Neo starts from its release zip, through bin\\launch.ps1 (what series-x.cmd runs). Building the source does not make that package.".into());
    }

    let (mut cmd, log, game_log) = match (install.launch.as_str(), script) {
        ("script", Some(script)) => {
            let mut cmd = Command::new(powershell());
            cmd.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"]).arg(&script);
            if console == "series-s" {
                cmd.arg("-SeriesS");
            }
            if install.prefs.intro && install.has_intro {
                cmd.arg("-Intro");
            }
            // Script starters inherit env into the child exe (launch.ps1 → larp/vodka/…).
            // Same LARP_* / controls / data folders as the direct-exe path, for every PortWatch build.
            let script_bin = script.parent().map(|p| p.to_path_buf()).unwrap_or_else(|| pkg.join("bin"));
            let exe_for_env = [
                script_bin.join("larp.exe"),
                script_bin.join("vodka.exe"),
                pkg.join("larp.exe"),
                pkg.join("vodka.exe"),
            ]
            .into_iter()
            .find(|p| p.is_file())
            .or_else(|| {
                install.exes.iter().map(|e| app_dir.join(e)).find(|p| p.is_file())
            })
            .unwrap_or_else(|| script_bin.join("larp.exe"));
            let home = script_bin.clone();
            ensure_runtimes(&home)?;
            larp_env(&mut cmd, &exe_for_env, &pkg, &c.controls, &install.prefs);
            (cmd, logs.join("launcher.log"), logs.join("play.log"))
        }
        _ => {
            if install.exe.is_empty() {
                return Err("This package has no engine program. Its own launcher makes that program on first setup, and this launcher does not run that setup.".into());
            }
            let exe = app_dir.join(&install.exe);
            if !exe.exists() {
                return Err(format!("{} is missing; install the build again", install.exe));
            }
            let kelvaroq = crate::kelvaroq::is_engine(&exe);
            let args = if kelvaroq {
                crate::kelvaroq::launch_args(&game_exe, &console, &install.prefs)
            } else {
                let filled = split_args(if launch_args.trim().is_empty() { DEFAULT_ARGS } else { &launch_args })
                    .into_iter()
                    .map(|a| a.replace("{game_exe}", &game_exe.display().to_string()).replace("{game_dir}", &c.game_dir).replace("{console}", &console))
                    .collect();
                crate::cli_help::with_console(&install, filled, &console)
            };
            let home = exe.parent().unwrap_or(app_dir.as_path());
            ensure_runtimes(home)?;
            let mut cmd = Command::new(&exe);
            cmd.args(&args);
            // Vodka-launcher puts --stream-budget / --card-budget before the trailing `--`.
            // Builds that do not take those flags ignore unknown args poorly, so only add
            // them when the filled line already uses the `run` form (every PortWatch larp fork).
            // Kelvaroq already has those flags in front of `--`, where its engine reads them.
            if !kelvaroq && args.iter().any(|a| a == "run") {
                if let Some(mb) = install.prefs.stream_budget {
                    cmd.arg("--stream-budget").arg(mb.to_string());
                }
                if let Some(mb) = install.prefs.card_budget {
                    cmd.arg("--card-budget").arg(mb.to_string());
                }
            }
            if kelvaroq {
                let data = install::data_dir(&id);
                let cache = data.parent().map(|p| p.join("cache")).unwrap_or_else(|| app_dir.join("cache"));
                let _ = std::fs::create_dir_all(&data);
                let _ = std::fs::create_dir_all(&cache);
                crate::kelvaroq::prepare(&mut cmd, &exe, &game_exe, &console, &data, &cache)?;
            } else {
                // Every PortWatch build that descends from VIctory / larp reads these. Builds that
                // ignore them are unchanged. Data/cache sit on the package folder (app\, or the
                // wrapper zip folder such as LarpNeo\) so Saves and Play share one place.
                larp_env(&mut cmd, &exe, &pkg, &c.controls, &install.prefs);
            }
            let stem = exe.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "build".into());
            let log = logs.join(format!("{stem}-{console}-{started}.log"));
            (cmd, log.clone(), log)
        }
    };
    if crate::mods::shvi_installed(&id) {
        cmd.env("LARP_SHVI", "1");
    }
    let out = std::fs::File::create(&log).map_err(|e| e.to_string())?;
    let err = out.try_clone().map_err(|e| e.to_string())?;
    let work = if crate::kelvaroq::is_engine(&app_dir.join(&install.exe)) {
        app_dir.join(&install.exe).parent().unwrap_or(app_dir.as_path()).to_path_buf()
    } else if install.launch == "script" {
        pkg.clone()
    } else {
        app_dir.clone()
    };
    cmd.current_dir(&work).stdin(Stdio::null()).stdout(Stdio::from(out)).stderr(Stdio::from(err)).creation_flags(CREATE_NO_WINDOW);
    let child = cmd.spawn().map_err(|e| format!("could not start {}: {e}", install.name))?;

    // ViceX finds the game once it runs, so it can start right away.
    let extra = if install.prefs.vicex {
        crate::mods::vicex_exe().and_then(|exe| Command::new(&exe).current_dir(exe.parent().unwrap_or(Path::new("."))).spawn().ok())
    } else {
        None
    };

    *state.run.lock().unwrap_or_else(|e| e.into_inner()) = Some(Run {
        child,
        id: id.clone(),
        log,
        game_log,
        started,
        name: install.name.clone(),
        version: install.version.clone(),
        console,
        launch: install.launch.clone(),
        extra,
        watch: Some(crate::fps::Watch::start(app_dir.clone())),
        app_dir: work,
        exe: install.exe.clone(),
        setup,
        sim_written: None,
        sky: crate::sky::Hold::default(),
        sim_try: std::time::Instant::now() - Duration::from_secs(3),
    });
    watch(app.clone());
    let _ = app.emit("run", Some(id));
    if c.minimize {
        if let Some(window) = app.get_webview_window("main") {
            let _ = window.minimize();
        }
    }
    Ok(status_of(&state))
}

/// LarpCity stops at once when `bin\shader-replace` has none of the compiled shaders from its
/// release. Those files are the built form of `shaders/replace` in the repository.
fn replacement_shaders(app_dir: &Path) -> Result<(), String> {
    let bin = app_dir.join("bin");
    if !bin.join("larp.exe").is_file() {
        return Ok(());
    }
    if install::has_dxil(&bin.join("shader-replace")) {
        return Ok(());
    }
    Err("This build is missing its replacement shaders (bin\\shader-replace). LarpCity does not start without them. They come in the FULL release zip; shaders/replace in the repository is the source those files are built from.".into())
}

/// Store entitlements + engine launch env the same way vodka-launcher does.
/// Every PortWatch build that reads a variable uses it; the rest ignore it.
fn owned_env(cmd: &mut Command, prefs: &install::BuildPrefs) {
    let mut ids = Vec::new();
    if prefs.ultimate_edition {
        ids.push("9PN4LLBR8RCH");
    }
    if prefs.vice_city_pack {
        ids.push("9PLVSSH8849X");
    }
    if !ids.is_empty() {
        cmd.env("LARP_OWNED", ids.join(","));
    }
}

fn engine_env(cmd: &mut Command, bin: &Path, prefs: &install::BuildPrefs) {
    owned_env(cmd, prefs);
    let workers = prefs.subrender_workers.clamp(5, 8);
    cmd.env("LARP_SUBRENDER_WORKERS", workers.to_string())
        .env("LARP_LAZY_PIPELINES", if prefs.lazy_pipelines { "1" } else { "0" })
        .env("LARP_ULTRAWIDE", if prefs.ultrawide { "1" } else { "0" });
    if !prefs.async_compute {
        cmd.env("LARP_ASYNC_COMPUTE", "0");
    }
    if !prefs.allow_tearing {
        cmd.env("LARP_NO_TEARING", "1");
    }
    if prefs.vsync {
        cmd.env("LARP_VSYNC", "1");
    }
    if prefs.weather_fix {
        cmd.env("LARP_WEATHER_FIX", "1");
    }
    if let Some(bias) = prefs.mip_bias {
        if bias.is_finite() {
            cmd.env("LARP_MIP_BIAS", bias.to_string());
        }
    }
    if let Some(mb) = prefs.kept_mips_mb {
        cmd.env("LARP_KEPT_MIPS_MB", mb.to_string());
    }
    if let Some(gb) = prefs.dstorage_cache_gb {
        cmd.env("LARP_DSTORAGE_CACHE_GB", gb.to_string());
    }
    // DualSense: vodka-launcher leaves these unset when on (auto while a PS pad is connected);
    // sets 0 when off. `1` would force the PS5 rumble curve on Xbox pads.
    if !prefs.ds_triggers {
        cmd.env("LARP_DS_TRIGGERS", "0");
    }
    if !prefs.ds_haptics {
        cmd.env("LARP_DS_HAPTICS", "0");
    }
    if matches!(prefs.ds_trigger_strength.as_str(), "strong" | "medium" | "weak" | "off") {
        cmd.env("LARP_DS_TRIGGER_STRENGTH", &prefs.ds_trigger_strength);
    }
    if prefs.ds_lightbar != "dynamic" && !prefs.ds_lightbar.is_empty() {
        cmd.env("LARP_DS_LIGHTBAR", &prefs.ds_lightbar);
    }
    let mfg = {
        let custom = prefs.mfg_unlocker.trim();
        if !custom.is_empty() {
            let p = PathBuf::from(custom);
            p.is_file().then_some(p)
        } else {
            let bundled = bin.join("mfg").join("MFGUnlocker.dll");
            bundled.is_file().then_some(bundled)
        }
    };
    if let Some(mfg) = mfg {
        cmd.env("LARP_MFG_UNLOCKER", mfg);
    }
    let shaders = {
        let custom = prefs.shader_replace.trim();
        if !custom.is_empty() {
            let p = PathBuf::from(custom);
            p.is_dir().then_some(p)
        } else {
            [bin.join("shader-replace"), bin.parent().unwrap_or(bin).join("shader-replace")]
                .into_iter()
                .find(|p| p.is_dir())
        }
    };
    if let Some(dir) = shaders {
        cmd.env("LARP_SHADER_REPLACE", dir);
    }
}

fn larp_env(cmd: &mut Command, exe: &Path, app_dir: &Path, controls: &str, prefs: &install::BuildPrefs) {
    let bin = exe.parent().unwrap_or(app_dir).to_path_buf();
    cmd.env("LARP_CACHE_DIR", app_dir.join("cache"))
        .env("LARP_DATA_DIR", app_dir.join("data"))
        .env("LARP_DISPLAY_MODE", "borderless")
        .env("LARP_PRELOAD_THREADS", "high");
    // Forks that renamed the variables. The same folders, so saves and the
    // settings file stay in this build instead of the engine's own AppData folder.
    for prefix in ["SUSPECT", "LEONIDA"] {
        cmd.env(format!("{prefix}_CACHE_DIR"), app_dir.join("cache"))
            .env(format!("{prefix}_DATA_DIR"), app_dir.join("data"));
    }
    for (var, folder) in [
        ("LARP_DLSS_PATH", "dlss"),
        ("LARP_FSR_PATH", "fsr"),
        ("LARP_STREAMLINE_DIR", "streamline"),
        ("SUSPECT_DLSS_PATH", "dlss"),
        ("SUSPECT_STREAMLINE_DIR", "streamline"),
        ("LEONIDA_DLSS_PATH", "dlss"),
        ("LEONIDA_STREAMLINE_DIR", "streamline"),
    ] {
        if bin.join(folder).is_dir() {
            cmd.env(var, bin.join(folder));
        }
    }
    if app_dir.join("controls.ini").exists() {
        cmd.env("LARP_CONTROLS_INI", app_dir.join("controls.ini"));
    }
    engine_env(cmd, &bin, prefs);
    if let Some(size) = install::output_resolution(&prefs.resolution) {
        cmd.env("LARP_RESOLUTION", size);
    }

    // Builds that ship SDL3.dll (vodka and forks): match vodka-launcher — keep SDL, bind
    // LARP_MNK_BINDINGS, force SDL Xbox pads onto XInput (RawInput often lists them dead).
    // LarpCity has no SDL3.dll and uses XInput + LARP_CONTROLS below.
    let has_sdl = bin.join("SDL3.dll").is_file() || app_dir.join("SDL3.dll").is_file();
    let bindings = [app_dir.join("bindings.ini"), bin.join("bindings.ini")]
        .into_iter()
        .find(|p| p.is_file());
    if let Some(path) = &bindings {
        let _ = set_bindings_mnk(path, true);
        cmd.env("LARP_MNK_BINDINGS", path);
    }
    if has_sdl {
        cmd.env("SDL_JOYSTICK_RAWINPUT", "0");
        cmd.env("SDL_XINPUT_ENABLED", "1");
        match controls {
            "xbox" => {
                cmd.env("LARP_PROMPTS", "xbox");
            }
            "ps" => {
                cmd.env("LARP_PROMPTS", "playstation");
            }
            "mnk" => {
                cmd.env("LARP_PROMPTS", "keys");
            }
            _ => {
                cmd.env("LARP_PROMPTS", "auto");
            }
        }
        return;
    }
    match controls {
        "xbox" => {
            cmd.env("LARP_CONTROLS", "pad").env("LARP_PROMPTS", "xbox").env("LARP_KEYBOARD_DRIVING", "0");
        }
        "ps" => {
            cmd.env("LARP_CONTROLS", "pad").env("LARP_PROMPTS", "playstation").env("LARP_DS_TRIGGERS", "1").env("LARP_KEYBOARD_DRIVING", "0");
        }
        "mnk" => {
            cmd.env("LARP_CONTROLS", "mnk")
                .env("LARP_PROMPTS", "keys")
                .env("LARP_MOUSE_CAMERA", "direct")
                .env("LARP_KEYBOARD_DRIVING", "1")
                .env("LARP_VEHICLE_AUTO_CENTER", "0");
        }
        _ => {
            cmd.env("LARP_CONTROLS", "auto")
                .env("LARP_MOUSE_CAMERA", "direct");
        }
    }
}

/// Vodka reads `Enabled` in `bindings.ini`. Off = pad only (mouse does not steal).
fn set_bindings_mnk(path: &Path, on: bool) -> Result<(), String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let want = if on { "1" } else { "0" };
    let mut replaced = false;
    let mut out = String::with_capacity(text.len() + 16);
    for line in text.lines() {
        let bare = line.split('#').next().unwrap_or("").trim();
        if let Some((k, _)) = bare.split_once('=') {
            if k.trim().eq_ignore_ascii_case("Enabled") {
                out.push_str("Enabled = ");
                out.push_str(want);
                out.push_str("\r\n");
                replaced = true;
                continue;
            }
        }
        out.push_str(line);
        out.push_str("\r\n");
    }
    if !replaced {
        let insert = format!("Enabled = {want}\r\n");
        if let Some(i) = out.find(|c: char| c == '\n') {
            out.insert_str(i + 1, &insert);
        } else {
            out.insert_str(0, &insert);
        }
    }
    let tmp = path.with_extension("ini.new");
    std::fs::write(&tmp, out).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())
}

/// Waits for the game to end (or for Stop), then records the session.
fn watch(app: AppHandle) {
    std::thread::spawn(move || loop {
        crate::background_thread();
        std::thread::sleep(Duration::from_millis(800));
        let state = app.state::<AppState>();
        let ended = {
            let mut guard = state.run.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(run) = guard.as_mut() {
                if run.sim_try.elapsed() >= Duration::from_secs(2) {
                    run.sim_try = std::time::Instant::now();
                    if let Some(inst) = install::load(&run.id) {
                        if crate::simpatch::vodka_or_larp(&inst.exe) {
                            let pid = run.child.id();
                            let _ = crate::simpatch::sync(pid, inst.prefs.sim_patch, inst.prefs.sim_cap_ms, &mut run.sim_written);
                            let sky_on = crate::experimental::sky_enabled();
                            let _ = crate::sky::sync(pid, sky_on, &mut run.sky);
                        }
                    }
                }
            }
            match guard.as_mut().map(|r| r.child.try_wait()) {
                None => return, // Stop took it.
                Some(Ok(None)) => None,
                Some(Ok(Some(status))) => guard.take().map(|r| (r, status.code())),
                Some(Err(_)) => guard.take().map(|r| (r, None)),
            }
        };
        if let Some((run, code)) = ended {
            finish(&app, run, code, false);
            return;
        }
    });
}

fn finish(app: &AppHandle, mut run: Run, code: Option<i32>, stopped: bool) {
    if let Some(mut extra) = run.extra.take() {
        crate::kill_tree(extra.id());
        let _ = extra.wait();
    }
    // The game has written its settings for the last time: now the changes made in the
    // launcher while it ran go in.
    let _ = crate::options::apply_pending(&run.id);
    // "Play without mods": its mods go back now the game is closed.
    crate::mods::restore_paused(&run.id);
    let ended = install::now();
    let window = run.watch.take().map(crate::fps::Watch::finish).unwrap_or_default();
    let logs = crate::fps::session_logs(&run.app_dir, &[&run.game_log, &run.log], &run.exe, &run.id, run.started, ended);
    let fps = crate::fps::session_stats(&logs, run.started, ended, &window);
    let errors = sessions::errors_in(&logs[..logs.len().min(4)]);
    sessions::add(sessions::Session {
        build: run.id.clone(),
        name: run.name.clone(),
        version: run.version.clone(),
        console: run.console.clone(),
        launch: run.launch.clone(),
        started: run.started,
        ended,
        exit_code: code,
        ended_how: if stopped {
            "stopped"
        } else if code == Some(0) {
            "closed"
        } else {
            "crashed"
        }
        .into(),
        fps,
        errors,
        fps_from: 0,
        setup: run.setup,
        note: String::new(),
    });
    let _ = app.emit("run", None::<String>);
    if config().minimize {
        if let Some(window) = app.get_webview_window("main") {
            let _ = window.unminimize();
        }
    }
    if EXIT_ON_CLOSE.swap(false, Ordering::Relaxed) {
        app.exit(0);
    }
}

/// Off the window's thread: it waits for the game to end and reads its logs.
#[tauri::command]
pub async fn stop(app: AppHandle) -> Result<Status, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        stop_now(&app, &state)
    })
    .await
    .map_err(|e| e.to_string())
}

/// Frame rate of the game that is running now: the current reading, the average so far, and
/// the 1% low so far. The same reading a finished session keeps. None when nothing is running.
#[derive(Serialize)]
pub struct LivePlay {
    pub fps: Option<f64>,
    pub avg: Option<f64>,
    pub low1: Option<f64>,
}

#[tauri::command]
pub fn live_play(state: tauri::State<AppState>) -> Option<LivePlay> {
    let (app_dir, game_log, log, exe, id, started, window) = {
        let guard = state.run.lock().unwrap_or_else(|e| e.into_inner());
        let run = guard.as_ref()?;
        let window = run.watch.as_ref().map(|w| w.peek()).unwrap_or_default();
        (run.app_dir.clone(), run.game_log.clone(), run.log.clone(), run.exe.clone(), run.id.clone(), run.started, window)
    };
    let ended = install::now();
    let logs = crate::fps::session_logs(&app_dir, &[&game_log, &log], &exe, &id, started, ended);
    let stats = crate::fps::session_stats(&logs, started, ended, &window);
    let fps = crate::fps::live().or_else(|| stats.timeline.last().map(|p| p[1]));
    Some(LivePlay { fps, avg: stats.avg, low1: stats.low1 })
}

fn stop_now(app: &AppHandle, state: &AppState) -> Status {
    let taken = state.run.lock().unwrap_or_else(|e| e.into_inner()).take();
    if let Some(mut run) = taken {
        crate::kill_tree(run.child.id());
        let code = run.child.wait().ok().and_then(|s| s.code());
        finish(&app, run, code, true);
    }
    status_of(&state)
}

/// Opens one of the build's own start scripts in a console window of its own.
#[tauri::command]
pub fn run_script(id: String, script: String) -> Result<(), String> {
    let install = install::load(&id).ok_or("not installed")?;
    if !install.scripts.contains(&script) {
        return Err("that script is not part of this build".into());
    }
    let app_dir = build_dir(&id).join("app");
    let c = config();
    if !c.game_dir.is_empty() {
        write_game_dir(&app_dir, &c.game_dir);
    }
    let full = app_dir.join(crate::mods::safe_rel(&script).ok_or("bad path")?);
    let dir = full.parent().unwrap_or(&app_dir).to_path_buf();
    Command::new("cmd")
        .raw_arg(format!("/c start \"\" /D \"{}\" \"{}\"", dir.display(), full.display()))
        .stdin(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// NVIDIA driver shader-heap profile. Larp: `nv-profile --mb N`. Vodka: `nvprofile`.
/// Windows asks for Administrator itself.
#[tauri::command]
pub fn nv_profile(id: String, mb: u32) -> Result<(), String> {
    if ![1024, 2048].contains(&mb) {
        return Err("1024 or 2048".into());
    }
    let install = install::load(&id).ok_or("not installed")?;
    let exe = build_dir(&id).join("app").join(&install.exe);
    let stem = exe.file_stem().map(|s| s.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    let args = if is_larp(&exe) {
        format!("'nv-profile','--mb','{mb}'")
    } else if stem.contains("vodka") {
        "'nvprofile'".to_owned()
    } else {
        return Err("this build has no NVIDIA profile command".into());
    };
    Command::new(powershell())
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            &format!("Start-Process -FilePath $env:LAUNCH_EXE -ArgumentList {args} -Verb RunAs -Wait"),
        ])
        .env("LAUNCH_EXE", &exe)
        .stdin(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// The log to show for a build: the running game's, else the newest one written.
fn newest_log(state: &AppState, id: &str) -> Option<PathBuf> {
    if let Some(run) = state.run.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        if run.id == id {
            let fresh = std::fs::metadata(&run.game_log)
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .is_some_and(|t| t.as_secs() + 2 >= run.started);
            return Some(if fresh { run.game_log.clone() } else { run.log.clone() });
        }
    }
    let app_dir = build_dir(id).join("app");
    [app_dir.join("logs"), app_dir.clone()]
        .iter()
        .filter_map(|d| std::fs::read_dir(d).ok())
        .flat_map(|d| d.flatten())
        .filter(|e| e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("log")))
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .max_by_key(|(t, _)| *t)
        .map(|(_, p)| p)
}

fn tail(path: &Path, bytes: u64) -> String {
    let Ok(mut f) = std::fs::File::open(path) else { return String::new() };
    let len = f.metadata().map(|m| m.len()).unwrap_or(0);
    let _ = f.seek(SeekFrom::Start(len.saturating_sub(bytes)));
    let mut buf = Vec::new();
    let _ = f.read_to_end(&mut buf);
    let text = String::from_utf8_lossy(&buf).into_owned();
    if len > bytes {
        text.split_once('\n').map(|(_, rest)| rest.to_owned()).unwrap_or(text)
    } else {
        text
    }
}

#[derive(Serialize)]
pub struct LogSource {
    /// "game", or a path under the build such as `mods/ViceHook.log`.
    id: String,
    name: String,
    /// "game" or "mod".
    kind: String,
}

#[derive(Serialize)]
pub struct LogTail {
    path: String,
    text: String,
    fps: Option<f64>,
    sources: Vec<LogSource>,
}

fn log_files(dir: &Path, root: &Path, kind: &str, out: &mut Vec<LogSource>) {
    let from = out.len();
    let mut stack = vec![dir.to_path_buf()];
    let mut seen = 0;
    while let Some(d) = stack.pop() {
        if seen > 400 {
            break;
        }
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            seen += 1;
            let path = e.path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            if !path.extension().is_some_and(|x| x.eq_ignore_ascii_case("log")) {
                continue;
            }
            let rel = path.strip_prefix(root).unwrap_or(&path);
            let id = rel.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>().join("/");
            let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| id.clone());
            let folder = rel.parent().and_then(|p| p.file_name()).map(|s| s.to_string_lossy().into_owned());
            let name = match folder.as_deref() {
                Some(f) if f != "mods" && f != "shvi" && f != "scripts" && f != "logs" => format!("{f} · {stem}"),
                _ => stem,
            };
            out.push(LogSource { id, name, kind: kind.into() });
        }
    }
    out[from..].sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
}

/// The game log, then every `.log` a mod wrote under `mods\` or Script Hook.
fn sources_of(state: &AppState, id: &str) -> Vec<LogSource> {
    let mut out = Vec::new();
    if newest_log(state, id).is_some() {
        out.push(LogSource { id: "game".into(), name: "Game".into(), kind: "game".into() });
    }
    let app = build_dir(id).join("app");
    log_files(&app.join("mods"), &app, "mod", &mut out);
    log_files(&app.join("data").join("shvi"), &app, "mod", &mut out);
    out
}

fn picked_log(state: &AppState, id: &str, source: &str) -> Option<PathBuf> {
    if source.is_empty() || source == "game" {
        return newest_log(state, id);
    }
    let rel = crate::mods::safe_rel(&source.replace('/', "\\"))?;
    if !rel.extension().is_some_and(|x| x.eq_ignore_ascii_case("log")) {
        return None;
    }
    let app = build_dir(id).join("app");
    let full = app.join(rel);
    let mods = app.join("mods");
    let shvi = app.join("data").join("shvi");
    if !(full.starts_with(&mods) || full.starts_with(&shvi)) || !full.is_file() {
        return None;
    }
    Some(full)
}

/// The last part of several logs one after another, each under a `==> name <==` line (the way
/// `tail` shows many files): the game's first when `with_game`, then every mod log, newest
/// written last so the end of the view is what changed most recently.
fn merged_logs(state: &AppState, id: &str, with_game: bool, sources: Vec<LogSource>) -> LogTail {
    let app = build_dir(id).join("app");
    let mut parts: Vec<(std::time::SystemTime, String, String)> = Vec::new();
    let mut game_path = None;
    for src in sources.iter().filter(|s| if with_game { true } else { s.kind == "mod" }).take(16) {
        let Some(path) = picked_log(state, id, &src.id) else { continue };
        let at = std::fs::metadata(&path).and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH);
        let (budget, at) = if src.kind == "game" {
            game_path = Some(path.clone());
            (112 * 1024, std::time::UNIX_EPOCH) // the game's log first
        } else {
            (24 * 1024, at)
        };
        parts.push((at, src.name.clone(), tail(&path, budget)));
    }
    parts.sort_by_key(|p| p.0);
    let mut text = String::new();
    for (_, name, body) in &parts {
        text.push_str(&format!("==> {name} <==
"));
        text.push_str(body.trim_end());
        text.push_str("

");
    }
    let fps = game_path.and_then(|p| {
        let detail = tail(&sessions::detail_log(&p), 16 * 1024);
        crate::fps::live().or_else(|| detail.lines().rev().find_map(|l| crate::fps::frame_on_line(&sessions::plain_log(l)).map(|(f, _)| f)))
    });
    let path = if with_game { app.join("logs") } else { app.join("mods") };
    LogTail { path: path.display().to_string(), text, fps, sources }
}

/// Off the window's thread: it reads up to 160 KB of one log. `source` is "game" or a mod log
/// from `sources` (`mods/ViceHook.log`). The list is read again each time, so a new mod log shows up.
#[tauri::command]
pub async fn log_tail(app: AppHandle, id: String, source: Option<String>) -> Result<LogTail, String> {
    let source = source.unwrap_or_else(|| "game".into());
    tauri::async_runtime::spawn_blocking(move || log_tail_now(&app.state::<AppState>(), id, source)).await.map_err(|e| e.to_string())
}

fn log_tail_now(state: &AppState, id: String, source: String) -> LogTail {
    let empty = LogTail { path: String::new(), text: String::new(), fps: None, sources: Vec::new() };
    if !install::valid_id(&id) {
        return empty;
    }
    let sources = sources_of(state, &id);
    if source == "all" || source == "mods" {
        return merged_logs(state, &id, source == "all", sources);
    }
    let Some(path) = picked_log(state, &id, &source) else {
        return LogTail { sources, ..empty };
    };
    let text = tail(&path, 160 * 1024);
    let game = source == "game";
    let fps = if game {
        let detail = tail(&sessions::detail_log(&path), 16 * 1024);
        crate::fps::live().or_else(|| {
            [detail.as_str(), text.as_str()]
                .iter()
                .find_map(|t| t.lines().rev().find_map(|l| crate::fps::frame_on_line(&sessions::plain_log(l)).map(|(f, _)| f)))
        })
    } else {
        None
    };
    LogTail { path: path.display().to_string(), text, fps, sources }
}

#[tauri::command]
pub fn open_build(id: String, what: String) -> Result<(), String> {
    if !install::valid_id(&id) || install::load(&id).is_none() {
        return Err("not a build".into());
    }
    let app_dir = build_dir(&id).join("app");
    let path = match what.as_str() {
        "logs" => app_dir.join("logs"),
        "src" => build_dir(&id).join("src"),
        "mods" => app_dir.join("mods"),
        "scripts" => app_dir.join("data").join("shvi").join("scripts"),
        _ => app_dir,
    };
    let _ = std::fs::create_dir_all(&path);
    Command::new("explorer").arg(path).spawn().map(|_| ()).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn open_game_dir() -> Result<(), String> {
    let c = config();
    if c.game_dir.is_empty() {
        return Err("no game folder chosen".into());
    }
    Command::new("explorer").arg(&c.game_dir).spawn().map(|_| ()).map_err(|e| e.to_string())
}

#[derive(Serialize)]
pub struct Readme {
    /// The file's path inside the build, e.g. `README.txt`.
    name: String,
    text: String,
    markdown: bool,
}

/// The build's own README: in `app\` first (what the release ships), then `app\bin`,
/// `app\docs`, and for source builds the source folder. Text only, at most 256 KB.
#[tauri::command]
pub fn build_readme(id: String) -> Option<Readme> {
    if !install::valid_id(&id) {
        return None;
    }
    let root = build_dir(&id);
    let places = [root.join("app"), root.join("app").join("bin"), root.join("app").join("docs"), root.join("src")];
    for dir in places {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        let mut found: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_file())
            .filter(|p| {
                let n = p.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
                n.starts_with("readme") && (n.ends_with(".md") || n.ends_with(".txt") || n == "readme")
            })
            .collect();
        // README.md before README.txt, shortest name (README before README-old) first.
        found.sort_by_key(|p| {
            let n = p.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
            (!n.ends_with(".md"), n.len())
        });
        if let Some(path) = found.into_iter().next() {
            let Ok(bytes) = std::fs::read(&path) else { continue };
            let bytes = &bytes[..bytes.len().min(256 * 1024)];
            let name = path.strip_prefix(&root).map(|p| p.display().to_string()).unwrap_or_default();
            let name = name.strip_prefix("app\\").unwrap_or(&name).to_owned();
            let markdown = name.to_ascii_lowercase().ends_with(".md");
            return Some(Readme { name, text: String::from_utf8_lossy(bytes).replace("\r\n", "\n"), markdown });
        }
    }
    None
}
