//! What a build wrote when it stopped: larp's `data\7952987A\crashes.log` (one entry a crash:
//! `unix time T, process P`, the reason, registers and stack) and the game's own
//! `data\7952987A\temp\*.crash.log` (running time, frame, mission). Read on this PC only; the
//! window matches them against what each code means. Nothing is sent anywhere.

use std::path::Path;

use serde::Serialize;

use crate::install::{self, build_dir};

#[derive(Serialize)]
pub struct CrashEntry {
    /// Unix seconds.
    time: u64,
    /// "larp" (the build's crashes.log) or "game" (the game's own crash report).
    source: &'static str,
    /// The first line that says what happened.
    title: String,
    /// The whole entry, as written.
    text: String,
}

const MAX_ENTRIES: usize = 30;
const MAX_TEXT: usize = 12_000;

fn clip(s: &str) -> String {
    if s.len() <= MAX_TEXT {
        return s.to_owned();
    }
    let mut end = MAX_TEXT;
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}\n…", &s[..end])
}

/// larp's entries: blocks that start with `unix time <secs>, process <pid>`.
fn larp_entries(path: &Path, out: &mut Vec<CrashEntry>) {
    let Ok(bytes) = std::fs::read(path) else { return };
    let text = String::from_utf8_lossy(&bytes);
    let mut cur: Option<(u64, Vec<&str>)> = None;
    let flush = |cur: &mut Option<(u64, Vec<&str>)>, out: &mut Vec<CrashEntry>| {
        if let Some((time, lines)) = cur.take() {
            let body = lines.join("\n").trim().to_owned();
            if body.is_empty() {
                return;
            }
            let title = lines.iter().find(|l| !l.trim().is_empty()).map(|l| l.trim().to_owned()).unwrap_or_default();
            out.push(CrashEntry { time, source: "larp", title, text: clip(&body) });
        }
    };
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("unix time ") {
            flush(&mut cur, out);
            let secs = rest.split(',').next().and_then(|n| n.trim().parse().ok()).unwrap_or(0);
            cur = Some((secs, Vec::new()));
        } else if let Some((_, lines)) = cur.as_mut() {
            lines.push(line);
        }
    }
    flush(&mut cur, out);
}

/// The game's own report: a file each, named `<exe>-YYYYMMDD-HHMMSS-<pid>.crash.log`.
fn game_entries(dir: &Path, out: &mut Vec<CrashEntry>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if !name.to_ascii_lowercase().ends_with(".crash.log") {
            continue;
        }
        let path = e.path();
        let Ok(bytes) = std::fs::read(&path) else { continue };
        let text = String::from_utf8_lossy(&bytes).into_owned();
        let time = e
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let field = |key: &str| text.lines().find_map(|l| l.trim().strip_prefix(key).map(|v| v.trim().to_owned()));
        let mut title = "The game wrote a crash report".to_owned();
        if let Some(t) = field("Game Running Time:") {
            title.push_str(&format!(" after {t}"));
        }
        if let Some(m) = field("Current Mission Name:") {
            let m = m.split_whitespace().next().unwrap_or("");
            if !m.is_empty() && m != "0x0" {
                title.push_str(&format!(", mission {m}"));
            }
        }
        out.push(CrashEntry { time, source: "game", title, text: clip(&text) });
    }
}

#[tauri::command]
pub async fn crash_report(id: String) -> Result<Vec<CrashEntry>, String> {
    if !install::valid_id(&id) {
        return Err("not a build".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let data = build_dir(&id).join("app").join("data").join("7952987A");
        let mut out = Vec::new();
        larp_entries(&data.join("crashes.log"), &mut out);
        game_entries(&data.join("temp"), &mut out);
        out.sort_by(|a, b| b.time.cmp(&a.time));
        out.truncate(MAX_ENTRIES);
        out
    })
    .await
    .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn larp_blocks_split_by_time_line() {
        let dir = std::env::temp_dir().join(format!("tzvi-crash-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("crashes.log");
        std::fs::write(&p, "unix time 100, process 1\nlarp: unhandled exception 0xc0000005 at x+0x10\n  #0 x\n\nunix time 200, process 2\nlarp: host GPU failure (0x887A0005)\n").unwrap();
        let mut out = Vec::new();
        larp_entries(&p, &mut out);
        std::fs::remove_dir_all(&dir).ok();
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].time, 100);
        assert!(out[0].title.contains("0xc0000005"));
        assert_eq!(out[1].title, "larp: host GPU failure (0x887A0005)");
    }
}
