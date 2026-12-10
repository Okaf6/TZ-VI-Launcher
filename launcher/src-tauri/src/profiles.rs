//! A named setup of this launcher: the choices that travel (accent, console, controls, and
//! each installed build's start, options and picture). The game folder and the save folder
//! stay on this PC, so a file sent to someone else does not point at them.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tauri::Manager;

use crate::install::{self, BuildPrefs};
use crate::options;
use crate::play;

const KIND: &str = "tzvi-launcher-settings";

#[derive(Serialize, Deserialize, Clone)]
pub struct Pack {
    pub kind: String,
    pub version: u32,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub saved: u64,
    #[serde(default = "series_s")]
    pub console: String,
    #[serde(default = "mnk")]
    pub controls: String,
    #[serde(default)]
    pub minimize: bool,
    #[serde(default = "violet")]
    pub accent: String,
    #[serde(default = "night")]
    pub theme: String,
    #[serde(default)]
    pub builds: Vec<BuildPack>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct BuildPack {
    /// The repository, so another launcher can match the same build.
    pub repo: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub launch: String,
    #[serde(default)]
    pub prefs: BuildPrefs,
    #[serde(default)]
    pub options: BTreeMap<String, String>,
    #[serde(default)]
    pub picture: BTreeMap<String, String>,
}

#[derive(Serialize, Clone)]
pub struct PackInfo {
    pub name: String,
    pub saved: u64,
    pub builds: usize,
}

#[derive(Serialize)]
pub struct PackApplied {
    pub status: play::Status,
    /// What was taken from the file, in one sentence.
    pub note: String,
}

fn series_s() -> String {
    "series-s".into()
}
fn mnk() -> String {
    "mnk".into()
}
fn violet() -> String {
    "violet".into()
}
fn night() -> String {
    "night".into()
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn dir() -> PathBuf {
    crate::root().join("profiles")
}

/// A name that is safe as a file name. Empty, dots and path pieces are refused.
fn file_name(name: &str) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty() || name.len() > 48 {
        return Err("give the setup a name, up to 48 characters".into());
    }
    if name == "." || name == ".." || name.chars().any(|c| !c.is_ascii_alphanumeric() && !" ._-".contains(c)) {
        return Err("a setup name uses letters, digits, spaces, . _ and -".into());
    }
    Ok(name.to_owned())
}

pub(crate) fn path_of(name: &str) -> Result<PathBuf, String> {
    Ok(dir().join(format!("{}.json", file_name(name)?)))
}

fn read_pack(path: &Path) -> Option<Pack> {
    let pack: Pack = serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
    (pack.kind == KIND && pack.version == 1).then_some(pack)
}

fn current(name: &str) -> Pack {
    let c = play::config();
    let mut builds = Vec::new();
    for inst in install::all() {
        if inst.repo.trim().is_empty() {
            continue;
        }
        let options = options::build_options(inst.id.clone()).unwrap_or_default().into_iter().map(|o| (o.key, o.value)).collect();
        let picture = match options::title_settings(inst.id.clone()) {
            Ok(v) => {
                let pending = v.pending;
                v.settings
                    .into_iter()
                    .map(|s| {
                        let value = pending.get(&s.key).cloned().unwrap_or(s.value);
                        (s.key, value)
                    })
                    .collect()
            }
            Err(_) => BTreeMap::new(),
        };
        builds.push(BuildPack {
            repo: inst.repo,
            name: inst.name,
            launch: inst.launch,
            prefs: inst.prefs,
            options,
            picture,
        });
    }
    Pack {
        kind: KIND.into(),
        version: 1,
        name: name.into(),
        saved: now(),
        console: c.console,
        controls: c.controls,
        minimize: c.minimize,
        accent: c.accent,
        theme: c.theme,
        builds,
    }
}

fn write_pack(path: &Path, pack: &Pack) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let tmp = path.with_extension("json.new");
    std::fs::write(&tmp, serde_json::to_vec_pretty(pack).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())
}

fn apply(state: &crate::AppState, pack: &Pack) -> Result<PackApplied, String> {
    if pack.kind != KIND || pack.version != 1 {
        return Err("this is not a TZ-VI Launcher settings file".into());
    }
    let mut c = play::config();
    if matches!(pack.console.as_str(), "series-s" | "series-x") {
        c.console = pack.console.clone();
    }
    if matches!(pack.controls.as_str(), "mnk" | "xbox" | "ps") {
        c.controls = pack.controls.clone();
    }
    if matches!(pack.accent.as_str(), "violet" | "pink" | "cyan" | "lime" | "amber") {
        c.accent = pack.accent.clone();
    }
    if play::known_theme(&pack.theme) {
        c.theme = pack.theme.clone();
    }
    c.minimize = pack.minimize;
    play::save_config(&c)?;

    let mut used = Vec::new();
    let mut missing = Vec::new();
    for build in pack.builds.iter().take(40) {
        let repo = build.repo.trim().to_ascii_lowercase();
        if repo.is_empty() {
            continue;
        }
        let Some(inst) = install::all().into_iter().find(|i| i.repo.eq_ignore_ascii_case(&repo)) else {
            let label = if build.name.is_empty() { build.repo.clone() } else { build.name.clone() };
            missing.push(label);
            continue;
        };
        let mut fresh = install::load(&inst.id).unwrap_or(inst);
        if matches!(build.launch.as_str(), "script" | "exe") && !(build.launch == "script" && fresh.launch_script().is_none()) {
            fresh.launch = build.launch.clone();
        }
        if build.prefs.console.is_empty() || matches!(build.prefs.console.as_str(), "series-s" | "series-x") {
            fresh.prefs = build.prefs.clone();
        }
        install::save(&fresh)?;
        let mut options_n = 0;
        for (key, value) in build.options.iter().take(80) {
            if options::set_build_option(fresh.id.clone(), key.clone(), value.clone()).is_ok() {
                options_n += 1;
            }
        }
        let picture_n = options::apply_picture(state, &fresh.id, build.picture.iter().map(|(k, v)| (k.clone(), v.clone())).collect()).unwrap_or(0);
        let label = if fresh.name.is_empty() { fresh.repo.clone() } else { fresh.name.clone() };
        used.push(format!("{label} ({picture_n} picture, {options_n} options)"));
    }

    let mut note = "Launcher choices loaded".to_owned();
    if !used.is_empty() {
        note.push_str(". Applied to ");
        note.push_str(&used.join(", "));
    }
    if !missing.is_empty() {
        note.push_str(". Not installed here: ");
        note.push_str(&missing.join(", "));
    }
    note.push('.');
    Ok(PackApplied { status: play::status_of(state), note })
}

#[tauri::command]
pub fn settings_packs() -> Vec<PackInfo> {
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir(dir()) else { return out };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().is_none_or(|e| !e.eq_ignore_ascii_case("json")) {
            continue;
        }
        let Some(name) = path.file_stem().and_then(|s| s.to_str()).map(str::to_owned) else { continue };
        if file_name(&name).is_err() {
            continue;
        }
        if let Some(pack) = read_pack(&path) {
            out.push(PackInfo { name, saved: pack.saved, builds: pack.builds.len() });
        }
    }
    out.sort_by(|a, b| b.saved.cmp(&a.saved).then_with(|| a.name.cmp(&b.name)));
    out
}

#[tauri::command]
pub fn save_settings_pack(name: String) -> Result<Vec<PackInfo>, String> {
    let name = file_name(&name)?;
    let pack = current(&name);
    write_pack(&path_of(&name)?, &pack)?;
    Ok(settings_packs())
}

#[tauri::command]
pub fn delete_settings_pack(name: String) -> Result<Vec<PackInfo>, String> {
    let path = path_of(&name)?;
    if path.is_file() {
        std::fs::remove_file(&path).map_err(|e| e.to_string())?;
    }
    Ok(settings_packs())
}

#[tauri::command]
pub fn load_settings_pack(state: tauri::State<crate::AppState>, name: String) -> Result<PackApplied, String> {
    let pack = read_pack(&path_of(&name)?).ok_or("that setup is not here")?;
    apply(&state, &pack)
}

#[tauri::command]
pub async fn export_settings_pack(name: String) -> Result<bool, String> {
    let name = {
        let t = name.trim();
        if t.is_empty() { "Setup".to_owned() } else { file_name(t)? }
    };
    let pack = current(&name);
    let picked = tauri::async_runtime::spawn_blocking(|| {
        rfd::FileDialog::new().set_title("Export these settings").add_filter("Launcher settings", &["json"]).set_file_name("tzvi-settings.json").save_file()
    })
    .await
    .map_err(|e| e.to_string())?;
    let Some(path) = picked else { return Ok(false) };
    write_pack(&path, &pack)?;
    Ok(true)
}

#[tauri::command]
pub async fn import_settings_pack(app: tauri::AppHandle) -> Result<Option<PackApplied>, String> {
    let picked = tauri::async_runtime::spawn_blocking(|| {
        rfd::FileDialog::new().set_title("Import launcher settings").add_filter("Launcher settings", &["json"]).pick_file()
    })
    .await
    .map_err(|e| e.to_string())?;
    let Some(path) = picked else { return Ok(None) };
    let pack = read_pack(&path).ok_or("this is not a TZ-VI Launcher settings file")?;
    if let Ok(name) = file_name(&pack.name) {
        let mut kept = pack.clone();
        kept.name = name.clone();
        let _ = write_pack(&path_of(&name)?, &kept);
    }
    let state = app.state::<crate::AppState>();
    apply(&state, &pack).map(Some)
}
