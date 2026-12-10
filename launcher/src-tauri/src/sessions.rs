//! Play sessions: each time a build runs, how long, how it ended, and its frame rate read
//! from the build's log. Kept in `<launcher folder>\sessions.json` (the newest 300). Nothing
//! leaves the PC.

use std::path::Path;

use serde::{Deserialize, Serialize};

const KEEP: usize = 300;

#[derive(Serialize, Deserialize, Clone, Default, Debug)]
pub struct FpsStats {
    pub samples: usize,
    pub avg: Option<f64>,
    pub median: Option<f64>,
    /// The 1 % and 5 % lows: the frame rate the slowest 1 % / 5 % of samples were at or below.
    pub low1: Option<f64>,
    pub low5: Option<f64>,
    pub max: Option<f64>,
    /// Where the figures came from: "log" (the build's report lines) or "window" (its window
    /// title, read once a second). See `fps.rs`.
    #[serde(default)]
    pub from: String,
    /// The slowest reading.
    #[serde(default)]
    pub min: Option<f64>,
    /// Share (0..1) of readings under 30 fps, the console's rate.
    #[serde(default)]
    pub under30: Option<f64>,
    /// Average draws a frame, where the build logs them.
    #[serde(default)]
    pub draws: Option<f64>,
    /// Average 99th percentile frame time (ms), where the build logs it.
    #[serde(default)]
    pub p99_ms: Option<f64>,
    /// The frame rate over the session: [seconds since 1970, fps], at most 240 points (each
    /// the average of the readings in its stretch of time). Empty for older sessions.
    #[serde(default)]
    pub timeline: Vec<[f64; 2]>,
}

/// What was set when the game started. Kept so two frame rates can be compared. A session
/// recorded before this was stored has every field empty.
#[derive(Serialize, Deserialize, Clone, Default, Debug)]
pub struct Setup {
    #[serde(default)]
    pub resolution: String,
    /// Upscaler and its mode, as the file had them (`dlss quality`, `off`).
    #[serde(default)]
    pub upscaler: String,
    #[serde(default)]
    pub frame_generation: String,
    /// Preset id when the picture keys matched one (`low`, `lab`); empty for a mix.
    #[serde(default)]
    pub preset: String,
    /// The mod profile name, `no mods`, or `mods on` when files were on without a profile.
    #[serde(default)]
    pub mods: String,
    /// Pipelines were empty (larp, just cleared or never built).
    #[serde(default)]
    pub shaders_cold: bool,
}

#[derive(Serialize, Deserialize, Clone, Default, Debug)]
pub struct Session {
    pub build: String,
    pub name: String,
    pub version: String,
    pub console: String,
    /// "script" or "exe".
    pub launch: String,
    /// Seconds since 1970.
    pub started: u64,
    pub ended: u64,
    pub exit_code: Option<i32>,
    /// "closed" (exit 0), "stopped" (the Stop button) or "crashed" (any other exit).
    pub ended_how: String,
    pub fps: FpsStats,
    /// Lines of the log with "error" or "panicked", the last few.
    pub errors: Vec<String>,
    /// Which reading of the log gave `fps`: 2 is the one that leaves settings lines and
    /// loading screens out. Older sessions took "desired_fps=60" from the settings line.
    #[serde(default)]
    pub fps_from: u8,
    /// Picture, mods and shaders at the start of the run.
    #[serde(default)]
    pub setup: Setup,
    /// One line the player wrote on the session.
    #[serde(default)]
    pub note: String,
}

/// Reads the picture, the mod profile and whether shaders were ready. Called at start, after
/// pending settings are written and before mods are moved aside.
pub fn capture(id: &str, no_mods: bool) -> Setup {
    let pic = crate::options::picture_now(id);
    Setup {
        resolution: pic.resolution,
        upscaler: pic.upscaler,
        frame_generation: pic.frame_generation,
        preset: pic.preset,
        mods: crate::mods::setup_mods(id, no_mods),
        shaders_cold: crate::shaders::shaders_cold(id),
    }
}

const FPS_FROM: u8 = 3;

fn path() -> std::path::PathBuf {
    crate::root().join("sessions.json")
}

pub fn all() -> Vec<Session> {
    let mut list: Vec<Session> = std::fs::read(path()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    if list.iter().any(|s| s.fps_from < FPS_FROM) {
        reread(&mut list);
        save(&list);
    }
    list
}

/// Sessions read the old way: the newest of each build is read again from its log if that
/// log is still the one it wrote; the others lose their numbers (each start overwrites the
/// log), rather than keep a wrong 60.
fn reread(list: &mut [Session]) {
    let mut seen = std::collections::HashSet::new();
    for s in list.iter_mut() {
        let newest = seen.insert(s.build.clone());
        if s.fps_from >= FPS_FROM {
            continue;
        }
        s.fps = FpsStats::default();
        s.fps_from = FPS_FROM;
        if !newest || !crate::install::valid_id(&s.build) {
            continue;
        }
        let logs = crate::install::build_dir(&s.build).join("app").join("logs");
        for name in ["play.log", "launcher.log"] {
            let log = logs.join(name);
            let written = |p: &Path| {
                std::fs::metadata(p).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs())
            };
            // Written during this session: started at its start, last written by its end.
            let fits = |p: &Path| written(p).is_some_and(|t| t + 5 >= s.started && t <= s.ended + 120);
            if fits(&log) || fits(&detail_log(&log)) {
                let app_dir = crate::install::build_dir(&s.build).join("app");
                let exe = crate::install::load(&s.build).map(|i| i.exe).unwrap_or_default();
                let logs = crate::fps::session_logs(&app_dir, &[&log], &exe, &s.build, s.started, s.ended);
                s.fps = crate::fps::session_stats(&logs, s.started, s.ended, &[]);
                break;
            }
        }
    }
}

fn save(list: &[Session]) {
    let _ = std::fs::create_dir_all(crate::root());
    if let Ok(bytes) = serde_json::to_vec(list) {
        let _ = std::fs::write(path(), bytes);
    }
}

pub fn add(session: Session) {
    let mut list = all();
    list.insert(0, Session { fps_from: FPS_FROM, ..session });
    list.truncate(KEEP);
    save(&list);
}

/// The detailed log beside a log: LarpCity's start script sends the game's own report lines
/// (the frame rate every 5 seconds among them) to `play.log.err`.
pub fn detail_log(log: &Path) -> std::path::PathBuf {
    let mut name = log.as_os_str().to_owned();
    name.push(".err");
    std::path::PathBuf::from(name)
}

/// The line with tracing's colour codes taken out, so a session can show it.
pub fn plain_log(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' && chars.peek() == Some(&'[') {
            chars.next();
            for d in chars.by_ref() {
                if d.is_ascii_alphabetic() {
                    break;
                }
            }
            continue;
        }
        out.push(c);
    }
    out
}

/// A tracing error or a panic. A warning is not one, even when it mentions "os error":
/// LarpCity logs that when SDL3.dll is absent, and that file is optional.
fn is_error_line(plain: &str) -> bool {
    let lower = plain.to_ascii_lowercase();
    if lower.contains("panicked") {
        return true;
    }
    let after = plain.split_once('Z').map(|(_, r)| r).unwrap_or(plain);
    matches!(after.split_whitespace().next().map(|w| w.to_ascii_lowercase()).as_deref(), Some("error" | "fatal"))
}

fn log_errors(text: &str) -> Vec<String> {
    let mut errors = Vec::new();
    for line in text.lines() {
        let plain = plain_log(line);
        if !is_error_line(&plain) {
            continue;
        }
        errors.push(plain.chars().take(300).collect());
        if errors.len() > 5 {
            errors.remove(0);
        }
    }
    errors
}

/// The last error lines of a session's logs.
pub fn errors_in(logs: &[std::path::PathBuf]) -> Vec<String> {
    let mut errors = Vec::new();
    for log in logs {
        if let Ok(bytes) = std::fs::read(log) {
            errors.extend(log_errors(&String::from_utf8_lossy(&bytes)));
        }
    }
    let skip = errors.len().saturating_sub(6);
    errors.into_iter().skip(skip).collect()
}

#[tauri::command]
pub fn sessions() -> Vec<Session> {
    all()
}

/// One line on a session ("shadows off to test"). Empty clears it. The build and start time name it.
#[tauri::command]
pub fn set_session_note(build: String, started: u64, note: String) -> Result<bool, String> {
    let note = note.trim();
    if note.chars().count() > 80 {
        return Err("A note is one line, up to 80 characters.".into());
    }
    if note.chars().any(|c| c.is_control()) {
        return Err("A note is one line of text.".into());
    }
    let mut list = all();
    let Some(s) = list.iter_mut().find(|s| s.build == build && s.started == started) else {
        return Err("That session is no longer in the list.".into());
    };
    s.note = note.to_owned();
    let bytes = serde_json::to_vec(&list).map_err(|e| e.to_string())?;
    std::fs::write(path(), bytes).map_err(|e| format!("Couldn't save the sessions: {e}"))?;
    Ok(true)
}

/// Forgets one session (the build and start time name it). The build's own logs stay.
#[tauri::command]
pub fn delete_session(build: String, started: u64) -> Result<(), String> {
    let mut list = all();
    let before = list.len();
    list.retain(|s| !(s.build == build && s.started == started));
    if list.len() == before {
        return Err("That session is no longer in the list.".into());
    }
    let bytes = serde_json::to_vec(&list).map_err(|e| e.to_string())?;
    std::fs::write(path(), bytes).map_err(|e| format!("Couldn't save the sessions: {e}"))
}

#[tauri::command]
pub fn clear_sessions() -> Result<(), String> {
    match std::fs::remove_file(path()) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn warnings_are_not_errors() {
        let line = "\u{1b}[2m2026-12-08T04:16:50.540485Z\u{1b}[0m \u{1b}[33m WARN\u{1b}[0m host pads: SDL3.dll not loaded (os error 126)";
        let text = format!("{line}\n\u{1b}[31m ERROR\u{1b}[0m 2026-12-08T04:16:51Z ERROR the device was removed\n");
        let errors = log_errors(&text);
        assert_eq!(errors.len(), 1);
        assert!(errors[0].contains("the device was removed"));
        assert!(!errors[0].contains('\u{1b}'));
    }
}
