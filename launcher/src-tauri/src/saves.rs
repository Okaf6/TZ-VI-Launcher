//! Game saves: the ones baked into the launcher, the player's own, and where they live.
//!
//! The game keeps its saves in `<data>\7952987A\saves\0009000000000001\<user>\`, one folder per
//! slot (`Player~<hash>`, `SARC0000~<hash>`, …), each with a `v<N>` folder holding `0` (the
//! data), `1` (the header, with the slot's title) and `manifest`. The profile itself is the
//! `storage` folder beside `saves`: without it the game treats the profile as empty and starts a
//! new story. A build's data folder sits beside its `bin\` (`app\data`, or the wrapper folder a
//! zip kept, such as `LarpNeo\data`). Unless the player picks one shared save folder: then the
//! launcher links each build's `saves` folder to it (a directory junction) when Play starts.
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
    /// When the game last wrote this slot (seconds since 1970). 0 for a built-in save.
    at: u64,
    /// Story completion stored in an ASAV header, 0–100. Absent on a header that has none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pct: Option<f32>,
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
    /// The picture the player gave a kept save, as a data: URL.
    picture: Option<String>,
}

#[derive(Serialize)]
pub struct SavesView {
    builtin: Vec<SaveInfo>,
    /// Saves the player kept from a build, listed on the Saves page.
    kept: Vec<SaveInfo>,
    backups: Vec<SaveInfo>,
    /// The folder saves go to for the asked build (or the custom one).
    target: String,
    /// The player's shared save folder, or "" for each build's own.
    custom: String,
    /// What is in the target now.
    current: Vec<Slot>,
    /// Award flags from the latest story save. Absent when that save could not be read.
    #[serde(skip_serializing_if = "Option::is_none")]
    awards: Option<crate::achievements::Awards>,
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

fn written_at(path: &Path) -> u64 {
    std::fs::metadata(path).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0)
}

/// The first `n` bytes of a file. The save body is hundreds of kilobytes;
/// the percent only needs the header.
fn read_prefix(path: &Path, n: usize) -> Vec<u8> {
    let mut file = match std::fs::File::open(path) {
        Ok(file) => file,
        Err(_) => return Vec::new(),
    };
    let mut buf = vec![0u8; n];
    let got = std::io::Read::read(&mut file, &mut buf).unwrap_or(0);
    buf.truncate(got);
    buf
}

fn story_pct(header: &[u8]) -> Option<f32> {
    if header.len() < 0x15c || &header[..4] != b"ASAV" {
        return None;
    }
    let bits = u32::from_le_bytes(header[0x158..0x15c].try_into().ok()?);
    let pct = f32::from_bits(bits);
    (pct.is_finite() && (0.0..=100.0).contains(&pct)).then_some(pct)
}

fn display_slot(name: &str, title: String, at: u64, header: &[u8]) -> Slot {
    let kind = name.split('~').next().unwrap_or(name).to_string();
    Slot { name: kind, title, at, pct: story_pct(header) }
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
            let header_path = v.join("1");
            let header = std::fs::read(&header_path).unwrap_or_default();
            // File 1 is the short title. The completion percent lives in the
            // ASAV body (file 0), at the same offset the story header uses.
            let body = read_prefix(&v.join("0"), 0x170);
            let pct_src = if body.len() >= 0x15c { &body } else { &header };
            Some(display_slot(&name, title_of(&header), written_at(&header_path), pct_src))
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
            slots.push(display_slot(slot, title_of(baked::BLOBS[*blob]), 0, baked::BLOBS[*blob]));
        }
    }
    slots.sort_by_key(slot_rank);
    SaveInfo { id: p.id.into(), name: p.name.into(), about: p.about.into(), kind: if full { "full" } else { "slots" }, slots, size, at: 0, picture: None }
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

/// A save written beside `app\` when the game reads a wrapper folder (`LarpNeo\data`). Move it
/// once, keeping a backup of whatever the game already had, so a save already chosen is the one
/// the game loads.
fn adopt_misplaced(id: &str) {
    let right = install::data_dir(id).join(TITLE);
    let wrong = build_dir(id).join("app").join("data").join(TITLE);
    if same_path(&right, &wrong) {
        return;
    }
    let from = wrong.join("saves");
    if !has_slots(&user_dir(&from)) {
        return;
    }
    let to = right.join("saves");
    if has_slots(&user_dir(&to)) {
        let _ = backup(&to, &user_dir(&to), id);
    }
    if copy_dir(&user_dir(&from), &user_dir(&to)).is_err() {
        return;
    }
    let from_storage = storage_dir(&from);
    if from_storage.is_dir() {
        let _ = copy_dir(&from_storage, &storage_dir(&to));
    }
    let _ = std::fs::remove_dir_all(&from);
    let _ = std::fs::remove_dir_all(&from_storage);
}

/// Copies a `7952987A` folder a PortWatch build already wrote (saves, the profile, and
/// `settings.ini`) into this install. Slots already here are backed up first.
pub(crate) fn absorb_title(from_title: &Path, id: &str) -> Result<(), String> {
    let dest = install::data_dir(id).join(TITLE);
    let user = user_dir(&dest.join("saves"));
    if has_slots(&user) {
        let keep = backups_dir().join(format!("{}-brought", install::now()));
        let _ = install::copy_tree(&user, &keep.join("slots"));
        let storage = dest.join("storage");
        if has_files(&storage) {
            let _ = install::copy_tree(&storage, &keep.join("storage"));
        }
    }
    let saves = from_title.join("saves");
    if saves.is_dir() {
        install::copy_tree(&saves, &dest.join("saves"))?;
    }
    let storage = from_title.join("storage");
    if storage.is_dir() {
        install::copy_tree(&storage, &dest.join("storage"))?;
    }
    let ini = from_title.join("settings.ini");
    if ini.is_file() {
        if let Some(parent) = dest.join("settings.ini").parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        std::fs::copy(&ini, dest.join("settings.ini")).map_err(|e| e.to_string())?;
    }
    if install::load(id).is_some_and(|inst| inst.id.eq_ignore_ascii_case("kelvaroq") || inst.repo.to_ascii_lowercase().contains("kelvaroq")) {
        keep_profile(&install::data_dir(id));
    }
    Ok(())
}

/// Kelvaroq reads `%LOCALAPPDATA%\kelvaroq\data` until `KELVAROQ_DATA_DIR` points at this
/// build. A save put in the build's folder is invisible there, and a folder of slots with no
/// `storage` beside it is treated as a new story. Bring the profile across once, and leave
/// slots the Saves page already wrote where they are.
pub(crate) fn keep_profile(data: &Path) {
    let title = data.join(TITLE);
    let Some(base) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) else { return };
    let theirs = base.join("kelvaroq").join("data").join(TITLE);
    if same_path(&theirs, &title) {
        return;
    }
    let user = user_dir(&title.join("saves"));
    if !has_slots(&user) {
        let their_user = user_dir(&theirs.join("saves"));
        if has_slots(&their_user) {
            let _ = copy_dir(&their_user, &user);
        }
    }
    let storage = title.join("storage");
    let from = theirs.join("storage");
    if !has_files(&storage) && has_files(&from) {
        let _ = copy_dir(&from, &storage);
    }
}

/// A build's own `saves` folder (the game's, under its data folder).
fn build_saves(id: &str) -> PathBuf {
    adopt_misplaced(id);
    let saves = install::data_dir(id).join(TITLE).join("saves");
    // Slots that sat at `saves\` or `saves\<device>\` (missing the user folder) are invisible
    // to the game. Move them into the path every PortWatch build reads.
    heal_slot_depth(&saves);
    saves
}

/// The game reads `saves\<device>\<user>\<Slot~hash>\`. An apply that wrote the slots one or
/// two folders too high left them where the game never looks. Pull them into the user folder.
fn heal_slot_depth(saves: &Path) {
    let user = user_dir(saves);
    let mut moved = false;
    // `saves\Player~…` → `saves\device\user\Player~…`
    if let Ok(rd) = std::fs::read_dir(saves) {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if !slot_ok(&name) || !e.path().is_dir() {
                continue;
            }
            let dest = user.join(&name);
            if dest.exists() {
                let _ = std::fs::remove_dir_all(&dest);
            }
            if std::fs::create_dir_all(&user).is_ok() && std::fs::rename(e.path(), &dest).is_ok() {
                moved = true;
            } else if copy_dir(&e.path(), &dest).is_ok() {
                let _ = std::fs::remove_dir_all(e.path());
                moved = true;
            }
        }
    }
    // `saves\device\Player~…` (device folder used as the user) → under the real user folder.
    let device = saves.join(DEVICE);
    if device.is_dir() {
        if let Ok(rd) = std::fs::read_dir(&device) {
            for e in rd.flatten() {
                let name = e.file_name().to_string_lossy().into_owned();
                if !slot_ok(&name) || !e.path().is_dir() {
                    continue;
                }
                let dest = user.join(&name);
                if dest.exists() {
                    let _ = std::fs::remove_dir_all(&dest);
                }
                if std::fs::create_dir_all(&user).is_ok() && std::fs::rename(e.path(), &dest).is_ok() {
                    moved = true;
                } else if copy_dir(&e.path(), &dest).is_ok() {
                    let _ = std::fs::remove_dir_all(e.path());
                    moved = true;
                }
            }
        }
    }
    let _ = moved;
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

/// Saves the player asked to keep, so they show on the Saves page and can be used again.
fn kept_dir() -> PathBuf {
    crate::root().join("kept-saves")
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

/// A folder name that stays inside its parent: no slashes, no leading dot.
fn plain_folder(name: &str) -> Result<&str, String> {
    if name.is_empty() || name.contains(['/', '\\']) || name.starts_with('.') {
        return Err("No such save".into());
    }
    Ok(name)
}

/// Backups and kept saves, newest first. `name.txt` is the name the player gave; backups use `from.txt`.
fn read_stored(root: &Path, prefix: &str) -> Vec<SaveInfo> {
    let mut out: Vec<SaveInfo> = std::fs::read_dir(root)
        .map(|d| d.flatten().collect::<Vec<_>>())
        .unwrap_or_default()
        .into_iter()
        .filter_map(|e| {
            let folder = e.file_name().to_string_lossy().into_owned();
            let at: u64 = folder.split('-').next()?.parse().ok()?;
            let named = std::fs::read_to_string(e.path().join("name.txt")).unwrap_or_default();
            let from = std::fs::read_to_string(e.path().join("from.txt")).unwrap_or_default();
            let name = if named.trim().is_empty() { from } else { named.trim().to_string() };
            let slots = slots_in(&e.path().join("slots"));
            Some(SaveInfo { id: format!("{prefix}:{folder}"), name, about: String::new(), kind: "full", slots, size: dir_size(&e.path()), at, picture: if prefix == "kept" { picture_of(&e.path()) } else { None } })
        })
        .collect();
    out.sort_by(|a, b| b.at.cmp(&a.at));
    out
}

/// The newest story slot's save body. An autosave wins over a newer manual slot.
fn story_body(user: &Path) -> Option<PathBuf> {
    let mut best: Option<(bool, u64, PathBuf)> = None;
    for e in std::fs::read_dir(user).ok()?.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if !name.starts_with("SARC") {
            continue;
        }
        let Some(v) = newest_version(&e.path()) else { continue };
        let header = std::fs::read(v.join("1")).unwrap_or_default();
        let auto = title_of(&header).to_ascii_lowercase().contains("autosave");
        let body = v.join("0");
        if !body.is_file() {
            continue;
        }
        let at = written_at(&v.join("1"));
        let rank = (auto, at);
        if best.as_ref().is_none_or(|b| rank > (b.0, b.1)) {
            best = Some((auto, at, body));
        }
    }
    best.map(|(_, _, p)| p)
}

fn view(build: Option<&str>) -> SavesView {
    let builtin = baked::PACKS.iter().map(pack_info).collect();
    let target = target_saves(build).ok();
    let user = target.as_deref().map(user_dir);
    SavesView {
        builtin,
        kept: read_stored(&kept_dir(), "kept"),
        backups: read_stored(&backups_dir(), "backup"),
        current: user.as_deref().map(slots_in).unwrap_or_default(),
        awards: user.as_deref().and_then(story_body).and_then(|p| crate::achievements::read(&p).ok()),
        target: target.map(|t| t.display().to_string()).unwrap_or_default(),
        custom: custom().map(|c| c.display().to_string()).unwrap_or_default(),
    }
}

fn empty_view() -> SavesView {
    SavesView { builtin: Vec::new(), kept: Vec::new(), backups: Vec::new(), target: String::new(), custom: String::new(), current: Vec::new(), awards: None }
}

#[tauri::command]
pub async fn saves_list(build: Option<String>) -> SavesView {
    tauri::async_runtime::spawn_blocking(move || view(build.as_deref())).await.unwrap_or_else(|_| empty_view())
}

/// A kept save or a backup: the folder under its root, or `None` for a built-in id.
fn stored_dir(save: &str) -> Result<Option<PathBuf>, String> {
    let (folder, root) = if let Some(n) = save.strip_prefix("backup:") {
        (n, backups_dir())
    } else if let Some(n) = save.strip_prefix("kept:") {
        (n, kept_dir())
    } else {
        return Ok(None);
    };
    let dir = root.join(plain_folder(folder)?);
    if !dir.join("slots").is_dir() {
        return Err("No such save".into());
    }
    Ok(Some(dir))
}

fn stopped(state: &tauri::State<AppState>, build: Option<&str>) -> Result<(), String> {
    if let Some(running) = play::running_id(state) {
        if custom().is_some() || build == Some(running.as_str()) {
            return Err(format!("{running} is running. Stop it first: the game would overwrite the save."));
        }
    }
    Ok(())
}

/// Puts a save in place: a built-in one (`id`), one the player kept (`kept:<folder>`), or a backup (`backup:<folder>`).
#[tauri::command]
pub fn save_apply(state: tauri::State<AppState>, save: String, build: Option<String>) -> Result<SavesView, String> {
    stopped(&state, build.as_deref())?;
    let saves = target_saves(build.as_deref())?;
    heal_slot_depth(&saves);
    let user = user_dir(&saves);
    std::fs::create_dir_all(&user).map_err(|e| format!("{}: {e}", user.display()))?;
    let from = build.clone().filter(|_| custom().is_none()).unwrap_or_else(|| "shared folder".into());

    if let Some(root) = stored_dir(&save)? {
        backup(&saves, &user, &from)?;
        clear_slots(&user, true)?;
        // A kept save's `slots` is the user folder's contents (Player~, SARC~, …), never the
        // `saves` root. Copy into device\user so every PortWatch build finds them.
        copy_dir(&root.join("slots"), &user)?;
        let stored = root.join("storage");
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
    heal_slot_depth(&saves);
    if let Some(id) = build.as_deref().filter(|b| install::valid_id(b)) {
        keep_profile(&install::data_dir(id));
    }
    if !has_slots(&user) {
        return Err("The save did not land in the folder the game reads (saves\\device\\user).".into());
    }
    Ok(view(build.as_deref()))
}

fn slot_dir(user: &Path, kind: &str) -> Option<PathBuf> {
    std::fs::read_dir(user).ok()?.flatten().find_map(|e| {
        let name = e.file_name().to_string_lossy().into_owned();
        (slot_ok(&name) && name.split('~').next() == Some(kind)).then(|| e.path())
    })
}

fn is_autosave(dir: &Path) -> bool {
    newest_version(dir).and_then(|v| std::fs::read(v.join("1")).ok()).is_some_and(|h| title_of(&h).starts_with("(Autosave)"))
}

/// Copies one slot's newest version into the next version, so that folder is the one just written.
fn copy_version(from: &Path, to: &Path) -> Result<(), String> {
    std::fs::create_dir_all(to).map_err(|e| e.to_string())?;
    let mut any = false;
    for name in ["0", "1", "manifest"] {
        let src = from.join(name);
        if src.is_file() {
            std::fs::copy(&src, to.join(name)).map_err(|e| format!("{}: {e}", src.display()))?;
            any = true;
        }
    }
    if !any {
        return Err("That save has no files to put back.".into());
    }
    Ok(())
}

/// Puts one slot into the autosave, after the usual backup, so the game loads that mission next.
/// The other slots stay. The slot name is the kind (`SARC0002`), not the hashed folder.
#[tauri::command]
pub fn save_use_slot(state: tauri::State<AppState>, build: Option<String>, slot: String) -> Result<SavesView, String> {
    stopped(&state, build.as_deref())?;
    let slot = slot.trim();
    if !slot.starts_with("SARC") {
        return Err("That is not a story save.".into());
    }
    let saves = target_saves(build.as_deref())?;
    let user = user_dir(&saves);
    let chosen = slot_dir(&user, slot).ok_or("That save is no longer in the folder.")?;
    let src = newest_version(&chosen).ok_or("That save has no files to put back.")?;
    let autos = std::fs::read_dir(&user)
        .map(|d| d.flatten().collect::<Vec<_>>())
        .unwrap_or_default()
        .into_iter()
        .find(|e| slot_ok(&e.file_name().to_string_lossy()) && is_autosave(&e.path()))
        .map(|e| e.path())
        .ok_or("There is no autosave yet. Play once, and the game makes one.")?;
    if autos == chosen {
        return Err("That save is already the autosave.".into());
    }
    let from = build.clone().filter(|_| custom().is_none()).unwrap_or_else(|| "shared folder".into());
    backup(&saves, &user, &from)?;
    let next = std::fs::read_dir(&autos)
        .ok()
        .map(|d| {
            d.flatten()
                .filter_map(|e| e.file_name().to_string_lossy().strip_prefix('v').and_then(|v| v.parse::<u64>().ok()))
                .max()
                .unwrap_or(0)
        })
        .unwrap_or(0)
        + 1;
    copy_version(&src, &autos.join(format!("v{next}")))?;
    Ok(view(build.as_deref()))
}

/// Copies the save that is in the build now into the launcher, so it shows on the Saves page.
#[tauri::command]
pub fn save_keep(state: tauri::State<AppState>, name: String, build: Option<String>) -> Result<SavesView, String> {
    stopped(&state, build.as_deref())?;
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 40 {
        return Err("Give the save a name, up to 40 characters.".into());
    }
    if !name.chars().all(|c| c.is_ascii_alphanumeric() || " ._-".contains(c)) {
        return Err("A save name uses letters, digits, spaces, . _ and -.".into());
    }
    let saves = target_saves(build.as_deref())?;
    let user = user_dir(&saves);
    if !has_slots(&user) {
        return Err("There is no save to keep yet. Play first, or use one below.".into());
    }
    let slug: String = name.chars().map(|c| if c.is_ascii_alphanumeric() || "-_.".contains(c) { c } else { '-' }).take(32).collect();
    let dir = kept_dir().join(format!("{}-{slug}", install::now()));
    backup_into(&user, &dir.join("slots"))?;
    let storage = storage_dir(&saves);
    if has_files(&storage) {
        backup_into(&storage, &dir.join("storage"))?;
    }
    std::fs::write(dir.join("name.txt"), name).map_err(|e| e.to_string())?;
    Ok(view(build.as_deref()))
}

/// Removes a save the player kept. Built-in saves and backups stay.
#[tauri::command]
pub fn save_forget(save: String, build: Option<String>) -> Result<SavesView, String> {
    let Some(folder) = save.strip_prefix("kept:") else {
        return Err("No such save".into());
    };
    let dir = kept_dir().join(plain_folder(folder)?);
    if dir.is_dir() {
        std::fs::remove_dir_all(&dir).map_err(|e| e.to_string())?;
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

fn reveal_dir(dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    Command::new("explorer").arg(dir).spawn().map(|_| ()).map_err(|e| e.to_string())
}

/// Selects a file in Explorer, so a saved setup can be opened from Settings or Saves.
fn reveal_file(file: &Path) -> Result<(), String> {
    if !file.is_file() {
        return Err("No such save".into());
    }
    Command::new("explorer").arg(format!("/select,{}", file.display())).spawn().map(|_| ()).map_err(|e| e.to_string())
}

/// Opens a save folder, a kept save (`kept:<folder>`), a setup file (`setup:<name>`), or the backups (`backups`).
#[tauri::command]
pub fn open_saves(_app: AppHandle, build: Option<String>, what: Option<String>) -> Result<(), String> {
    let what = what.unwrap_or_default();
    if what == "backups" {
        return reveal_dir(&backups_dir());
    }
    if let Some(folder) = what.strip_prefix("kept:").or_else(|| what.strip_prefix("backup:")) {
        let root = if what.starts_with("backup:") { backups_dir() } else { kept_dir() };
        let dir = root.join(plain_folder(folder)?);
        if !dir.is_dir() {
            return Err("No such save".into());
        }
        return reveal_dir(&dir);
    }
    if let Some(name) = what.strip_prefix("setup:") {
        return reveal_file(&crate::profiles::path_of(name)?);
    }
    let saves = target_saves(build.as_deref())?;
    let user = user_dir(&saves);
    reveal_dir(if user.is_dir() { &user } else { &saves })
}

// ---------------------------------------------------------------- rename, export, import, pictures

fn tar_exe() -> PathBuf {
    let windows = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    windows.join("System32").join("tar.exe")
}

fn run_tar(args: &[&std::ffi::OsStr]) -> Result<(), String> {
    let out = Command::new(tar_exe())
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("tar.exe could not start: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_owned());
    }
    Ok(())
}

fn check_name(name: &str) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 40 {
        return Err("Give the save a name, up to 40 characters.".into());
    }
    if !name.chars().all(|c| c.is_ascii_alphanumeric() || " ._-()".contains(c)) {
        return Err("A save name uses letters, digits, spaces, . _ - and ( ).".into());
    }
    Ok(name.to_owned())
}

fn slug_of(name: &str) -> String {
    name.chars().map(|c| if c.is_ascii_alphanumeric() || "-_.".contains(c) { c } else { '-' }).take(32).collect()
}

/// A new kept save from a folder of slots (and the profile `storage` folder, if there is one).
fn keep_from(slots: &Path, storage: Option<&Path>, name: &str) -> Result<(), String> {
    let dir = kept_dir().join(format!("{}-{}", install::now(), slug_of(name)));
    let result = (|| {
        std::fs::create_dir_all(dir.join("slots")).map_err(|e| e.to_string())?;
        for e in std::fs::read_dir(slots).map_err(|e| e.to_string())?.flatten() {
            if slot_ok(&e.file_name().to_string_lossy()) && e.path().is_dir() {
                copy_dir(&e.path(), &dir.join("slots").join(e.file_name()))?;
            }
        }
        if let Some(s) = storage.filter(|s| has_files(s)) {
            copy_dir(s, &dir.join("storage"))?;
        }
        std::fs::write(dir.join("name.txt"), name).map_err(|e| e.to_string())
    })();
    if result.is_err() {
        let _ = std::fs::remove_dir_all(&dir);
    }
    result
}

/// Gives a kept save a new name.
#[tauri::command]
pub fn save_rename(save: String, name: String, build: Option<String>) -> Result<SavesView, String> {
    let Some(folder) = save.strip_prefix("kept:") else {
        return Err("Only saves you kept can be renamed.".into());
    };
    let name = check_name(&name)?;
    let dir = kept_dir().join(plain_folder(folder)?);
    if !dir.join("slots").is_dir() {
        return Err("No such save".into());
    }
    std::fs::write(dir.join("name.txt"), name).map_err(|e| e.to_string())?;
    Ok(view(build.as_deref()))
}

/// Writes a save to a zip the player picks: a kept save or backup (`kept:`/`backup:`), or the
/// save in the build now (`current`). The zip holds `slots\`, `storage\` and `name.txt`.
#[tauri::command]
pub async fn save_export(save: String, build: Option<String>) -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let staging = std::env::temp_dir().join(format!("tzvi-save-export-{}", install::now()));
        let (dir, name) = if save == "current" {
            let saves = target_saves(build.as_deref())?;
            let user = user_dir(&saves);
            if !has_slots(&user) {
                return Err("There is no save in this build yet.".to_owned());
            }
            copy_dir(&user, &staging.join("slots"))?;
            let storage = storage_dir(&saves);
            if has_files(&storage) {
                copy_dir(&storage, &staging.join("storage"))?;
            }
            let name = format!("{} save", build.clone().unwrap_or_else(|| "Shared".into()));
            std::fs::write(staging.join("name.txt"), &name).map_err(|e| e.to_string())?;
            (staging.clone(), name)
        } else {
            let dir = stored_dir(&save)?.ok_or("Built-in saves are part of the launcher.")?;
            let name = std::fs::read_to_string(dir.join("name.txt")).or_else(|_| std::fs::read_to_string(dir.join("from.txt"))).unwrap_or_default();
            (dir, if name.trim().is_empty() { "save".to_owned() } else { name.trim().to_owned() })
        };
        let picked = rfd::FileDialog::new().set_title("Export the save").set_file_name(format!("{}.zip", slug_of(&name))).add_filter("Zip", &["zip"]).save_file();
        let Some(mut out) = picked else {
            let _ = std::fs::remove_dir_all(&staging);
            return Ok(false);
        };
        if out.extension().is_none_or(|e| !e.eq_ignore_ascii_case("zip")) {
            out.set_extension("zip");
        }
        let _ = std::fs::remove_file(&out);
        let mut parts: Vec<std::ffi::OsString> = vec!["-a".into(), "-c".into(), "-f".into(), out.clone().into_os_string(), "-C".into(), dir.clone().into_os_string()];
        for p in ["slots", "storage", "name.txt", "picture.png", "picture.jpg"] {
            if dir.join(p).exists() {
                parts.push(p.into());
            }
        }
        let args: Vec<&std::ffi::OsStr> = parts.iter().map(|s| s.as_os_str()).collect();
        let result = run_tar(&args).map_err(|e| format!("Could not write the zip: {e}"));
        let _ = std::fs::remove_dir_all(&staging);
        result.map(|_| true)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The folder in `dir` (or below, up to six levels) that holds slot folders.
fn find_slots(dir: &Path, depth: u32) -> Option<PathBuf> {
    if has_slots(dir) {
        return Some(dir.to_path_buf());
    }
    if depth == 0 {
        return None;
    }
    std::fs::read_dir(dir).ok()?.flatten().filter(|e| e.path().is_dir()).find_map(|e| find_slots(&e.path(), depth - 1))
}

/// The profile folder that goes with a slots folder: `storage` beside it in a launcher zip, or
/// the game's `7952987A\storage` above `saves\<device>\<user>`.
fn storage_for(slots: &Path) -> Option<PathBuf> {
    let beside = slots.parent()?.join("storage");
    if beside.is_dir() && slots.file_name().is_some_and(|n| n == "slots") {
        return Some(beside);
    }
    let title = slots.parent()?.parent()?.parent()?;
    let storage = title.join("storage");
    storage.is_dir().then_some(storage)
}

fn import_folder(root: &Path, fallback: &str) -> Result<(), String> {
    let slots = find_slots(root, 6).ok_or("No game save in there: no Player~ or SARC folders were found.")?;
    let named = std::fs::read_to_string(slots.parent().map(|p| p.join("name.txt")).unwrap_or_default()).unwrap_or_default();
    let name = check_name(&named).unwrap_or_else(|_| check_name(fallback).unwrap_or_else(|_| "Imported save".into()));
    keep_from(&slots, storage_for(&slots).as_deref(), &name)?;
    let pic = slots.parent().map(|p| p.to_path_buf());
    if let (Some(p), Some(dir)) = (pic, newest_kept()) {
        for ext in ["png", "jpg"] {
            let from = p.join(format!("picture.{ext}"));
            if from.is_file() {
                let _ = std::fs::copy(&from, dir.join(format!("picture.{ext}")));
            }
        }
    }
    Ok(())
}

fn newest_kept() -> Option<PathBuf> {
    std::fs::read_dir(kept_dir()).ok()?.flatten().map(|e| e.path()).filter(|p| p.is_dir()).max_by_key(|p| p.file_name().and_then(|n| n.to_str()).and_then(|n| n.split('-').next()).and_then(|t| t.parse::<u64>().ok()).unwrap_or(0))
}

/// Imports a save zip (exported here, or the game's own `saves` folder zipped) as a kept save.
#[tauri::command]
pub async fn save_import_zip(build: Option<String>) -> Result<SavesView, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let Some(zip) = rfd::FileDialog::new().set_title("Import a save").add_filter("Zip", &["zip"]).pick_file() else {
            return Ok(view(build.as_deref()));
        };
        let tmp = std::env::temp_dir().join(format!("tzvi-save-import-{}", install::now()));
        std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
        let result = run_tar(&["-xf".as_ref(), zip.as_os_str(), "-C".as_ref(), tmp.as_os_str()]).map_err(|e| format!("Could not open the zip: {e}")).and_then(|_| {
            let stem = zip.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            import_folder(&tmp, &stem)
        });
        let _ = std::fs::remove_dir_all(&tmp);
        result.map(|_| view(build.as_deref()))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Imports a save from a folder the player picks (another launcher's or a build's `saves`).
#[tauri::command]
pub async fn save_import_dir(build: Option<String>) -> Result<SavesView, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let Some(dir) = rfd::FileDialog::new().set_title("A folder with a game save").pick_folder() else {
            return Ok(view(build.as_deref()));
        };
        let name = dir.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        import_folder(&dir, &format!("From {name}"))?;
        Ok(view(build.as_deref()))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[derive(Serialize)]
pub struct SaveSource {
    /// The user folder holding the slots.
    path: String,
    /// The program folder it was found under ("TZ-VI", "VIctory Launcher", …).
    label: String,
    slots: Vec<Slot>,
    /// Seconds since 1970 of the newest slot change.
    at: u64,
}

const SKIP: &[&str] = &["microsoft", "packages", "temp", "google", "mozilla", "nvidia", "nvidia corporation", "amd", "intel", "steam", "discord", "programs", "pip", "npm-cache", "comms", "d3dscache", "crashdumps", "connecteddevicesplatform", "tzvi-launcher", "claude", "anthropic"];

fn newest_mtime(dir: &Path, depth: u32) -> u64 {
    let Ok(rd) = std::fs::read_dir(dir) else { return 0 };
    rd.flatten()
        .map(|e| {
            let own = e.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
            if depth > 0 && e.path().is_dir() { own.max(newest_mtime(&e.path(), depth - 1)) } else { own }
        })
        .max()
        .unwrap_or(0)
}

/// Game saves other launchers and builds keep under `%LOCALAPPDATA%` and `%APPDATA%`: any
/// `7952987A\saves\<device>\<user>` with slots, up to four folders down. The launcher's own
/// builds are left out.
fn scan_sources() -> Vec<SaveSource> {
    let mut out = Vec::new();
    let mut budget = 6000u32;
    fn walk(dir: &Path, depth: u32, label: &str, budget: &mut u32, out: &mut Vec<SaveSource>) {
        if *budget == 0 {
            return;
        }
        *budget -= 1;
        let saves = dir.join(TITLE).join("saves");
        if saves.is_dir() {
            if let Ok(devices) = std::fs::read_dir(&saves) {
                for dev in devices.flatten().filter(|e| e.path().is_dir()) {
                    for user in std::fs::read_dir(dev.path()).map(|d| d.flatten().collect::<Vec<_>>()).unwrap_or_default() {
                        let p = user.path();
                        if has_slots(&p) {
                            out.push(SaveSource { path: p.display().to_string(), label: label.to_owned(), slots: slots_in(&p), at: newest_mtime(&p, 3) });
                        }
                    }
                }
            }
            return;
        }
        if depth == 0 {
            return;
        }
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        for e in rd.flatten() {
            let Ok(t) = e.file_type() else { continue };
            if !t.is_dir() || t.is_symlink() {
                continue;
            }
            let name = e.file_name().to_string_lossy().to_ascii_lowercase();
            if name.starts_with('.') || ["node_modules", "cache", "shadercache", "target", "logs"].contains(&name.as_str()) {
                continue;
            }
            walk(&e.path(), depth - 1, label, budget, out);
        }
    }
    for var in ["LOCALAPPDATA", "APPDATA"] {
        let Some(base) = std::env::var_os(var).map(PathBuf::from) else { continue };
        let Ok(rd) = std::fs::read_dir(&base) else { continue };
        for e in rd.flatten() {
            let Ok(t) = e.file_type() else { continue };
            let name = e.file_name().to_string_lossy().into_owned();
            if !t.is_dir() || t.is_symlink() || SKIP.contains(&name.to_ascii_lowercase().as_str()) {
                continue;
            }
            walk(&e.path(), 4, &name, &mut budget, &mut out);
        }
    }
    // The same folder can be reached twice (a junction to a shared folder): keep one.
    let mut seen = std::collections::HashSet::new();
    out.retain(|s| seen.insert(s.path.to_ascii_lowercase()));
    if let Some(c) = custom() {
        let own = user_dir(&c).display().to_string().to_ascii_lowercase();
        out.retain(|s| s.path.to_ascii_lowercase() != own);
    }
    out.sort_by(|a, b| b.at.cmp(&a.at));
    out
}

#[tauri::command]
pub async fn save_sources() -> Result<Vec<SaveSource>, String> {
    tauri::async_runtime::spawn_blocking(scan_sources).await.map_err(|e| e.to_string())
}

/// Keeps a save found by `save_sources`. Only a path from that list is taken.
#[tauri::command]
pub async fn save_import_source(path: String, build: Option<String>) -> Result<SavesView, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let found = scan_sources();
        let src = found.iter().find(|s| s.path == path).ok_or("That save is no longer there.")?;
        let p = PathBuf::from(&src.path);
        let name = check_name(&format!("From {}", src.label)).unwrap_or_else(|_| "Imported save".into());
        keep_from(&p, storage_for(&p).as_deref(), &name)?;
        Ok(view(build.as_deref()))
    })
    .await
    .map_err(|e| e.to_string())?
}

const PICTURE_MAX: u64 = 8 * 1024 * 1024;

/// A kept save's picture as a `data:` URL.
fn picture_of(dir: &Path) -> Option<String> {
    for (ext, mime) in [("png", "image/png"), ("jpg", "image/jpeg")] {
        let p = dir.join(format!("picture.{ext}"));
        if let Ok(bytes) = std::fs::read(&p) {
            return Some(format!("data:{mime};base64,{}", crate::images::base64(&bytes)));
        }
    }
    None
}

/// Picks a picture for a kept save (PNG or JPEG, up to 8 MB), or removes it (`clear`).
#[tauri::command]
pub async fn save_picture(save: String, clear: Option<bool>, build: Option<String>) -> Result<SavesView, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let Some(folder) = save.strip_prefix("kept:") else {
            return Err("Only saves you kept can have a picture.".to_owned());
        };
        let dir = kept_dir().join(plain_folder(folder)?);
        if !dir.join("slots").is_dir() {
            return Err("No such save".into());
        }
        if clear.unwrap_or(false) {
            for ext in ["png", "jpg"] {
                let _ = std::fs::remove_file(dir.join(format!("picture.{ext}")));
            }
            return Ok(view(build.as_deref()));
        }
        let Some(file) = rfd::FileDialog::new().set_title("A picture for this save").add_filter("Pictures", &["png", "jpg", "jpeg"]).pick_file() else {
            return Ok(view(build.as_deref()));
        };
        let size = std::fs::metadata(&file).map(|m| m.len()).map_err(|e| e.to_string())?;
        if size > PICTURE_MAX {
            return Err("Pick a picture under 8 MB.".into());
        }
        let bytes = std::fs::read(&file).map_err(|e| e.to_string())?;
        let ext = if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
            "png"
        } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
            "jpg"
        } else {
            return Err("That is not a PNG or JPEG picture.".into());
        };
        for old in ["png", "jpg"] {
            let _ = std::fs::remove_file(dir.join(format!("picture.{old}")));
        }
        std::fs::write(dir.join(format!("picture.{ext}")), bytes).map_err(|e| e.to_string())?;
        Ok(view(build.as_deref()))
    })
    .await
    .map_err(|e| e.to_string())?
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
