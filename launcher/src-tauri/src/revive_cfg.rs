//! ReVive keeps its own settings in `%LOCALAPPDATA%\VictoryX\launcher.toml` and
//! refuses to start when `game_exe` is missing. `--play` does not take the game
//! path. This writes the folder, console and picture choices from this launcher
//! into that file, and leaves every other key as ReVive saved it.

use std::path::{Path, PathBuf};

use crate::install::BuildPrefs;

pub fn is_revive(exe: &str) -> bool {
    let name = Path::new(exe).file_stem().map(|s| s.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    name == "revive" || name == "victoryx"
}

pub fn settings_ini() -> PathBuf {
    app_dir().join("game").join("data").join("settings.ini")
}

fn app_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("VictoryX")
}

/// Puts this launcher's game folder, console and the picture keys ReVive would
/// otherwise ignore into `launcher.toml`.
pub fn apply(game_exe: &Path, console: &str, prefs: &BuildPrefs) -> Result<(), String> {
    let dir = app_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join("launcher.toml");
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    let console = if console == "series-x" { "series-x" } else { "series-s" };
    let picture = std::fs::read_to_string(settings_ini()).unwrap_or_default();
    let frame = match ini_value(&picture, "frame_rate").as_deref().or(ini_value(&picture, "desired_fps").as_deref()) {
        Some(v) if matches!(v, "30" | "40" | "60" | "120" | "240") => v.to_owned(),
        _ => "0".into(),
    };
    let display = match ini_value(&picture, "display_mode").as_deref() {
        Some(v) if matches!(v, "windowed" | "borderless" | "fullscreen" | "game") => Some(v.to_owned()),
        _ => None,
    };
    let mut next = set_key(&text, "game_exe", &toml_string(&game_exe.display().to_string()));
    next = set_key(&next, "console", &toml_string(console));
    next = set_key(&next, "frame_rate", &frame);
    next = set_key(&next, "intro_video", if prefs.intro { "true" } else { "false" });
    if let Some(mb) = prefs.stream_budget {
        next = set_key(&next, "stream_budget", &toml_string("custom"));
        next = set_key(&next, "stream_budget_mb", &mb.to_string());
    } else {
        next = set_key(&next, "stream_budget", &toml_string("auto"));
    }
    if let Some(mode) = display {
        next = set_key(&next, "display_mode", &toml_string(&mode));
    }
    let pipeline = match prefs.fix_pipeline_ms.as_str() {
        "8" | "4" => Some(prefs.fix_pipeline_ms.as_str()),
        _ => None,
    };
    let cores = match prefs.fix_cores.as_str() {
        "free" | "ccd" => Some(prefs.fix_cores.as_str()),
        _ => None,
    };
    next = set_section_key(&next, "fixes", "pipeline_wait", pipeline);
    next = set_section_key(&next, "fixes", "cores", cores);
    next = set_section_key(&next, "fixes", "fg_hudless", prefs.fix_fg_hudless.then_some("0"));
    next = set_section_key(&next, "fixes", "dred", prefs.fix_dred.then_some("1"));
    let tmp = path.with_extension("toml.new");
    std::fs::write(&tmp, next).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &path).map_err(|e| e.to_string())
}

fn ini_value(text: &str, key: &str) -> Option<String> {
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') || line.starts_with('[') {
            continue;
        }
        let (k, v) = line.split_once('=')?;
        if k.trim().eq_ignore_ascii_case(key) {
            let v = v.trim().trim_matches('"').trim();
            if !v.is_empty() && !v.eq_ignore_ascii_case("default") {
                return Some(v.to_owned());
            }
        }
    }
    None
}

fn toml_string(value: &str) -> String {
    let mut out = String::from("\"");
    for c in value.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            _ => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Replaces a top-level `key = ...` line, or inserts it before the first table.
fn set_key(text: &str, key: &str, value: &str) -> String {
    let new = format!("{key} = {value}");
    let mut lines: Vec<String> = Vec::new();
    let mut replaced = false;
    let mut inserted = false;
    for line in text.lines() {
        let t = line.trim();
        if !replaced && (t.starts_with(&format!("{key} =")) || t.starts_with(&format!("{key}="))) && !t.starts_with('[') {
            lines.push(new.clone());
            replaced = true;
            continue;
        }
        if !replaced && !inserted && t.starts_with('[') {
            lines.push(new.clone());
            inserted = true;
        }
        lines.push(line.to_owned());
    }
    if !replaced && !inserted {
        lines.push(new);
    }
    let mut out = lines.join("\n");
    if !out.ends_with('\n') {
        out.push('\n');
    }
    out
}

/// Sets or removes one key inside `[section]`. A missing value deletes the key.
fn set_section_key(text: &str, section: &str, key: &str, value: Option<&str>) -> String {
    let header = format!("[{section}]");
    let mut lines: Vec<String> = text.lines().map(|l| l.to_owned()).collect();
    let start = lines.iter().position(|l| l.trim() == header);
    let Some(start) = start else {
        if let Some(value) = value {
            if !lines.is_empty() && !lines.last().is_some_and(|l| l.is_empty()) {
                lines.push(String::new());
            }
            lines.push(header);
            lines.push(format!("{key} = {}", toml_string(value)));
        }
        let mut out = lines.join("\n");
        if !out.ends_with('\n') {
            out.push('\n');
        }
        return out;
    };
    let end = lines.iter().skip(start + 1).position(|l| l.trim().starts_with('[')).map(|n| start + 1 + n).unwrap_or(lines.len());
    let at = lines[start + 1..end].iter().position(|l| {
        let t = l.trim();
        t.starts_with(&format!("{key} =")) || t.starts_with(&format!("{key}="))
    });
    match (at, value) {
        (Some(i), Some(value)) => lines[start + 1 + i] = format!("{key} = {}", toml_string(value)),
        (Some(i), None) => {
            lines.remove(start + 1 + i);
        }
        (None, Some(value)) => lines.insert(end, format!("{key} = {}", toml_string(value))),
        (None, None) => {}
    }
    let mut out = lines.join("\n");
    if !out.ends_with('\n') {
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_game_path_and_console_are_written_and_other_keys_stay() {
        let src = "console = \"auto\"\nframe_rate = 60\n\n[extra_env]\n\n[fixes]\n";
        let next = set_key(src, "game_exe", &toml_string(r"D:\game\game_scarlett_master.exe"));
        let next = set_key(&next, "console", &toml_string("series-s"));
        let next = set_key(&next, "frame_rate", "0");
        assert!(next.contains("game_exe = \"D:\\\\game\\\\game_scarlett_master.exe\""));
        assert!(next.contains("console = \"series-s\""));
        assert!(next.contains("frame_rate = 0"));
        assert!(next.contains("[extra_env]"));
        assert!(next.contains("[fixes]"));
        assert!(!is_revive("victory-amd.exe"));
        assert!(is_revive(r"app\revive.exe"));
    }

    #[test]
    fn a_fix_is_added_and_cleared_without_dropping_the_table() {
        let src = "console = \"series-s\"\n\n[fixes]\ncores = \"free\"\n";
        let on = set_section_key(src, "fixes", "dred", Some("1"));
        assert!(on.contains("dred = \"1\""));
        assert!(on.contains("cores = \"free\""));
        let off = set_section_key(&on, "fixes", "cores", None);
        assert!(!off.contains("cores"));
        assert!(off.contains("[fixes]"));
        assert!(off.contains("dred = \"1\""));
    }
}
