//! Installing builds. A build lives in `<launcher folder>\builds\<id>\`:
//!
//! - `app\`: what is run (a release zip unpacked, or the programs a source build made),
//!   with the build's own `cache\`, `data\` and `logs\` beside it, so an update keeps them;
//! - `src\` and `target\`: the source and cargo's output, for builds made here;
//! - `install.json`: what is installed, from where, and how to start it.
//!
//! Every step reports to the window as a `job` event.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Emitter};

use crate::net;
use crate::CREATE_NO_WINDOW;

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Install {
    pub id: String,
    pub name: String,
    pub repo: String,
    /// "release" or "source".
    pub kind: String,
    /// The release tag, or the branch for a source build.
    pub version: String,
    /// The release file, or the commit a source build was made from.
    #[serde(default)]
    pub asset: String,
    #[serde(default)]
    pub sha256: String,
    /// Seconds since 1970.
    #[serde(default)]
    pub installed: u64,
    /// The program to start, relative to `app\`.
    #[serde(default)]
    pub exe: String,
    /// The command line after the program. `{game_exe}`, `{game_dir}` and `{console}` are filled in.
    #[serde(default)]
    pub args: String,
    /// Every program found in `app\`, for picking another.
    #[serde(default)]
    pub exes: Vec<String>,
    /// Start scripts (`.bat`, `.cmd`) that came with the build.
    #[serde(default)]
    pub scripts: Vec<String>,
    /// How Play starts it: "script" (the build's own `bin\launch.ps1`, which reads its
    /// `options.ini`) or "exe" (the program and `args` above).
    #[serde(default)]
    pub launch: String,
    /// The launcher's choices for this build.
    #[serde(default)]
    pub prefs: BuildPrefs,
    /// Mods the launcher put into this build, with the files each added.
    #[serde(default)]
    pub mods: Vec<crate::mods::ModRecord>,
    /// Whether the build ships `bin\launch.ps1`. Worked out on load, never read from the file.
    #[serde(default, skip_deserializing)]
    pub has_script: bool,
    /// The starter accepts `-Intro`. Worked out on load.
    #[serde(default, skip_deserializing)]
    pub has_intro: bool,
}

fn true_default() -> bool {
    true
}
fn workers_default() -> u8 {
    8
}
fn ds_strength_default() -> String {
    "strong".into()
}
fn ds_lightbar_default() -> String {
    "dynamic".into()
}

#[derive(Serialize, Deserialize, Clone)]
pub struct BuildPrefs {
    /// "series-s" or "series-x"; empty follows the launcher's setting.
    #[serde(default)]
    pub console: String,
    /// Start ViceX (if installed) together with this build.
    #[serde(default)]
    pub vicex: bool,
    /// Keep the game's intro video (larp's `-Intro`).
    #[serde(default)]
    pub intro: bool,
    /// Title add-on: Ultimate Edition (`LARP_OWNED` id 9PN4LLBR8RCH).
    #[serde(default)]
    pub ultimate_edition: bool,
    /// Title add-on: Vice City Pack (`LARP_OWNED` id 9PLVSSH8849X).
    #[serde(default)]
    pub vice_city_pack: bool,
    /// Async compute queue (`LARP_ASYNC_COMPUTE=0` turns it off). Vodka-launcher default: on.
    #[serde(default = "true_default")]
    pub async_compute: bool,
    /// Lazy pipeline compilation (`LARP_LAZY_PIPELINES`).
    #[serde(default)]
    pub lazy_pipelines: bool,
    /// Command-recording threads 5..=8 (`LARP_SUBRENDER_WORKERS`).
    #[serde(default = "workers_default")]
    pub subrender_workers: u8,
    /// Optional mip bias override (`LARP_MIP_BIAS`). Empty / none = Auto.
    #[serde(default)]
    pub mip_bias: Option<f32>,
    /// Optional stream budget in MB (`--stream-budget` when the build takes it).
    #[serde(default)]
    pub stream_budget: Option<u64>,
    /// Optional card VRAM budget in MB (`--card-budget`).
    #[serde(default)]
    pub card_budget: Option<u64>,
    /// Texture retention cache MiB (`LARP_KEPT_MIPS_MB`). None = Auto.
    #[serde(default)]
    pub kept_mips_mb: Option<u64>,
    /// DirectStorage disk cache cap in GB (`LARP_DSTORAGE_CACHE_GB`). None = build default.
    #[serde(default)]
    pub dstorage_cache_gb: Option<u64>,
    /// Ultrawide / any-aspect (`LARP_ULTRAWIDE`).
    #[serde(default)]
    pub ultrawide: bool,
    /// Allow tearing (off → `LARP_NO_TEARING=1`). Vodka-launcher default: allow.
    #[serde(default = "true_default")]
    pub allow_tearing: bool,
    /// Force vsync (`LARP_VSYNC=1`).
    #[serde(default)]
    pub vsync: bool,
    /// Weather fix (`LARP_WEATHER_FIX=1`).
    #[serde(default)]
    pub weather_fix: bool,
    /// DualSense adaptive triggers. Off → `LARP_DS_TRIGGERS=0`.
    #[serde(default = "true_default")]
    pub ds_triggers: bool,
    /// DualSense USB haptics. Off → `LARP_DS_HAPTICS=0`.
    #[serde(default = "true_default")]
    pub ds_haptics: bool,
    /// `strong` / `medium` / `weak` / `off` → `LARP_DS_TRIGGER_STRENGTH`.
    #[serde(default = "ds_strength_default")]
    pub ds_trigger_strength: String,
    /// `dynamic` or a fixed colour → `LARP_DS_LIGHTBAR` (unset when dynamic).
    #[serde(default = "ds_lightbar_default")]
    pub ds_lightbar: String,
    /// Optional MFG-Unlocker DLL path. Empty = built-in `mfg/MFGUnlocker.dll`.
    #[serde(default)]
    pub mfg_unlocker: String,
    /// Optional shader-replace folder. Empty = beside the exe.
    #[serde(default)]
    pub shader_replace: String,
    /// Output size set at start (`LARP_RESOLUTION`). Empty follows the build's own default.
    #[serde(default)]
    pub resolution: String,
    /// Raise the title's simulation-step cap while a vodka or larp build is running.
    #[serde(default)]
    pub sim_patch: bool,
    /// Cap in milliseconds, 70 to 250. The game's own cap is 66.67.
    #[serde(default = "sim_cap_default")]
    pub sim_cap_ms: u16,
    /// ReVive: pipeline wait per frame. "" leaves the runtime's default. "8" or "4".
    #[serde(default)]
    pub fix_pipeline_ms: String,
    /// ReVive: "" fast cores, "free" lets Windows place them, "ccd" keeps one Ryzen die.
    #[serde(default)]
    pub fix_cores: String,
    /// ReVive: frame generation without a separate HUD picture. Helps cutscene crashes.
    #[serde(default)]
    pub fix_fg_hudless: bool,
    /// ReVive: record what the card was doing when the device is lost.
    #[serde(default)]
    pub fix_dred: bool,
}

fn sim_cap_default() -> u16 {
    150
}

impl Default for BuildPrefs {
    fn default() -> Self {
        Self {
            console: String::new(),
            vicex: false,
            intro: false,
            ultimate_edition: false,
            vice_city_pack: false,
            async_compute: true,
            lazy_pipelines: false,
            subrender_workers: 8,
            mip_bias: None,
            stream_budget: None,
            card_budget: None,
            kept_mips_mb: None,
            dstorage_cache_gb: None,
            ultrawide: false,
            allow_tearing: true,
            vsync: false,
            weather_fix: false,
            ds_triggers: true,
            ds_haptics: true,
            ds_trigger_strength: ds_strength_default(),
            ds_lightbar: ds_lightbar_default(),
            mfg_unlocker: String::new(),
            shader_replace: String::new(),
            resolution: String::new(),
            sim_patch: false,
            sim_cap_ms: sim_cap_default(),
            fix_pipeline_ms: String::new(),
            fix_cores: String::new(),
            fix_fg_hudless: false,
            fix_dred: false,
        }
    }
}

/// A known output size for `LARP_RESOLUTION`, or none when the build should keep its own.
pub fn output_resolution(raw: &str) -> Option<&'static str> {
    const SIZES: &[&str] = &[
        "3840x2400", "3840x2160", "3440x1440", "2560x1600", "2560x1440", "1920x1200", "1920x1080", "1680x1050", "1664x936", "1280x800", "1280x720",
    ];
    let s = raw.trim();
    SIZES.iter().copied().find(|x| x.eq_ignore_ascii_case(s))
}

impl Install {
    /// The build's own launch script, which reads its `options.ini`.
    /// A release zip sometimes keeps one wrapper folder (`LarpNeo\`, `Larp\`) beside a readme,
    /// so the script is `app\<folder>\bin\launch.ps1` rather than `app\bin\launch.ps1`.
    pub fn launch_script(&self) -> Option<PathBuf> {
        let app = build_dir(&self.id).join("app");
        let top = app.join("bin").join("launch.ps1");
        if top.is_file() {
            return Some(top);
        }
        let Ok(rd) = std::fs::read_dir(&app) else { return None };
        for entry in rd.flatten() {
            let p = entry.path().join("bin").join("launch.ps1");
            if p.is_file() {
                return Some(p);
            }
        }
        None
    }
}

/// `data\` beside the package: `app\data`, or `<wrapper>\data` when the zip kept one folder.
pub(crate) fn data_dir(id: &str) -> PathBuf {
    load(id).map(|i| package_dir(&i).join("data")).unwrap_or_else(|| build_dir(id).join("app").join("data"))
}

/// The folder the launch script treats as the package: `game-dir.txt`, `options.ini`, `cache`,
/// `data` and `logs` sit beside `bin\`, which is `app\` or one wrapper folder under it.
pub(crate) fn package_dir(install: &Install) -> PathBuf {
    let app = build_dir(&install.id).join("app");
    install.launch_script().and_then(|script| script.parent().and_then(|bin| bin.parent().map(|p| p.to_path_buf()))).unwrap_or(app)
}

pub fn builds_dir() -> PathBuf {
    crate::root().join("builds")
}

pub fn build_dir(id: &str) -> PathBuf {
    builds_dir().join(id)
}

pub fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c)) && !id.starts_with('.')
}

/// A build's own desktop launcher (`vodka-launcher.exe`, `Kelvaroq.exe`, and the same
/// kind of program). The launcher starts the port itself and never opens these.
pub(crate) fn foreign_launcher(path: &str) -> bool {
    let stem = Path::new(path).file_stem().map(|s| s.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    // `Kelvaroq.exe` is that package's window. The game is `native\kelvaroq-engine.exe`.
    stem.contains("launcher") || stem == "kelvaroq"
}

pub fn load(id: &str) -> Option<Install> {
    let text = std::fs::read(build_dir(id).join("install.json")).ok()?;
    let mut install: Install = serde_json::from_slice(&text).ok()?;
    let had_script = install.has_script;
    install.has_script = install.launch_script().is_some();
    install.has_intro = install.launch_script().is_some_and(|p| std::fs::read_to_string(p).unwrap_or_default().contains("-Intro"));
    // Empty means an install from before the launch choice. `exe` with no script on record
    // means the script was in a wrapper folder this launcher did not look in yet (LarpCity Neo).
    if install.launch.is_empty() || (install.launch == "exe" && !had_script && install.has_script) {
        install.launch = if install.has_script { "script" } else { "exe" }.into();
        let _ = save(&install);
    }
    Some(install)
}

pub fn save(install: &Install) -> Result<(), String> {
    let path = build_dir(&install.id).join("install.json");
    std::fs::write(path, serde_json::to_vec_pretty(install).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}

pub fn all() -> Vec<Install> {
    let mut list: Vec<Install> = std::fs::read_dir(builds_dir())
        .map(|d| {
            d.flatten()
                .filter_map(|e| e.file_name().to_str().map(str::to_owned))
                .filter(|id| valid_id(id))
                .filter_map(|id| load(&id))
                .collect()
        })
        .unwrap_or_default();
    let order = crate::play::config().install_order;
    list.sort_by(|a, b| {
        let ia = order.iter().position(|id| id == &a.id);
        let ib = order.iter().position(|id| id == &b.id);
        match (ia, ib) {
            (Some(x), Some(y)) => x.cmp(&y),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => b.installed.cmp(&a.installed),
        }
    });
    list
}

/// The installed list, in the order the player dropped the rows.
#[tauri::command]
pub fn reorder_installs(ids: Vec<String>) -> Result<Vec<Install>, String> {
    if ids.len() > 64 || ids.iter().any(|id| !valid_id(id)) {
        return Err("not a list of builds".into());
    }
    let mut c = crate::play::config();
    c.install_order = ids.into_iter().filter(|id| load(id).is_some()).collect();
    crate::play::save_config(&c)?;
    Ok(all())
}

// ---------------------------------------------------------------------------
// Jobs
// ---------------------------------------------------------------------------

/// A job that runs: the process it waits on now (to stop it) and whether Cancel was pressed.
#[derive(Clone, Default)]
pub struct Job {
    pub(crate) pid: Arc<AtomicU32>,
    cancel: Arc<AtomicBool>,
}

#[derive(Default)]
pub struct Jobs(Mutex<HashMap<String, Job>>);

#[derive(Serialize, Clone, Default)]
struct JobEvent {
    id: String,
    /// "download", "check", "unpack", "build", "copy", "done", "failed".
    stage: String,
    text: String,
    done: u64,
    total: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    line: Option<String>,
    finished: bool,
    ok: bool,
}

pub(crate) struct Reporter {
    app: AppHandle,
    id: String,
    pub(crate) job: Job,
}

impl Reporter {
    pub(crate) fn send(&self, stage: &str, text: &str, done: u64, total: u64) {
        let _ = self.app.emit(
            "job",
            JobEvent { id: self.id.clone(), stage: stage.into(), text: text.into(), done, total, ..JobEvent::default() },
        );
    }
    pub(crate) fn line(&self, stage: &str, line: String, done: u64) {
        let _ = self.app.emit(
            "job",
            JobEvent { id: self.id.clone(), stage: stage.into(), done, line: Some(line), ..JobEvent::default() },
        );
    }
    pub(crate) fn cancelled(&self) -> bool {
        self.job.cancel.load(Ordering::Relaxed)
    }
}

#[tauri::command]
pub fn jobs_running(jobs: tauri::State<Jobs>) -> Vec<String> {
    jobs.0.lock().unwrap_or_else(|e| e.into_inner()).keys().cloned().collect()
}

#[tauri::command]
pub fn cancel_job(jobs: tauri::State<Jobs>, id: String) {
    if let Some(job) = jobs.0.lock().unwrap_or_else(|e| e.into_inner()).get(&id) {
        job.cancel.store(true, Ordering::Relaxed);
        let pid = job.pid.load(Ordering::Relaxed);
        if pid != 0 {
            crate::kill_tree(pid);
        }
    }
}

pub(crate) fn start_job(app: &AppHandle, jobs: &Jobs, id: &str, work: impl FnOnce(&Reporter) -> Result<String, String> + Send + 'static) -> Result<(), String> {
    let job = {
        let mut map = jobs.0.lock().unwrap_or_else(|e| e.into_inner());
        if map.contains_key(id) {
            return Err("this build is already being installed".into());
        }
        let job = Job::default();
        map.insert(id.to_owned(), job.clone());
        job
    };
    let reporter = Reporter { app: app.clone(), id: id.to_owned(), job };
    let app = app.clone();
    std::thread::spawn(move || {
        let result = work(&reporter);
        let state: tauri::State<Jobs> = tauri::Manager::state(&app);
        state.0.lock().unwrap_or_else(|e| e.into_inner()).remove(&reporter.id);
        let (ok, text) = match result {
            Ok(text) => (true, text),
            Err(_) if reporter.cancelled() => (false, "Cancelled".to_owned()),
            Err(text) => (false, text),
        };
        let _ = app.emit(
            "job",
            JobEvent {
                id: reporter.id.clone(),
                stage: if ok { "done" } else { "failed" }.into(),
                text,
                finished: true,
                ok,
                ..JobEvent::default()
            },
        );
    });
    Ok(())
}

// ---------------------------------------------------------------------------
// Steps
// ---------------------------------------------------------------------------

/// Downloads `url` to `to`, reporting the bytes so far.
pub(crate) fn download(r: &Reporter, url: &str, to: &Path, size: u64, what: &str) -> Result<(), String> {
    if let Some(parent) = to.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let _ = std::fs::remove_file(to);
    let mut child = net::curl()
        .args(["-s", "-S", "-L", "--fail", "--retry", "2", "-H", net::USER_AGENT, "-o"])
        .arg(to)
        .arg(url)
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("curl.exe could not start: {e}"))?;
    r.job.pid.store(child.id(), Ordering::Relaxed);
    let status = loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            break status;
        }
        let got = std::fs::metadata(to).map(|m| m.len()).unwrap_or(0);
        r.send("download", what, got, size);
        std::thread::sleep(Duration::from_millis(250));
    };
    r.job.pid.store(0, Ordering::Relaxed);
    if r.cancelled() {
        let _ = std::fs::remove_file(to);
        return Err("Cancelled".into());
    }
    if !status.success() {
        let mut err = String::new();
        if let Some(mut e) = child.stderr.take() {
            let _ = e.read_to_string(&mut err);
        }
        let _ = std::fs::remove_file(to);
        return Err(format!("The download failed: {}", err.trim()));
    }
    let got = std::fs::metadata(to).map(|m| m.len()).unwrap_or(0);
    r.send("download", what, got, got.max(size));
    Ok(())
}

pub(crate) fn sha256_file(r: &Reporter, path: &Path) -> Result<String, String> {
    let mut file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let total = file.metadata().map(|m| m.len()).unwrap_or(0);
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    let mut done = 0u64;
    loop {
        let n = file.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        done += n as u64;
        if done % (16 << 20) < n as u64 {
            r.send("check", "Checking the file's sha256", done, total);
        }
    }
    Ok(hex::encode(hasher.finalize()))
}

/// Windows' own `tar.exe` (libarchive), which reads zip and 7z.
pub(crate) fn unpack(r: &Reporter, archive: &Path, into: &Path) -> Result<(), String> {
    let _ = std::fs::remove_dir_all(into);
    std::fs::create_dir_all(into).map_err(|e| e.to_string())?;
    r.send("unpack", "Unpacking", 0, 0);
    let windows = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    let out = Command::new(windows.join("System32").join("tar.exe"))
        .arg("-xf")
        .arg(archive)
        .arg("-C")
        .arg(into)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("tar.exe could not start: {e}"))?;
    if !out.status.success() {
        return Err(format!("Could not unpack: {}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    Ok(())
}

fn is_package(dir: &Path) -> bool {
    dir.join("bin").join("launch.ps1").is_file()
        || dir.join("bin").join("larp.exe").is_file()
        || dir.join("kelvaroq-cli.exe").is_file()
}

/// Archives often hold one folder (`Larp\`, `LarpNeo\`, `repo-main\`): that folder is the
/// content. A readme beside the folder does not keep it wrapped, when that folder is the
/// package (`bin\launch.ps1`, `bin\larp.exe`, or `kelvaroq-cli.exe`).
pub(crate) fn content_root(dir: &Path) -> PathBuf {
    let mut dir = dir.to_path_buf();
    for _ in 0..3 {
        if is_package(&dir) {
            break;
        }
        let entries: Vec<_> = std::fs::read_dir(&dir).map(|d| d.flatten().collect()).unwrap_or_default();
        let dirs: Vec<_> = entries.iter().filter(|e| e.file_type().is_ok_and(|t| t.is_dir())).collect();
        let package = dirs.len() == 1 && is_package(&dirs[0].path());
        if entries.len() == 1 && dirs.len() == 1 || package {
            dir = dirs[0].path();
        } else {
            break;
        }
    }
    dir
}

/// Copies a folder's content over another, keeping what is only in the target.
pub(crate) fn copy_over(from: &Path, to: &Path) -> Result<u64, String> {
    std::fs::create_dir_all(to).map_err(|e| format!("{}: {e}", to.display()))?;
    let mut count = 0;
    for entry in std::fs::read_dir(from).map_err(|e| e.to_string())?.flatten() {
        let target = to.join(entry.file_name());
        if entry.file_type().map_err(|e| e.to_string())?.is_dir() {
            count += copy_over(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), &target).map_err(|e| format!("{}: {e}", target.display()))?;
            count += 1;
        }
    }
    Ok(count)
}

pub(crate) fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Programs and start scripts in `app\` (two levels deep), with the one to start picked.
pub(crate) fn survey(mut install: &mut Install) {
    let app = build_dir(&install.id).join("app");
    let mut exes = Vec::new();
    let mut scripts = Vec::new();
    let skip_dirs = ["cache", "data", "logs", "dlss", "fsr", "D3D12", "shader-replace", "mods", "tools"];
    fn walk(base: &Path, dir: &Path, depth: u32, skip: &[&str], exes: &mut Vec<String>, scripts: &mut Vec<String>) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for e in entries.flatten() {
            let path = e.path();
            let name = e.file_name().to_string_lossy().into_owned();
            if path.is_dir() {
                if depth < 2 && !skip.iter().any(|s| s.eq_ignore_ascii_case(&name)) {
                    walk(base, &path, depth + 1, skip, exes, scripts);
                }
                continue;
            }
            let rel = path.strip_prefix(base).map(|p| p.to_string_lossy().into_owned()).unwrap_or(name.clone());
            let lower = name.to_ascii_lowercase();
            if lower.ends_with(".exe")
                && !lower.contains("unins")
                && !lower.contains("crashpad")
                && !lower.starts_with("vc_redist")
                && !foreign_launcher(&name)
            {
                exes.push(rel);
            } else if lower.ends_with(".bat") || lower.ends_with(".cmd") {
                scripts.push(rel);
            }
        }
    }
    walk(&app, &app, 0, &skip_dirs, &mut exes, &mut scripts);
    exes.sort();
    scripts.sort();
    if foreign_launcher(&install.exe) || helper_exe(&install.exe) {
        // A previous look started the build's own launcher. Drop that choice so Play
        // uses the port (vodka.exe, larp.exe) and reads its --help, not the window.
        install.exe.clear();
        install.args.clear();
    }
    if install.exe.is_empty() || !exes.contains(&install.exe) {
        install.exe = pick_exe(&app, &exes, &install.repo);
    }
    // An install that was pointed at kelvaroq-cli still opens Kelvaroq's window.
    // The engine is the program Play runs.
    if let Some(rel) = crate::kelvaroq::engine_rel(&app) {
        install.exe = rel;
        install.launch = "exe".into();
    }
    if install.args.trim().is_empty() {
        install.args = crate::play::DEFAULT_ARGS.to_owned();
    }
    install.exes = exes;
    install.scripts = scripts;
    // A build with its own launch script is started through it, so its options.ini and
    // switches apply. A choice the player already made stays. `exe` from before the script
    // was found (it lived in a wrapper folder) becomes the script.
    restore_saves(&install.id);
    let had_script = install.has_script;
    install.has_script = install.launch_script().is_some();
    if install.launch.is_empty() || (install.launch == "exe" && !had_script && install.has_script) {
        install.launch = if install.has_script { "script" } else { "exe" }.into();
    }
    if install.launch == "script" && !install.has_script {
        install.launch = "exe".into();
    }
    crate::cli_help::align(&mut install);
}

/// Programs that prepare files. They are not the game.
fn helper_exe(path: &str) -> bool {
    let lower = path.replace('/', "\\").to_ascii_lowercase();
    let stem = Path::new(path).file_stem().map(|s| s.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    lower.starts_with("tools\\")
        || lower.contains("\\tools\\")
        || stem.contains("baker")
        || stem.contains("convert")
        || stem == "scarlett-gut"
        || stem == "make-pack"
        || stem.ends_with("-native")
        || stem == "hustler"
        || stem == "shadermaker"
        || stem == "packtool"
}

/// The emulator, not a helper or a desktop launcher.
/// A known engine name wins, then a name like the repository's, then the biggest
/// program that is not a tool. A package whose own launcher has not made the
/// engine yet (larp-more-better) gets no program.
fn pick_exe(app: &Path, exes: &[String], repo: &str) -> String {
    let repo_name = repo.rsplit('/').next().unwrap_or("").to_ascii_lowercase();
    let stem = |p: &String| Path::new(p).file_stem().map(|s| s.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    let size = |p: &String| std::fs::metadata(app.join(p)).map(|m| m.len()).unwrap_or(0);
    let engines = ["larp", "kelvaroq-engine", "vodka", "vodka-continued", "tequila", "leonida", "victory-suspect", "coroq"];
    let usable: Vec<String> = exes.iter().filter(|p| !helper_exe(p)).cloned().collect();
    engines
        .iter()
        .find_map(|name| usable.iter().find(|p| stem(p) == *name).cloned())
        .or_else(|| usable.iter().find(|p| !repo_name.is_empty() && stem(p) == repo_name).cloned())
        .or_else(|| usable.iter().max_by_key(|p| size(p)).cloned())
        .unwrap_or_default()
}

// ---------------------------------------------------------------------------
// Release install
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
pub struct ReleaseFile {
    id: String,
    name: String,
    repo: String,
    tag: String,
    asset: String,
    url: String,
    #[serde(default)]
    size: u64,
    #[serde(default)]
    digest: String,
}

#[tauri::command]
pub fn install_release(app: AppHandle, jobs: tauri::State<Jobs>, file: ReleaseFile) -> Result<(), String> {
    if !valid_id(&file.id) || !net::valid_repo(&file.repo) {
        return Err("not a build the launcher knows".into());
    }
    if net::flagged(&file.repo) {
        return Err("PortWatch flags this repository, so the launcher will not install it".into());
    }
    // Only a file this build's own release list named. The host can be GitHub, a forge,
    // GitLab, or a Radicle release that points at the file.
    if !net::listed_release(&file.repo, &file.url, &file.asset) {
        return Err("that file is not from this build's own releases".into());
    }
    let lower = file.asset.to_ascii_lowercase();
    if ![".zip", ".7z", ".exe", ".tar.gz", ".tgz"].iter().any(|e| lower.ends_with(e)) {
        return Err("the launcher can install .zip, .7z and .exe release files".into());
    }
    // A setup exe installs that build for the Windows account. The launcher keeps the
    // portable zip and starts the program itself.
    if lower.ends_with(".exe") && (lower.contains("setup") || lower.contains("install")) {
        return Err("that file is an installer. Install the Windows zip from the same release.".into());
    }
    start_job(&app, &jobs, &file.id.clone(), move |r| {
        let dir = build_dir(&file.id);
        let archive = dir.join("download").join(&file.asset);
        download(r, &file.url, &archive, file.size, &format!("Downloading {}", file.asset))?;
        let sha = sha256_file(r, &archive)?;
        let listed = if file.digest.trim().is_empty() && (net::forge_of(&file.repo).is_some() || file.url.contains("/releases/download/")) {
            net::release_sum(&file.url, &file.asset).unwrap_or_default()
        } else {
            file.digest.clone()
        };
        let want = listed.trim_start_matches("sha256:").to_ascii_lowercase();
        if !want.is_empty() && want != sha {
            let _ = std::fs::remove_file(&archive);
            return Err(format!("The file's sha256 is {sha}, the release lists {want}. Not installed."));
        }
        let app_dir = dir.join("app");
        if lower.ends_with(".exe") {
            std::fs::create_dir_all(&app_dir).map_err(|e| e.to_string())?;
            std::fs::copy(&archive, app_dir.join(&file.asset)).map_err(|e| e.to_string())?;
        } else {
            let staging = dir.join("staging");
            unpack(r, &archive, &staging)?;
            r.send("copy", "Putting the files in place", 0, 0);
            // Over what is there: an UPDATE zip only holds the new program, and the build's
            // cache, data and settings stay.
            copy_over(&content_root(&staging), &app_dir)?;
            let _ = std::fs::remove_dir_all(&staging);
        }
        let _ = std::fs::remove_dir_all(dir.join("download"));
        let mut install = load(&file.id).unwrap_or_default();
        install.id = file.id.clone();
        install.name = file.name.clone();
        install.repo = file.repo.clone();
        install.kind = "release".into();
        install.version = file.tag.clone();
        install.asset = file.asset.clone();
        install.sha256 = sha.clone();
        install.installed = now();
        survey(&mut install);
        save(&install)?;
        Ok(format!("Installed {} {}", file.name, file.tag))
    })
}

// ---------------------------------------------------------------------------
// Source build
// ---------------------------------------------------------------------------

/// cargo, from PATH or rustup's usual place.
pub fn cargo_path() -> Option<PathBuf> {
    let home = std::env::var_os("CARGO_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("USERPROFILE").map(|p| PathBuf::from(p).join(".cargo")));
    if let Some(home) = home {
        let c = home.join("bin").join("cargo.exe");
        if c.exists() {
            return Some(c);
        }
    }
    let out = Command::new("where").arg("cargo.exe").stdin(Stdio::null()).stderr(Stdio::null()).creation_flags(CREATE_NO_WINDOW).output().ok()?;
    String::from_utf8_lossy(&out.stdout).lines().next().map(|l| PathBuf::from(l.trim())).filter(|p| p.exists())
}

/// Visual Studio's C++ build tools (the linker Rust needs on Windows), through vswhere.
fn msvc_found() -> bool {
    let pf = std::env::var_os("ProgramFiles(x86)").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Program Files (x86)"));
    let vswhere = pf.join("Microsoft Visual Studio").join("Installer").join("vswhere.exe");
    let Ok(out) = Command::new(vswhere)
        .args(["-latest", "-products", "*", "-requires", "Microsoft.VisualStudio.Component.VC.Tools.x86.x64", "-property", "installationPath"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    else {
        return false;
    };
    !String::from_utf8_lossy(&out.stdout).trim().is_empty()
}

#[derive(Serialize)]
pub struct Toolchain {
    cargo: Option<String>,
    version: String,
    msvc: bool,
}

#[tauri::command]
pub async fn toolchain() -> Toolchain {
    tauri::async_runtime::spawn_blocking(|| {
        let cargo = cargo_path();
        let version = cargo
            .as_ref()
            .and_then(|c| Command::new(c).arg("--version").stdin(Stdio::null()).creation_flags(CREATE_NO_WINDOW).output().ok())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
            .unwrap_or_default();
        Toolchain { cargo: cargo.map(|c| c.display().to_string()), version, msvc: msvc_found() }
    })
    .await
    .unwrap_or(Toolchain { cargo: None, version: String::new(), msvc: false })
}

/// Runs cargo and sends its lines; the count of crates compiled is the progress.
fn cargo_build(r: &Reporter, cargo: &Path, src: &Path, target: &Path, log: &Path) -> Result<(), String> {
    let mut child = Command::new(cargo)
        .args(["build", "--release", "--color", "never"])
        .current_dir(src)
        .env("CARGO_TARGET_DIR", target)
        .env("CARGO_TERM_PROGRESS_WHEN", "never")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| format!("cargo could not start: {e}"))?;
    r.job.pid.store(child.id(), Ordering::Relaxed);
    let mut file = std::fs::File::create(log).ok();
    // cargo's progress is on stderr; build scripts may print on stdout.
    let out = child.stdout.take();
    let out_thread = std::thread::spawn(move || {
        let mut lines = Vec::new();
        if let Some(out) = out {
            for line in BufReader::new(out).lines().map_while(Result::ok) {
                lines.push(line);
            }
        }
        lines
    });
    let mut compiled = 0u64;
    let mut tail: Vec<String> = Vec::new();
    if let Some(err) = child.stderr.take() {
        for line in BufReader::new(err).lines().map_while(Result::ok) {
            if let Some(f) = file.as_mut() {
                use std::io::Write;
                let _ = writeln!(f, "{line}");
            }
            if line.trim_start().starts_with("Compiling") {
                compiled += 1;
            }
            tail.push(line.clone());
            if tail.len() > 40 {
                tail.remove(0);
            }
            r.line("build", line, compiled);
        }
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    let _ = out_thread.join();
    r.job.pid.store(0, Ordering::Relaxed);
    if r.cancelled() {
        return Err("Cancelled".into());
    }
    if !status.success() {
        let why = tail.iter().rev().find(|l| l.starts_with("error")).cloned().unwrap_or_else(|| "cargo stopped with an error".into());
        return Err(format!("The build failed: {why}. The whole output is in {}", log.display()));
    }
    Ok(())
}

/// A compiled replacement shader. The repository's `shaders/replace` is the source; a release
/// ships the `.dxil` files, and LarpCity will not start without those.
pub(crate) fn has_dxil(dir: &Path) -> bool {
    let Ok(rd) = std::fs::read_dir(dir) else { return false };
    rd.flatten().any(|e| {
        let path = e.path();
        if path.is_dir() {
            has_dxil(&path)
        } else {
            path.extension().is_some_and(|x| x.eq_ignore_ascii_case("dxil"))
        }
    })
}

/// The runtime folders a release has beside the program (DLSS, FSR, the D3D12 Agility SDK,
/// and the compiled replacement shaders). A source build has none: they are taken from
/// another installed build that has them.
fn borrow_runtime(id: &str, bin: &Path) -> Vec<String> {
    let mut taken = Vec::new();
    for folder in ["dlss", "fsr", "D3D12", "shader-replace"] {
        let dest = bin.join(folder);
        if folder == "shader-replace" {
            if has_dxil(&dest) {
                continue;
            }
        } else if dest.exists() {
            continue;
        }
        let donor = all()
            .into_iter()
            .filter(|i| i.id != id)
            .map(|i| build_dir(&i.id).join("app").join("bin").join(folder))
            .find(|p| if folder == "shader-replace" { has_dxil(p) } else { p.is_dir() });
        if let Some(donor) = donor {
            if copy_over(&donor, &bin.join(folder)).is_ok() {
                taken.push(folder.to_owned());
            }
        }
    }
    taken
}

#[tauri::command]
pub fn build_source(app: AppHandle, jobs: tauri::State<Jobs>, id: String, name: String, repo: String, branch: String) -> Result<(), String> {
    if !valid_id(&id) || !net::valid_repo(&repo) || !net::valid_ref(&branch) {
        return Err("not a build the launcher knows".into());
    }
    if net::flagged(&repo) {
        return Err("PortWatch flags this repository, so the launcher will not build it".into());
    }
    if repo.eq_ignore_ascii_case("larpcity/larpcity-neo") {
        return Err("LarpCity Neo is not built with cargo. Install a release zip; it starts through its own bin\\launch.ps1.".into());
    }
    if repo.eq_ignore_ascii_case("fablinoo/kelvaroq") {
        return Err("Kelvaroq is installed from its Windows zip. Play starts native\\kelvaroq-engine.exe.".into());
    }
    let cargo = cargo_path().ok_or("Rust is not installed. Download it from https://rustup.rs/ and run the installer, then try again.")?;
    if !msvc_found() {
        return Err("The C++ build tools are missing (Rust needs their linker). Download Build Tools for Visual Studio from https://visualstudio.microsoft.com/visual-cpp-build-tools/ and install \"Desktop development with C++\", then try again.".into());
    }
    start_job(&app, &jobs, &id.clone(), move |r| {
        let dir = build_dir(&id);
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        r.send("download", "Asking for the newest commit", 0, 0);
        let commit = net::branch_commit(&repo, &branch).unwrap_or_default();
        let zip = dir.join("download").join("source.zip");
        let url = net::source_zip(&repo, &branch);
        download(r, &url, &zip, 0, &format!("Downloading the source of {repo} ({branch})"))?;
        let staging = dir.join("staging");
        unpack(r, &zip, &staging)?;
        let src = dir.join("src");
        let _ = std::fs::remove_dir_all(&src);
        std::fs::rename(content_root(&staging), &src).map_err(|e| format!("could not move the source in place: {e}"))?;
        let _ = std::fs::remove_dir_all(&staging);
        let _ = std::fs::remove_dir_all(dir.join("download"));
        if !src.join("Cargo.toml").exists() {
            return Err("This source has no Cargo.toml at its top: the launcher only builds Rust projects.".into());
        }

        r.send("build", "Building with cargo (the first build takes a while)", 0, 0);
        let logs = dir.join("app").join("logs");
        std::fs::create_dir_all(&logs).map_err(|e| e.to_string())?;
        let target = dir.join("target");
        cargo_build(r, &cargo, &src, &target, &logs.join("build.log"))?;

        r.send("copy", "Putting the programs in place", 0, 0);
        let bin = dir.join("app").join("bin");
        std::fs::create_dir_all(&bin).map_err(|e| e.to_string())?;
        let mut made = 0;
        for e in std::fs::read_dir(target.join("release")).map_err(|e| e.to_string())?.flatten() {
            let p = e.path();
            if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("exe")) {
                std::fs::copy(&p, bin.join(e.file_name())).map_err(|e| e.to_string())?;
                made += 1;
            }
        }
        if made == 0 {
            return Err("cargo finished but made no program".into());
        }
        // Replacement shaders that ship as source in the repository.
        let replace = src.join("shaders").join("replace");
        if replace.is_dir() && !bin.join("shader-replace").exists() {
            let _ = copy_over(&replace, &bin.join("shader-replace"));
        }
        let borrowed = borrow_runtime(&id, &bin);

        let mut install = load(&id).unwrap_or_default();
        install.id = id.clone();
        install.name = name.clone();
        install.repo = repo.clone();
        install.kind = "source".into();
        install.version = branch.clone();
        install.asset = commit.clone();
        install.sha256 = String::new();
        install.installed = now();
        survey(&mut install);
        save(&install)?;
        let mut text = format!("Built {name} from {branch}");
        if !commit.is_empty() {
            text.push_str(&format!(" ({})", &commit[..7]));
        }
        if !borrowed.is_empty() {
            text.push_str(&format!(". Took {} from another installed build", borrowed.join(", ")));
        }
        Ok(text)
    })
}

// ---------------------------------------------------------------------------
// Library
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn installed() -> Vec<Install> {
    all()
}

#[derive(Deserialize)]
pub struct LaunchChoice {
    id: String,
    /// "script" or "exe".
    launch: String,
    exe: String,
    args: String,
    prefs: BuildPrefs,
}

/// How Play starts a build. The program must be one found in the build, the command line
/// goes to it as arguments (never through a shell), and the script mode needs the build's
/// own `bin\launch.ps1`.
#[tauri::command]
pub fn set_launch(mut choice: LaunchChoice) -> Result<Install, String> {
    let mut install = load(&choice.id).ok_or("not installed")?;
    if !install.exes.contains(&choice.exe) {
        return Err("that program is not part of this build".into());
    }
    match choice.launch.as_str() {
        "script" if install.launch_script().is_none() => return Err(r"this build has no bin\launch.ps1".into()),
        "script" | "exe" => {}
        _ => return Err("launch is script or exe".into()),
    }
    if choice.args.len() > 2000 || choice.args.contains(['\r', '\n', '\0']) {
        return Err("the command line is one line of at most 2000 characters".into());
    }
    if !choice.prefs.console.is_empty() && choice.prefs.console != "series-s" && choice.prefs.console != "series-x" {
        return Err("console is series-s or series-x".into());
    }
    match output_resolution(&choice.prefs.resolution) {
        Some(size) => choice.prefs.resolution = size.to_owned(),
        None if choice.prefs.resolution.trim().is_empty() || choice.prefs.resolution.eq_ignore_ascii_case("default") => {
            choice.prefs.resolution.clear();
        }
        None => return Err("resolution is one of the output sizes, or empty".into()),
    }
    install.launch = choice.launch;
    install.exe = choice.exe;
    install.args = choice.args;
    install.prefs = choice.prefs;
    save(&install)?;
    Ok(install)
}

/// Looks at `app\` again (after files were added by hand).
#[tauri::command]
pub fn rescan(id: String) -> Result<Install, String> {
    let mut install = load(&id).ok_or("not installed")?;
    survey(&mut install);
    save(&install)?;
    Ok(install)
}

/// Copies a folder the user already has into `builds\<id>\app` and treats it like an install.
/// The copy is real files. A junction is not followed, so removing the build later cannot
/// delete the folder they picked.
#[tauri::command]
pub async fn import_build(app: AppHandle, jobs: tauri::State<'_, Jobs>) -> Result<String, String> {
    let picked = tauri::async_runtime::spawn_blocking(|| rfd::FileDialog::new().set_title("The folder that holds the build").pick_folder())
        .await
        .map_err(|e| e.to_string())?;
    let Some(dir) = picked else { return Ok(String::new()) };
    if inside_launcher(&dir) {
        return Err("Pick the build's own folder, not one this launcher already keeps.".into());
    }
    if !folder_has_program(&dir, 0) {
        return Err("That folder has no program to start.".into());
    }
    let mut id = slug_id(&dir.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default());
    let mut n = 2u32;
    while build_dir(&id).exists() {
        id = format!("{}-{n}", slug_id(&dir.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()));
        n += 1;
        if n > 50 {
            return Err("too many copies of this folder".into());
        }
    }
    let name = dir.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| id.clone());
    let dest_id = id.clone();
    let from = dir.clone();
    let job = format!("import-{id}");
    start_job(&app, &jobs, &job, move |r| {
        r.send("install", "Copying the build", 0, 0);
        let app_dir = build_dir(&dest_id).join("app");
        if let Err(e) = copy_tree(&from, &app_dir) {
            let _ = std::fs::remove_dir_all(build_dir(&dest_id));
            return Err(e);
        }
        let mut install = Install {
            id: dest_id.clone(),
            name,
            kind: "import".into(),
            version: "imported".into(),
            installed: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0),
            ..Install::default()
        };
        survey(&mut install);
        if install.exe.is_empty() {
            let _ = std::fs::remove_dir_all(build_dir(&dest_id));
            return Err("That folder has no program to start.".into());
        }
        save(&install)?;
        Ok(format!("Imported {}", install.name))
    })?;
    Ok(id)
}

fn inside_launcher(path: &Path) -> bool {
    let Ok(path) = path.canonicalize() else { return false };
    let Ok(root) = crate::root().canonicalize() else { return false };
    path.starts_with(root)
}

fn slug_id(name: &str) -> String {
    let s: String = name
        .chars()
        .filter_map(|c| {
            if c.is_ascii_alphanumeric() {
                Some(c.to_ascii_lowercase())
            } else if c == ' ' || c == '-' || c == '_' {
                Some('-')
            } else {
                None
            }
        })
        .collect();
    let s = s.trim_matches('-');
    let s: String = s.chars().take(48).collect();
    if valid_id(&s) { s } else { "build".into() }
}

fn folder_has_program(dir: &Path, depth: u32) -> bool {
    if depth > 3 {
        return false;
    }
    let Ok(rd) = std::fs::read_dir(dir) else { return false };
    for e in rd.flatten() {
        let path = e.path();
        let name = e.file_name().to_string_lossy().to_ascii_lowercase();
        if name.ends_with(".exe") && !foreign_launcher(&name) && !name.contains("unins") && !name.starts_with("vc_redist") {
            return true;
        }
        let dir_ok = e.file_type().ok().is_some_and(|t| t.is_dir() && !t.is_symlink());
        if dir_ok && folder_has_program(&path, depth + 1) {
            return true;
        }
    }
    false
}

/// Copies files. A junction or symlink is left behind so the original folder stays put.
pub(crate) fn copy_tree(from: &Path, to: &Path) -> Result<(), String> {
    std::fs::create_dir_all(to).map_err(|e| format!("{}: {e}", to.display()))?;
    for entry in std::fs::read_dir(from).map_err(|e| e.to_string())?.flatten() {
        let path = entry.path();
        let meta = match std::fs::symlink_metadata(&path) {
            Ok(m) => m,
            Err(_) => continue,
        };
        if meta.file_type().is_symlink() {
            continue;
        }
        let target = to.join(entry.file_name());
        if meta.is_dir() {
            copy_tree(&path, &target)?;
        } else if meta.is_file() {
            std::fs::copy(&path, &target).map_err(|e| format!("{}: {e}", target.display()))?;
        }
    }
    Ok(())
}

/// Removes a build: its program, cache, data and source. The window asks first.
#[tauri::command]
pub fn uninstall(state: tauri::State<crate::AppState>, jobs: tauri::State<Jobs>, id: String) -> Result<(), String> {
    if !valid_id(&id) || load(&id).is_none() {
        return Err("not installed".into());
    }
    if jobs.0.lock().unwrap_or_else(|e| e.into_inner()).contains_key(&id) {
        return Err("this build is being installed".into());
    }
    if crate::play::running_id(&state).as_deref() == Some(id.as_str()) {
        return Err("this build is running".into());
    }
    keep_saves(&id)?;
    std::fs::remove_dir_all(build_dir(&id)).map_err(|e| e.to_string())
}

/// Where an uninstalled build's saves go: `saves\<id>-<time>\data`.
fn saves_dir() -> PathBuf {
    crate::root().join("saves")
}

/// Moves the build's `data` (saves and settings) out before it is deleted.
fn keep_saves(id: &str) -> Result<(), String> {
    let data = data_dir(id);
    let has_any = std::fs::read_dir(&data).map(|mut d| d.next().is_some()).unwrap_or(false);
    if !has_any {
        return Ok(());
    }
    let to = saves_dir().join(format!("{id}-{}", now()));
    std::fs::create_dir_all(&to).map_err(|e| e.to_string())?;
    std::fs::rename(&data, to.join("data")).map_err(|e| format!("could not keep the saves, so nothing was deleted: {e}"))
}

/// Puts the newest kept saves of this build back, if the build has none of its own.
fn restore_saves(id: &str) {
    let data = data_dir(id);
    if data.exists() {
        return;
    }
    let prefix = format!("{id}-");
    let Ok(entries) = std::fs::read_dir(saves_dir()) else { return };
    let newest = entries
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let at: u64 = name.strip_prefix(&prefix)?.parse().ok()?;
            Some((at, e.path()))
        })
        .max_by_key(|(at, _)| *at);
    if let Some((_, dir)) = newest {
        if std::fs::rename(dir.join("data"), &data).is_ok() {
            let _ = std::fs::remove_dir(&dir);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kelvaroq_is_started_through_its_cli() {
        let dir = std::env::temp_dir().join(format!("tzvi-kelvaroq-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("native")).unwrap();
        std::fs::write(dir.join("Kelvaroq.exe"), vec![0; 8]).unwrap();
        std::fs::write(dir.join("kelvaroq-cli.exe"), vec![0; 4]).unwrap();
        std::fs::write(dir.join("native").join("kelvaroq-engine.exe"), vec![0; 64]).unwrap();
        let names = ["Kelvaroq.exe", "kelvaroq-cli.exe", r"native\kelvaroq-engine.exe"];
        let kept: Vec<String> = names.into_iter().filter(|n| !foreign_launcher(n)).map(|n| n.to_owned()).collect();
        assert_eq!(pick_exe(&dir, &kept, "fablinoo/kelvaroq"), r"native\kelvaroq-engine.exe");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_engine_is_picked_and_a_setup_package_is_not() {
        let dir = std::env::temp_dir().join(format!("tzvi-pick-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("tools")).unwrap();
        std::fs::write(dir.join("leonida.exe"), vec![0; 8]).unwrap();
        std::fs::write(dir.join("tools").join("make-pack.exe"), vec![0; 64]).unwrap();
        let mandy = ["leonida.exe".to_string(), r"tools\make-pack.exe".to_string()];
        assert_eq!(pick_exe(&dir, &mandy, "MandyFR/mandy"), "leonida.exe");
        std::fs::write(dir.join("victory-suspect.exe"), vec![0; 8]).unwrap();
        assert_eq!(pick_exe(&dir, &["victory-suspect.exe".to_string()], "DKSus17/Suspect"), "victory-suspect.exe");
        let lmb = [r"tools\larp-baker.exe".to_string(), r"tools\scarlett-gut.exe".to_string()];
        assert_eq!(pick_exe(&dir, &lmb, "larp-more-better/larp-more-better"), "");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
