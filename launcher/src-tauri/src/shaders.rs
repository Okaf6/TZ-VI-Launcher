//! Getting shaders ready before the first start.
//!
//! - Darner-family builds (TZ-VI, Darner, NVIctory, … any program whose `--help` lists a
//!   `preload` command) prepare every known pipeline with `<exe> preload <game folder> --all` and
//!   exit. The launcher runs that as a job and reads its lines for the progress (the same lines
//!   the build's own preload window reads: "… shaders in the cache, file N of M", "N pipelines
//!   known, M to make", "N of M", "… in the library").
//! - larp builds cannot prepare and exit: they build pipelines while the game runs and keep them
//!   in `app\cache\pipelines`. For them the launcher shows how many are kept and can clear them.

use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tauri::AppHandle;

use crate::install::{self, build_dir, Jobs, Reporter};
use crate::CREATE_NO_WINDOW;

#[derive(Serialize)]
pub struct ShaderStatus {
    /// "preload" or "prepare" (can build shaders and exit), "larp" (keeps what it builds while playing) or "none".
    kind: &'static str,
    /// The program that prepares, relative to `app\`.
    exe: String,
    /// The preload finished for this exe as it is now.
    prepared: bool,
    /// Seconds since 1970 of the last finished preload (0 if never).
    prepared_at: u64,
    /// larp: pipelines its draws used (lines of `drawn-pipelines.txt`).
    pipelines: u64,
    /// larp: bytes of the kept pipeline files.
    bytes: u64,
}

#[derive(Serialize, Deserialize, Default)]
struct Support {
    /// exe (relative) -> (size, modified secs, command: "preload", "prepare", or "")
    seen: HashMap<String, (u64, u64, String)>,
}

#[derive(Serialize, Deserialize, Default)]
struct Prepared {
    exe: String,
    size: u64,
    modified: u64,
    at: u64,
}

fn support_file(id: &str) -> PathBuf {
    build_dir(id).join("shader-support.json")
}

fn prepared_file(id: &str) -> PathBuf {
    build_dir(id).join("shaders-prepared.json")
}

fn stamp(p: &Path) -> Option<(u64, u64)> {
    let m = std::fs::metadata(p).ok()?;
    let t = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
    Some((m.len(), t))
}

/// Runs `<exe> --help` (up to 8 s). "preload" or "prepare" when the program can
/// build shaders and exit; "" when it cannot. A build's own launcher window is not started.
fn shader_command(exe: &Path) -> String {
    if crate::install::foreign_launcher(&exe.to_string_lossy()) {
        return String::new();
    }
    let Ok(mut child) = Command::new(exe)
        .arg("--help")
        .current_dir(exe.parent().unwrap_or(Path::new(".")))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
    else {
        return String::new();
    };
    let out = child.stdout.take();
    let reader = std::thread::spawn(move || {
        let mut text = String::new();
        if let Some(o) = out {
            for line in BufReader::new(o).lines().map_while(Result::ok).take(400) {
                text.push_str(&line);
                text.push('\n');
            }
        }
        text
    });
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if start.elapsed() < Duration::from_secs(8) => std::thread::sleep(Duration::from_millis(50)),
            _ => {
                crate::kill_tree(child.id());
                let _ = child.wait();
                break;
            }
        }
    }
    let text = reader.join().unwrap_or_default();
    let has = |name: &str| text.lines().any(|l| l.trim() == name || l.trim_start().starts_with(&format!("{name} ")));
    if has("preload") {
        "preload".into()
    } else if has("prepare-shaders") {
        "prepare".into()
    } else {
        String::new()
    }
}

/// The build's program that can prepare shaders, and which command it uses.
fn preload_exe(id: &str) -> Option<(String, String)> {
    let install = install::load(id)?;
    let app = build_dir(id).join("app");
    let mut candidates: Vec<String> = Vec::new();
    if !install.exe.is_empty() {
        candidates.push(install.exe.clone());
    }
    for e in &install.exes {
        if !candidates.contains(e) {
            candidates.push(e.clone());
        }
    }
    candidates.retain(|e| {
        let lower = e.to_ascii_lowercase();
        lower.ends_with(".exe")
            && !lower.ends_with("larp.exe")
            && !lower.contains("unins")
            && !lower.contains("game_scarlett")
            && !crate::install::foreign_launcher(e)
    });
    candidates.truncate(4);
    let mut support: Support = std::fs::read(support_file(id)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let mut found = None;
    let mut changed = false;
    for rel in candidates {
        let path = app.join(&rel);
        let Some((size, modified)) = stamp(&path) else { continue };
        let command = match support.seen.get(&rel) {
            Some((s, m, command)) if *s == size && *m == modified => command.clone(),
            _ => {
                let command = shader_command(&path);
                support.seen.insert(rel.clone(), (size, modified, command.clone()));
                changed = true;
                command
            }
        };
        if !command.is_empty() {
            found = Some((rel, command));
            break;
        }
    }
    if changed {
        if let Ok(json) = serde_json::to_vec_pretty(&support) {
            let _ = std::fs::write(support_file(id), json);
        }
    }
    found
}

/// Playable package root (`app\`, or a wrapper such as `app\LarpNeo\`).
fn package_root(id: &str) -> PathBuf {
    install::load(id)
        .map(|i| install::package_dir(&i))
        .unwrap_or_else(|| build_dir(id).join("app"))
}

fn larp_bin(id: &str) -> Option<PathBuf> {
    let pkg = package_root(id);
    let flat = build_dir(id).join("app").join("bin").join("larp.exe");
    [pkg.join("bin").join("larp.exe"), flat].into_iter().find(|p| p.is_file())
}

fn larp_cache(id: &str) -> PathBuf {
    package_root(id).join("cache").join("pipelines")
}

fn status(id: &str) -> ShaderStatus {
    let app = build_dir(id).join("app");
    let none = ShaderStatus { kind: "none", exe: String::new(), prepared: false, prepared_at: 0, pipelines: 0, bytes: 0 };
    if install::load(id).is_none() {
        return none;
    }
    if let Some(larp) = larp_bin(id) {
        let dir = larp_cache(id);
        let pipelines = std::fs::read_to_string(dir.join("drawn-pipelines.txt")).map(|t| t.lines().filter(|l| !l.trim().is_empty()).count() as u64).unwrap_or(0);
        let bytes = std::fs::read_dir(&dir).map(|d| d.flatten().filter_map(|e| e.metadata().ok()).filter(|m| m.is_file()).map(|m| m.len()).sum()).unwrap_or(0);
        let rel = larp
            .strip_prefix(&app)
            .map(|p| p.to_string_lossy().replace('/', "\\"))
            .unwrap_or_else(|_| "bin\\larp.exe".into());
        return ShaderStatus { kind: "larp", exe: rel, prepared: pipelines > 0, prepared_at: 0, pipelines, bytes };
    }
    let Some((exe, command)) = preload_exe(id) else { return none };
    let done: Option<Prepared> = std::fs::read(prepared_file(id)).ok().and_then(|b| serde_json::from_slice(&b).ok());
    let now = stamp(&app.join(&exe));
    let prepared = done.as_ref().is_some_and(|d| d.exe == exe && Some((d.size, d.modified)) == now);
    let kind = if command == "prepare" { "prepare" } else { "preload" };
    ShaderStatus { kind, exe, prepared, prepared_at: done.map(|d| d.at).unwrap_or(0), pipelines: 0, bytes: 0 }
}

#[tauri::command]
pub async fn shader_status(id: String) -> Result<ShaderStatus, String> {
    if !install::valid_id(&id) {
        return Err("not a build".into());
    }
    tauri::async_runtime::spawn_blocking(move || status(&id)).await.map_err(|e| e.to_string())
}

/// What a preload line says: (step 1..3, done, total).
fn progress_of(line: &str) -> Option<(u8, u64, u64)> {
    fn count_of(line: &str) -> Option<(u64, u64)> {
        let (done, rest) = line.split_once(" of ")?;
        let total: String = rest.chars().take_while(char::is_ascii_digit).collect();
        Some((done.trim().rsplit(' ').next()?.parse().ok()?, total.parse().ok()?))
    }
    fn number_before(line: &str, word: &str) -> Option<u64> {
        let before = &line[..line.find(word)?];
        let digits: String = before.trim_end().chars().rev().take_while(char::is_ascii_digit).collect();
        digits.chars().rev().collect::<String>().parse().ok()
    }
    if let Some((_, rest)) = line.split_once(" shaders in the cache, file ") {
        let total: String = rest.split_once(" of ")?.1.chars().take_while(char::is_ascii_digit).collect();
        let done: u64 = rest.split_once(" of ")?.0.trim().parse().ok()?;
        return Some((1, done, total.parse().ok()?));
    }
    if line.contains(" pipelines known, ") {
        return Some((2, 0, number_before(line, " to make").unwrap_or(0)));
    }
    if line.starts_with("host pipeline library: making ") || line.starts_with("into the pipeline library: ") {
        return Some((3, 0, number_before(line, " pipelines").unwrap_or(0)));
    }
    let (n, _) = line.split_once(" of ")?;
    if !n.trim().bytes().all(|b| b.is_ascii_digit()) || n.trim().is_empty() {
        return None;
    }
    let (done, total) = count_of(line)?;
    Some((if line.contains(" in the library") { 3 } else { 2 }, done, total))
}

const STEPS: [&str; 3] = ["Translating shaders", "Building pipelines", "Storing the pipeline library"];

fn prepare(r: &Reporter, id: &str, exe_rel: &str, command: &str, game_dir: &str) -> Result<String, String> {
    let app = build_dir(id).join("app");
    let pkg = package_root(id);
    let exe = app.join(exe_rel);
    let logs = pkg.join("logs");
    let _ = std::fs::create_dir_all(&logs);
    let log_path = logs.join("launcher-preload.log");
    let mut log = std::fs::File::create(&log_path).ok();
    r.send("build", "Starting", 0, 0);
    let mut child = Command::new(&exe);
    if command == "prepare" {
        child.arg("prepare-shaders").arg(game_dir).arg("--pipelines");
    } else {
        child.arg("preload").arg(game_dir).arg("--all");
    }
    let mut child = child
        .current_dir(exe.parent().unwrap_or(&pkg))
        .env("LARP_CACHE_DIR", pkg.join("cache"))
        .env("LARP_DATA_DIR", pkg.join("data"))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| format!("{} could not start: {e}", exe.display()))?;
    r.job.pid.store(child.id(), Ordering::Relaxed);
    let err = child.stderr.take();
    let err_thread = std::thread::spawn(move || {
        let mut tail = Vec::new();
        if let Some(e) = err {
            for line in BufReader::new(e).lines().map_while(Result::ok) {
                tail.push(line);
                if tail.len() > 30 {
                    tail.remove(0);
                }
            }
        }
        tail
    });
    let mut last = (0u8, 0u64, 0u64);
    let mut last_sent = Instant::now() - Duration::from_secs(1);
    let mut tail: Vec<String> = Vec::new();
    if let Some(out) = child.stdout.take() {
        for line in BufReader::new(out).lines().map_while(Result::ok) {
            if let Some(f) = log.as_mut() {
                use std::io::Write;
                let _ = writeln!(f, "{line}");
            }
            if let Some(p) = progress_of(&line) {
                if p != last && (p.0 != last.0 || last_sent.elapsed() > Duration::from_millis(250)) {
                    let (step, done, total) = p;
                    r.send("build", &format!("Step {step} of 3: {}", STEPS[step as usize - 1]), done, total);
                    last = p;
                    last_sent = Instant::now();
                }
            } else if !line.trim().is_empty() {
                tail.push(line.clone());
                if tail.len() > 30 {
                    tail.remove(0);
                }
                r.line("build", line, last.1);
            }
        }
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    r.job.pid.store(0, Ordering::Relaxed);
    let errs = err_thread.join().unwrap_or_default();
    if r.cancelled() {
        return Err("Stopped. What was prepared is kept; the next Prepare goes on from there.".into());
    }
    if !status.success() {
        let why = errs.iter().chain(tail.iter()).rev().find(|l| !l.trim().is_empty()).cloned().unwrap_or_else(|| format!("exit code {}", status.code().unwrap_or(-1)));
        return Err(format!("The preload stopped: {why}. Its output is in {}", log_path.display()));
    }
    if let Some((size, modified)) = stamp(&exe) {
        let rec = Prepared { exe: exe_rel.to_owned(), size, modified, at: install::now() };
        if let Ok(json) = serde_json::to_vec_pretty(&rec) {
            let _ = std::fs::write(prepared_file(id), json);
        }
    }
    Ok("Shaders are ready".into())
}

/// Pipelines were empty at start: a larp build whose cache was cleared (or never built).
/// Does not run the program, so Play is not held up by an `--help` check.
pub fn shaders_cold(id: &str) -> bool {
    if !install::valid_id(id) {
        return false;
    }
    if larp_bin(id).is_some() {
        let n = std::fs::read_to_string(larp_cache(id).join("drawn-pipelines.txt")).map(|t| t.lines().filter(|l| !l.trim().is_empty()).count()).unwrap_or(0);
        return n == 0;
    }
    false
}

/// Starts the preload job (`shaders-<id>`).
#[tauri::command]
pub async fn shader_prepare(app: AppHandle, state: tauri::State<'_, crate::AppState>, jobs: tauri::State<'_, Jobs>, id: String) -> Result<String, String> {
    if !install::valid_id(&id) || install::load(&id).is_none() {
        return Err("not an installed build".into());
    }
    if crate::play::running_id(&state).is_some() {
        return Err("Close the game first: the preload and the game share the cache.".into());
    }
    let c = crate::play::config();
    if c.game_dir.is_empty() || !Path::new(&c.game_dir).is_dir() {
        return Err("Pick the game folder in Settings first.".into());
    }
    let probe = id.clone();
    let (exe, command) = tauri::async_runtime::spawn_blocking(move || preload_exe(&probe)).await.map_err(|e| e.to_string())?.ok_or("This build cannot prepare shaders ahead of time.")?;
    let job = format!("shaders-{id}");
    let game_dir = c.game_dir.clone();
    install::start_job(&app, &jobs, &job, move |r| prepare(r, &id, &exe, &command, &game_dir))?;
    Ok(job)
}

/// Clears larp's kept pipelines (`app\cache\pipelines`). The next start builds them again.
#[tauri::command]
pub async fn shader_clear(state: tauri::State<'_, crate::AppState>, id: String) -> Result<ShaderStatus, String> {
    if !install::valid_id(&id) {
        return Err("not a build".into());
    }
    if crate::play::running_id(&state).as_deref() == Some(id.as_str()) {
        return Err("Close the game first.".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let dir = larp_cache(&id);
        if larp_bin(&id).is_none() {
            return Err("Only larp builds keep a pipeline cache here.".to_owned());
        }
        if dir.is_dir() {
            std::fs::remove_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        Ok(status(&id))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::progress_of;

    #[test]
    fn reads_the_preload_lines() {
        assert_eq!(progress_of("12345 shaders in the cache, file 3 of 9"), Some((1, 3, 9)));
        assert_eq!(progress_of("40000 pipelines known, 1200 to make"), Some((2, 0, 1200)));
        assert_eq!(progress_of("300 of 1200 pipelines"), Some((2, 300, 1200)));
        assert_eq!(progress_of("host pipeline library: making 900 pipelines"), Some((3, 0, 900)));
        assert_eq!(progress_of("450 of 900 in the library"), Some((3, 450, 900)));
        assert_eq!(progress_of("the game's folder is D:\\x"), None);
    }
}
