//! The TZ-VI menu. It is VICE Menu (itself Kerosene, both MIT) with the name
//! drawn in the game changed to TZ-VI. The copyright notices stay in
//! `experimental/vice-menu`.
//!
//! Experimental on copies `Kerosene.asi`, the `Kerosene` folder, and ViceHook
//! into the build's `mods` folder. The plugin keeps the name `Kerosene.asi`
//! because that is the name the port loads. ViceHook.dll and the xinput loader
//! are ViceHook's own files from Kerosene's larp package (MIT). Off deletes
//! only what this wrote and puts back a menu that was already there.

use std::fs;
use std::io::Write;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::Serialize;

use crate::install::{self, Install};
use crate::CREATE_NO_WINDOW;

const ASI: &[u8] = include_bytes!("../experimental/vice-menu/build/Kerosene.asi");
const DATA: &[u8] = include_bytes!("../experimental/vice-menu/build/tzvi-menu-data.zip");
/// ViceHook, the script hook the menu runs on. From Kerosene's larp package.
const HOOK: &[u8] = include_bytes!("../experimental/vice-menu/build/ViceHook.dll");
/// Loads ViceHook.dll from the mods folder. Same package. Sits beside the program.
const LOADER: &[u8] = include_bytes!("../experimental/vice-menu/build/xinput1_4.dll");
const MARK: &str = "tzvi-menu.txt";
const LOADER_MARK: &str = "tzvi-loader.txt";

#[derive(Serialize)]
pub struct ExpStatus {
    /// The TZ-VI menu switch. This is what copies the menu in and takes it out.
    menu: bool,
    /// The aircraft height cap. Written into a running vodka or larp image when the bytes match.
    sky: bool,
    sky_note: String,
    /// ViceHook.dll is in this build's mods folder.
    hook: bool,
    /// The loader sits beside the program, so the game loads ViceHook.
    loader: bool,
    installed: bool,
    mods: String,
    note: String,
}

fn mark_path(mods: &Path) -> PathBuf {
    mods.join(MARK)
}

fn is_link(path: &Path) -> bool {
    fs::symlink_metadata(path).ok().is_some_and(|m| m.file_type().is_symlink())
}

fn mods_dir(id: &str) -> PathBuf {
    install::build_dir(id).join("app").join("mods")
}

fn asi_held(mods: &Path) -> PathBuf {
    mods.join("Kerosene.asi.tzvi-bak")
}

fn data_held(mods: &Path) -> PathBuf {
    mods.join("Kerosene.tzvi-bak")
}

fn extract_data(mods: &Path) -> Result<(), String> {
    let folder = mods.join("Kerosene");
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let zip = std::env::temp_dir().join(format!("tzvi-menu-{}.zip", std::process::id()));
    {
        let mut f = fs::File::create(&zip).map_err(|e| e.to_string())?;
        f.write_all(DATA).map_err(|e| e.to_string())?;
    }
    let tar = std::env::var_os("SystemRoot")
        .map(|r| PathBuf::from(r).join("System32").join("tar.exe"))
        .unwrap_or_else(|| PathBuf::from("tar.exe"));
    let out = Command::new(tar)
        .args(["-xf"])
        .arg(&zip)
        .arg("-C")
        .arg(&folder)
        .stdin(std::process::Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| e.to_string())?;
    let _ = fs::remove_file(&zip);
    if !out.status.success() {
        return Err("The menu's folder could not be unpacked.".into());
    }
    Ok(())
}

fn install_into(mods: &Path) -> Result<(), String> {
    if is_link(mods) {
        return Err("The mods folder is a link, so the menu was not copied.".into());
    }
    fs::create_dir_all(mods).map_err(|e| e.to_string())?;
    let asi = mods.join("Kerosene.asi");
    let data = mods.join("Kerosene");
    if !mark_path(mods).is_file() {
        let held_asi = asi_held(mods);
        if asi.is_file() && !held_asi.exists() && !is_link(&asi) {
            let _ = fs::rename(&asi, &held_asi);
        }
        let held_data = data_held(mods);
        if data.is_dir() && !held_data.exists() && !is_link(&data) {
            let _ = fs::rename(&data, &held_data);
        }
    }
    let asi_same = fs::read(&asi).ok().is_some_and(|b| b.as_slice() == ASI);
    if !asi_same {
        fs::write(&asi, ASI).map_err(|e| e.to_string())?;
    }
    if !data.is_dir() {
        extract_data(mods)?;
    }
    let mut lines = vec!["tzvi".to_string()];
    let hook = mods.join("ViceHook.dll");
    if !hook.is_file() {
        fs::write(&hook, HOOK).map_err(|e| e.to_string())?;
        lines.push("hook".into());
    } else if mark_owns_hook(mods) {
        lines.push("hook".into());
    }
    fs::write(mark_path(mods), lines.join("\n")).map_err(|e| e.to_string())?;
    Ok(())
}

fn mark_owns_hook(mods: &Path) -> bool {
    fs::read_to_string(mark_path(mods)).ok().is_some_and(|s| s.lines().any(|l| l == "hook"))
}

fn program_dir(inst: &Install) -> Option<PathBuf> {
    let rel = inst.exe.trim();
    if rel.is_empty() || rel.contains("..") || Path::new(rel).is_absolute() {
        return None;
    }
    let exe = install::build_dir(&inst.id).join("app").join(rel);
    let dir = exe.parent()?.to_path_buf();
    if is_link(&dir) || is_link(&exe) { None } else { Some(dir) }
}

fn place_loader(inst: &Install) -> bool {
    let Some(dir) = program_dir(inst) else { return false };
    let dll = dir.join("xinput1_4.dll");
    let note = mods_dir(&inst.id).join(LOADER_MARK);
    if dll.is_file() && !note.is_file() {
        return true;
    }
    if is_link(&dll) {
        return false;
    }
    if !dll.is_file() {
        if fs::write(&dll, LOADER).is_err() {
            return false;
        }
    }
    let rel = Path::new(inst.exe.trim()).parent().unwrap_or(Path::new("")).join("xinput1_4.dll");
    let _ = fs::write(&note, rel.display().to_string());
    dll.is_file()
}

fn remove_loader(id: &str) {
    let note = mods_dir(id).join(LOADER_MARK);
    let Ok(rel) = fs::read_to_string(&note) else { return };
    let root = install::build_dir(id);
    let dll = root.join(rel.trim());
    if dll.starts_with(&root) && dll.file_name().and_then(|n| n.to_str()) == Some("xinput1_4.dll") && !is_link(&dll) {
        let _ = fs::remove_file(&dll);
    }
    let _ = fs::remove_file(&note);
}

fn remove_from(mods: &Path) {
    if !mark_path(mods).is_file() {
        return;
    }
    if mark_owns_hook(mods) {
        let hook = mods.join("ViceHook.dll");
        if !is_link(&hook) {
            let _ = fs::remove_file(&hook);
        }
    }
    let _ = fs::remove_file(mods.join("Kerosene.asi"));
    let _ = fs::remove_dir_all(mods.join("Kerosene"));
    let _ = fs::remove_file(mark_path(mods));
    let held_asi = asi_held(mods);
    if held_asi.is_file() && !mods.join("Kerosene.asi").exists() {
        let _ = fs::rename(&held_asi, mods.join("Kerosene.asi"));
    }
    let held_data = data_held(mods);
    if held_data.is_dir() && !mods.join("Kerosene").exists() {
        let _ = fs::rename(&held_data, mods.join("Kerosene"));
    }
}

fn remove_old_scripts(dir: &Path, depth: u32) {
    if depth > 6 {
        return;
    }
    let Ok(rd) = fs::read_dir(dir) else { return };
    for ent in rd.flatten() {
        let path = ent.path();
        if is_link(&path) {
            continue;
        }
        let name = ent.file_name().to_string_lossy().into_owned();
        if matches!(name.as_str(), "tzvi_gps.luau" | "tzvi_trainer.luau" | "tzvi_taxi.luau" | "tzvi_hustle.luau") {
            let _ = fs::remove_file(&path);
        } else if path.is_dir() && !matches!(name.as_str(), "pipelines" | "shaders" | "cache" | "target") {
            remove_old_scripts(&path, depth + 1);
        }
    }
}

#[derive(serde::Serialize, serde::Deserialize, Default)]
struct Flags {
    #[serde(default)]
    menu: bool,
    #[serde(default)]
    sky: bool,
}

fn flags_path() -> PathBuf {
    crate::root().join("experimental.json")
}

fn flags() -> Flags {
    fs::read(flags_path()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

fn save_flags(flags: &Flags) -> Result<(), String> {
    let bytes = serde_json::to_vec_pretty(flags).map_err(|e| e.to_string())?;
    fs::write(flags_path(), bytes).map_err(|e| e.to_string())
}

pub(crate) fn sky_enabled() -> bool {
    flags().sky
}

pub(crate) fn sync_all() {
    let on = flags().menu;
    for inst in install::installed() {
        remove_old_scripts(&install::build_dir(&inst.id).join("app"), 0);
        let mods = mods_dir(&inst.id);
        if on {
            let _ = install_into(&mods);
            let _ = place_loader(&inst);
        } else {
            remove_loader(&inst.id);
            remove_from(&mods);
        }
    }
}

fn sky_note(exe: &str, live: Option<&str>) -> String {
    if let Some(live) = live {
        return live.to_string();
    }
    if !flags().sky {
        return "Off. The game keeps its own height.".into();
    }
    if !crate::simpatch::vodka_or_larp(exe) {
        return "On for vodka and larp. This build's image is not that one, so nothing is written here.".into();
    }
    "On. The higher cap is written once the 1.0.2.1 image is loaded, and only if its height values match.".into()
}

fn apply_sky(state: &crate::AppState) -> Option<String> {
    let mut guard = state.run.lock().unwrap_or_else(|e| e.into_inner());
    let run = guard.as_mut()?;
    if !crate::simpatch::vodka_or_larp(&run.exe) {
        return None;
    }
    let pid = run.child.id();
    Some(crate::sky::sync(pid, flags().sky, &mut run.sky))
}

fn status_for(inst: &Install, live: Option<&str>) -> ExpStatus {
    let mods = mods_dir(&inst.id);
    let hook = mods.join("ViceHook.dll").is_file();
    let loader = program_dir(inst).is_some_and(|dir| dir.join("xinput1_4.dll").is_file());
    let installed = mark_path(&mods).is_file();
    let saved = flags();
    let note = if !saved.menu {
        "Off. Turn it on to copy the menu into this build. Turn it off to take that copy out.".into()
    } else if installed && hook && loader {
        "On. Start the game and press F4 (F5 on Nerr, F6 on darner, F7 on VIctory).".into()
    } else if installed && hook {
        "On. The menu and ViceHook are in mods. The loader could not sit beside this build's program.".into()
    } else {
        "On, but the menu could not be copied into mods.".into()
    };
    ExpStatus {
        menu: saved.menu,
        sky: saved.sky,
        sky_note: sky_note(&inst.exe, live),
        hook,
        loader,
        installed,
        mods: mods.display().to_string(),
        note,
    }
}

#[tauri::command]
pub fn experimental_status(id: String, state: tauri::State<crate::AppState>) -> Result<ExpStatus, String> {
    let live = apply_sky(&state);
    if id.is_empty() {
        let saved = flags();
        let note = if saved.menu { "On. Install a build and it is copied into that build.".into() } else { "Off.".into() };
        let sky_note = if saved.sky {
            "On. It is written into a running vodka or larp game when the height values match.".into()
        } else {
            "Off. The game keeps its own height.".into()
        };
        return Ok(ExpStatus { menu: saved.menu, sky: saved.sky, sky_note, hook: false, loader: false, installed: false, mods: String::new(), note });
    }
    if !install::valid_id(&id) {
        return Err("unknown build".into());
    }
    let inst = install::load(&id).ok_or("this build is not installed")?;
    let live = live.filter(|_| {
        state.run.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|r| r.id == id)
    });
    Ok(status_for(&inst, live.as_deref()))
}

#[tauri::command]
pub fn experimental_set(id: String, feature: String, on: bool, state: tauri::State<crate::AppState>) -> Result<ExpStatus, String> {
    match feature.as_str() {
        "menu" => {
            let mut saved = flags();
            saved.menu = on;
            save_flags(&saved)?;
            sync_all();
        }
        "sky" => {
            let mut saved = flags();
            saved.sky = on;
            save_flags(&saved)?;
        }
        "garage" => {
            return Err("The garage layout addresses are not verified, so this stays off.".into());
        }
        "doors" => {
            return Err("The door calls are not verified, so this stays off.".into());
        }
        _ => return Err("That is not an experimental feature.".into()),
    }
    experimental_status(id, state)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn off_puts_back_the_menu_that_was_there() {
        let root = std::env::temp_dir().join(format!("tzvi-menu-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let mods = root.join("mods");
        fs::create_dir_all(&mods).unwrap();
        fs::write(mods.join("Kerosene.asi"), b"theirs").unwrap();
        fs::create_dir_all(mods.join("Kerosene")).unwrap();
        fs::write(mods.join("Kerosene").join("keep.txt"), b"theirs").unwrap();
        install_into(&mods).unwrap();
        assert_eq!(fs::read(mods.join("Kerosene.asi")).unwrap(), ASI);
        assert!(mark_path(&mods).is_file());
        remove_from(&mods);
        assert_eq!(fs::read(mods.join("Kerosene.asi")).unwrap(), b"theirs");
        assert_eq!(fs::read(mods.join("Kerosene").join("keep.txt")).unwrap(), b"theirs");
        assert!(!mark_path(&mods).is_file());
        assert!(!mods.join("ViceHook.dll").is_file());
        let _ = fs::remove_dir_all(&root);
    }
}
