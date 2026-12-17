//! How a build's own program wants to be started, read from its `--help`.
//!
//! Larp-family builds ship `bin\launch.ps1` and are started through that. The others name
//! their start on `--help`: a `play` command (JustCity, MiniXS, and the forks that have one)
//! or `run` (ReVIctory and the rest of that family). The flags under that command are the
//! settings the build actually accepts. Anything it does not list is not offered.

use std::io::Read;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::install::{self, Install};
use crate::play::{self, DEFAULT_ARGS};
use crate::CREATE_NO_WINDOW;

const SKIP: &[&str] = &[
    "help",
    "version",
    "set",
    "preload",
    "unimplemented",
    "strict",
    "execute",
    "series-s",
    "console",
    "no-framegen-ready",
];

#[derive(Serialize, Deserialize, Clone)]
pub struct CliFlag {
    pub flag: String,
    /// "switch", "choice" or "text".
    pub kind: String,
    #[serde(default)]
    pub choices: Vec<String>,
    #[serde(default)]
    pub default: String,
    #[serde(default)]
    pub about: String,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct LaunchForm {
    /// "play", "run", or "" when the program's help says nothing we can follow.
    pub command: String,
    /// `run` needs `--execute` or it stops before the game starts.
    #[serde(default)]
    pub execute: bool,
    /// "series-s" (`--series-s` when that console is picked), "console" (`--console`), or "".
    #[serde(default)]
    pub series: String,
    #[serde(default)]
    pub flags: Vec<CliFlag>,
}

#[derive(Serialize, Deserialize)]
struct Cache {
    exe: String,
    mtime: u64,
    /// Bumped when the help reading changes, so an old "no command" cache is read again.
    #[serde(default)]
    ver: u32,
    form: LaunchForm,
}

const FORM_VER: u32 = 2;

#[derive(Serialize, Clone)]
pub struct CliFlagView {
    pub flag: String,
    pub kind: String,
    pub choices: Vec<String>,
    pub default: String,
    pub value: String,
    pub about: String,
}

#[derive(Serialize, Clone)]
pub struct CliView {
    pub command: String,
    pub flags: Vec<CliFlagView>,
}

impl LaunchForm {
    /// The command line Play should use when the build has never been given one of its own.
    pub fn starter(&self) -> String {
        match self.command.as_str() {
            "play" if self.series == "console" => r#"play "{game_exe}" --console {console}"#.into(),
            "play" => r#"play "{game_exe}""#.into(),
            "--play" if self.series == "console" => "--play --console {console}".into(),
            "--play" => "--play".into(),
            "run" if self.series == "console" => r#"run "{game_exe}" --console {console} --execute"#.into(),
            "run" if self.execute => r#"run "{game_exe}" --execute"#.into(),
            "run" => r#"run "{game_exe}""#.into(),
            _ => String::new(),
        }
    }
}

fn mtime(path: &Path) -> u64 {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn cache_path(id: &str) -> PathBuf {
    install::build_dir(id).join("launch-form.json")
}

/// The cached form, when it still matches this program. Does not run the program.
pub fn cached(inst: &Install) -> Option<LaunchForm> {
    let exe = install::build_dir(&inst.id).join("app").join(&inst.exe);
    let cache: Cache = std::fs::read(cache_path(&inst.id)).ok().and_then(|b| serde_json::from_slice(&b).ok())?;
    (cache.ver == FORM_VER && cache.exe == inst.exe && cache.mtime == mtime(&exe)).then_some(cache.form)
}

/// Reads `--help` (once per program, then from `launch-form.json`) and, when the saved command
/// line is still the larp one, replaces it with the command this program documents.
pub fn align(inst: &mut Install) {
    if inst.has_script || inst.launch == "script" || inst.exe.is_empty() {
        return;
    }
    // Kelvaroq's engine is started with a fixed line. Its `--help` is not what Play follows,
    // and the CLI beside it opens Kelvaroq's own window.
    if Path::new(&inst.exe).file_stem().is_some_and(|s| s.eq_ignore_ascii_case("kelvaroq-engine")) {
        return;
    }
    let Some(form) = form_for(inst) else { return };
    let current = inst.args.trim();
    // Lines the launcher wrote itself. A command the player typed is left as it is.
    let automatic = current.is_empty() || current == DEFAULT_ARGS || current == "\"{game_exe}\"" || current == "{game_exe}";
    if automatic {
        // A program whose help names play or run is started that way. One that
        // prints nothing (an imported build, a silent window) is started with the
        // game path on its own, not another build's command line.
        let next = form.starter();
        let next = if next.is_empty() { "\"{game_exe}\"".to_owned() } else { next };
        if inst.args != next {
            inst.args = next;
            let _ = install::save(inst);
        }
    }
}

pub fn form_for(inst: &Install) -> Option<LaunchForm> {
    if let Some(form) = cached(inst) {
        return Some(form);
    }
    let exe = install::build_dir(&inst.id).join("app").join(&inst.exe);
    if !exe.is_file() {
        return None;
    }
    let top = help_of(&exe, &["--help"]);
    if top.is_empty() {
        // Remember the silence. A program that opens a window instead of printing help
        // would otherwise be started again every time the page asks.
        let form = LaunchForm { command: String::new(), execute: false, series: String::new(), flags: Vec::new() };
        let cache = Cache { exe: inst.exe.clone(), mtime: mtime(&exe), ver: FORM_VER, form: form.clone() };
        if let Ok(bytes) = serde_json::to_vec_pretty(&cache) {
            let _ = std::fs::write(cache_path(&inst.id), bytes);
        }
        return Some(form);
    }
    let command = preferred_command(&top);
    let sub = if command.is_empty() || command.starts_with('-') {
        top.clone()
    } else {
        help_of(&exe, &[&command, "--help"])
    };
    let form = parse_form(&command, &sub);
    let cache = Cache { exe: inst.exe.clone(), mtime: mtime(&exe), ver: FORM_VER, form: form.clone() };
    if let Ok(bytes) = serde_json::to_vec_pretty(&cache) {
        let _ = std::fs::write(cache_path(&inst.id), bytes);
    }
    Some(form)
}

fn preferred_command(help: &str) -> String {
    let commands = command_names(help);
    if commands.iter().any(|c| c == "play") {
        "play".into()
    } else if commands.iter().any(|c| c == "run") {
        "run".into()
    } else if usage_switch(help, "--play") {
        // ReVIve and the same kind of program: `--play` starts the game. The game
        // path is not an argument; the program already knows the folder.
        "--play".into()
    } else {
        String::new()
    }
}

fn usage_switch(help: &str, flag: &str) -> bool {
    help.lines().any(|line| {
        let t = line.trim();
        t.contains(flag) && !t.contains(&format!("{flag} <")) && (t.contains(".exe") || t.starts_with(flag))
    })
}

fn command_names(help: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut in_commands = false;
    for line in help.lines() {
        let t = line.trim();
        if t == "Commands:" {
            in_commands = true;
            continue;
        }
        if !in_commands {
            continue;
        }
        if t.is_empty() || t.starts_with("Options:") {
            break;
        }
        let name = t.split_whitespace().next().unwrap_or("");
        if !name.is_empty() && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') {
            out.push(name.to_owned());
        }
    }
    out
}

fn parse_form(command: &str, help: &str) -> LaunchForm {
    let flags = parse_flags(help);
    let series = if flags.iter().any(|f| f.flag == "series-s") || help.contains("--series-s") {
        "series-s".into()
    } else if help.contains("--console") {
        "console".into()
    } else {
        String::new()
    };
    LaunchForm {
        command: command.to_owned(),
        execute: help.contains("--execute"),
        series,
        flags: flags.into_iter().filter(|f| !SKIP.contains(&f.flag.as_str())).collect(),
    }
}

fn parse_flags(help: &str) -> Vec<CliFlag> {
    let mut out = Vec::new();
    let mut cur: Option<CliFlag> = None;
    for line in help.lines() {
        if let Some((name, takes, desc)) = option_line(line) {
            if let Some(done) = cur.take() {
                out.push(finish(done));
            }
            cur = Some(CliFlag {
                flag: name,
                kind: if takes { "text".into() } else { "switch".into() },
                choices: Vec::new(),
                default: if takes { String::new() } else { "off".into() },
                about: desc,
            });
        } else if let Some(flag) = cur.as_mut() {
            let extra = line.trim();
            if !extra.is_empty() && !extra.starts_with('-') {
                if !flag.about.is_empty() {
                    flag.about.push(' ');
                }
                flag.about.push_str(extra);
            }
        }
    }
    if let Some(done) = cur.take() {
        out.push(finish(done));
    }
    out
}

fn finish(mut flag: CliFlag) -> CliFlag {
    if let Some(values) = bracket(&flag.about, "possible values:") {
        flag.choices = values.split(',').map(|s| s.trim().to_owned()).filter(|s| !s.is_empty()).collect();
        if !flag.choices.is_empty() {
            flag.kind = "choice".into();
        }
    }
    if let Some(default) = bracket(&flag.about, "default:") {
        let default = default.trim();
        if !default.is_empty() && !default.contains(' ') {
            flag.default = default.to_owned();
        }
    }
    flag.about = strip_brackets(&flag.about);
    if flag.kind == "choice" && !flag.default.is_empty() && !flag.choices.contains(&flag.default) {
        flag.choices.insert(0, flag.default.clone());
    }
    flag
}

fn bracket<'a>(text: &'a str, label: &str) -> Option<&'a str> {
    let lower = text.to_ascii_lowercase();
    let at = lower.find(label)?;
    let rest = text[at + label.len()..].trim_start();
    let end = rest.find(']').unwrap_or(rest.len());
    Some(rest[..end].trim())
}

fn strip_brackets(text: &str) -> String {
    let mut out = String::new();
    let mut depth = 0;
    for c in text.chars() {
        match c {
            '[' => depth += 1,
            ']' if depth > 0 => depth -= 1,
            c if depth == 0 => out.push(c),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn option_line(line: &str) -> Option<(String, bool, String)> {
    let trimmed = line.trim_start();
    let rest = trimmed.strip_prefix("--")?;
    if rest.starts_with('-') {
        return None;
    }
    let name_len = rest.find(|c: char| !c.is_ascii_alphanumeric() && c != '-').unwrap_or(rest.len());
    if name_len == 0 {
        return None;
    }
    let name = rest[..name_len].to_owned();
    let after = rest[name_len..].trim_start();
    let takes = after.starts_with('<') || after.starts_with('[');
    let desc = after.find("  ").map(|i| after[i..].trim().to_owned()).unwrap_or_else(|| if takes { String::new() } else { after.trim().to_owned() });
    Some((name, takes, desc))
}

fn help_of(exe: &Path, args: &[&str]) -> String {
    // A build's own window (vodka-launcher.exe) stays open when asked for --help, and
    // asking again opens another. The port is what gets read.
    if crate::install::foreign_launcher(&exe.to_string_lossy()) {
        return String::new();
    }
    let mut cmd = Command::new(exe);
    cmd.args(args)
        .current_dir(exe.parent().unwrap_or(Path::new(".")))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW);
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(_) => return String::new(),
    };
    let mut stdout = child.stdout.take();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut text = String::new();
        if let Some(out) = stdout.as_mut() {
            let _ = out.read_to_string(&mut text);
        }
        let _ = tx.send(text);
    });
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if start.elapsed() > Duration::from_secs(8) => {
                crate::kill_tree(child.id());
                break;
            }
            _ => std::thread::sleep(Duration::from_millis(40)),
        }
    }
    let _ = child.wait();
    rx.recv_timeout(Duration::from_secs(1)).unwrap_or_default()
}

/// Adds the console flag this program documents, when the saved line does not already carry it.
pub fn with_console(inst: &Install, args: Vec<String>, console: &str) -> Vec<String> {
    let Some(form) = cached(inst) else { return args };
    let mut args = args;
    if form.series == "series-s" && console == "series-s" && !args.iter().any(|a| a == "--series-s") {
        args.push("--series-s".into());
    }
    if form.series == "console" && !args.iter().any(|a| a == "--console") {
        args.push("--console".into());
        args.push(console.to_owned());
    }
    if form.command == "run" && form.execute && !args.iter().any(|a| a == "--execute") {
        args.push("--execute".into());
    }
    args
}

fn token_value(args: &str, flag: &str) -> Option<String> {
    let parts = play::split_args(args);
    let needle = format!("--{flag}");
    let at = parts.iter().position(|p| p == &needle)?;
    Some(parts.get(at + 1).filter(|v| !v.starts_with("--")).cloned().unwrap_or_else(|| "on".into()))
}

pub fn view_of(inst: &Install) -> CliView {
    let Some(form) = form_for(inst) else {
        return CliView { command: String::new(), flags: Vec::new() };
    };
    let flags = form
        .flags
        .iter()
        .map(|f| {
            let value = token_value(&inst.args, &f.flag).unwrap_or_else(|| if f.kind == "switch" { "off".into() } else { f.default.clone() });
            CliFlagView {
                flag: f.flag.clone(),
                kind: f.kind.clone(),
                choices: f.choices.clone(),
                default: f.default.clone(),
                value,
                about: f.about.clone(),
            }
        })
        .collect();
    CliView { command: form.command, flags }
}

/// Rewrites one flag on the build's command line. A switch "off", or a value equal to the
/// program's own default, drops the flag so the build keeps its default.
pub fn set_flag(inst: &mut Install, flag: &str, value: &str) -> Result<(), String> {
    if !flag.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') || flag.len() > 40 {
        return Err("not a flag of this build".into());
    }
    if value.len() > 80 || value.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err("that value is not one line".into());
    }
    let form = form_for(inst).ok_or("this build's program did not say how it starts")?;
    let known = form.flags.iter().find(|f| f.flag == flag).ok_or("this build does not have that setting")?;
    if known.kind == "choice" && !value.is_empty() && value != known.default && !known.choices.iter().any(|c| c == value) {
        return Err("that is not one of the values this build lists".into());
    }
    let mut parts = play::split_args(&inst.args);
    let needle = format!("--{flag}");
    if let Some(at) = parts.iter().position(|p| p == &needle) {
        let drop_value = parts.get(at + 1).is_some_and(|v| !v.starts_with("--"));
        parts.drain(at..at + if drop_value { 2 } else { 1 });
    }
    let keep_default = value.is_empty() || value == known.default || (known.kind == "switch" && value != "on");
    if !keep_default {
        parts.push(needle);
        if known.kind != "switch" {
            parts.push(value.to_owned());
        }
    }
    let line = parts.join(" ");
    if line.len() > 2000 {
        return Err("the command line is one line of at most 2000 characters".into());
    }
    inst.args = line;
    install::save(inst)
}

#[tauri::command]
pub async fn cli_options(id: String) -> Result<CliView, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut inst = install::load(&id).ok_or("not installed")?;
        align(&mut inst);
        Ok(view_of(&inst))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn set_cli_option(id: String, flag: String, value: String) -> Result<Install, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut inst = install::load(&id).ok_or("not installed")?;
        align(&mut inst);
        set_flag(&mut inst, &flag, &value)?;
        Ok(inst)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    const JUST: &str = r#"
Commands:
  play            Play: the title with this fork's settings
  run             Prepare, map and bind a title executable

Options:
  -h, --help     Print help
"#;

    const PLAY: &str = r#"
Options:
      --series-s             The Series S profile (1280x720 inside: faster, softer)
      --res <RES>            1440: output and scene [default: 1440] [possible values: 1440, 1080to1440, 4k]
      --dlss <DLSS>          DLSS in place of the title's upscaling [default: quality] [possible values: off, quality, performance]
      --fps <FPS>            Frames a second at most [default: 1000]
      --framegen-ready       Frame generation made ready but off at the start
      --set <NAME=VALUE>     Add or override a switch
      --preload              Make every shader before the title starts
  -h, --help                 Print help
"#;

    #[test]
    fn play_is_preferred_and_its_flags_are_the_settings() {
        assert_eq!(preferred_command(JUST), "play");
        let form = parse_form("play", PLAY);
        assert_eq!(form.series, "series-s");
        let res = form.flags.iter().find(|f| f.flag == "res").unwrap();
        assert_eq!(res.kind, "choice");
        assert_eq!(res.default, "1440");
        assert_eq!(res.choices, vec!["1440", "1080to1440", "4k"]);
        assert!(form.flags.iter().any(|f| f.flag == "fps" && f.kind == "text"));
        assert!(form.flags.iter().any(|f| f.flag == "framegen-ready" && f.kind == "switch"));
        assert!(form.flags.iter().all(|f| f.flag != "set" && f.flag != "preload" && f.flag != "series-s" && f.flag != "help"));
        assert_eq!(form.starter(), r#"play "{game_exe}""#);
    }

    #[test]
    fn a_run_only_program_keeps_console_and_execute() {
        let help = "Usage: victory.exe run\nOptions:\n      --execute    Actually start\n      --console <CONSOLE>  The console model [possible values: series-x, series-s]\n";
        let form = parse_form("run", help);
        assert!(form.execute);
        assert_eq!(form.series, "console");
        assert_eq!(form.starter(), r#"run "{game_exe}" --console {console} --execute"#);
    }

    #[test]
    fn a_play_switch_does_not_take_the_game_path() {
        let help = "Usage:\n  revive.exe --play                 start the game directly\nOptions:\n  --console auto|series-x|series-s  this console\n";
        assert_eq!(preferred_command(help), "--play");
        let form = parse_form("--play", help);
        assert_eq!(form.series, "console");
        assert_eq!(form.starter(), "--play --console {console}");
    }

    #[test]
    fn kelvaroq_play_takes_the_game_and_the_console() {
        let top = "Commands:\n  play       Run the game with the native backend\n  launch     Start a game from the library\n";
        assert_eq!(preferred_command(top), "play");
        let sub = "Usage: kelvaroq-cli.exe play [OPTIONS] <IMAGE>\nOptions:\n      --console <CONSOLE>  Virtual console profile [default: series-x] [possible values: series-x, series-s]\n";
        let form = parse_form("play", sub);
        assert_eq!(form.series, "console");
        assert_eq!(form.starter(), r#"play "{game_exe}" --console {console}"#);
        assert!(crate::install::foreign_launcher("Kelvaroq.exe"));
        assert!(!crate::install::foreign_launcher("kelvaroq-cli.exe"));
        assert!(!crate::install::foreign_launcher(r"native\kelvaroq-engine.exe"));
    }
}
