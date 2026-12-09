//! Game saves: the ones baked into the launcher, the player's own, and where they live.
//!
//! The game keeps its saves in `<data>\7952987A\saves\0009000000000001\<user>\`, one folder per
//! slot (`Player~<hash>`, `SARC0000~<hash>`, …), each with a `v<N>` folder holding `0` (the
//! data), `1` (the header, with the slot's title) and `manifest`. The profile itself is the
//! `storage` folder beside `saves`: without it the game treats the profile as empty and starts a
//! new story. A build's data folder is its own `app\data` (larp builds force that), unless the
//! player picks one shared save folder: then the launcher links each build's `saves` folder to it
//! (a directory junction) when Play starts.
//!
//! Using a save always copies what was there into `save-backups\` first, so nothing is lost.

use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde::Serialize;
use tauri::AppHandle;

use crate::install::{self, build_dir};
use crate::play;
use crate::{AppState, CREATE_NO_WINDOW};

/// One baked-in save: slot files (`Slot~hash/vN/0`) and the profile `storage` files beside them,
/// each an index into `BLOBS`.
pub struct Pack {
    pub id: &'static str,
    pub name: &'static str,
    pub about: &'static str,
    pub files: &'static [(&'static str, usize)],
    /// Paths under the title's `storage` folder (`settings/settings.xml`, `GA412_…`).
    pub storage: &'static [(&'static str, usize)],
}

mod baked {
    use super::Pack;
    include!(concat!(env!("OUT_DIR"), "/saves_pack.rs"));
}

const TITLE: &str = "7952987A";
const DEVICE: &str = "0009000000000001";
const USER: &str = "00000000-0000-0000-0000-00007952987a";

#[derive(Serialize, Clone)]
pub struct Slot {
    /// "Player", "SARC0003", …
    name: String,
    /// The title the game shows for it ("Gone Fishing"), from its header.
    title: String,
}

#[derive(Serialize)]
pub struct SaveInfo {
    id: String,
    name: String,
    about: String,
    /// "full": a whole save (replaces every slot); "slots": only adds or replaces its slots.
    kind: &'static str,
    slots: Vec<Slot>,
    size: u64,
    /// Seconds since 1970, for backups.
    at: u64,
}

#[derive(Serialize)]
pub struct SavesView {
    builtin: Vec<SaveInfo>,
    backups: Vec<SaveInfo>,
    /// The folder saves go to for the asked build (or the custom one).
    target: String,
    /// The player's shared save folder, or "" for each build's own.
    custom: String,
    /// What is in the target now.
    current: Vec<Slot>,
}

fn slot_ok(name: &str) -> bool {
    let Some((kind, hash)) = name.split_once('~') else { return false };
    let kind_ok = kind == "Player" || kind == "SettingsProfileSettings" || (kind.len() == 8 && kind.starts_with("SARC") && kind[4..].chars().all(|c| c.is_ascii_digit()));
    kind_ok && hash.len() == 16 && hash.chars().all(|c| c.is_ascii_hexdigit())
}

/// The title in a slot header: UTF-16 from byte 0x24 to the first zero.
fn title_of(header: &[u8]) -> String {
    let words: Vec<u16> = header.get(0x24..).unwrap_or_default().chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&w| w != 0).take(128).collect();
    String::from_utf16_lossy(&words)
}

fn display_slot(name: &str, title: String) -> Slot {
    let kind = name.split('~').next().unwrap_or(name).to_string();
    Slot { name: kind, title }
}

/// Slot order: Player first, then SARC0000…, settings last.
fn slot_rank(s: &Slot) -> (u8, String) {
    match s.name.as_str() {
        "Player" => (0, String::new()),
        "SettingsProfileSettings" => (2, String::new()),
        n => (1, n.to_string()),
    }
}

/// The newest `vN` folder of a slot.
fn newest_version(slot: &Path) -> Option<PathBuf> {
    std::fs::read_dir(slot)
        .ok()?
        .flatten()
        .filter_map(|e| {
            let n = e.file_name().to_string_lossy().into_owned();
            n.strip_prefix('v').and_then(|v| v.parse::<u64>().ok()).map(|v| (v, e.path()))
        })
        .max_by_key(|(v, _)| *v)
        .map(|(_, p)| p)
}

/// The slots in a user folder, with their titles.
fn slots_in(user: &Path) -> Vec<Slot> {
    let mut out: Vec<Slot> = std::fs::read_dir(user)
        .map(|d| d.flatten().collect::<Vec<_>>())
        .unwrap_or_default()
        .into_iter()
        .filter(|e| slot_ok(&e.file_name().to_string_lossy()))
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let v = newest_version(&e.path())?;
            let header = std::fs::read(v.join("1")).unwrap_or_default();
            Some(display_slot(&name, title_of(&header)))
        })
        .collect();
    out.sort_by_key(slot_rank);
    out
}

fn dir_size(p: &Path) -> u64 {
    std::fs::read_dir(p)
        .map(|d| d.flatten().map(|e| if e.path().is_dir() { dir_size(&e.path()) } else { e.metadata().map(|m| m.len()).unwrap_or(0) }).sum())
        .unwrap_or(0)
}

fn pack_info(p: &Pack) -> SaveInfo {
    let mut slots: Vec<Slot> = Vec::new();
    let mut size = 0u64;
    let mut full = false;
    for (rel, blob) in p.files.iter().chain(p.storage) {
        size += baked::BLOBS[*blob].len() as u64;
        let mut parts = rel.split('/');
        let (Some(slot), Some(_), Some(file)) = (parts.next(), parts.next(), parts.next()) else { continue };
        if slot.starts_with("Player~") {
            full = true;
        }
        if file == "1" {
            slots.push(display_slot(slot, title_of(baked::BLOBS[*blob])));
        }
    }
    slots.sort_by_key(slot_rank);
    SaveInfo { id: p.id.into(), name: p.name.into(), about: p.about.into(), kind: if full { "full" } else { "slots" }, slots, size, at: 0 }
}

// ---------------------------------------------------------------- where saves live

/// A picked folder, read the way the player most likely meant it: the game's `saves` folder,
/// or a folder above it (`7952987A`, or the data folder holding `7952987A`).
fn normalize_custom(p: &Path) -> PathBuf {
    if p.join(TITLE).join("saves").is_dir() {
        return p.join(TITLE).join("saves");
    }
    if p.file_name().is_some_and(|n| n.eq_ignore_ascii_case(TITLE)) && p.join("saves").is_dir() {
        return p.join("saves");
    }
    p.to_path_buf()
}

/// A build's own `saves` folder (the game's, under its data folder).
fn build_saves(id: &str) -> PathBuf {
    build_dir(id).join("app").join("data").join(TITLE).join("saves")
}

fn custom() -> Option<PathBuf> {
    let c = play::config();
    (!c.save_dir.is_empty()).then(|| PathBuf::from(c.save_dir))
}

/// The `saves` folder that a save goes into: the custom one, else the build's.
fn target_saves(build: Option<&str>) -> Result<PathBuf, String> {
    if let Some(c) = custom() {
        return Ok(c);
    }
    let id = build.filter(|b| install::valid_id(b)).ok_or("Pick a build first")?;
    if install::load(id).is_none() {
        return Err("This build is not installed".into());
    }
    Ok(build_saves(id))
}

fn user_dir(saves: &Path) -> PathBuf {
    saves.join(DEVICE).join(USER)
}

/// The profile folder beside a `saves` folder. The game starts a new story when this is empty.
fn storage_dir(saves: &Path) -> PathBuf {
    saves.parent().map(|p| p.join("storage")).unwrap_or_else(|| saves.join("storage"))
}

fn backups_dir() -> PathBuf {
    crate::root().join("save-backups")
}

fn is_link(p: &Path) -> bool {
    std::fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_symlink())
}

fn copy_dir(from: &Path, to: &Path) -> Result<(), String> {
    std::fs::create_dir_all(to).map_err(|e| format!("{}: {e}", to.display()))?;
    for e in std::fs::read_dir(from).map_err(|e| format!("{}: {e}", from.display()))?.flatten() {
        let (src, dst) = (e.path(), to.join(e.file_name()));
        if src.is_dir() {
            copy_dir(&src, &dst)?;
        } else {
            std::fs::copy(&src, &dst).map_err(|e| format!("{}: {e}", dst.display()))?;
        }
    }
    Ok(())
}

fn has_slots(user: &Path) -> bool {
    std::fs::read_dir(user).is_ok_and(|d| d.flatten().any(|e| slot_ok(&e.file_name().to_string_lossy())))
}

fn has_files(dir: &Path) -> bool {
    fn walk(p: &Path) -> bool {
        std::fs::read_dir(p).is_ok_and(|d| {
            d.flatten().any(|e| {
                let path = e.path();
                path.is_file() || (path.is_dir() && walk(&path))
            })
        })
    }
    walk(dir)
}

/// Copies a user folder into `save-backups\<time>-<from>\`, if it holds any slot or profile files.
fn backup(saves: &Path, user: &Path, from: &str) -> Result<(), String> {
    let storage = storage_dir(saves);
    let keep_storage = has_files(&storage);
    if !has_slots(user) && !keep_storage {
        return Ok(());
    }
    let safe: String = from.chars().map(|c| if c.is_ascii_alphanumeric() || "-_.".contains(c) { c } else { '-' }).take(40).collect();
    let dir = backups_dir().join(format!("{}-{safe}", install::now()));
    if has_slots(user) {
        backup_into(user, &dir.join("slots"))?;
    }
    if keep_storage {
        backup_into(&storage, &dir.join("storage"))?;
    }
    let _ = std::fs::write(dir.join("from.txt"), from);
    Ok(())
}

fn backup_into(user: &Path, to: &Path) -> Result<(), String> {
    copy_dir(user, to)
}

/// Makes a build's `saves` folder match the save-folder choice: a junction to the custom
/// folder, or a plain folder again. Called before Play and after the choice changes. Nothing is
/// thrown away: a build's own saves are copied over (or backed up) first.
pub fn link_build(id: &str) -> Result<(), String> {
    let own = build_saves(id);
    match custom() {
        Some(c) => {
            if is_link(&own) {
                if std::fs::read_link(&own).ok().is_some_and(|t| same_path(&t, &c)) {
                    return Ok(());
                }
                std::fs::remove_dir(&own).map_err(|e| e.to_string())?;
            } else if own.is_dir() {
                let user = user_dir(&own);
                if has_slots(&user) {
                    if !has_slots(&user_dir(&c)) {
                        copy_dir(&user, &user_dir(&c))?;
                    }
                    backup(&own, &user, id)?;
                }
                std::fs::remove_dir_all(&own).map_err(|e| e.to_string())?;
            }
            std::fs::create_dir_all(&c).map_err(|e| format!("{}: {e}", c.display()))?;
            if let Some(parent) = own.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            junction(&own, &c)
        }
        None => {
            if is_link(&own) {
                let target = std::fs::read_link(&own).ok();
                std::fs::remove_dir(&own).map_err(|e| e.to_string())?;
                // Keep playing where the shared folder was.
                if let Some(t) = target.filter(|t| t.is_dir()) {
                    copy_dir(&t, &own)?;
                }
            }
            Ok(())
        }
    }
}

fn same_path(a: &Path, b: &Path) -> bool {
    let clean = |p: &Path| p.display().to_string().trim_start_matches(r"\\?\").trim_end_matches('\\').to_lowercase();
    clean(a) == clean(b)
}

fn junction(link: &Path, target: &Path) -> Result<(), String> {
    let out = Command::new("cmd")
        .arg("/C")
        .arg("mklink")
        .arg("/J")
        .arg(link)
        .arg(target)
        .stdin(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        Err(format!("Could not link the save folder: {}", String::from_utf8_lossy(&out.stdout).trim()))
    }
}

fn link_all() -> Result<(), String> {
    for i in install::installed() {
        link_build(&i.id)?;
    }
    Ok(())
}

// ---------------------------------------------------------------- commands

fn view(build: Option<&str>) -> SavesView {
    let builtin = baked::PACKS.iter().map(pack_info).collect();
    let mut backups: Vec<SaveInfo> = std::fs::read_dir(backups_dir())
        .map(|d| d.flatten().collect::<Vec<_>>())
        .unwrap_or_default()
        .into_iter()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let at: u64 = name.split('-').next()?.parse().ok()?;
            let from = std::fs::read_to_string(e.path().join("from.txt")).unwrap_or_default();
            let slots = slots_in(&e.path().join("slots"));
            Some(SaveInfo { id: format!("backup:{name}"), name: from, about: String::new(), kind: "full", slots, size: dir_size(&e.path()), at })
        })
        .collect();
    backups.sort_by(|a, b| b.at.cmp(&a.at));
    let target = target_saves(build).ok();
    SavesView {
        builtin,
        backups,
        current: target.as_deref().map(|t| slots_in(&user_dir(t))).unwrap_or_default(),
        target: target.map(|t| t.display().to_string()).unwrap_or_default(),
        custom: custom().map(|c| c.display().to_string()).unwrap_or_default(),
    }
}

#[tauri::command]
pub async fn saves_list(build: Option<String>) -> SavesView {
    tauri::async_runtime::spawn_blocking(move || view(build.as_deref())).await.unwrap_or(SavesView {
        builtin: Vec::new(),
        backups: Vec::new(),
        target: String::new(),
        custom: String::new(),
        current: Vec::new(),
    })
}

/// Puts a save in place: a built-in one (`id`) or a backup (`backup:<folder>`).
#[tauri::command]
pub fn save_apply(state: tauri::State<AppState>, save: String, build: Option<String>) -> Result<SavesView, String> {
    if let Some(running) = play::running_id(&state) {
        if custom().is_some() || build.as_deref() == Some(running.as_str()) {
            return Err(format!("{running} is running. Stop it first: the game would overwrite the save."));
        }
    }
    let saves = target_saves(build.as_deref())?;
    let user = user_dir(&saves);
    let from = build.clone().filter(|_| custom().is_none()).unwrap_or_else(|| "shared folder".into());

    if let Some(name) = save.strip_prefix("backup:") {
        if name.is_empty() || name.contains(['/', '\\']) || name.starts_with('.') {
            return Err("No such backup".into());
        }
        let src = backups_dir().join(name).join("slots");
        if !src.is_dir() {
            return Err("No such backup".into());
        }
        backup(&saves, &user, &from)?;
        clear_slots(&user, true)?;
        copy_dir(&src, &user)?;
        let stored = backups_dir().join(name).join("storage");
        if stored.is_dir() {
            restore_storage(&stored, &storage_dir(&saves))?;
        }
    } else {
        let pack = baked::PACKS.iter().find(|p| p.id == save).ok_or("No such save")?;
        let full = pack.files.iter().any(|(rel, _)| rel.starts_with("Player~"));
        backup(&saves, &user, &from)?;
        if full {
            // A whole save: every slot goes, but the player's own game settings stay.
            clear_slots(&user, false)?;
        } else {
            for slot in pack.files.iter().filter_map(|(rel, _)| rel.split('/').next()) {
                let _ = std::fs::remove_dir_all(user.join(slot));
            }
        }
        write_pack(pack, &user)?;
        // The slots alone are not a profile. The game starts a new story unless `storage`
        // (its settings, and the gallery files a save brought with it) is there too.
        if full {
            write_storage(pack, &saves)?;
        }
    }
    Ok(view(build.as_deref()))
}

fn write_bytes(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    std::fs::write(path, bytes).map_err(|e| format!("{}: {e}", path.display()))
}

fn write_pack(pack: &Pack, user: &Path) -> Result<(), String> {
    for (rel, blob) in pack.files {
        write_bytes(&user.join(rel.replace('/', "\\")), baked::BLOBS[*blob])?;
    }
    Ok(())
}

/// Puts a whole save's profile in `storage`. Gallery files from the previous profile go, so the
/// game does not keep another save's pictures with this one. `settings.xml` is written only when
/// the save brought one and the player does not already have one: theirs is the picture and
/// frame-rate choices, and a second launch must not reset them.
fn write_storage(pack: &Pack, saves: &Path) -> Result<(), String> {
    let storage = storage_dir(saves);
    clear_gallery(&storage)?;
    for (rel, blob) in pack.storage {
        let path = storage.join(rel.replace('/', "\\"));
        if rel.replace('\\', "/").ends_with("settings/settings.xml") && path.is_file() {
            continue;
        }
        write_bytes(&path, baked::BLOBS[*blob])?;
    }
    Ok(())
}

fn clear_gallery(storage: &Path) -> Result<(), String> {
    for e in std::fs::read_dir(storage).map(|d| d.flatten().collect::<Vec<_>>()).unwrap_or_default() {
        let name = e.file_name().to_string_lossy().into_owned();
        if name.starts_with("GA") && e.path().is_file() {
            std::fs::remove_file(e.path()).map_err(|err| err.to_string())?;
        }
    }
    Ok(())
}

fn restore_storage(from: &Path, to: &Path) -> Result<(), String> {
    clear_gallery(to)?;
    copy_dir(from, to)
}

/// Removes the slot folders in a user folder; settings too only when asked.
fn clear_slots(user: &Path, settings: bool) -> Result<(), String> {
    for e in std::fs::read_dir(user).map(|d| d.flatten().collect::<Vec<_>>()).unwrap_or_default() {
        let name = e.file_name().to_string_lossy().into_owned();
        if slot_ok(&name) && (settings || !name.starts_with("SettingsProfileSettings~")) {
            std::fs::remove_dir_all(e.path()).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

#[tauri::command]
pub async fn choose_save_dir(state: tauri::State<'_, AppState>, build: Option<String>) -> Result<SavesView, String> {
    if let Some(running) = play::running_id(&state) {
        return Err(format!("{running} is running. Stop it first."));
    }
    let picked = tauri::async_runtime::spawn_blocking(|| rfd::FileDialog::new().set_title("The folder for the game's saves").pick_folder()).await.map_err(|e| e.to_string())?;
    let Some(dir) = picked else { return Ok(view(build.as_deref())) };
    let dir = normalize_custom(&dir);
    if dir.starts_with(crate::root().join("builds")) {
        return Err("Pick a folder outside the launcher's builds: those are removed with their build.".into());
    }
    let mut c = play::config();
    c.save_dir = dir.display().to_string();
    play::save_config(&c)?;
    tauri::async_runtime::spawn_blocking(link_all).await.map_err(|e| e.to_string())??;
    Ok(view(build.as_deref()))
}

#[tauri::command]
pub async fn reset_save_dir(state: tauri::State<'_, AppState>, build: Option<String>) -> Result<SavesView, String> {
    if let Some(running) = play::running_id(&state) {
        return Err(format!("{running} is running. Stop it first."));
    }
    let mut c = play::config();
    c.save_dir = String::new();
    play::save_config(&c)?;
    tauri::async_runtime::spawn_blocking(link_all).await.map_err(|e| e.to_string())??;
    Ok(view(build.as_deref()))
}

/// Opens the save folder for a build (or the shared one), or the backups (`backups`).
#[tauri::command]
pub fn open_saves(_app: AppHandle, build: Option<String>, what: Option<String>) -> Result<(), String> {
    let dir = if what.as_deref() == Some("backups") {
        backups_dir()
    } else {
        let saves = target_saves(build.as_deref())?;
        let user = user_dir(&saves);
        if user.is_dir() {
            user
        } else {
            saves
        }
    };
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Command::new("explorer").arg(dir).spawn().map(|_| ()).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_and_slots() {
        let mut h = vec![0u8; 0x24];
        h.extend("Gone Fishing".encode_utf16().flat_map(|w| w.to_le_bytes()));
        h.extend([0, 0, 0, 0]);
        assert_eq!(title_of(&h), "Gone Fishing");
        assert!(slot_ok("SARC0015~f3ad35e1a05a7da0"));
        assert!(slot_ok("Player~333dc56ddffd8ea0"));
        assert!(!slot_ok("SARC15~f3ad35e1a05a7da0"));
        assert!(!slot_ok("..~f3ad35e1a05a7da0"));
        for p in baked::PACKS {
            for (rel, b) in p.files {
                assert!(*b < baked::BLOBS.len());
                assert!(slot_ok(rel.split('/').next().unwrap()), "{rel}");
            }
            for (_, b) in p.storage {
                assert!(*b < baked::BLOBS.len());
            }
        }
        assert!(baked::PACKS.iter().any(|p| p.id == "story-100" && p.storage.iter().any(|(r, _)| r.ends_with("settings.xml"))));
        assert!(baked::PACKS.iter().any(|p| p.id == "ch1-missions" && p.storage.iter().any(|(r, _)| r.starts_with("GA"))));
    }

    #[test]
    fn write_read_and_link() {
        let tmp = std::env::temp_dir().join(format!("tzvi-saves-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let Some(pack) = baked::PACKS.iter().find(|p| p.id == "story-100") else { return };
        let user = user_dir(&tmp.join("shared"));
        write_pack(pack, &user).unwrap();
        write_storage(pack, &tmp.join("shared")).unwrap();
        assert!(storage_dir(&tmp.join("shared")).join("settings").join("settings.xml").is_file());
        let slots = slots_in(&user);
        assert!(slots.iter().any(|s| s.title == "(Autosave) The End of the Road"), "{:?}", slots.iter().map(|s| &s.title).collect::<Vec<_>>());
        // A junction to the shared folder, seen as a link, removed without touching the target.
        let link = tmp.join("build").join("saves");
        std::fs::create_dir_all(link.parent().unwrap()).unwrap();
        junction(&link, &tmp.join("shared")).unwrap();
        assert!(is_link(&link));
        assert!(same_path(&std::fs::read_link(&link).unwrap(), &tmp.join("shared")));
        assert_eq!(slots_in(&user_dir(&link)).len(), slots.len());
        std::fs::remove_dir(&link).unwrap();
        assert!(!link.exists() && user.is_dir());
        backup_into(&user, &tmp.join("bk")).unwrap();
        assert_eq!(slots_in(&tmp.join("bk")).len(), slots.len());
        std::fs::remove_dir_all(&tmp).unwrap();
    }
}
