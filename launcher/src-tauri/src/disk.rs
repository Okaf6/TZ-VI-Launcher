//! Disk usage: what each installed build and the launcher's own folders take, and the parts
//! that can be cleaned up without losing anything the player made. Saves, kept saves and mods
//! are shown but never cleaned here. Folder links (a build's saves folder can be a junction to
//! the player's own folder) are not followed: their size is not counted and nothing is deleted
//! through them.

use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::install::{self, build_dir, Jobs};

/// Backups of the game's saves kept by "keep the newest".
const KEEP_BACKUPS: usize = 3;

#[derive(Serialize, Clone, Debug)]
pub struct Part {
    /// Stable name, passed back to `disk_clean`.
    pub key: String,
    pub label: String,
    pub about: String,
    pub bytes: u64,
    pub files: u64,
    /// What cleaning does, as a button label; empty when this part is not cleaned here.
    pub clean: String,
}

#[derive(Serialize, Clone, Debug)]
pub struct BuildUsage {
    pub id: String,
    pub name: String,
    pub bytes: u64,
    pub parts: Vec<Part>,
}

#[derive(Serialize, Clone, Debug)]
pub struct DiskReport {
    /// The launcher's folder (`%LOCALAPPDATA%\tzvi-launcher`) and all it holds.
    pub bytes: u64,
    /// Free and total space of the drive it is on, if Windows says.
    pub free: Option<u64>,
    pub capacity: Option<u64>,
    pub builds: Vec<BuildUsage>,
    pub launcher: Vec<Part>,
    /// What every "clean" button together would free.
    pub cleanable: u64,
}

#[derive(Default, Clone, Copy)]
struct Size {
    bytes: u64,
    files: u64,
}

impl std::ops::AddAssign for Size {
    fn add_assign(&mut self, o: Size) {
        self.bytes += o.bytes;
        self.files += o.files;
    }
}

fn is_link(p: &Path) -> bool {
    std::fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_symlink() || is_junction(&m))
}

#[cfg(windows)]
fn is_junction(m: &std::fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    const REPARSE_POINT: u32 = 0x400;
    m.file_attributes() & REPARSE_POINT != 0
}

/// A folder entry, link or not (a junction's own entry is a folder; Rust calls it a symlink).
#[cfg(windows)]
fn is_dir_entry(m: &std::fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    const DIRECTORY: u32 = 0x10;
    m.file_attributes() & DIRECTORY != 0
}

#[cfg(not(windows))]
fn is_dir_entry(m: &std::fs::Metadata) -> bool {
    m.is_dir()
}

#[cfg(not(windows))]
fn is_junction(_: &std::fs::Metadata) -> bool {
    false
}

/// Size of a file or folder, links left out.
fn size_of(p: &Path) -> Size {
    let Ok(meta) = std::fs::symlink_metadata(p) else { return Size::default() };
    if meta.file_type().is_symlink() || is_junction(&meta) {
        return Size::default();
    }
    if meta.is_file() {
        return Size { bytes: meta.len(), files: 1 };
    }
    walk(p, 1)
}

/// A folder's size. On Windows a folder listing already carries each entry's size and
/// attributes (`DirEntry::metadata` opens nothing), so this reads each folder once and never
/// opens a file. The first `spread` levels measure their subfolders on threads of their own:
/// a build's program, cache and source folders are measured at the same time.
fn walk(dir: &Path, spread: u8) -> Size {
    let Ok(list) = std::fs::read_dir(dir) else { return Size::default() };
    let mut total = Size::default();
    let mut subdirs = Vec::new();
    for e in list.flatten() {
        let Ok(m) = e.metadata() else { continue };
        if m.file_type().is_symlink() || (m.is_dir() && is_junction(&m)) {
            continue;
        }
        if m.is_dir() {
            subdirs.push(e.path());
        } else {
            total += Size { bytes: m.len(), files: 1 };
        }
    }
    if spread > 0 && subdirs.len() > 1 {
        std::thread::scope(|s| {
            let handles: Vec<_> = subdirs.iter().map(|d| s.spawn(move || walk(d, spread - 1))).collect();
            for h in handles {
                total += h.join().unwrap_or_default();
            }
        });
    } else {
        for d in &subdirs {
            total += walk(d, spread.saturating_sub(1));
        }
    }
    total
}

/// Every entry of a folder measured on its own, in parallel: (name, size).
fn children(dir: &Path) -> Vec<(String, Size)> {
    let names: Vec<(String, PathBuf)> = std::fs::read_dir(dir).map(|d| d.flatten().map(|e| (e.file_name().to_string_lossy().to_lowercase(), e.path())).collect()).unwrap_or_default();
    std::thread::scope(|s| {
        let handles: Vec<_> = names.iter().map(|(n, p)| (n.clone(), s.spawn(move || size_of(p)))).collect();
        handles.into_iter().map(|(n, h)| (n, h.join().unwrap_or_default())).collect()
    })
}

fn part(key: &str, label: &str, about: &str, size: Size, clean: &str) -> Part {
    Part { key: key.into(), label: label.into(), about: about.into(), bytes: size.bytes, files: size.files, clean: if size.bytes > 0 { clean.into() } else { String::new() } }
}

/// The cache folders a build's own "clear shader cache" deletes: the translated shaders and
/// the pipelines made of them. The translated game (`images`) and the rest are left: making
/// them again takes a while.
const SHADER_FOLDERS: &[&str] = &["shaders", "pipelines"];

/// The folders of a build that are made again when needed (left from an interrupted install,
/// or the output of building a source build), relative to the build folder.
const LEFTOVERS: &[&str] = &["download", "staging", "target"];

fn build_usage(id: &str, name: &str) -> BuildUsage {
    // One pass: each entry of the build folder (and of its app folder) measured once, in
    // parallel, then put in its part.
    let dir = build_dir(id);
    let (mut program, mut cache, mut kept, mut logs, mut data, mut leftovers) = (Size::default(), Size::default(), Size::default(), Size::default(), Size::default(), Size::default());
    std::thread::scope(|s| {
        let app = s.spawn(|| children(&dir.join("app")));
        let caches = s.spawn(|| children(&dir.join("app").join("cache")));
        for (name, size) in caches.join().unwrap_or_default() {
            if SHADER_FOLDERS.contains(&name.as_str()) {
                cache += size;
            } else {
                kept += size;
            }
        }
        for (name, size) in children(&dir) {
            if name == "app" {
                continue;
            }
            if LEFTOVERS.contains(&name.as_str()) {
                leftovers += size;
            } else {
                program += size;
            }
        }
        for (name, size) in app.join().unwrap_or_default() {
            match name.as_str() {
                "cache" => {}
                "logs" => logs += size,
                "data" => data += size,
                _ => program += size,
            }
        }
    });
    let mut all = program;
    for s in [cache, kept, logs, data, leftovers] {
        all += s;
    }
    BuildUsage {
        id: id.into(),
        name: name.into(),
        bytes: all.bytes,
        parts: vec![
            part("program", "Program", "The build's files, its mods and, for source builds, the source.", program, ""),
            part("cache", "Shader caches", "Translated shaders and the pipelines made of them. Made again on the next start, which then stutters or prepares for a while.", cache, "Clear"),
            part("kept-cache", "Translated game", "The game translated for this PC and other files made at the first start. Making them again takes a while, so they are not cleaned here.", kept, ""),
            part("logs", "Logs", "The build's play and install logs. Sessions already recorded keep their numbers.", logs, "Delete"),
            part("leftovers", "Leftovers", "Downloads from an unfinished install and a source build's compile output. Not needed to play.", leftovers, "Delete"),
            part("data", "Saves and settings", "The game's saves and settings for this build. Never cleaned here.", data, ""),
        ],
    }
}

/// The save backups, oldest first (their names start with the time they were made).
fn backups() -> Vec<PathBuf> {
    let mut list: Vec<(u64, PathBuf)> = std::fs::read_dir(crate::root().join("save-backups"))
        .map(|d| d.flatten().filter(|e| e.path().is_dir()).filter_map(|e| e.file_name().to_string_lossy().split('-').next()?.parse().ok().map(|t: u64| (t, e.path()))).collect())
        .unwrap_or_default();
    list.sort();
    list.into_iter().map(|(_, p)| p).collect()
}

fn report() -> DiskReport {
    let root = crate::root();
    let installs = install::all();
    // The builds, and the rest of the launcher's folder, measured at the same time.
    let (mut builds, rest) = std::thread::scope(|s| {
        let rest = s.spawn(|| children(&root));
        let handles: Vec<_> = installs.iter().map(|i| s.spawn(move || build_usage(&i.id, &i.name))).collect();
        let builds: Vec<BuildUsage> = handles.into_iter().filter_map(|h| h.join().ok()).collect();
        (builds, rest.join().unwrap_or_default())
    });
    let sized = |name: &str| rest.iter().find(|(n, _)| n == name).map(|(_, s)| *s).unwrap_or_default();
    builds.sort_by(|a, b| b.bytes.cmp(&a.bytes));

    let all_backups = backups();
    let old = all_backups.len().saturating_sub(KEEP_BACKUPS);
    let mut backups_old = Size::default();
    let mut backups_all = Size::default();
    for (k, b) in all_backups.iter().enumerate() {
        let s = size_of(b);
        backups_all += s;
        if k < old {
            backups_old += s;
        }
    }
    let backups_about = if all_backups.is_empty() {
        "Copies of the game's saves made before the launcher changed them.".to_string()
    } else {
        format!("{} copies of the game's saves made before the launcher changed them. Cleaning keeps the newest {KEEP_BACKUPS}.", all_backups.len())
    };
    let mut backups_part = part("backups", "Save backups", &backups_about, backups_all, "Keep newest 3");
    if backups_old.bytes == 0 {
        backups_part.clean.clear();
    }

    let launcher = vec![
        part("launcher-cache", "Launcher cache", "Pictures, GitHub answers and downloaded launcher updates. Fetched again when needed.", sized("cache"), "Clear"),
        backups_part,
        part("kept-saves", "Kept saves", "Saves you kept on the Saves page. Never cleaned here.", sized("kept-saves"), ""),
        part("removed-saves", "Saves of removed builds", "The saves and settings moved out when a build was removed. Never cleaned here.", sized("saves"), ""),
        part("tools", "Mod tools", "Programs some mods need, shared by the builds.", sized("tools"), ""),
        part("settings", "Settings and sessions", "The launcher's settings, picture profiles and recorded sessions.", {
            let mut s = sized("profiles");
            s += sized("launcher.json");
            s += sized("sessions.json");
            s
        }, ""),
    ];

    let mut cleanable: u64 = builds.iter().flat_map(|b| &b.parts).filter(|p| !p.clean.is_empty()).map(|p| p.bytes).sum();
    cleanable += launcher.iter().filter(|p| !p.clean.is_empty() && p.key != "backups").map(|p| p.bytes).sum::<u64>();
    cleanable += backups_old.bytes;

    let (free, capacity) = drive_space(&root);
    // The folder's total: everything in it, measured once above (builds are in "builds").
    let bytes = rest.iter().map(|(_, s)| s.bytes).sum();
    let r = DiskReport { bytes, free, capacity, builds, launcher, cleanable };
    *LAST.lock().unwrap_or_else(|e| e.into_inner()) = Some(r.clone());
    r
}

/// The last report, so the page shows at once while it measures again.
static LAST: std::sync::Mutex<Option<DiskReport>> = std::sync::Mutex::new(None);

#[cfg(windows)]
fn drive_space(p: &Path) -> (Option<u64>, Option<u64>) {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    // The folder may not exist yet: ask about the nearest one that does.
    let mut at = p.to_path_buf();
    while !at.exists() {
        if !at.pop() {
            return (None, None);
        }
    }
    let wide: Vec<u16> = at.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    let (mut free, mut total) = (0u64, 0u64);
    // SAFETY: a NUL-terminated path and two out values that live through the call.
    let ok = unsafe { GetDiskFreeSpaceExW(wide.as_ptr(), &mut free, &mut total, std::ptr::null_mut()) };
    if ok == 0 {
        (None, None)
    } else {
        (Some(free), Some(total))
    }
}

#[cfg(not(windows))]
fn drive_space(_: &Path) -> (Option<u64>, Option<u64>) {
    (None, None)
}

/// Deletes what is in a folder, but not the folder, and not through links (a link itself is
/// removed, never what it points to).
fn empty_dir(dir: &Path) -> Result<(), String> {
    if !dir.exists() || is_link(dir) {
        return Ok(());
    }
    for e in std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?.flatten() {
        remove(&e.path())?;
    }
    Ok(())
}

fn remove(p: &Path) -> Result<(), String> {
    let Ok(meta) = std::fs::symlink_metadata(p) else { return Ok(()) };
    let link = meta.file_type().is_symlink() || is_junction(&meta);
    let r = if meta.is_dir() && !link {
        std::fs::remove_dir_all(p)
    } else if link && is_dir_entry(&meta) {
        // A junction or folder link: remove the link only.
        std::fs::remove_dir(p)
    } else {
        std::fs::remove_file(p)
    };
    r.map_err(|e| format!("{}: {e}", p.display()))
}

fn clean(build: Option<&str>, key: &str) -> Result<(), String> {
    match (build, key) {
        (Some(id), "cache") => SHADER_FOLDERS.iter().try_for_each(|f| remove(&build_dir(id).join("app").join("cache").join(f))),
        (Some(id), "logs") => empty_dir(&build_dir(id).join("app").join("logs")),
        (Some(id), "leftovers") => LEFTOVERS.iter().try_for_each(|l| remove(&build_dir(id).join(l))),
        (None, "launcher-cache") => empty_dir(&crate::root().join("cache")),
        (None, "backups") => {
            let all = backups();
            let old = all.len().saturating_sub(KEEP_BACKUPS);
            all[..old].iter().try_for_each(|b| remove(b))
        }
        _ => Err("That can't be cleaned here.".into()),
    }
}

/// How much each build and launcher folder takes. Walks the folders, so it runs off the
/// window's thread.
/// With `quick`, the last report if there is one (null if none yet), without measuring.
#[tauri::command]
pub async fn disk_usage(quick: bool) -> Result<Option<DiskReport>, String> {
    if quick {
        return Ok(LAST.lock().unwrap_or_else(|e| e.into_inner()).clone());
    }
    tauri::async_runtime::spawn_blocking(report).await.map(Some).map_err(|e| e.to_string())
}

/// Cleans one part (`Part::key`) of a build, or of the launcher when `build` is null, and
/// returns the new report.
#[tauri::command]
pub async fn disk_clean(state: tauri::State<'_, crate::AppState>, jobs: tauri::State<'_, Jobs>, build: Option<String>, part: String) -> Result<DiskReport, String> {
    if let Some(id) = &build {
        if !install::valid_id(id) || install::load(id).is_none() {
            return Err("not an installed build".into());
        }
        if crate::play::running_id(&state).as_deref() == Some(id.as_str()) {
            return Err("Close the game first.".into());
        }
        if install::jobs_running(jobs.clone()).iter().any(|j| j == id || j.ends_with(&format!("-{id}"))) {
            return Err("Wait for this build's install, update or shader prepare to finish.".into());
        }
    } else if part == "launcher-cache" && install::jobs_running(jobs.clone()).iter().any(|j| j.contains("launcher")) {
        return Err("Wait for the launcher update to finish.".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        clean(build.as_deref(), &part)?;
        Ok(report())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Times a real report of this PC's launcher folder: `cargo test --lib -- --ignored disk::`.
    #[test]
    #[ignore]
    fn time_the_real_folder() {
        let start = std::time::Instant::now();
        let r = report();
        eprintln!("{} builds, {} bytes, {} cleanable, in {:?}", r.builds.len(), r.bytes, r.cleanable, start.elapsed());
        for b in &r.builds {
            for p in &b.parts {
                eprintln!("  {} {}: {} ({} files)", b.id, p.key, p.bytes, p.files);
            }
        }
        for p in &r.launcher {
            eprintln!("  launcher {}: {}", p.key, p.bytes);
        }
    }

    #[test]
    fn sizes_leave_links_out_and_cleaning_keeps_the_folder() {
        let base = std::env::temp_dir().join(format!("tzvi-disk-test-{}", std::process::id()));
        let dir = base.join("cache");
        let outside = base.join("outside");
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(dir.join("a.bin"), [0u8; 100]).unwrap();
        std::fs::write(dir.join("sub").join("b.bin"), [0u8; 50]).unwrap();
        std::fs::write(outside.join("keep.bin"), [0u8; 1000]).unwrap();
        // A junction inside the cache to a folder outside it.
        let junction = dir.join("link");
        let made = std::process::Command::new("cmd").args(["/C", "mklink", "/J"]).arg(&junction).arg(&outside).output().is_ok_and(|o| o.status.success());
        let s = size_of(&dir);
        assert_eq!(s.bytes, 150);
        assert_eq!(s.files, 2);
        empty_dir(&dir).unwrap();
        assert!(dir.is_dir());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
        if made {
            assert!(outside.join("keep.bin").is_file(), "cleaning must not delete through a junction");
        }
        std::fs::remove_dir_all(&base).unwrap();
    }
}
