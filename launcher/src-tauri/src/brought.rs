//! A PortWatch build that was started on its own keeps pipelines, shaders and saves
//! outside this launcher. For an install that matches a PortWatch entry, look only in
//! the folders named after that entry and copy what is there into the install.

use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::Value;
use tauri::{AppHandle, State};

use crate::install::{self, Jobs};
use crate::play;
use crate::AppState;

const CACHE_PARTS: &[&str] = &["pipelines", "shaders", "shared", "series-s", "series-x", "images", "dstorage", "cpu-mirrors"];

#[derive(Serialize, Clone)]
pub struct Piece {
    /// "cache", "saves" or "settings".
    kind: String,
    /// The folder or file to copy. Checked again against a fresh look before anything is copied.
    from: String,
    /// The same path with `%LOCALAPPDATA%` or `%APPDATA%` in front, for the window.
    place: String,
    detail: String,
    bytes: u64,
}

#[derive(Serialize)]
pub struct Found {
    pieces: Vec<Piece>,
}

fn repo_name(repo: &str) -> String {
    let mut s = repo.trim().trim_end_matches('/').trim_end_matches(".git").to_string();
    let lower = s.to_ascii_lowercase();
    for host in ["https://github.com/", "http://github.com/", "https://git.larpcity.xyz/", "http://git.larpcity.xyz/", "github.com/", "git.larpcity.xyz/"] {
        if let Some(rest) = lower.strip_prefix(host) {
            s = rest.to_string();
            break;
        }
    }
    s.to_ascii_lowercase()
}

/// Folder names PortWatch uses for this install, when the install is one of its builds.
fn portwatch_names(install: &install::Install) -> Vec<String> {
    let Ok(text) = std::fs::read(crate::root().join("cache").join("portwatch-community.json")) else { return Vec::new() };
    let Ok(value) = serde_json::from_slice::<Value>(&text) else { return Vec::new() };
    let Some(builds) = value.get("builds").and_then(|v| v.as_object()) else { return Vec::new() };
    let repo = repo_name(&install.repo);
    let mut names = Vec::new();
    for (key, build) in builds {
        let their = repo_name(build.get("repo").and_then(|r| r.as_str()).unwrap_or(""));
        let same_repo = !repo.is_empty() && repo == their;
        let same_key = key.eq_ignore_ascii_case(&install.id);
        if !same_repo && !same_key {
            continue;
        }
        names.push(key.to_ascii_lowercase());
        if let Some(leaf) = their.rsplit('/').next().filter(|s| !s.is_empty()) {
            names.push(leaf.to_string());
        }
        if let Some(name) = build.get("name").and_then(|n| n.as_str()) {
            let flat: String = name.chars().filter(|c| c.is_ascii_alphanumeric()).flat_map(|c| c.to_lowercase()).collect();
            if !flat.is_empty() {
                names.push(flat);
            }
        }
    }
    let stem = Path::new(&install.exe).file_stem().map(|s| s.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    if !stem.is_empty() {
        names.push(stem.clone());
        for suffix in ["-engine", "-cli", "-launcher"] {
            if let Some(base) = stem.strip_suffix(suffix).filter(|s| !s.is_empty()) {
                names.push(base.to_string());
            }
        }
    }
    names.sort();
    names.dedup();
    names
}

/// A top-level AppData folder belongs to this build when its name is the PortWatch key, the
/// repository, or the program, or when a fork keeps its files in the family folder
/// (`victory-rx580` in `victory`, `CNF-Larp` for LarpCity).
fn folder_is_this_build(folder: &str, names: &[String]) -> bool {
    let folder_l = folder.to_ascii_lowercase();
    if names.iter().any(|n| n == &folder_l || n.starts_with(&format!("{folder_l}-"))) {
        return true;
    }
    folder_l
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|t| t.len() >= 3)
        .any(|token| names.iter().any(|n| n == token || n.starts_with(&format!("{token}-"))))
}

fn shown(path: &Path) -> String {
    let text = path.display().to_string();
    let swap = |var: &str| -> Option<String> {
        let base = std::env::var_os(var).map(PathBuf::from)?;
        let base = base.display().to_string().trim_end_matches('\\').to_string();
        let lower_text = text.to_ascii_lowercase();
        let lower_base = base.to_ascii_lowercase();
        lower_text.starts_with(&lower_base).then(|| format!("%{var}%{}", &text[base.len()..]))
    };
    swap("LOCALAPPDATA").or_else(|| swap("APPDATA")).unwrap_or(text)
}

fn same(a: &Path, b: &Path) -> bool {
    let clean = |p: &Path| p.display().to_string().trim_start_matches(r"\\?\").trim_end_matches('\\').to_ascii_lowercase();
    clean(a) == clean(b)
}

fn inside_launcher(path: &Path) -> bool {
    let Ok(path) = path.canonicalize() else { return false };
    let Ok(root) = crate::root().canonicalize() else { return false };
    path.starts_with(root)
}

/// The cache folder that holds this `pipelines` or `shaders` directory.
fn cache_home(dir: &Path) -> Option<PathBuf> {
    let name = dir.file_name()?.to_string_lossy().to_ascii_lowercase();
    if name != "pipelines" && name != "shaders" {
        return None;
    }
    let parent = dir.parent()?;
    let parent_name = parent.file_name().map(|s| s.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    if parent_name == "shared" || parent_name == "series-s" || parent_name == "series-x" {
        parent.parent().map(|p| p.to_path_buf())
    } else {
        Some(parent.to_path_buf())
    }
}

fn has_file(dir: &Path) -> bool {
    std::fs::read_dir(dir).ok().is_some_and(|d| d.flatten().next().is_some())
}

fn dir_bytes(dir: &Path) -> u64 {
    fn walk(dir: &Path, n: &mut u64) {
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        for e in rd.flatten() {
            let Ok(meta) = std::fs::symlink_metadata(e.path()) else { continue };
            if meta.file_type().is_symlink() {
                continue;
            }
            if meta.is_file() {
                *n += meta.len();
            } else if meta.is_dir() {
                walk(&e.path(), n);
            }
        }
    }
    let mut n = 0;
    walk(dir, &mut n);
    n
}

fn slot_count(title: &Path) -> u64 {
    let saves = title.join("saves");
    let Ok(devices) = std::fs::read_dir(&saves) else { return 0 };
    let mut n = 0;
    for dev in devices.flatten().filter(|e| e.path().is_dir()) {
        let Ok(users) = std::fs::read_dir(dev.path()) else { continue };
        for user in users.flatten().filter(|e| e.path().is_dir()) {
            let Ok(slots) = std::fs::read_dir(user.path()) else { continue };
            n += slots.flatten().filter(|e| e.file_name().to_string_lossy().contains('~') && e.path().is_dir()).count() as u64;
        }
    }
    n
}

fn look_at(dir: &Path, depth: u32, caches: &mut Vec<PathBuf>, saves: &mut Vec<PathBuf>, settings: &mut Vec<PathBuf>) {
    if inside_launcher(dir) {
        return;
    }
    let name = dir.file_name().map(|s| s.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    if name == "pipelines" || name == "shaders" {
        if has_file(dir) {
            if let Some(home) = cache_home(dir) {
                if !caches.iter().any(|c| same(c, &home)) {
                    caches.push(home);
                }
            }
        }
        return;
    }
    if name == "7952987a" && slot_count(dir) > 0 && !saves.iter().any(|s| same(s, dir)) {
        saves.push(dir.to_path_buf());
        return;
    }
    if depth == 0 {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let path = e.path();
        let Ok(meta) = std::fs::symlink_metadata(&path) else { continue };
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_file() && e.file_name().to_string_lossy().eq_ignore_ascii_case("graphics.json") {
            settings.push(path);
        } else if meta.is_dir() {
            look_at(&path, depth - 1, caches, saves, settings);
        }
    }
}

fn pieces_of(install: &install::Install) -> Vec<Piece> {
    let names = portwatch_names(install);
    if names.is_empty() {
        return Vec::new();
    }
    let own_cache = install::package_dir(install).join("cache");
    let own_title = install::data_dir(&install.id).join("7952987A");
    let mut caches = Vec::new();
    let mut saves = Vec::new();
    let mut settings = Vec::new();
    for var in ["LOCALAPPDATA", "APPDATA"] {
        let Some(base) = std::env::var_os(var).map(PathBuf::from) else { continue };
        let Ok(rd) = std::fs::read_dir(&base) else { continue };
        for e in rd.flatten() {
            let folder = e.file_name().to_string_lossy().to_ascii_lowercase();
            if !folder_is_this_build(&folder, &names) {
                continue;
            }
            let Ok(meta) = std::fs::symlink_metadata(e.path()) else { continue };
            if !meta.is_dir() || meta.file_type().is_symlink() {
                continue;
            }
            look_at(&e.path(), 4, &mut caches, &mut saves, &mut settings);
        }
    }
    let mut pieces = Vec::new();
    for cache in caches {
        if same(&cache, &own_cache) {
            continue;
        }
        let mut bytes = 0u64;
        let mut parts = Vec::new();
        for name in CACHE_PARTS {
            let part = cache.join(name);
            if part.is_dir() {
                bytes += dir_bytes(&part);
                parts.push(*name);
            }
        }
        if bytes == 0 {
            continue;
        }
        let detail = if parts.iter().any(|p| *p == "images" || *p == "dstorage") {
            "pipelines, shaders and the translated game".to_string()
        } else {
            "pipelines and shaders".to_string()
        };
        pieces.push(Piece { kind: "cache".into(), from: cache.display().to_string(), place: shown(&cache), detail, bytes });
    }
    for title in saves {
        if same(&title, &own_title) {
            continue;
        }
        let slots = slot_count(&title);
        if slots == 0 {
            continue;
        }
        pieces.push(Piece {
            kind: "saves".into(),
            from: title.display().to_string(),
            place: shown(&title),
            detail: format!("{slots} save folders"),
            bytes: dir_bytes(&title.join("saves")) + dir_bytes(&title.join("storage")),
        });
    }
    for file in settings {
        if !file.is_file() {
            continue;
        }
        let bytes = std::fs::metadata(&file).map(|m| m.len()).unwrap_or(0);
        if !names.iter().any(|n| n == "kelvaroq") {
            continue;
        }
        if let Ok(dest) = crate::kelvaroq::graphics_file() {
            if same(&file, &dest) {
                continue;
            }
        }
        pieces.push(Piece { kind: "settings".into(), from: file.display().to_string(), place: shown(&file), detail: "picture settings".into(), bytes });
    }
    pieces
}

#[tauri::command]
pub async fn brought_list(id: String) -> Result<Found, String> {
    if !install::valid_id(&id) {
        return Err("not a build".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let install = install::load(&id).ok_or("not installed")?;
        Ok(Found { pieces: pieces_of(&install) })
    })
    .await
    .map_err(|e| e.to_string())?
}

fn piece<'a>(pieces: &'a [Piece], kind: &str, from: &str) -> Option<&'a Piece> {
    pieces.iter().find(|p| p.kind == kind && same(Path::new(&p.from), Path::new(from)))
}

#[tauri::command]
pub async fn brought_copy(app: AppHandle, jobs: State<'_, Jobs>, state: State<'_, AppState>, id: String, kind: String, from: String) -> Result<String, String> {
    if !install::valid_id(&id) {
        return Err("not a build".into());
    }
    if play::running_id(&state).as_deref() == Some(id.as_str()) {
        return Err("Stop the game first. It would overwrite what is brought in.".into());
    }
    let build_id = id.clone();
    let (install, piece) = tauri::async_runtime::spawn_blocking(move || {
        let install = install::load(&build_id).ok_or("not installed")?;
        let pieces = pieces_of(&install);
        let piece = piece(&pieces, &kind, &from).cloned().ok_or("That folder is not one this build kept.".to_string())?;
        Ok::<_, String>((install, piece))
    })
    .await
    .map_err(|e| e.to_string())??;
    let job = format!("bring-{id}");
    let build = id.clone();
    install::start_job(&app, &jobs, &job, move |r| {
        r.send("install", "Copying", 0, 0);
        if r.cancelled() {
            return Err("Cancelled".into());
        }
        match piece.kind.as_str() {
            "cache" => {
                let dest = install::package_dir(&install).join("cache");
                std::fs::create_dir_all(&dest).map_err(|e| e.to_string())?;
                for name in CACHE_PARTS {
                    let src = Path::new(&piece.from).join(name);
                    if src.is_dir() {
                        r.send("install", &format!("Copying {name}"), 0, 0);
                        install::copy_tree(&src, &dest.join(name))?;
                    }
                }
                Ok("Brought the pipelines and shaders in".into())
            }
            "saves" => {
                r.send("install", "Copying saves", 0, 0);
                crate::saves::absorb_title(Path::new(&piece.from), &build)?;
                Ok("Brought the saves in".into())
            }
            "settings" => {
                let dest = crate::kelvaroq::graphics_file()?;
                if let Some(parent) = dest.parent() {
                    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                }
                std::fs::copy(Path::new(&piece.from), &dest).map_err(|e| e.to_string())?;
                Ok("Brought the picture settings in".into())
            }
            _ => Err("That is not something this build kept.".into()),
        }
    })?;
    Ok(job)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shared_shader_folder_belongs_to_the_cache_above_it() {
        let home = cache_home(Path::new(r"D:\kelvaroq\cache\shared\shaders")).unwrap();
        assert_eq!(home, Path::new(r"D:\kelvaroq\cache"));
        let home = cache_home(Path::new(r"D:\kelvaroq\cache\pipelines")).unwrap();
        assert_eq!(home, Path::new(r"D:\kelvaroq\cache"));
    }

    #[test]
    fn a_repository_name_drops_the_host() {
        assert_eq!(repo_name("https://github.com/fablinoo/kelvaroq"), "fablinoo/kelvaroq");
        assert_eq!(repo_name("git.larpcity.xyz/larpcity/larp"), "larpcity/larp");
    }

    #[test]
    fn a_fork_claims_its_family_folder_and_not_a_different_build() {
        let victory = vec!["victory-rx580".to_string(), "victoryrx580".to_string()];
        assert!(folder_is_this_build("victory", &victory));
        assert!(folder_is_this_build("victory-rx580", &victory));
        assert!(!folder_is_this_build("darner", &victory));
        assert!(!folder_is_this_build("NVIDIA", &victory));
        let larp = vec!["cnf".to_string(), "larp".to_string(), "larpcity".to_string()];
        assert!(folder_is_this_build("CNF-Larp", &larp));
        assert!(folder_is_this_build("larp", &larp));
        assert!(!folder_is_this_build("Kelvaroq", &larp));
        let revive = vec!["victoryx".to_string(), "revive".to_string()];
        assert!(folder_is_this_build("VictoryX", &revive));
        assert!(!folder_is_this_build("victory", &revive));
    }
}
