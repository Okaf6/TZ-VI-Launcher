//! A build's own settings: larp-family packages read `options.ini` (`key = value`, `;`
//! comments) in `bin\launch.ps1` at every start. The launcher shows and edits that file, so a
//! change is what the build itself reads, and it stays when the launcher restarts.
//!
//! The keys, their defaults and their allowed values come from `launch.ps1` itself: its
//! `$opt = @{ key = 'default'; ... }` table and its `if ($opt['key'] -notin 'a', 'b')` checks.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::Serialize;

use crate::install::{self, build_dir};

#[derive(Serialize, Clone, Debug, Default)]
pub struct BuildOption {
    pub key: String,
    pub value: String,
    /// The default `launch.ps1` uses when the key is left out.
    pub default: String,
    /// The comment above the key in `options.ini`.
    pub about: String,
    /// The values `launch.ps1` accepts, when it lists them.
    pub choices: Vec<String>,
    /// `launch.ps1`'s own words for what it accepts, when it checks a pattern instead.
    pub hint: String,
}

fn paths(id: &str) -> Result<(PathBuf, PathBuf), String> {
    if !install::valid_id(id) {
        return Err("not a build".into());
    }
    let Some(install) = install::load(id) else { return Err("not a build".into()) };
    let Some(script) = install.launch_script() else {
        return Err("this build has no options.ini settings (no bin\\launch.ps1)".into());
    };
    let Some(pkg) = script.parent().and_then(|bin| bin.parent()) else { return Err("not a build".into()) };
    Ok((pkg.join("options.ini"), script))
}

/// The text between the first pair of single quotes after `from`.
fn quoted(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(a) = rest.find('\'') {
        let after = &rest[a + 1..];
        let Some(b) = after.find('\'') else { break };
        out.push(after[..b].to_owned());
        rest = &after[b + 1..];
    }
    out
}

/// `$opt = @{ frame_rate = '60'; stream_budget = 'default' }` → [(frame_rate, 60), ...].
fn defaults(script: &str) -> Vec<(String, String)> {
    let Some(line) = script.lines().find(|l| l.trim_start().starts_with("$opt = @{")) else { return Vec::new() };
    let inner = line.split_once("@{").map(|(_, r)| r).unwrap_or("");
    let inner = inner.rsplit_once('}').map(|(l, _)| l).unwrap_or(inner);
    inner
        .split(';')
        .filter_map(|pair| {
            let (k, v) = pair.split_once('=')?;
            let k = k.trim().to_owned();
            let v = quoted(v).into_iter().next().unwrap_or_default();
            (!k.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')).then_some((k, v))
        })
        .collect()
}

/// The checks: `if ($opt['k'] -notin 'a', 'b')` gives choices, a `-notmatch` check gives the
/// message of the `throw` on the next line as a hint.
fn checks(script: &str) -> Vec<(String, Vec<String>, String)> {
    let lines: Vec<&str> = script.lines().collect();
    let mut out = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let t = line.trim();
        let Some(rest) = t.strip_prefix("if ($opt['") else { continue };
        let Some((key, rest)) = rest.split_once("']") else { continue };
        let hint = lines
            .get(i + 1)
            .and_then(|n| n.split_once("}: ").map(|(_, m)| m))
            .map(|m| m.split(", not ").next().unwrap_or(m).trim_end_matches('"').to_owned())
            .unwrap_or_default();
        if let Some(list) = rest.trim_start().strip_prefix("-notin") {
            let list = list.split(')').next().unwrap_or("");
            out.push((key.to_owned(), quoted(list), hint));
        } else {
            out.push((key.to_owned(), Vec::new(), hint));
        }
    }
    out
}

/// (key, value, comment above it) for each `key = value` line of options.ini.
fn ini_entries(ini: &str) -> Vec<(String, String, String)> {
    let mut out = Vec::new();
    let mut about: Vec<String> = Vec::new();
    for line in ini.lines() {
        let t = line.trim();
        if t.is_empty() {
            about.clear();
            continue;
        }
        if let Some(c) = t.strip_prefix(';').or_else(|| t.strip_prefix('#')) {
            about.push(c.trim().to_owned());
            continue;
        }
        if let Some((k, v)) = t.split_once('=') {
            let v = v.split([';', '#']).next().unwrap_or("").trim();
            out.push((k.trim().to_ascii_lowercase(), v.to_owned(), about.join(" ")));
        }
        about.clear();
    }
    out
}

pub fn read(id: &str) -> Result<Vec<BuildOption>, String> {
    let (ini_path, script_path) = paths(id)?;
    let script = std::fs::read_to_string(&script_path).map_err(|e| e.to_string())?;
    let ini = std::fs::read_to_string(&ini_path).unwrap_or_default();
    let entries = ini_entries(&ini);
    let checks = checks(&script);
    let mut list: Vec<BuildOption> = defaults(&script)
        .into_iter()
        .map(|(key, default)| {
            let entry = entries.iter().find(|(k, _, _)| *k == key);
            let check = checks.iter().find(|(k, _, _)| *k == key);
            BuildOption {
                value: entry.map(|(_, v, _)| v.clone()).unwrap_or_else(|| default.clone()),
                about: entry.map(|(_, _, a)| a.clone()).unwrap_or_default(),
                choices: check.map(|(_, c, _)| c.clone()).unwrap_or_default(),
                hint: check.map(|(_, _, h)| h.clone()).unwrap_or_default(),
                key,
                default,
            }
        })
        .collect();
    // Keys only in options.ini (a script with no defaults table): shown, free text.
    for (k, v, a) in entries {
        if !list.iter().any(|o| o.key == k) {
            list.push(BuildOption { key: k, value: v, about: a, ..BuildOption::default() });
        }
    }
    Ok(list)
}

#[tauri::command]
pub fn build_options(id: String) -> Result<Vec<BuildOption>, String> {
    read(&id)
}

/// Sets one key in options.ini, keeping every other line and comment as it is.
#[tauri::command]
pub fn set_build_option(id: String, key: String, value: String) -> Result<Vec<BuildOption>, String> {
    let options = read(&id)?;
    let option = options.iter().find(|o| o.key == key).ok_or("not one of this build's options")?;
    let value = value.trim().to_owned();
    if !option.choices.is_empty() {
        if !option.choices.iter().any(|c| c == &value) {
            return Err(format!("{key} is one of {}", option.choices.join(", ")));
        }
    } else if value.is_empty() || value.len() > 400 || !value.chars().all(|c| c.is_ascii_alphanumeric() || ".,_-+".contains(c)) {
        return Err(format!("{key}: letters, digits and . , _ - + only"));
    }
    let (ini_path, _) = paths(&id)?;
    let ini = std::fs::read_to_string(&ini_path).unwrap_or_default();
    let mut found = false;
    let mut out: Vec<String> = ini
        .lines()
        .map(|line| {
            let t = line.trim();
            if !t.starts_with([';', '#']) {
                if let Some((k, _)) = t.split_once('=') {
                    if k.trim().eq_ignore_ascii_case(&key) {
                        found = true;
                        return format!("{key} = {value}");
                    }
                }
            }
            line.to_owned()
        })
        .collect();
    if !found {
        out.push(format!("{key} = {value}"));
    }
    let text = out.join("\r\n") + "\r\n";
    std::fs::write(&ini_path, text).map_err(|e| e.to_string())?;
    read(&id)
}

/// One key of the game's own `settings.ini` (the file its F10 menu reads and writes).
#[derive(Serialize, Clone, Debug)]
pub struct TitleSetting {
    pub section: String,
    pub key: String,
    pub value: String,
    /// The comment above the key, without the `Values:` list.
    pub about: String,
    pub choices: Vec<String>,
    /// The environment variable that wins over this key (`LARP_FRAME_RATE`), from its comment.
    pub env: String,
}

/// The game's settings as the window shows them.
///
/// The game reads `settings.ini` once, at start, and its F10 menu rewrites the whole file while
/// it runs. So a change made here while the game runs is kept as *pending* and written when
/// the game has closed (and before the next start); written at once, the menu would undo it.
#[derive(Serialize, Debug)]
pub struct TitleView {
    pub settings: Vec<TitleSetting>,
    /// Changes waiting for the game to close: key → value.
    pub pending: BTreeMap<String, String>,
    /// The game's own value behind `default`, for the keys its log has named.
    pub defaults: BTreeMap<String, String>,
    /// Keys something else sets at start, so this file's value is not used: key → by what.
    pub fixed: BTreeMap<String, String>,
    /// The preset the values match, if one does.
    pub preset: Option<String>,
    /// When the game last wrote the file (seconds since 1970), to notice its menu's changes.
    pub stamp: u64,
}

/// `data\<title>\settings.ini`. The title folder is the one the build created.
fn title_settings_path(id: &str) -> Result<PathBuf, String> {
    if !install::valid_id(id) {
        return Err("not a build".into());
    }
    if install::load(id).is_some_and(|i| crate::revive_cfg::is_revive(&i.exe)) {
        let vx = crate::revive_cfg::settings_ini();
        if vx.is_file() {
            return Ok(vx);
        }
    }
    let data = install::data_dir(id);
    let mut found = Vec::new();
    if let Ok(dir) = std::fs::read_dir(&data) {
        for entry in dir.flatten() {
            let path = entry.path().join("settings.ini");
            if path.is_file() {
                found.push(path);
            }
        }
    }
    found.sort();
    found.into_iter().next().ok_or("this build has not written its settings yet".into())
}

/// `Values: default, off, on. Takes effect...` → the listed choices, or every integer of a
/// `lo to hi` range. A path is not a choice the window may set.
fn setting_choices(values_line: &str) -> Option<Vec<String>> {
    let list = values_line.split(". ").next().unwrap_or("").trim().trim_end_matches('.');
    if list.to_ascii_lowercase().contains("folder") || list.to_ascii_lowercase().contains("path") {
        return None;
    }
    let mut choices = Vec::new();
    for part in list.split(',') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        if let Some((lo, hi)) = part.split_once(" to ") {
            let lo = lo.trim().parse::<i64>().ok();
            let hi = hi.trim().parse::<i64>().ok();
            if let (Some(lo), Some(hi)) = (lo, hi) {
                if (0..=40).contains(&(hi - lo)) {
                    for n in lo..=hi {
                        choices.push(n.to_string());
                    }
                }
                continue;
            }
        }
        let part = part.split(" (").next().unwrap_or(part).trim();
        if !part.is_empty() && !choices.iter().any(|c| c == part) {
            choices.push(part.to_owned());
        }
    }
    (!choices.is_empty()).then_some(choices)
}

/// `LARP_FRAME_RATE wins over it` → `LARP_FRAME_RATE`.
fn env_of(about: &str) -> String {
    about
        .split_whitespace()
        .collect::<Vec<_>>()
        .windows(3)
        .find(|w| w[0].starts_with("LARP_") && w[1] == "wins" && w[2].starts_with("over"))
        .map(|w| w[0].trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '_').to_owned())
        .unwrap_or_default()
}

fn parse_title_settings(text: &str) -> Vec<TitleSetting> {
    let mut out = Vec::new();
    let mut section = String::new();
    let mut about: Vec<String> = Vec::new();
    for line in text.lines() {
        let t = line.trim();
        if t.is_empty() {
            about.clear();
            continue;
        }
        if t.starts_with('[') && t.ends_with(']') && t.len() > 2 {
            section = t[1..t.len() - 1].to_owned();
            about.clear();
            continue;
        }
        if let Some(c) = t.strip_prefix(';').or_else(|| t.strip_prefix('#')) {
            about.push(c.trim().to_owned());
            continue;
        }
        if section.is_empty() {
            about.clear();
            continue;
        }
        if let Some((k, v)) = t.split_once('=') {
            let key = k.trim().to_owned();
            let value = v.split([';', '#']).next().unwrap_or("").trim().to_owned();
            let values = about.iter().find_map(|l| l.strip_prefix("Values:").map(|s| s.trim().to_owned()));
            let choices = values.as_deref().and_then(setting_choices);
            let note = about
                .iter()
                .filter(|l| !l.starts_with("Values:"))
                .cloned()
                .chain(values.iter().filter_map(|l| l.split_once(". ").map(|(_, r)| r.trim().to_owned())).filter(|s| !s.is_empty()))
                .collect::<Vec<_>>()
                .join(" ");
            if key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                if let Some(choices) = choices {
                    let env = env_of(&note);
                    out.push(TitleSetting { section: section.clone(), key, value, about: note, choices, env });
                }
            }
        }
        about.clear();
    }
    out
}

/// Sets keys in the file's text, keeping every other line and comment.
fn write_values(text: &str, values: &[(String, String)]) -> String {
    if values.is_empty() {
        return text.to_owned();
    }
    let lines: Vec<String> = text
        .lines()
        .map(|line| {
            let t = line.trim();
            if !t.starts_with([';', '#', '[']) {
                if let Some((k, _)) = t.split_once('=') {
                    let k = k.trim();
                    if let Some((_, value)) = values.iter().find(|(key, _)| key == k) {
                        return format!("{k} = {value}");
                    }
                }
            }
            line.to_owned()
        })
        .collect();
    let nl = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut out = lines.join(nl);
    if text.ends_with('\n') {
        out.push_str(nl);
    }
    out
}

/// Only values the file lists for a key it has.
fn checked(settings: &[TitleSetting], values: Vec<(String, String)>) -> Result<Vec<(String, String)>, String> {
    for (key, value) in &values {
        let s = settings.iter().find(|s| &s.key == key).ok_or_else(|| format!("{key} is not one of this build's settings"))?;
        if !s.choices.iter().any(|c| c == value) {
            return Err(format!("{key} is one of {}", s.choices.join(", ")));
        }
    }
    Ok(values)
}

// ------------------------------------------------------------------ pending changes

fn pending_path(id: &str) -> PathBuf {
    build_dir(id).join("pending-settings.json")
}

fn pending(id: &str) -> BTreeMap<String, String> {
    std::fs::read(pending_path(id)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

fn save_pending(id: &str, p: &BTreeMap<String, String>) -> Result<(), String> {
    if p.is_empty() {
        let _ = std::fs::remove_file(pending_path(id));
        return Ok(());
    }
    std::fs::write(pending_path(id), serde_json::to_vec_pretty(p).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}

/// Writes the changes made while the game ran. Called when a run ends and before a start.
pub fn apply_pending(id: &str) -> Result<(), String> {
    let p = pending(id);
    if p.is_empty() {
        return Ok(());
    }
    let path = title_settings_path(id)?;
    let text = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
    let settings = parse_title_settings(&text);
    // A key or value this build no longer has is dropped, not an error.
    let values: Vec<(String, String)> = p
        .into_iter()
        .filter(|(k, v)| settings.iter().any(|s| &s.key == k && s.choices.iter().any(|c| c == v)))
        .collect();
    let out = write_values(&text, &values);
    if out != text {
        std::fs::write(&path, out).map_err(|e| e.to_string())?;
    }
    save_pending(id, &BTreeMap::new())
}

// ------------------------------------------------------------------ what the window is told

/// The game's own values, from its log: `ours put in: key value (the title's X), ...`. Kept
/// in `title-defaults.json`, since each start writes the log anew and names only the keys set.
fn title_defaults(id: &str) -> BTreeMap<String, String> {
    let file = build_dir(id).join("title-defaults.json");
    let mut known: BTreeMap<String, String> = std::fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let log = std::fs::read_to_string(build_dir(id).join("app").join("logs").join("play.log")).unwrap_or_default();
    let mut changed = false;
    if let Some(rest) = log.lines().find_map(|l| l.split_once("ours put in:").map(|(_, r)| r.to_owned())) {
        for part in rest.split("), ") {
            let Some((head, own)) = part.split_once(" (the title's ") else { continue };
            let Some((key, _)) = head.trim().split_once(' ') else { continue };
            let own = own.trim_end_matches(')').trim();
            if key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') && !own.is_empty() && own.len() < 40 && known.get(key).map(String::as_str) != Some(own) {
                known.insert(key.to_owned(), own.to_owned());
                changed = true;
            }
        }
    }
    if changed {
        let _ = std::fs::write(&file, serde_json::to_vec_pretty(&known).unwrap_or_default());
    }
    known
}

/// Environment variables the start sets, so the file's value for those keys is not used:
/// env → by what. The build's starter (`$env:LARP_X = ...` outside an `if`), or the launcher.
fn fixed_envs(id: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let Some(inst) = install::load(id) else { return out };
    match (inst.launch.as_str(), inst.launch_script()) {
        ("script", Some(script)) => {
            for line in std::fs::read_to_string(script).unwrap_or_default().lines() {
                let t = line.trim();
                let Some(rest) = t.strip_prefix("$env:") else { continue };
                let Some((env, rhs)) = rest.split_once('=') else { continue };
                let env = env.trim();
                if !env.starts_with("LARP_") {
                    continue;
                }
                let by = match rhs.split("$opt['").nth(1).and_then(|r| r.split_once("']")) {
                    Some((key, _)) => format!("option:{key}"),
                    None => "starter".to_owned(),
                };
                out.insert(env.to_owned(), by);
            }
        }
        _ if inst.exe.to_ascii_lowercase().contains("larp") => {
            for env in ["LARP_DISPLAY_MODE", "LARP_PRELOAD_THREADS", "LARP_CONTROLS", "LARP_PROMPTS", "LARP_KEYBOARD_DRIVING", "LARP_DS_TRIGGERS"] {
                out.insert(env.to_owned(), "launcher".to_owned());
            }
        }
        _ => {}
    }
    out
}

fn stamp_of(path: &PathBuf) -> u64 {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn view(id: &str) -> Result<TitleView, String> {
    let path = title_settings_path(id)?;
    let text = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
    let settings = parse_title_settings(&text);
    let pending = pending(id);
    let envs = fixed_envs(id);
    let fixed = settings
        .iter()
        .filter_map(|s| envs.get(&s.env).map(|by| (s.key.clone(), by.clone())))
        .collect();
    let current: BTreeMap<String, String> = settings.iter().map(|s| (s.key.clone(), pending.get(&s.key).cloned().unwrap_or_else(|| s.value.clone()))).collect();
    let preset = PRESETS.iter().find(|p| {
        let want = preset_values(&settings, p, false);
        !want.is_empty() && want.iter().all(|(k, v)| current.get(k) == Some(v))
    });
    Ok(TitleView {
        settings,
        pending,
        defaults: title_defaults(id),
        fixed,
        preset: preset.map(|p| (*p).to_owned()),
        stamp: stamp_of(&path),
    })
}

#[tauri::command]
pub fn title_settings(id: String) -> Result<TitleView, String> {
    view(&id)
}

/// The picture keys as the file has them at start: resolution, upscaler (with its mode),
/// frame generation, and the preset id when the quality keys match one.
#[derive(Clone, Default)]
pub struct PictureNow {
    pub resolution: String,
    pub upscaler: String,
    pub frame_generation: String,
    pub preset: String,
}

pub fn picture_now(id: &str) -> PictureNow {
    let Ok(path) = title_settings_path(id) else { return PictureNow::default() };
    let Ok(text) = std::fs::read_to_string(&path) else { return PictureNow::default() };
    let settings = parse_title_settings(&text);
    let get = |key: &str| settings.iter().find(|s| s.key == key).map(|s| s.value.clone()).unwrap_or_default();
    let up = get("upscaler");
    let mode = get("upscaler_mode");
    let upscaler = match (up.as_str(), mode.as_str()) {
        ("", _) => String::new(),
        (u, "" | "default") => u.to_owned(),
        (u, m) => format!("{u} {m}"),
    };
    let frame = get("frame_generation");
    let frame_generation = if frame.is_empty() { get("frame_generator") } else { frame };
    let current: BTreeMap<String, String> = settings.iter().map(|s| (s.key.clone(), s.value.clone())).collect();
    let preset = PRESETS
        .iter()
        .find(|p| {
            let want = preset_values(&settings, p, false);
            !want.is_empty() && want.iter().all(|(k, v)| current.get(k) == Some(v))
        })
        .copied()
        .unwrap_or("")
        .to_owned();
    PictureNow { resolution: get("resolution"), upscaler, frame_generation, preset }
}

/// Writes the picture keys this build actually has. A key or a value it does not list is left out.
pub fn apply_picture(state: &crate::AppState, id: &str, values: Vec<(String, String)>) -> Result<usize, String> {
    let path = title_settings_path(id)?;
    let settings = parse_title_settings(&std::fs::read_to_string(&path).map_err(|e| e.to_string())?);
    let values: Vec<_> = values
        .into_iter()
        .filter(|(k, v)| settings.iter().any(|s| &s.key == k && s.choices.iter().any(|c| c == v)))
        .take(240)
        .collect();
    let n = values.len();
    if n > 0 {
        set_values(state, id, values)?;
    }
    Ok(n)
}

/// Sets keys: in the file at once, or as pending while this build runs.
fn set_values(state: &crate::AppState, id: &str, values: Vec<(String, String)>) -> Result<TitleView, String> {
    let path = title_settings_path(id)?;
    let text = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
    let settings = parse_title_settings(&text);
    let values = checked(&settings, values)?;
    if crate::play::running_id(state).as_deref() == Some(id) {
        let mut p = pending(id);
        for (k, v) in values {
            // Back to what the file already says: nothing is waiting any more.
            if settings.iter().any(|s| s.key == k && s.value == v) {
                p.remove(&k);
            } else {
                p.insert(k, v);
            }
        }
        save_pending(id, &p)?;
    } else {
        let out = write_values(&text, &values);
        if out != text {
            std::fs::write(&path, out).map_err(|e| e.to_string())?;
        }
        // Anything still waiting from a run is older than this change.
        let mut p = pending(id);
        for (k, _) in &values {
            p.remove(k);
        }
        save_pending(id, &p)?;
    }
    view(id)
}

#[tauri::command]
pub fn set_title_setting(state: tauri::State<crate::AppState>, id: String, key: String, value: String) -> Result<TitleView, String> {
    set_values(&state, &id, vec![(key, value.trim().to_owned())])
}

/// Every key back to `default` (the build's own value), except the language and the
/// resolution, which belong to the player's screen. `section`: only that section.
#[tauri::command]
pub fn reset_title_settings(state: tauri::State<crate::AppState>, id: String, section: Option<String>) -> Result<TitleView, String> {
    let path = title_settings_path(&id)?;
    let settings = parse_title_settings(&std::fs::read_to_string(&path).map_err(|e| e.to_string())?);
    let values = settings
        .iter()
        .filter(|s| section.as_deref().is_none_or(|sec| s.section == sec))
        .filter(|s| !matches!(s.key.as_str(), "language" | "resolution") && s.choices.iter().any(|c| c == "default"))
        .map(|s| (s.key.clone(), "default".to_owned()))
        .collect();
    set_values(&state, &id, values)
}

#[tauri::command]
pub fn set_title_preset(state: tauri::State<crate::AppState>, id: String, preset: String) -> Result<TitleView, String> {
    let preset = PRESETS.iter().find(|p| **p == preset).ok_or("no such preset")?;
    let path = title_settings_path(&id)?;
    let settings = parse_title_settings(&std::fs::read_to_string(&path).map_err(|e| e.to_string())?);
    let app_dir = build_dir(&id).join("app");
    let nvidia = crate::play::card_vram(&app_dir).1;
    let mut values = preset_values(&settings, preset, nvidia);
    if values.is_empty() {
        return Err("this build's settings have none of the keys the presets set".into());
    }
    values.sort();
    set_values(&state, &id, values)
}

#[tauri::command]
pub fn discard_pending_settings(id: String) -> Result<TitleView, String> {
    save_pending(&id, &BTreeMap::new())?;
    view(&id)
}

// ------------------------------------------------------------------ presets

/// Ultra low to Max scale the game's own quality keys; `lab` is PortWatch's Lab rule.
pub const PRESETS: &[&str] = &["ultra-low", "low", "medium", "high", "very-high", "ultra-high", "max", "lab"];

/// Keys a preset never touches: the player's own choices, not picture quality.
const PERSONAL: &[&str] = &[
    "language", "resolution", "frame_rate", "desired_fps", "upscaler", "upscaler_sharpening", "hud_placement", "hud_scale", "exposure", "gamma",
    "frame_generator", "reflex", "nvapi_cvv", "first_person", "sync_interval", "motion_blur", "motion_blur_limit", "motion_blur_scale",
    "damage_models_enabled", "async_compute_enabled", "transfer_queues_enabled", "map_msaa", "graphics_quality_preset", "taa", "scaling_mode",
];
/// Distance factors (`1` is the game's own).
const DISTANCE: &[&str] = &["object_detail_distance", "grass_lod", "texture_distance_all"];
/// On/off picture extras.
const EXTRAS: &[&str] = &["shadow_long_shadows", "shadow_particle_shadows", "shadow_alpha_tinted_shadows", "water_reflection_ssr", "tree_tessellation_enabled"];

/// The values a preset gives this build's keys: only keys it has, only values it lists.
/// `nvidia` picks DLSS or FSR for the Lab preset. Keys left to `default` are included,
/// so a preset also undoes another preset's choice.
fn preset_values(settings: &[TitleSetting], preset: &str, nvidia: bool) -> Vec<(String, String)> {
    let level = PRESETS.iter().position(|p| *p == preset).unwrap_or(0);
    let lab = preset == "lab";
    let mut out = Vec::new();
    for s in settings {
        let has = |v: &str| s.choices.iter().any(|c| c == v);
        let key = s.key.as_str();
        let want: Option<&str> = if lab {
            match key {
                "resolution" => Some("3840x2160"),
                "upscaler" => Some(if nvidia { "dlss" } else { "fsr" }),
                "upscaler_mode" => Some("quality"),
                "frame_generation" => Some("off"),
                "texture_detail" => Some("default"),
                _ if PERSONAL.contains(&key) => None,
                _ => Some("default"),
            }
        } else if PERSONAL.contains(&key) {
            None
        } else if key == "texture_detail" {
            Some(["2 levels down", "2 levels down", "1 level down", "full", "full", "full", "full"][level])
        } else if key == "upscaler_mode" {
            Some(["ultra performance", "performance", "balanced", "quality", "quality", "ultra quality", "native"][level])
        } else if key == "frame_generation" {
            None
        } else if DISTANCE.contains(&key) {
            Some(["0.5", "0.75", "1", "1", "1.5", "2", "4"][level])
        } else if key.starts_with("rt_") && has("on") && has("off") {
            Some(if level >= 4 { "on" } else { "off" })
        } else if EXTRAS.contains(&key) {
            Some(match level {
                0 | 1 => "off",
                5 | 6 => "on",
                _ => "default",
            })
        } else if ["low", "medium", "high", "ultra"].iter().all(|v| has(v)) {
            Some(["low", "low", "medium", "high", "high", "ultra", "ultra"][level])
        } else {
            None
        };
        if let Some(v) = want.filter(|v| has(v)) {
            out.push((s.key.clone(), v.to_owned()));
        }
    }
    out
}

// ------------------------------------------------------------------ small cards

/// Picture keys a card under 11.5 GB can hold. Each level of texture detail
/// takes about three quarters off the nearest streamed textures, which is what
/// keeps the title's pool from sitting full and reusing buffers the shadow
/// copies still read. Ray tracing and the shadow maps stay at the low end of
/// the same list. A value the menu already wrote is left as it is.
const SMALL_CARD: &[(&str, &str)] = &[
    ("texture_detail", "2 levels down"),
    ("directional_shadow_quality", "low"),
    ("local_shadow_quality", "low"),
    ("global_illumination_quality", "low"),
    ("reflection_quality", "low"),
    ("volumetrics_quality", "low"),
    ("bvh_quality", "low"),
    ("rt_directional_shadows", "low"),
    ("rt_local_shadows", "low"),
    ("rt_lod_light_shadows", "off"),
    ("rt_dynamic_shadows", "off"),
    ("shadow_grass_shadows", "low"),
    ("texture_streaming_quality", "low"),
];

const SMALL_CARD_NVIDIA: &[(&str, &str)] = &[("upscaler", "dlss"), ("upscaler_mode", "performance")];

/// Rewrites `text`, setting only keys that are still `default` and whose choice
/// the file lists. Returns the text unchanged when nothing applies.
fn ease_text(text: &str, nvidia: bool) -> String {
    let settings = parse_title_settings(text);
    let mut pairs: Vec<(&str, &str)> = SMALL_CARD.to_vec();
    if nvidia {
        pairs.extend_from_slice(SMALL_CARD_NVIDIA);
    }
    let want: Vec<(String, String)> = pairs
        .into_iter()
        .filter(|(key, value)| settings.iter().any(|s| s.key == *key && s.value == "default" && s.choices.iter().any(|c| c == value)))
        .map(|(k, v)| (k.to_owned(), v.to_owned()))
        .collect();
    write_values(text, &want)
}

/// Applies [`ease_text`] to this build's `settings.ini`, once per build: after that the
/// player's choices (a key set back to `default` too) are left alone.
pub fn ease_small_card(id: &str, nvidia: bool) -> Result<(), String> {
    let marker = build_dir(id).join("small-card-eased");
    if marker.exists() {
        return Ok(());
    }
    let path = match title_settings_path(id) {
        Ok(p) => p,
        Err(_) => return Ok(()),
    };
    let text = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
    let out = ease_text(&text, nvidia);
    if out != text {
        std::fs::write(&path, out).map_err(|e| e.to_string())?;
    }
    let _ = std::fs::write(marker, "");
    Ok(())
}


#[cfg(test)]
mod tests {
    use super::*;

    const SCRIPT: &str = "$opt = @{ frame_rate = '60'; stream_budget = 'default' }\n\
if ($opt['frame_rate'] -notin '30', '40', '60') {\n    throw \"${ini}: frame_rate is 30, 40 or 60, not $($opt['frame_rate'])\"\n}\n\
if ($opt['stream_budget'] -notmatch '^(default|[1-9][0-9]{0,6})$') {\n    throw \"${ini}: stream_budget is default or a number of MB (as 2000), not $($opt['stream_budget'])\"\n}\n";

    #[test]
    fn reads_the_script() {
        assert_eq!(defaults(SCRIPT), vec![("frame_rate".into(), "60".into()), ("stream_budget".into(), "default".into())]);
        let c = checks(SCRIPT);
        assert_eq!(c[0].1, vec!["30", "40", "60"]);
        assert!(c[1].1.is_empty());
        assert_eq!(c[1].2, "stream_budget is default or a number of MB (as 2000)");
    }

    #[test]
    fn reads_the_ini() {
        let e = ini_entries("; Frames a second.\n; The game's own is 30.\nframe_rate = 40 ; cap\n\nstream_budget = default\n");
        assert_eq!(e[0], ("frame_rate".into(), "40".into(), "Frames a second. The game's own is 30.".into()));
        assert_eq!(e[1].2, "");
    }

    #[test]
    fn reads_the_title_settings() {
        let text = "\
; Header the file starts with.\n\
[picture]\n\
; Language. The menu's language.\n\
; Values: default, en, de. Takes effect at once. LARP_LANGUAGE wins over it.\n\
language = en\n\
\n\
; Gamma. The picture's gamma.\n\
; Values: default, 0 to 2. Takes effect at once.\n\
gamma = default\n\
\n\
[layer]\n\
; Pipeline cache folder. A path.\n\
; Values: default, a folder's path. Takes effect at the next start.\n\
pipeline_cache_dir = default\n\
; Keep pipelines. For a PC with a lot of memory.\n\
; Values: default (off), off, on. Takes effect at the next start.\n\
keep_graphics_pipelines = default\n";
        let s = parse_title_settings(text);
        assert_eq!(s.len(), 3);
        assert_eq!(s[0].key, "language");
        assert_eq!(s[0].value, "en");
        assert_eq!(s[0].choices, vec!["default", "en", "de"]);
        assert!(s[0].about.contains("The menu's language"));
        assert!(s[0].about.contains("Takes effect at once"));
        assert_eq!(s[1].choices, vec!["default", "0", "1", "2"]);
        assert_eq!(s[2].key, "keep_graphics_pipelines");
        assert_eq!(s[2].choices, vec!["default", "off", "on"]);
        assert_eq!(s[0].env, "LARP_LANGUAGE");
    }

    #[test]
    fn decimal_values_and_presets() {
        let text = "[picture]
; Upscaler mode.
; Values: default, native, quality, performance, ultra performance. Takes effect at once. LARP_UPSCALER_SCALE wins over it.
upscaler_mode = quality
; Resolution.
; Values: default, 3840x2160, 2560x1440. Takes effect at the next start.
resolution = 2560x1440
[untested]
; Object detail distance.
; Values: default, 0.25, 0.5, 0.75, 1, 1.5, 2, 4. Takes effect at once.
object_detail_distance = default
; Sun shadows.
; Values: default, low, medium, high, ultra. Takes effect at once.
directional_shadow_quality = default
; RT moving shadows.
; Values: default, off, on. Takes effect at once.
rt_dynamic_shadows = default
";
        let s = parse_title_settings(text);
        assert_eq!(s[2].choices, vec!["default", "0.25", "0.5", "0.75", "1", "1.5", "2", "4"]);
        let low = preset_values(&s, "low", false);
        assert!(low.contains(&("object_detail_distance".into(), "0.75".into())));
        assert!(low.contains(&("directional_shadow_quality".into(), "low".into())));
        assert!(low.contains(&("rt_dynamic_shadows".into(), "off".into())));
        assert!(low.contains(&("upscaler_mode".into(), "performance".into())));
        assert!(!low.iter().any(|(k, _)| k == "resolution"));
        let lab = preset_values(&s, "lab", true);
        assert!(lab.contains(&("resolution".into(), "3840x2160".into())));
        assert!(lab.contains(&("upscaler_mode".into(), "quality".into())));
        assert!(lab.contains(&("directional_shadow_quality".into(), "default".into())));
        let written = write_values(text, &low);
        assert!(written.contains("object_detail_distance = 0.75"));
        assert!(written.contains("; Values: default, 0.25"));
    }

    #[test]
    fn eases_a_small_card_without_touching_a_chosen_value() {
        let text = "\
[picture]\n\
; Texture detail. For a card whose memory fills.\n\
; Values: default, full, 1 level down, 2 levels down. Takes effect at once.\n\
texture_detail = default\n\
; Upscaler.\n\
; Values: default, off, dlss, fsr. Takes effect at once.\n\
upscaler = off\n\
; Sun shadow quality.\n\
; Values: default, low, medium, high. Takes effect at once.\n\
directional_shadow_quality = medium\n";
        let out = ease_text(text, true);
        assert!(out.contains("texture_detail = 2 levels down"));
        assert!(out.contains("upscaler = off"));
        assert!(out.contains("directional_shadow_quality = medium"));
        assert_eq!(ease_text(&out, true), out);
    }
}
