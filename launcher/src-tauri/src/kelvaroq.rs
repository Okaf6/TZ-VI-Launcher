//! Kelvaroq's own window (`Kelvaroq.exe`, and `kelvaroq-cli` when it opens that window)
//! is never started. Play runs `native\kelvaroq-engine.exe` the way Kelvaroq's CLI does,
//! and the picture settings are the same `graphics.json` that window and F10 share.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde::Serialize;
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};

use crate::install::{self, BuildPrefs};
use crate::play::{self, TITLE_EXE};

const FORMAT: &str = "kelvaroq-graphics";

struct Spec {
    key: &'static str,
    group: &'static str,
    label: &'static str,
    kind: &'static str,
    choices: &'static [&'static str],
    default: &'static str,
}

const SPECS: &[Spec] = &[
    Spec { key: "language", group: "display", label: "Language", kind: "choice", choices: &["system", "en", "fr", "es", "de", "it", "pt-BR", "ru", "pl", "zh-CN"], default: "en" },
    Spec { key: "display.mode", group: "display", label: "Window", kind: "choice", choices: &["borderless", "fullscreen", "windowed"], default: "borderless" },
    Spec { key: "display.aspect", group: "display", label: "Aspect", kind: "choice", choices: &["screen", "wide", "pillarbox", "stretch"], default: "screen" },
    Spec { key: "display.shape", group: "display", label: "Shape", kind: "choice", choices: &["16:9", "screen", "21:9", "32:9"], default: "16:9" },
    Spec { key: "display.tearing", group: "display", label: "Tearing", kind: "switch", choices: &[], default: "true" },
    Spec { key: "display.hdr", group: "display", label: "HDR", kind: "choice", choices: &["off", "auto", "on"], default: "off" },
    Spec { key: "audio.channels", group: "display", label: "Audio channels", kind: "choice", choices: &["auto", "stereo", "5.1", "7.1"], default: "auto" },
    Spec { key: "audio.latency", group: "display", label: "Audio latency", kind: "choice", choices: &["auto", "low", "safe"], default: "auto" },
    Spec { key: "audio.volume", group: "display", label: "Volume", kind: "number", choices: &[], default: "" },
    Spec { key: "upscaler", group: "upscaling", label: "Upscaler", kind: "choice", choices: &["auto", "off", "dlss", "fsr", "xess"], default: "auto" },
    Spec { key: "dlss_mode", group: "upscaling", label: "DLSS mode", kind: "choice", choices: &["performance", "quality", "balanced", "ultra_performance", "dlaa", "custom"], default: "performance" },
    Spec { key: "render_scale", group: "upscaling", label: "Render scale", kind: "number", choices: &[], default: "75" },
    Spec { key: "sharpen", group: "upscaling", label: "Sharpen", kind: "choice", choices: &["0", "0.1", "0.2", "0.3", "0.4", "0.5", "0.6", "0.7", "0.8", "0.9", "1"], default: "0" },
    Spec { key: "dlss_sharpener", group: "upscaling", label: "DLSS sharpener", kind: "choice", choices: &["nis", "cas"], default: "nis" },
    Spec { key: "dlss_preset", group: "upscaling", label: "DLSS preset", kind: "choice", choices: &["default", "recommended", "j", "k", "l", "m"], default: "default" },
    Spec { key: "dlss_rr", group: "upscaling", label: "DLSS ray reconstruction", kind: "switch", choices: &[], default: "false" },
    Spec { key: "fsr_rr", group: "upscaling", label: "FSR ray regeneration", kind: "switch", choices: &[], default: "false" },
    Spec { key: "frame_generation", group: "frames", label: "Frame generation", kind: "choice", choices: &["off", "2x", "3x", "4x", "5x", "6x", "8x", "dynamic"], default: "off" },
    Spec { key: "frame_generator", group: "frames", label: "Frame generator", kind: "choice", choices: &["auto", "dlss", "fsr", "xess"], default: "auto" },
    Spec { key: "reflex", group: "frames", label: "Reflex", kind: "choice", choices: &["on", "off", "boost"], default: "on" },
    Spec { key: "anti_lag", group: "frames", label: "Anti-Lag", kind: "switch", choices: &[], default: "true" },
    Spec { key: "frame_rate_cap", group: "frames", label: "Frame rate cap", kind: "choice", choices: &["0", "30", "40", "60", "120"], default: "0" },
    Spec { key: "frame_rate_cap_frames", group: "frames", label: "Cap counts", kind: "choice", choices: &["displayed", "rendered"], default: "displayed" },
    Spec { key: "frame_generation_auto", group: "frames", label: "Frame generation follows the cap", kind: "switch", choices: &[], default: "false" },
    Spec { key: "vendor_latency", group: "frames", label: "Vendor latency", kind: "switch", choices: &[], default: "false" },
    Spec { key: "frame_warp", group: "frames", label: "Frame warp", kind: "switch", choices: &[], default: "false" },
    Spec { key: "ray_tracing_mode", group: "quality", label: "Ray tracing", kind: "choice", choices: &["dxr", "off", "console"], default: "dxr" },
    Spec { key: "alias_share", group: "quality", label: "Alias share", kind: "choice", choices: &["auto", "on", "off"], default: "auto" },
    Spec { key: "rt_off_light", group: "quality", label: "Light with RT off", kind: "choice", choices: &["uniform", "off"], default: "uniform" },
    Spec { key: "vignette", group: "quality", label: "Vignette", kind: "switch", choices: &[], default: "true" },
    Spec { key: "depth_of_field", group: "quality", label: "Depth of field", kind: "switch", choices: &[], default: "true" },
    Spec { key: "heat_haze", group: "quality", label: "Heat haze", kind: "switch", choices: &[], default: "true" },
    Spec { key: "draw_distance", group: "quality", label: "Draw distance", kind: "choice", choices: &["50", "60", "70", "80", "90", "100"], default: "100" },
    Spec { key: "crowd_density", group: "quality", label: "Crowd", kind: "choice", choices: &["20", "30", "40", "50", "60", "70", "80", "90", "100"], default: "100" },
    Spec { key: "traffic_density", group: "quality", label: "Traffic", kind: "choice", choices: &["20", "30", "40", "50", "60", "70", "80", "90", "100"], default: "100" },
    Spec { key: "texture_detail", group: "textures", label: "Texture detail", kind: "choice", choices: &["0", "1", "2"], default: "0" },
    Spec { key: "anisotropic_filtering", group: "textures", label: "Anisotropic filtering", kind: "choice", choices: &["auto", "2", "4", "8", "16"], default: "auto" },
    Spec { key: "texture_budget", group: "textures", label: "Texture budget", kind: "choice", choices: &["game", "reduced", "auto"], default: "game" },
    Spec { key: "vram_limit_mb", group: "memory", label: "VRAM limit (MB, 0 is automatic)", kind: "number", choices: &[], default: "0" },
    Spec { key: "cpu_placement", group: "memory", label: "CPU placement", kind: "choice", choices: &["fast", "title", "free"], default: "fast" },
    Spec { key: "efficient_cores", group: "memory", label: "Efficient cores", kind: "choice", choices: &["pipelines", "all", "off"], default: "pipelines" },
    Spec { key: "pipeline_workers", group: "memory", label: "Pipeline workers", kind: "choice", choices: &["0", "1", "2", "4"], default: "0" },
    Spec { key: "process_priority", group: "memory", label: "Process priority", kind: "choice", choices: &["normal", "above_normal"], default: "normal" },
];

#[derive(Serialize)]
pub struct Field {
    key: String,
    group: String,
    label: String,
    kind: String,
    choices: Vec<String>,
    default: String,
    value: String,
}

pub fn is_engine(path: &Path) -> bool {
    path.file_stem().is_some_and(|s| s.eq_ignore_ascii_case("kelvaroq-engine"))
}

/// The engine inside this install, relative to `app\`, when the package is Kelvaroq.
pub fn engine_rel(app: &Path) -> Option<String> {
    let rel = Path::new("native").join("kelvaroq-engine.exe");
    app.join(&rel).is_file().then(|| rel.to_string_lossy().replace('/', "\\"))
}

/// Folder Kelvaroq uses for this game: `%APPDATA%\Kelvaroq\games\<16 hex of the exe name>`.
pub fn title_key(exe_name: &str) -> String {
    let hash = Sha256::digest(exe_name.to_ascii_lowercase().as_bytes());
    hex::encode(hash)[..16].to_owned()
}

pub(crate) fn graphics_file() -> Result<PathBuf, String> {
    graphics_path(&game_exe())
}

fn graphics_path(game_exe: &Path) -> Result<PathBuf, String> {
    let name = game_exe.file_name().and_then(|s| s.to_str()).ok_or("the game path has no file name")?;
    let appdata = std::env::var_os("APPDATA").map(PathBuf::from).ok_or("APPDATA is not set")?;
    Ok(appdata.join("Kelvaroq").join("games").join(title_key(name)).join("graphics.json"))
}

fn game_exe() -> PathBuf {
    PathBuf::from(&play::config().game_dir).join(TITLE_EXE)
}

fn read_doc(path: &Path) -> Map<String, Value> {
    let text = std::fs::read_to_string(path).unwrap_or_default();
    serde_json::from_str::<Map<String, Value>>(&text).unwrap_or_default()
}

fn lookup<'a>(doc: &'a Map<String, Value>, key: &str) -> Option<&'a Value> {
    let (head, tail) = key.split_once('.').unwrap_or((key, ""));
    let value = doc.get(head)?;
    if tail.is_empty() { Some(value) } else { value.as_object()?.get(tail) }
}

fn shown(value: &Value) -> String {
    match value {
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => n.to_string(),
        Value::String(s) => s.clone(),
        _ => String::new(),
    }
}

fn write_doc(path: &Path, doc: &Map<String, Value>) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let mut out = Map::new();
    out.insert("format".into(), Value::String(FORMAT.into()));
    out.insert("version".into(), Value::from(1));
    for (k, v) in doc {
        if k != "format" && k != "version" {
            out.insert(k.clone(), v.clone());
        }
    }
    let text = serde_json::to_string_pretty(&out).map_err(|e| e.to_string())?;
    std::fs::write(path, text).map_err(|e| e.to_string())
}

fn put(doc: &mut Map<String, Value>, key: &str, value: Value) {
    let Some((head, tail)) = key.split_once('.') else {
        if value.is_null() { doc.remove(key); } else { doc.insert(key.into(), value); }
        return;
    };
    let obj = doc.entry(head).or_insert_with(|| Value::Object(Map::new()));
    let Some(obj) = obj.as_object_mut() else { return };
    if value.is_null() { obj.remove(tail); } else { obj.insert(tail.into(), value); }
}

fn encode(spec: &Spec, raw: &str) -> Result<Value, String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Ok(Value::Null);
    }
    match spec.kind {
        "switch" => match raw {
            "true" | "on" => Ok(Value::Bool(true)),
            "false" | "off" => Ok(Value::Bool(false)),
            _ => Err("that switch is on or off".into()),
        },
        "number" => {
            let n: i64 = raw.parse().map_err(|_| "that value is a whole number".to_string())?;
            let (lo, hi) = match spec.key {
                "render_scale" => (33, 100),
                "audio.volume" => (0, 100),
                "vram_limit_mb" => (0, 262_144),
                _ => (0, 10_000),
            };
            if !(lo..=hi).contains(&n) {
                return Err(format!("that value is from {lo} to {hi}"));
            }
            Ok(Value::from(n))
        }
        _ => {
            if !spec.choices.iter().any(|c| *c == raw) {
                return Err("that is not one of the values Kelvaroq lists".into());
            }
            if spec.key == "sharpen" {
                let n: f64 = raw.parse().unwrap_or(0.0);
                Ok(Value::from(n))
            } else if spec.key == "frame_rate_cap" || spec.key == "texture_detail" || spec.key == "draw_distance" || spec.key == "crowd_density" || spec.key == "traffic_density" || spec.key == "pipeline_workers" {
                Ok(Value::from(raw.parse::<i64>().unwrap_or(0)))
            } else {
                Ok(Value::String(raw.into()))
            }
        }
    }
}

fn fields_from(doc: &Map<String, Value>) -> Vec<Field> {
    SPECS.iter().map(|s| Field {
        key: s.key.into(),
        group: s.group.into(),
        label: s.label.into(),
        kind: s.kind.into(),
        choices: s.choices.iter().map(|c| (*c).to_owned()).collect(),
        default: s.default.into(),
        value: lookup(doc, s.key).map(shown).unwrap_or_default(),
    }).collect()
}

fn require_install(id: &str) -> Result<(), String> {
    let install = install::load(id).ok_or("not installed")?;
    let app = install::build_dir(id).join("app");
    if engine_rel(&app).is_none() && !install.repo.eq_ignore_ascii_case("fablinoo/kelvaroq") {
        return Err("that build is not Kelvaroq".into());
    }
    Ok(())
}

#[tauri::command]
pub async fn kelvaroq_graphics(id: String) -> Result<Vec<Field>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        require_install(&id)?;
        let path = graphics_path(&game_exe())?;
        Ok(fields_from(&read_doc(&path)))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn set_kelvaroq_graphics(id: String, key: String, value: String) -> Result<Vec<Field>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        require_install(&id)?;
        let spec = SPECS.iter().find(|s| s.key == key).ok_or("that is not a Kelvaroq setting")?;
        let encoded = encode(spec, &value)?;
        let path = graphics_path(&game_exe())?;
        let mut doc = read_doc(&path);
        put(&mut doc, spec.key, encoded);
        write_doc(&path, &doc)?;
        Ok(fields_from(&doc))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The command line Kelvaroq's own CLI uses for `play`: the engine, not the window.
pub fn launch_args(game: &Path, console: &str, prefs: &BuildPrefs) -> Vec<String> {
    let mut args = vec!["run".into(), game.display().to_string(), "--console".into(), console.into()];
    if let Some(mb) = prefs.stream_budget.filter(|n| *n > 0) {
        args.push("--stream-budget".into());
        args.push(mb.to_string());
    }
    if let Some(mb) = prefs.card_budget.filter(|n| *n > 0) {
        args.push("--card-budget".into());
        args.push(mb.to_string());
    }
    args.push("--execute".into());
    args.push("--".into());
    args.push("-skipToIIS".into());
    args
}

/// Points the engine at this game's `graphics.json`, this build's data folder, and the
/// runtime folders beside the engine. The data folder is the one the Saves page writes,
/// the same place every other build reads.
pub fn prepare(cmd: &mut Command, engine: &Path, game: &Path, console: &str, data: &Path, cache: &Path) -> Result<(), String> {
    crate::saves::keep_profile(data);
    let path = graphics_path(game)?;
    let mut doc = read_doc(&path);
    put(&mut doc, "console_request", Value::String(console.into()));
    write_doc(&path, &doc)?;
    cmd.env("KELVAROQ_GRAPHICS_FILE", &path);
    cmd.env("KELVAROQ_GAME_DIR", game.parent().unwrap_or(game));
    cmd.env("KELVAROQ_DATA_DIR", data);
    cmd.env("KELVAROQ_CACHE_DIR", cache);
    let folder = engine.parent().unwrap_or(Path::new("."));
    for (var, name) in [("KELVAROQ_DLSS_PATH", "streamline"), ("KELVAROQ_FSR_PATH", "fsr")] {
        let dir = folder.join(name);
        if dir.is_dir() {
            cmd.env(var, dir);
        }
    }
    if let Ok(text) = std::fs::read_to_string(folder.join("engine-switches.txt")) {
        for line in text.lines() {
            let line = line.trim();
            if let Some(name) = line.strip_suffix("=0") {
                if name.starts_with("KELVAROQ_") && name.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_') && std::env::var_os(name).is_none() {
                    cmd.env(name, "0");
                }
            }
        }
    }
    if crate::system::gpu_vendor() == "amd" {
        cmd.env("KELVAROQ_INDIRECT_GUARD", "0");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_game_folder_key_is_sixteen_hex_characters() {
        let key = title_key("game_scarlett_master.exe");
        assert_eq!(key, "419239bf355abb2d");
        assert!(key.chars().all(|c| c.is_ascii_hexdigit()));
        assert_eq!(key, title_key("Game_Scarlett_Master.EXE"));
    }

    #[test]
    fn play_starts_the_engine_with_the_console() {
        let prefs = BuildPrefs::default();
        let args = launch_args(Path::new(r"D:\game\game_scarlett_master.exe"), "series-s", &prefs);
        assert_eq!(args[0], "run");
        assert!(args[1].ends_with("game_scarlett_master.exe"));
        assert_eq!(&args[2..4], ["--console", "series-s"]);
        assert_eq!(&args[args.len() - 3..], ["--execute", "--", "-skipToIIS"]);
    }
}
