//! Mods. The catalog is fixed here, so the window can only ask for mods the launcher knows,
//! from their own release pages. Each is installed the way its README says:
//!
//! - Menyoo DX12 (joeplenty/menyoo-dx12): `dxgi.dll` and `menyooStuff\` beside the build's
//!   program (`bin\` in larp builds). A `dxgi.dll` already there is kept as `dxgi_chain.dll`,
//!   which Menyoo loads after itself, and put back on uninstall.
//! - Kerosene (ACDevkit/Kerosene): its `-larp.zip` holds `bin\` (a small `xinput1_4.dll`
//!   loader) and `mods\` (`ViceHook.dll`, `Kerosene.asi`, `Kerosene\`), copied into the build.
//! - Script Hook VI (Geckomacabre/Script-Hook-VI): `ScriptHookVI.dll` into the build's
//!   `data\shvi\`, its plugins in `scripts\` (on) and `scripts-off\` (off). Needs a larp build
//!   with the Script Hook VI host and a `natives.txt` made from your own game.
//! - ViceX (Draco/ViceX-Larp on git.gtahub.st): one program that finds the running game and
//!   loads itself into it. Kept once for all builds; checked against the release's
//!   `SHA256SUMS.txt`, and started with a build when that build says so.
//!
//! Files a mod adds are recorded in the build's `install.json`, so uninstalling removes those
//! and nothing else.

use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};

use tauri::AppHandle;

use crate::install::{self, build_dir, Jobs, Reporter};
use crate::net::{self, Release};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Host {
    GitHub,
    GtaHub,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// Beside the build's program (Menyoo).
    Beside,
    /// The zip's `bin\` and `mods\` into the build (Kerosene).
    Tree,
    /// Into `data\shvi\` (Script Hook VI).
    Shvi,
    /// A program of its own, kept once for all builds (ViceX).
    Tool,
}

struct ModDef {
    id: &'static str,
    name: &'static str,
    author: &'static str,
    about: &'static str,
    host: Host,
    repo: &'static str,
    kind: Kind,
    /// The release file to take.
    asset: fn(&str) -> bool,
    /// Where the menu opens.
    keys: &'static str,
}

const CATALOG: &[ModDef] = &[
    ModDef {
        id: "menyoo",
        name: "Menyoo DX12",
        author: "joeplenty",
        about: "Mod menu and trainer drawn over the game: spooner, vehicles, wardrobe, weather, co-op.",
        host: Host::GitHub,
        repo: "joeplenty/menyoo-dx12",
        kind: Kind::Beside,
        asset: |n| n.starts_with("menyoo-dx12-") && n.ends_with("-windows-x64.zip"),
        keys: "F7, or RB + D-pad left",
    },
    ModDef {
        id: "kerosene",
        name: "Kerosene",
        author: "ACDevkit",
        about: "Mod menu on the ViceHook script hook. The larp package: works on larp, larp-amd and their forks.",
        host: Host::GitHub,
        repo: "ACDevkit/Kerosene",
        kind: Kind::Tree,
        asset: |n| n.starts_with("kerosene-") && n.ends_with("-larp.zip"),
        keys: "F5 under larp",
    },
    ModDef {
        id: "shvi",
        name: "Script Hook VI",
        author: "Geckomacabre",
        about: "Plugin scripts (*.asi) in the manner of Script Hook V. Needs a larp build with its host and a natives.txt made from your own game.",
        host: Host::GitHub,
        repo: "Geckomacabre/Script-Hook-VI",
        kind: Kind::Shvi,
        asset: |n| n == "scripthookvi.dll" || (n.contains("scripthookvi") && n.ends_with(".zip")),
        keys: "Each plugin has its own",
    },
    ModDef {
        id: "vicex",
        name: "ViceX",
        author: "Draco",
        about: "Trainer that loads itself into the running game, drawn in its own window over it. For darner and larp.",
        host: Host::GtaHub,
        repo: "Draco/ViceX-Larp",
        kind: Kind::Tool,
        asset: |n| n.starts_with("vicex-") && n.ends_with(".exe"),
        keys: "See ViceX's page",
    },
];

fn def(id: &str) -> Result<&'static ModDef, String> {
    CATALOG.iter().find(|m| m.id == id).ok_or_else(|| "not a mod the launcher knows".into())
}

fn page(m: &ModDef) -> String {
    match m.host {
        Host::GitHub => format!("https://github.com/{}", m.repo),
        Host::GtaHub => format!("{}/{}", net::GTAHUB, m.repo),
    }
}

fn releases(m: &ModDef, force: bool) -> (Vec<Release>, Option<String>) {
    let answer = match m.host {
        Host::GitHub => net::github(m.repo, force),
        Host::GtaHub => net::gtahub(m.repo, force),
    };
    let error = answer.get("error").and_then(|e| e.as_str()).map(str::to_owned);
    (net::releases_in(&answer), error)
}

/// The newest release with a file for this mod, and that file.
fn newest(m: &ModDef, force: bool) -> (Option<(Release, net::Asset)>, Option<String>) {
    let (list, error) = releases(m, force);
    let found = list.into_iter().find_map(|r| {
        let a = r.assets.iter().find(|a| (m.asset)(&a.name.to_ascii_lowercase())).cloned()?;
        Some((r, a))
    });
    (found, error)
}

/// What a mod put into a build.
#[derive(Serialize, Deserialize, Clone, Default, Debug)]
pub struct ModRecord {
    pub id: String,
    pub version: String,
    /// Paths relative to the build's `app\`.
    pub files: Vec<String>,
    /// A `dxgi.dll` that was there before and was renamed to `dxgi_chain.dll`, relative to `app\`.
    #[serde(default)]
    pub chained: Option<String>,
    pub installed: u64,
    /// The mod's name, for mods from PortWatch's list (the catalog's have their own).
    #[serde(default)]
    pub name: Option<String>,
}

// ---------------------------------------------------------------------------
// The tool kept once (ViceX)
// ---------------------------------------------------------------------------

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct ToolRecord {
    pub version: String,
    pub file: String,
    pub sha256: String,
}

fn tool_dir(id: &str) -> PathBuf {
    crate::root().join("tools").join(id)
}

pub fn tool(id: &str) -> Option<ToolRecord> {
    let text = std::fs::read(tool_dir(id).join("tool.json")).ok()?;
    serde_json::from_slice(&text).ok()
}

/// The ViceX program, if installed and still where it was put.
pub fn vicex_exe() -> Option<PathBuf> {
    let t = tool("vicex")?;
    let p = tool_dir("vicex").join(&t.file);
    p.exists().then_some(p)
}

// ---------------------------------------------------------------------------
// Catalog
// ---------------------------------------------------------------------------

#[derive(Serialize)]
pub struct ModInfo {
    id: &'static str,
    name: &'static str,
    author: &'static str,
    about: &'static str,
    kind: Kind,
    keys: &'static str,
    page: String,
    /// The newest release with a file for this mod.
    latest: Option<String>,
    published: Option<String>,
    file: Option<String>,
    size: u64,
    error: Option<String>,
    /// For ViceX: the version kept, if any.
    tool: Option<String>,
}

fn catalog(force: bool) -> Vec<ModInfo> {
    CATALOG
        .iter()
        .map(|m| {
            let (found, error) = newest(m, force);
            ModInfo {
                id: m.id,
                name: m.name,
                author: m.author,
                about: m.about,
                kind: m.kind,
                keys: m.keys,
                page: page(m),
                latest: found.as_ref().map(|(r, _)| r.tag.clone()),
                published: found.as_ref().and_then(|(r, _)| r.published.clone()),
                file: found.as_ref().map(|(_, a)| a.name.clone()),
                size: found.as_ref().map(|(_, a)| a.size).unwrap_or(0),
                error,
                tool: if m.kind == Kind::Tool { tool(m.id).map(|t| t.version) } else { None },
            }
        })
        .collect()
}

#[tauri::command]
pub async fn mod_catalog(force: Option<bool>) -> Vec<ModInfo> {
    let force = force.unwrap_or(false);
    tauri::async_runtime::spawn_blocking(move || catalog(force)).await.unwrap_or_default()
}

// ---------------------------------------------------------------------------
// Install
// ---------------------------------------------------------------------------

/// A relative path that stays inside its folder: no `..`, no root, no drive.
pub fn safe_rel(rel: &str) -> Option<PathBuf> {
    let p = Path::new(rel);
    if rel.is_empty() || p.is_absolute() || rel.contains(':') {
        return None;
    }
    p.components().all(|c| matches!(c, Component::Normal(_))).then(|| p.to_path_buf())
}

/// Copies `from` into `to`, adding each file's path (relative to `base`) to `files`.
fn copy_recorded(from: &Path, to: &Path, base: &Path, files: &mut Vec<String>) -> Result<(), String> {
    std::fs::create_dir_all(to).map_err(|e| format!("{}: {e}", to.display()))?;
    for entry in std::fs::read_dir(from).map_err(|e| e.to_string())?.flatten() {
        let target = to.join(entry.file_name());
        if entry.file_type().map_err(|e| e.to_string())?.is_dir() {
            copy_recorded(&entry.path(), &target, base, files)?;
        } else {
            std::fs::copy(entry.path(), &target).map_err(|e| format!("{}: {e}", target.display()))?;
            if let Ok(rel) = target.strip_prefix(base) {
                let rel = rel.to_string_lossy().into_owned();
                if !files.contains(&rel) {
                    files.push(rel);
                }
            }
        }
    }
    Ok(())
}

/// The first folder (depth 3) that holds `name`.
fn find_dir_with(dir: &Path, name: &str, depth: u32) -> Option<PathBuf> {
    if dir.join(name).is_file() {
        return Some(dir.to_path_buf());
    }
    if depth == 0 {
        return None;
    }
    std::fs::read_dir(dir).ok()?.flatten().filter(|e| e.path().is_dir()).find_map(|e| find_dir_with(&e.path(), name, depth - 1))
}

fn is_larp(install: &install::Install) -> bool {
    Path::new(&install.exe).file_stem().is_some_and(|s| s.to_string_lossy().to_ascii_lowercase().starts_with("larp"))
}

/// Builds that load loose `.asi` / `.dll` from `mods\` (every PortWatch VIctory/larp fork,
/// vodka, and any install that already has a mods or Script Hook folder).
fn accepts_mods(install: &install::Install) -> bool {
    if is_larp(install) {
        return true;
    }
    let stem = Path::new(&install.exe)
        .file_stem()
        .map(|s| s.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    if stem.contains("vodka")
        || stem.contains("victory")
        || stem.contains("darner")
        || stem.contains("longroad")
        || stem.contains("revictory")
        || stem.contains("justcity")
    {
        return true;
    }
    let app = build_dir(&install.id).join("app");
    let pkg = install::package_dir(install);
    app.join("mods").is_dir()
        || pkg.join("mods").is_dir()
        || app.join("data").join("shvi").exists()
        || pkg.join("data").join("shvi").exists()
}

/// Downloads a mod's file into the build's (or the tool's) download folder and checks it.
fn fetch(r: &Reporter, m: &ModDef, release: &Release, asset: &net::Asset, into: &Path) -> Result<PathBuf, String> {
    fetch_from(r, m.host, m.repo, release, asset, into)
}

/// A mod from PortWatch's list: the file has to be one its own release named.
fn fetch_listed(r: &Reporter, repo: &str, release: &Release, asset: &net::Asset, into: &Path) -> Result<PathBuf, String> {
    if !net::listed_release(repo, &asset.url, &asset.name) {
        return Err("that file is not from the mod's own releases".into());
    }
    let file = into.join(&asset.name);
    install::download(r, &asset.url, &file, asset.size, &format!("Downloading {}", asset.name))?;
    let sha = install::sha256_file(r, &file)?;
    let mut want = asset.digest.clone().unwrap_or_default().trim_start_matches("sha256:").to_ascii_lowercase();
    if want.is_empty() {
        if let Some(sum) = net::release_sum(&asset.url, &asset.name) {
            want = sum;
        }
    }
    if !want.is_empty() && want != sha {
        let _ = std::fs::remove_file(&file);
        return Err(format!("{} has sha256 {sha}, its release lists {want}. Not installed.", asset.name));
    }
    let _ = release;
    Ok(file)
}

fn fetch_from(r: &Reporter, host: Host, repo: &str, release: &Release, asset: &net::Asset, into: &Path) -> Result<PathBuf, String> {
    let prefix = match host {
        Host::GitHub => format!("https://github.com/{repo}/releases/download/"),
        Host::GtaHub => format!("{}/{repo}/releases/download/", net::GTAHUB),
    };
    if !asset.url.to_ascii_lowercase().starts_with(&prefix.to_ascii_lowercase()) || asset.name.contains(['/', '\\']) || asset.name.contains("..") {
        return Err("that file is not from the mod's own releases".into());
    }
    let file = into.join(&asset.name);
    install::download(r, &asset.url, &file, asset.size, &format!("Downloading {}", asset.name))?;
    let sha = install::sha256_file(r, &file)?;
    // GitHub lists a digest; ViceX's releases carry a SHA256SUMS.txt.
    let mut want = asset.digest.clone().unwrap_or_default().trim_start_matches("sha256:").to_ascii_lowercase();
    if want.is_empty() {
        if let Some(sums) = release.assets.iter().find(|a| a.name.eq_ignore_ascii_case("SHA256SUMS.txt")) {
            if sums.url.to_ascii_lowercase().starts_with(&prefix.to_ascii_lowercase()) {
                let text = net::text_of(&sums.url)?;
                want = text
                    .lines()
                    .find_map(|l| {
                        let mut parts = l.split_whitespace();
                        let hash = parts.next()?;
                        let name = parts.next()?.trim_start_matches('*');
                        name.eq_ignore_ascii_case(&asset.name).then(|| hash.to_ascii_lowercase())
                    })
                    .ok_or("SHA256SUMS.txt does not list this file")?;
            }
        }
    }
    if !want.is_empty() && want != sha {
        let _ = std::fs::remove_file(&file);
        return Err(format!("{} has sha256 {sha}, its release lists {want}. Not installed.", asset.name));
    }
    Ok(file)
}

fn install_into_build(r: &Reporter, m: &ModDef, build: &str, force: bool) -> Result<String, String> {
    let mut inst = install::load(build).ok_or("the build is not installed")?;
    if !accepts_mods(&inst) && m.kind != Kind::Beside {
        return Err(format!("{} needs a build with a mods folder; {} has none", m.name, inst.name));
    }
    r.send("download", "Asking for the newest release", 0, 0);
    let (found, error) = newest(m, force);
    let (release, asset) = found.ok_or_else(|| error.unwrap_or_else(|| format!("{} has no release file yet", m.name)))?;
    let dir = build_dir(build);
    let app = dir.join("app");
    let work = dir.join("mod-download");
    let file = fetch(r, m, &release, &asset, &work)?;

    // A reinstall or update replaces the old record (its files are overwritten or removed).
    let old = inst.mods.iter().position(|x| x.id == m.id).map(|i| inst.mods.remove(i));
    let mut rec = ModRecord { id: m.id.into(), version: release.tag.clone(), installed: install::now(), ..ModRecord::default() };
    rec.chained = old.as_ref().and_then(|o| o.chained.clone());

    let is_zip = asset.name.to_ascii_lowercase().ends_with(".zip");
    let staging = work.join("unpacked");
    let root = if is_zip {
        install::unpack(r, &file, &staging)?;
        install::content_root(&staging)
    } else {
        work.clone()
    };
    r.send("copy", "Putting the files in place", 0, 0);
    match m.kind {
        Kind::Beside => {
            let src = find_dir_with(&root, "dxgi.dll", 3).ok_or("the zip has no dxgi.dll")?;
            let exe_dir = app.join(&inst.exe).parent().map(Path::to_path_buf).unwrap_or_else(|| app.clone());
            let ours = old.as_ref().is_some_and(|o| o.files.iter().any(|f| f.to_ascii_lowercase().ends_with("dxgi.dll")));
            let target = exe_dir.join("dxgi.dll");
            if target.exists() && !ours {
                let chain = exe_dir.join("dxgi_chain.dll");
                if chain.exists() {
                    return Err("this build already has a dxgi.dll and a dxgi_chain.dll; move one away first".into());
                }
                std::fs::rename(&target, &chain).map_err(|e| e.to_string())?;
                rec.chained = chain.strip_prefix(&app).ok().map(|p| p.to_string_lossy().into_owned());
            }
            std::fs::copy(src.join("dxgi.dll"), &target).map_err(|e| e.to_string())?;
            rec.files.push(target.strip_prefix(&app).map_err(|e| e.to_string())?.to_string_lossy().into_owned());
            for extra in ["menyooStuff", "menyooConfig.ini"] {
                let p = src.join(extra);
                if p.is_dir() {
                    copy_recorded(&p, &exe_dir.join(extra), &app, &mut rec.files)?;
                } else if p.is_file() && !exe_dir.join(extra).exists() {
                    // The user's own config stays on update.
                    std::fs::copy(&p, exe_dir.join(extra)).map_err(|e| e.to_string())?;
                    rec.files.push(exe_dir.join(extra).strip_prefix(&app).map_err(|e| e.to_string())?.to_string_lossy().into_owned());
                }
            }
        }
        Kind::Tree => {
            let mut any = false;
            for part in ["bin", "mods"] {
                let p = root.join(part);
                if p.is_dir() {
                    copy_recorded(&p, &app.join(part), &app, &mut rec.files)?;
                    any = true;
                }
            }
            if !any {
                return Err("the zip has no bin or mods folder".into());
            }
        }
        Kind::Shvi => {
            let shvi = app.join("data").join("shvi");
            std::fs::create_dir_all(shvi.join("scripts")).map_err(|e| e.to_string())?;
            std::fs::create_dir_all(shvi.join("scripts-off")).map_err(|e| e.to_string())?;
            let src = find_dir_with(&root, "ScriptHookVI.dll", 3).ok_or("no ScriptHookVI.dll in the release")?;
            std::fs::copy(src.join("ScriptHookVI.dll"), shvi.join("ScriptHookVI.dll")).map_err(|e| e.to_string())?;
            rec.files.push(r"data\shvi\ScriptHookVI.dll".into());
        }
        Kind::Tool => unreachable!(),
    }
    let _ = std::fs::remove_dir_all(&work);
    // Files the old version had that the new one does not: removed.
    if let Some(old) = old {
        for f in old.files.iter().filter(|f| !rec.files.contains(f)) {
            if let Some(rel) = safe_rel(f) {
                let _ = std::fs::remove_file(app.join(rel));
            }
        }
    }
    let text = format!("{} {} is in {}", m.name, rec.version, inst.name);
    inst.mods.push(rec);
    install::save(&inst)?;
    Ok(text)
}

fn install_tool(r: &Reporter, m: &ModDef, force: bool) -> Result<String, String> {
    r.send("download", "Asking for the newest release", 0, 0);
    let (found, error) = newest(m, force);
    let (release, asset) = found.ok_or_else(|| error.unwrap_or_else(|| format!("{} has no release file yet", m.name)))?;
    let dir = tool_dir(m.id);
    let work = dir.join("download");
    let file = fetch(r, m, &release, &asset, &work)?;
    let sha = install::sha256_file(r, &file)?;
    let old = tool(m.id);
    std::fs::rename(&file, dir.join(&asset.name)).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_dir_all(&work);
    if let Some(old) = old.filter(|o| o.file != asset.name) {
        let _ = std::fs::remove_file(dir.join(old.file));
    }
    let rec = ToolRecord { version: release.tag.clone(), file: asset.name.clone(), sha256: sha };
    std::fs::write(dir.join("tool.json"), serde_json::to_vec_pretty(&rec).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    Ok(format!("{} {} is ready. Turn it on in a build's settings to start it with that build.", m.name, rec.version))
}

pub fn job_id(mod_id: &str, build: &str) -> String {
    if build.is_empty() {
        format!("mod-{mod_id}")
    } else {
        format!("mod-{mod_id}-{build}")
    }
}

#[tauri::command]
pub fn mod_install(app: AppHandle, jobs: tauri::State<Jobs>, mod_id: String, build: String) -> Result<String, String> {
    if let Some(pw_id) = mod_id.strip_prefix(LISTED) {
        let listed = listed_mod(pw_id)?;
        if !install::valid_id(&build) || install::load(&build).is_none() {
            return Err("pick an installed build".into());
        }
        let job = job_id(&mod_id, &build);
        install::start_job(&app, &jobs, &job, move |r| install_listed(r, &listed, &build))?;
        return Ok(job);
    }
    let m = def(&mod_id)?;
    let job = if m.kind == Kind::Tool {
        job_id(m.id, "")
    } else {
        if !install::valid_id(&build) || install::load(&build).is_none() {
            return Err("pick an installed build".into());
        }
        job_id(m.id, &build)
    };
    let id = job.clone();
    install::start_job(&app, &jobs, &job, move |r| if m.kind == Kind::Tool { install_tool(r, m, true) } else { install_into_build(r, m, &build, true) })?;
    Ok(id)
}

#[tauri::command]
pub fn mod_uninstall(state: tauri::State<crate::AppState>, mod_id: String, build: String) -> Result<(), String> {
    let known = def(&mod_id);
    if known.is_err() && !mod_id.starts_with(LISTED) {
        return Err("not a mod the launcher knows".into());
    }
    if let Some(m) = known.ok().filter(|m| m.kind == Kind::Tool) {
        if crate::play::running_id(&state).is_some() {
            return Err("close the game first".into());
        }
        let dir = tool_dir(m.id);
        return if dir.exists() { std::fs::remove_dir_all(dir).map_err(|e| e.to_string()) } else { Ok(()) };
    }
    if crate::play::running_id(&state).as_deref() == Some(build.as_str()) {
        return Err("close the game first".into());
    }
    let mut inst = install::load(&build).ok_or("not installed")?;
    let pos = inst.mods.iter().position(|x| x.id == mod_id).ok_or("this mod is not in this build")?;
    let rec = inst.mods.remove(pos);
    let app = build_dir(&build).join("app");
    let mut dirs: Vec<PathBuf> = Vec::new();
    for f in &rec.files {
        if let Some(rel) = safe_rel(f) {
            let p = app.join(&rel);
            let _ = std::fs::remove_file(&p);
            // Also its switched-off copy.
            let _ = std::fs::remove_file(PathBuf::from(format!("{}.off", p.display())));
            if let Some(parent) = p.parent() {
                dirs.push(parent.to_path_buf());
            }
        }
    }
    // Folders the mod made and left empty (deepest first); the build's own stay.
    dirs.sort_by_key(|d| std::cmp::Reverse(d.components().count()));
    dirs.dedup();
    for d in dirs {
        let mut cur = d;
        while cur.starts_with(&app) && cur != app && !["bin", "mods", "data"].iter().any(|k| cur == app.join(k)) {
            if std::fs::remove_dir(&cur).is_err() {
                break;
            }
            match cur.parent() {
                Some(p) => cur = p.to_path_buf(),
                None => break,
            }
        }
    }
    if let Some(chained) = rec.chained.as_deref().and_then(safe_rel) {
        let chain = app.join(&chained);
        let back = chain.with_file_name("dxgi.dll");
        if chain.exists() && !back.exists() {
            let _ = std::fs::rename(chain, back);
        }
    }
    install::save(&inst)
}

// ---------------------------------------------------------------------------
// A build's mods folder
// ---------------------------------------------------------------------------

#[derive(Serialize)]
pub struct ModFile {
    /// Relative to `app\`, as it is now (with `.off`, or in `scripts-off\`).
    rel: String,
    name: String,
    on: bool,
    size: u64,
    /// "mods" (the build's mods folder, off = `.off`) or "shvi" (scripts / scripts-off).
    place: &'static str,
    /// The catalog mod that put it there, if one did.
    from: Option<String>,
}

#[derive(Serialize)]
pub struct BuildMods {
    /// The build has a place for mods (a larp build: `mods\`, `data\shvi\scripts\`).
    supports: bool,
    files: Vec<ModFile>,
    installed: Vec<ModRecord>,
    shvi: bool,
    natives: bool,
}

fn list_dir(app: &Path, dir: &Path, place: &'static str, on: bool, exts: &[&str], records: &[ModRecord], out: &mut Vec<ModFile>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for e in entries.flatten() {
        let path = e.path();
        if !path.is_file() {
            continue;
        }
        let name = e.file_name().to_string_lossy().into_owned();
        let lower = name.to_ascii_lowercase();
        let (base, is_on) = match lower.strip_suffix(".off") {
            Some(b) => (b.to_owned(), false),
            None => (lower.clone(), on),
        };
        if !exts.iter().any(|x| base.ends_with(x)) {
            continue;
        }
        let rel = path.strip_prefix(app).map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
        let plain = rel.trim_end_matches(".off").replace(r"\scripts-off\", r"\scripts\");
        let from = records.iter().find(|r| r.files.iter().any(|f| f.eq_ignore_ascii_case(&plain))).map(|r| r.id.clone());
        out.push(ModFile {
            rel,
            name: name.trim_end_matches(".off").to_owned(),
            on: is_on,
            size: e.metadata().map(|m| m.len()).unwrap_or(0),
            place,
            from,
        });
    }
}

#[tauri::command]
pub fn build_mods(id: String) -> Result<BuildMods, String> {
    let inst = install::load(&id).ok_or("not installed")?;
    let app = build_dir(&id).join("app");
    let supports = accepts_mods(&inst);
    let mut files = Vec::new();
    list_dir(&app, &app.join("mods"), "mods", true, &[".asi", ".dll"], &inst.mods, &mut files);
    let shvi = app.join("data").join("shvi");
    list_dir(&app, &shvi.join("scripts"), "shvi", true, &[".asi"], &inst.mods, &mut files);
    list_dir(&app, &shvi.join("scripts-off"), "shvi", false, &[".asi"], &inst.mods, &mut files);
    list_beside(&app, &inst.exe, &inst.mods, &mut files);
    files.sort_by(|a, b| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()));
    Ok(BuildMods {
        supports,
        files,
        installed: inst.mods.clone(),
        shvi: shvi.join("ScriptHookVI.dll").exists(),
        natives: shvi.join("natives.txt").exists(),
    })
}

/// Turns a mod file on or off the way its folder does it: `.off` in `mods\`, a move between
/// `scripts\` and `scripts-off\` for Script Hook VI plugins.
#[tauri::command]
pub fn set_mod_file(state: tauri::State<crate::AppState>, id: String, rel: String, on: bool) -> Result<BuildMods, String> {
    if crate::play::running_id(&state).as_deref() == Some(id.as_str()) {
        return Err("close the game first".into());
    }
    let listed = build_mods(id.clone())?;
    let file = listed.files.iter().find(|f| f.rel == rel).ok_or("not a mod file of this build")?;
    if file.on == on {
        return Ok(listed);
    }
    switch_file(&build_dir(&id).join("app"), file, on)?;
    build_mods(id)
}

/// Proxy DLLs that load from beside the program (Menyoo's `dxgi.dll`). SDL3 is the
/// build's own runtime and is not listed.
fn list_beside(app: &Path, exe: &str, records: &[ModRecord], out: &mut Vec<ModFile>) {
    let dir = if exe.is_empty() { app.to_path_buf() } else { app.join(exe).parent().map(Path::to_path_buf).unwrap_or_else(|| app.to_path_buf()) };
    let menyoo = dir.join("menyooStuff").is_dir();
    let Ok(entries) = std::fs::read_dir(&dir) else { return };
    for e in entries.flatten() {
        let path = e.path();
        if !path.is_file() {
            continue;
        }
        let name = e.file_name().to_string_lossy().into_owned();
        let lower = name.to_ascii_lowercase();
        let (base, is_on) = match lower.strip_suffix(".off") {
            Some(b) => (b.to_owned(), false),
            None => (lower, true),
        };
        if !PROXIES.iter().any(|p| base == *p) {
            continue;
        }
        let rel = path.strip_prefix(app).map(|p| p.to_string_lossy().replace('/', "\\")).unwrap_or_default();
        if rel.is_empty() {
            continue;
        }
        let plain = rel.trim_end_matches(".off");
        let from = records
            .iter()
            .find(|r| r.files.iter().any(|f| f.eq_ignore_ascii_case(plain)))
            .map(|r| r.id.clone())
            .or_else(|| (menyoo && base == "dxgi.dll").then(|| "Menyoo DX12".to_owned()));
        out.push(ModFile {
            rel,
            name: name.trim_end_matches(".off").to_owned(),
            on: is_on,
            size: e.metadata().map(|m| m.len()).unwrap_or(0),
            place: "beside".into(),
            from,
        });
    }
}

/// Turns one listed mod file on or off: `.off` in `mods\` and beside the program, a move between `scripts\` and
/// `scripts-off\` for Script Hook plugins.
fn switch_file(app: &Path, file: &ModFile, on: bool) -> Result<(), String> {
    if file.on == on {
        return Ok(());
    }
    let from = app.join(safe_rel(&file.rel).ok_or("bad path")?);
    let to = if file.place == "shvi" {
        if on { app.join("data").join("shvi").join("scripts").join(&file.name) } else { app.join("data").join("shvi").join("scripts-off").join(&file.name) }
    } else if on {
        PathBuf::from(from.display().to_string().trim_end_matches(".off"))
    } else {
        PathBuf::from(format!("{}.off", from.display()))
    };
    if to.exists() {
        return Err(format!("{} is there twice; remove one copy by hand", file.name));
    }
    if let Some(parent) = to.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    std::fs::rename(&from, &to).map_err(|e| e.to_string())
}

/// A mod file's name that stays the same whether it is on or off.
fn ident(f: &ModFile) -> String {
    format!("{}:{}", f.place, f.name.to_ascii_lowercase())
}

fn setting_name(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    ["ini", "cfg", "conf", "xml", "json", "txt", "toml"].iter().any(|e| n.ends_with(&format!(".{e}")))
}

fn push_setting(path: &Path, rel: String, out: &mut Vec<ModSetting>) {
    if out.iter().any(|s| s.rel == rel) {
        return;
    }
    let Ok(meta) = std::fs::metadata(path) else { return };
    if !meta.is_file() || meta.len() > 256 * 1024 || !setting_name(&rel) {
        return;
    }
    let Ok(bytes) = std::fs::read(path) else { return };
    if bytes.contains(&0) {
        return;
    }
    out.push(ModSetting { rel, text: String::from_utf8_lossy(&bytes).into_owned() });
}

fn walk_settings(dir: &Path, base: &Path, out: &mut Vec<ModSetting>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for e in entries.flatten() {
        let path = e.path();
        if path.is_dir() {
            walk_settings(&path, base, out);
        } else if let Ok(rel) = path.strip_prefix(base) {
            push_setting(&path, rel.to_string_lossy().replace('/', "\\"), out);
        }
    }
}

/// The text files a mod can be set up with, before the game starts.
/// An empty `mod_id` is every settings file you dropped into `mods\` and `data\shvi`.
fn setting_files(id: &str, mod_id: &str) -> Result<Vec<ModSetting>, String> {
    let mut out = Vec::new();
    if def(mod_id).is_ok_and(|m| m.kind == Kind::Tool) {
        let dir = tool_dir(mod_id);
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for e in entries.flatten() {
                push_setting(&e.path(), e.file_name().to_string_lossy().into_owned(), &mut out);
            }
        }
        out.sort_by(|a, b| a.rel.to_ascii_lowercase().cmp(&b.rel.to_ascii_lowercase()));
        return Ok(out);
    }
    if !install::valid_id(id) || install::load(id).is_none() {
        return Err("not a build".into());
    }
    let app = build_dir(id).join("app");
    if mod_id.is_empty() {
        walk_settings(&app.join("mods"), &app, &mut out);
        walk_settings(&app.join("data").join("shvi"), &app, &mut out);
    } else if let Some(rec) = install::load(id).and_then(|i| i.mods.into_iter().find(|m| m.id == mod_id)) {
        for rel in rec.files {
            let Some(safe) = safe_rel(&rel) else { continue };
            push_setting(&app.join(&safe), rel.replace('/', "\\"), &mut out);
        }
    } else {
        return Err("this mod is not in the build".into());
    }
    out.sort_by(|a, b| a.rel.to_ascii_lowercase().cmp(&b.rel.to_ascii_lowercase()));
    Ok(out)
}

#[derive(Serialize)]
pub struct ModSetting {
    rel: String,
    text: String,
}

#[tauri::command]
pub fn mod_settings(id: String, mod_id: String) -> Result<Vec<ModSetting>, String> {
    setting_files(&id, &mod_id)
}

#[tauri::command]
pub fn save_mod_setting(state: tauri::State<crate::AppState>, id: String, mod_id: String, rel: String, text: String) -> Result<(), String> {
    if !id.is_empty() && crate::play::running_id(&state).as_deref() == Some(id.as_str()) {
        return Err("close the game first".into());
    }
    if text.len() > 256 * 1024 || text.contains('\0') {
        return Err("that settings file is too large".into());
    }
    let known = setting_files(&id, &mod_id)?;
    let rel = rel.replace('/', "\\");
    if !known.iter().any(|s| s.rel == rel) {
        return Err("not a settings file of this mod".into());
    }
    let path = if def(&mod_id).is_ok_and(|m| m.kind == Kind::Tool) {
        let name = safe_rel(&rel).ok_or("bad path")?;
        if name.components().count() != 1 {
            return Err("bad path".into());
        }
        tool_dir(&mod_id).join(name)
    } else {
        build_dir(&id).join("app").join(safe_rel(&rel).ok_or("bad path")?)
    };
    std::fs::write(&path, text.replace('\n', "\r\n").replace("\r\r\n", "\r\n")).map_err(|e| e.to_string())
}

/// Mods with a newer release than the one in the build (from the cached release lists).
pub fn mod_updates(inst: &install::Install) -> Vec<(String, String)> {
    let listed = if inst.mods.iter().any(|m| m.id.starts_with(LISTED)) { Some(pw_mods(false)) } else { None };
    inst.mods
        .iter()
        .filter_map(|rec| {
            if let Some(pw_id) = rec.id.strip_prefix(LISTED) {
                let tag = listed.as_ref()?.mods.iter().find(|m| m.id == pw_id)?.release.clone()?;
                return (tag != rec.version).then(|| (rec.id.clone(), tag));
            }
            let m = def(&rec.id).ok()?;
            let (found, _) = newest(m, false);
            let (release, _) = found?;
            (release.tag != rec.version).then(|| (rec.id.clone(), release.tag))
        })
        .collect()
}

pub fn shvi_installed(id: &str) -> bool {
    build_dir(id).join("app").join("data").join("shvi").join("ScriptHookVI.dll").exists()
}


// ------------------------------------------------------------------ PortWatch's mod list

/// Which builds players say a mod works on.
#[derive(Serialize)]
pub struct PwWorks {
    /// PortWatch's build key (`cnf` is LarpCity, `larp-amd`, …).
    build: String,
    name: String,
    yes: u64,
    n: u64,
}

/// One mod from PortWatch's Mods page.
#[derive(Serialize)]
pub struct PwMod {
    id: String,
    name: String,
    repo: String,
    category: String,
    likes: u64,
    stars: u64,
    description: String,
    lead: String,
    release: Option<String>,
    released: Option<String>,
    works: Vec<PwWorks>,
    /// The launcher's own catalog entry for the same repository: it can install that one.
    catalog: Option<String>,
    /// The project's own page, on whichever host PortWatch lists.
    page: String,
}

#[derive(Serialize)]
pub struct PwMods {
    mods: Vec<PwMod>,
    age: u64,
    error: Option<String>,
}

/// PortWatch writes `owner/name` and names the host in `forge`. The launcher keeps the host
/// in the name, so a GitLab mod is not asked of GitHub.
fn listed_repo(m: &serde_json::Value) -> String {
    let repo = m.get("repo").and_then(|x| x.as_str()).unwrap_or("").trim();
    let forge = m.get("forge").and_then(|x| x.as_str()).unwrap_or("github");
    let host = match forge {
        "gitlab" => Some("gitlab.com"),
        "codeberg" => Some("codeberg.org"),
        "codefloe" => Some("codefloe.com"),
        "gitea" => Some("gitea.com"),
        _ => None,
    };
    if let Some(host) = host {
        if !repo.contains('/') || repo.matches('/').count() == 1 {
            return format!("{host}/{repo}");
        }
    }
    if forge == "radicle" && !repo.starts_with("rad:") {
        if let Some(url) = m.get("repoUrl").and_then(|x| x.as_str()) {
            if let Some(rid) = url.split('/').find(|p| p.starts_with("rad:") || p.starts_with("rad%3A")) {
                return rid.replace("rad%3A", "rad:");
            }
        }
    }
    repo.to_owned()
}

fn pw_mods(force: bool) -> PwMods {
    let (value, age, error) = net::portwatch_mods(force);
    let text = |v: &serde_json::Value, k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").chars().take(600).collect::<String>();
    let count = |v: &serde_json::Value, k: &str| v.get(k).and_then(|x| x.as_u64()).unwrap_or(0);
    let mods = value
        .get("mods")
        .and_then(|m| m.as_array())
        .into_iter()
        .flatten()
        .filter_map(|m| {
            let repo = listed_repo(m);
            // A repository the launcher can read, never one PortWatch flags, never an archived or stale one.
            if !net::valid_repo(&repo) || net::flagged(&repo) || m.get("stale").and_then(|s| s.as_bool()) == Some(true) {
                return None;
            }
            let gh = m.get("gh").cloned().unwrap_or_default();
            if gh.get("archived").and_then(|a| a.as_bool()) == Some(true) {
                return None;
            }
            let works = m
                .get("works")
                .and_then(|w| w.as_array())
                .into_iter()
                .flatten()
                .map(|w| PwWorks { build: text(w, "build"), name: text(w, "name"), yes: count(w, "yes"), n: count(w, "n") })
                .collect();
            let catalog = CATALOG.iter().find(|d| matches!(d.host, Host::GitHub) && d.repo.eq_ignore_ascii_case(&repo)).map(|d| d.id.to_owned());
            let page = text(m, "repoUrl");
            let page = if page.starts_with("https://") { page } else { format!("https://github.com/{repo}") };
            let release = m.get("releases").and_then(|r| r.as_array()).and_then(|r| r.first());
            Some(PwMod {
                id: text(m, "id"),
                name: text(m, "name"),
                category: text(m, "category"),
                likes: count(m, "likes"),
                stars: count(&gh, "stars"),
                description: text(&gh, "description"),
                lead: text(&gh, "lead"),
                release: gh
                    .get("release")
                    .map(|r| text(r, "tag"))
                    .filter(|s| !s.is_empty())
                    .or_else(|| release.map(|r| text(r, "version")).filter(|s| !s.is_empty())),
                released: gh.get("release").map(|r| text(r, "at")).filter(|s| !s.is_empty()),
                works,
                catalog,
                repo,
                page,
            })
        })
        .collect();
    PwMods { mods, age, error }
}

#[tauri::command]
pub async fn portwatch_mods(force: Option<bool>) -> PwMods {
    let force = force.unwrap_or(false);
    tauri::async_runtime::spawn_blocking(move || pw_mods(force)).await.unwrap_or(PwMods { mods: Vec::new(), age: 0, error: Some("could not read".into()) })
}

// ------------------------------------------------------------------ Any mod on PortWatch's list

/// The id prefix of a mod installed from PortWatch's list (not from the catalog above).
pub const LISTED: &str = "pw-";

/// DLL names Windows or the game load by name from beside the program. A mod that ships one
/// of these replaces a system DLL there; the launcher leaves that to the mod's own steps.
const PROXIES: &[&str] = &["dxgi.dll", "d3d11.dll", "d3d12.dll", "dinput8.dll", "version.dll", "winmm.dll", "xinput1_3.dll", "xinput1_4.dll", "winhttp.dll", "dbghelp.dll"];

/// A mod PortWatch lists (from its cached list), so only those can be installed this way.
fn listed_mod(pw_id: &str) -> Result<PwMod, String> {
    if pw_id.is_empty() || pw_id.len() > 80 || !pw_id.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c)) {
        return Err("not a mod on PortWatch's list".into());
    }
    let m = pw_mods(false).mods.into_iter().find(|m| m.id == pw_id).ok_or("not a mod on PortWatch's list")?;
    if m.category.eq_ignore_ascii_case("launchers") {
        return Err(format!("{} is a launcher of its own; get it from its page", m.name));
    }
    Ok(m)
}

/// The file to take from a release: a Windows zip first, then any zip, then a lone .asi or .dll.
fn pick_asset(release: &Release) -> Option<net::Asset> {
    let lower = |a: &net::Asset| a.name.to_ascii_lowercase();
    let not_other_os = |n: &str| !["linux", "macos", "darwin", "source", "src", "debug", "symbols", "pdb"].iter().any(|w| n.contains(w));
    let zips: Vec<&net::Asset> = release.assets.iter().filter(|a| lower(a).ends_with(".zip") && not_other_os(&lower(a))).collect();
    zips.iter()
        .find(|a| ["windows", "win64", "win-x64", "x64"].iter().any(|w| lower(a).contains(w)))
        .or_else(|| zips.first())
        .map(|a| (*a).clone())
        .or_else(|| release.assets.iter().find(|a| lower(a).ends_with(".asi")).cloned())
        .or_else(|| release.assets.iter().find(|a| lower(a).ends_with(".dll") && !PROXIES.contains(&lower(a).as_str())).cloned())
}

/// The shallowest folder (depth 4) that holds an .asi or .dll.
fn plugin_dir(dir: &Path, depth: u32) -> Option<PathBuf> {
    let has = std::fs::read_dir(dir).ok()?.flatten().any(|e| {
        let n = e.file_name().to_string_lossy().to_ascii_lowercase();
        e.path().is_file() && (n.ends_with(".asi") || n.ends_with(".dll"))
    });
    if has {
        return Some(dir.to_path_buf());
    }
    if depth == 0 {
        return None;
    }
    let mut subs: Vec<PathBuf> = std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    subs.sort();
    subs.iter().find_map(|d| plugin_dir(d, depth - 1))
}

/// Installs a mod from PortWatch's list into a larp-family build, from what its newest
/// release holds:
/// - a zip with `bin\` or `mods\` at its top (the larp layout): those folders into the build;
/// - otherwise the folder with its .asi and .dll files (and what sits beside them) into `mods\`,
///   which larp builds load at start;
/// - a lone .asi or .dll: into `mods\`.
/// A release with only a program, or a DLL that replaces a system one, is refused.
fn install_listed(r: &Reporter, m: &PwMod, build: &str) -> Result<String, String> {
    let mut inst = install::load(build).ok_or("the build is not installed")?;
    if !accepts_mods(&inst) {
        return Err(format!("{} goes into a build's mods folder; {} has none", m.name, inst.name));
    }
    r.send("download", "Asking for the newest release", 0, 0);
    let answer = net::project(&m.repo, true);
    let error = answer.get("error").and_then(|e| e.as_str()).map(str::to_owned);
    let found = net::releases_in(&answer).into_iter().find_map(|rel| Some((pick_asset(&rel)?, rel)));
    let (asset, release) = found.ok_or_else(|| {
        error.unwrap_or_else(|| format!("{}'s releases have no zip, .asi or .dll the launcher can put in place. Use its page.", m.name))
    })?;
    let dir = build_dir(build);
    let app = dir.join("app");
    let work = dir.join("mod-download");
    let _ = std::fs::remove_dir_all(&work);
    let file = fetch_listed(r, &m.repo, &release, &asset, &work)?;

    let id = format!("{LISTED}{}", m.id);
    let old = inst.mods.iter().position(|x| x.id == id).map(|i| inst.mods.remove(i));
    let mut rec = ModRecord { id: id.clone(), version: release.tag.clone(), installed: install::now(), name: Some(m.name.clone()), ..ModRecord::default() };
    let lower = asset.name.to_ascii_lowercase();
    r.send("copy", "Putting the files in place", 0, 0);
    let mods = app.join("mods");
    if lower.ends_with(".zip") {
        let staging = work.join("unpacked");
        install::unpack(r, &file, &staging)?;
        let root = install::content_root(&staging);
        if root.join("bin").is_dir() || root.join("mods").is_dir() {
            for part in ["bin", "mods"] {
                let p = root.join(part);
                if p.is_dir() {
                    if part == "bin" {
                        if let Some(bad) = PROXIES.iter().find(|n| p.join(n).exists() && app.join("bin").join(n).exists()) {
                            return Err(format!("{} brings its own {bad}, and the build already has one. Use its page.", m.name));
                        }
                    }
                    copy_recorded(&p, &app.join(part), &app, &mut rec.files)?;
                }
            }
        } else {
            let src = plugin_dir(&root, 4).ok_or_else(|| format!("{}'s zip has no .asi or .dll. Use its page.", m.name))?;
            if let Some(bad) = PROXIES.iter().find(|n| src.join(n).exists()) {
                return Err(format!("{} loads as {bad} beside the game, which the launcher does not replace. Use its page.", m.name));
            }
            copy_recorded(&src, &mods, &app, &mut rec.files)?;
        }
    } else {
        std::fs::create_dir_all(&mods).map_err(|e| e.to_string())?;
        let target = mods.join(&asset.name);
        std::fs::copy(&file, &target).map_err(|e| e.to_string())?;
        rec.files.push(target.strip_prefix(&app).map_err(|e| e.to_string())?.to_string_lossy().into_owned());
    }
    let _ = std::fs::remove_dir_all(&work);
    if let Some(old) = old {
        for f in old.files.iter().filter(|f| !rec.files.contains(f)) {
            if let Some(rel) = safe_rel(f) {
                let _ = std::fs::remove_file(app.join(rel));
            }
        }
    }
    let text = format!("{} {} is in {}", m.name, rec.version, inst.name);
    inst.mods.push(rec);
    install::save(&inst)?;
    Ok(text)
}

#[cfg(test)]
mod listed_tests {
    use super::*;

    fn asset(name: &str) -> net::Asset {
        net::Asset { name: name.into(), size: 1, url: String::new(), digest: None }
    }
    fn release(names: &[&str]) -> Release {
        Release { tag: "v1".into(), name: None, published: None, prerelease: None, url: None, body: None, assets: names.iter().map(|n| asset(n)).collect() }
    }

    #[test]
    fn picks_the_windows_zip_then_plugins() {
        assert_eq!(pick_asset(&release(&["mod-linux.zip", "mod-windows-x64.zip", "mod.asi"])).unwrap().name, "mod-windows-x64.zip");
        assert_eq!(pick_asset(&release(&["mod-linux.tar.gz", "Mod.asi"])).unwrap().name, "Mod.asi");
        assert_eq!(pick_asset(&release(&["dxgi.dll"])).map(|a| a.name), None);
        assert_eq!(pick_asset(&release(&["tool.exe", "SHA256SUMS.txt"])).map(|a| a.name), None);
    }
}

// ------------------------------------------------------------------ Mod profiles

/// A named set of a build's mod files that are on (the rest off), kept in
/// `builds\<id>\mod-profiles.json`.
#[derive(Serialize, Deserialize, Clone, Default)]
pub struct ModProfile {
    name: String,
    /// `place:name` of each file that is on, lowercase.
    on: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct ModProfiles {
    /// The profile last put in place, if the files still match it.
    #[serde(default)]
    active: Option<String>,
    #[serde(default)]
    profiles: Vec<ModProfile>,
}

fn profiles_path(id: &str) -> PathBuf {
    build_dir(id).join("mod-profiles.json")
}

fn load_profiles(id: &str) -> ModProfiles {
    std::fs::read(profiles_path(id)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

fn save_profiles(id: &str, p: &ModProfiles) -> Result<(), String> {
    let text = serde_json::to_vec_pretty(p).map_err(|e| e.to_string())?;
    std::fs::write(profiles_path(id), text).map_err(|e| e.to_string())
}

fn on_now(files: &[ModFile]) -> Vec<String> {
    let mut on: Vec<String> = files.iter().filter(|f| f.on && f.place != "beside").map(ident).collect();
    on.sort();
    on
}

/// What a session should say was on: the profile name, `no mods`, or `mods on`.
pub fn setup_mods(id: &str, no_mods: bool) -> String {
    if no_mods {
        return "no mods".into();
    }
    let Ok(mods) = build_mods(id.to_owned()) else { return String::new() };
    if mods.files.iter().all(|f| !f.on) {
        return "no mods".into();
    }
    profiles_view(id).ok().and_then(|p| p.active).filter(|n| !n.is_empty()).unwrap_or_else(|| "mods on".into())
}

/// The profiles, with `active` cleared when the files were switched since.
fn profiles_view(id: &str) -> Result<ModProfiles, String> {
    let mut p = load_profiles(id);
    let now = on_now(&build_mods(id.to_owned())?.files);
    if let Some(name) = p.active.clone() {
        let same = p.profiles.iter().find(|x| x.name == name).is_some_and(|x| {
            let mut want = x.on.clone();
            want.sort();
            want == now
        });
        if !same {
            p.active = None;
        }
    }
    Ok(p)
}

fn valid_profile_name(name: &str) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 32 {
        return Err("Give the profile a name, up to 32 characters.".into());
    }
    if !name.chars().all(|c| c.is_alphanumeric() || " ._-+()".contains(c)) {
        return Err("A profile name uses letters, digits, spaces and . _ - + ( ).".into());
    }
    Ok(name.to_owned())
}

#[tauri::command]
pub fn mod_profiles(id: String) -> Result<ModProfiles, String> {
    if !install::valid_id(&id) {
        return Err("not a build".into());
    }
    profiles_view(&id)
}

/// Saves the files that are on now as a profile (a new one, or over one of the same name).
#[tauri::command]
pub fn save_mod_profile(id: String, name: String) -> Result<ModProfiles, String> {
    if !install::valid_id(&id) {
        return Err("not a build".into());
    }
    let name = valid_profile_name(&name)?;
    let on = on_now(&build_mods(id.clone())?.files);
    let mut p = load_profiles(&id);
    match p.profiles.iter_mut().find(|x| x.name.eq_ignore_ascii_case(&name)) {
        Some(x) => x.on = on,
        None => p.profiles.push(ModProfile { name: name.clone(), on }),
    }
    p.active = Some(name);
    save_profiles(&id, &p)?;
    profiles_view(&id)
}

/// Turns on exactly the profile's files and turns the others off.
#[tauri::command]
pub fn apply_mod_profile(state: tauri::State<crate::AppState>, id: String, name: String) -> Result<ModProfiles, String> {
    if !install::valid_id(&id) {
        return Err("not a build".into());
    }
    if crate::play::running_id(&state).as_deref() == Some(id.as_str()) {
        return Err("close the game first".into());
    }
    let mut p = load_profiles(&id);
    let want = p.profiles.iter().find(|x| x.name == name).ok_or("no such profile")?.on.clone();
    set_files(&id, |f| if f.place == "beside" { f.on } else { want.contains(&ident(f)) })?;
    p.active = Some(name);
    save_profiles(&id, &p)?;
    profiles_view(&id)
}

#[tauri::command]
pub fn delete_mod_profile(id: String, name: String) -> Result<ModProfiles, String> {
    if !install::valid_id(&id) {
        return Err("not a build".into());
    }
    let mut p = load_profiles(&id);
    p.profiles.retain(|x| x.name != name);
    if p.active.as_deref() == Some(name.as_str()) {
        p.active = None;
    }
    save_profiles(&id, &p)?;
    profiles_view(&id)
}

/// Every listed mod file on, or every one off.
#[tauri::command]
pub fn set_all_mods(state: tauri::State<crate::AppState>, id: String, on: bool) -> Result<BuildMods, String> {
    if !install::valid_id(&id) {
        return Err("not a build".into());
    }
    if crate::play::running_id(&state).as_deref() == Some(id.as_str()) {
        return Err("close the game first".into());
    }
    set_files(&id, |_| on)?;
    build_mods(id)
}

/// Switches each listed file to `want(file)`. Stops at the first file that cannot move.
fn set_files(id: &str, want: impl Fn(&ModFile) -> bool) -> Result<(), String> {
    let app = build_dir(id).join("app");
    for f in build_mods(id.to_owned())?.files {
        switch_file(&app, &f, want(&f))?;
    }
    Ok(())
}

// ------------------------------------------------------------------ Start without mods

/// The files "Play without mods" moved aside for one run: `[from, to]` relative to `app\`.
/// Kept on disk, so a launcher that closed during the run still puts them back.
fn paused_path(id: &str) -> PathBuf {
    build_dir(id).join("mods-paused.json")
}

/// Moves every mod of the build aside for one run: the listed files (`.off`, `scripts-off\`)
/// and the files a catalog mod put beside the program (Menyoo's `dxgi.dll`).
pub fn pause_all(id: &str) -> Result<usize, String> {
    restore_paused(id);
    let app = build_dir(id).join("app");
    let mut moved: Vec<[String; 2]> = Vec::new();
    let rel_of = |p: &Path| p.strip_prefix(&app).map(|x| x.to_string_lossy().into_owned()).unwrap_or_default();
    let result = (|| -> Result<(), String> {
        for f in build_mods(id.to_owned())?.files.into_iter().filter(|f| f.on) {
            let from = app.join(safe_rel(&f.rel).ok_or("bad path")?);
            switch_file(&app, &f, false)?;
            let to = if f.place == "shvi" {
                app.join("data").join("shvi").join("scripts-off").join(&f.name)
            } else {
                PathBuf::from(format!("{}.off", from.display()))
            };
            moved.push([rel_of(&from), rel_of(&to)]);
        }
        let inst = install::load(id).ok_or("not installed")?;
        for rec in &inst.mods {
            for rel in &rec.files {
                let lower = rel.to_ascii_lowercase();
                if lower.starts_with("mods\\") || lower.starts_with("data\\shvi\\") {
                    continue;
                }
                let Some(r) = safe_rel(rel) else { continue };
                let from = app.join(&r);
                let lowname = from.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
                if !from.is_file() || !(lowname.ends_with(".dll") || lowname.ends_with(".asi")) {
                    continue;
                }
                let to = PathBuf::from(format!("{}.off", from.display()));
                if to.exists() {
                    continue;
                }
                std::fs::rename(&from, &to).map_err(|e| e.to_string())?;
                moved.push([rel_of(&from), rel_of(&to)]);
            }
        }
        Ok(())
    })();
    // Written even after a failure, so what did move goes back.
    let _ = std::fs::write(paused_path(id), serde_json::to_vec(&moved).unwrap_or_default());
    if let Err(e) = result {
        restore_paused(id);
        return Err(e);
    }
    Ok(moved.len())
}

/// Puts back what `pause_all` moved, if anything is still aside.
pub fn restore_paused(id: &str) {
    let path = paused_path(id);
    let Ok(bytes) = std::fs::read(&path) else { return };
    let moved: Vec<[String; 2]> = serde_json::from_slice(&bytes).unwrap_or_default();
    let app = build_dir(id).join("app");
    let mut left = Vec::new();
    for pair in moved.into_iter().rev() {
        let (Some(from), Some(to)) = (safe_rel(&pair[0]), safe_rel(&pair[1])) else { continue };
        let (from, to) = (app.join(from), app.join(to));
        if to.exists() && !from.exists() && std::fs::rename(&to, &from).is_err() {
            left.push(pair);
        }
    }
    if left.is_empty() {
        let _ = std::fs::remove_file(&path);
    } else {
        let _ = std::fs::write(&path, serde_json::to_vec(&left).unwrap_or_default());
    }
}

/// At start: any build whose run without mods did not finish here gets its mods back.
pub fn restore_all_paused() {
    for inst in install::installed() {
        if paused_path(&inst.id).exists() {
            restore_paused(&inst.id);
        }
    }
}
