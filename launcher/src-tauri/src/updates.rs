//! Is there something newer than what is installed? For a release install: the newest
//! Windows release for this PC's card, a test included, when it was published after the
//! installed one. An Arc or AMD package is not an update on an NVIDIA PC; those files stay
//! on the install list. For a source build: a newer commit on its branch. Also each mod in
//! the build. Answers come from the hour-long caches, so this asks the hosts little.

use serde::Serialize;

use crate::{install, mods, net, system};

#[derive(Serialize, Default)]
pub struct BuildUpdate {
    id: String,
    /// The build itself has something newer.
    available: bool,
    current: String,
    latest: String,
    /// (mod, newest version) for mods with a newer release.
    mods: Vec<(String, String)>,
}

fn windows_name(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    (n.ends_with(".zip") || n.ends_with(".7z") || n.ends_with(".exe")) && !n.contains("linux") && !n.contains("proton")
}

fn has_word(name: &str, word: &str) -> bool {
    let n = name.to_ascii_lowercase();
    let w = word.to_ascii_lowercase();
    let bytes = n.as_bytes();
    let mut i = 0;
    while let Some(at) = n[i..].find(&w) {
        let start = i + at;
        let end = start + w.len();
        let before = start == 0 || !bytes[start - 1].is_ascii_lowercase();
        let after = end == n.len() || !bytes[end].is_ascii_lowercase();
        if before && after {
            return true;
        }
        i = start + 1;
    }
    false
}

/// A vendor named on this file, when the release uses it to tell files apart. A name that is
/// on every file (a build called larp-amd) says nothing.
fn file_vendor(name: &str, names: &[&str]) -> Option<&'static str> {
    for vendor in ["nvidia", "amd", "arc", "intel"] {
        if has_word(name, vendor) && !names.iter().all(|n| has_word(n, vendor)) {
            return Some(vendor);
        }
    }
    None
}

fn vendor_matches(tag: Option<&str>, pc: &str) -> bool {
    match tag {
        // The file with no vendor, beside AMD or Arc files, is the NVIDIA package.
        None => pc == "nvidia",
        Some("arc" | "intel") => pc == "arc" || pc == "intel",
        Some(v) => v == pc,
    }
}

/// This release has a Windows file for `pc`. A release that names no card is for every card.
/// One that names a card on every file (an Arc package, an AMD package) is only for that card.
/// An unknown card is not filtered.
fn for_this_pc(r: &net::Release, pc: &str) -> bool {
    let names: Vec<&str> = r.assets.iter().filter(|a| windows_name(&a.name)).map(|a| a.name.as_str()).collect();
    if names.is_empty() {
        return false;
    }
    if pc.is_empty() {
        return true;
    }
    let tags: Vec<Option<&str>> = names.iter().map(|n| file_vendor(n, &names)).collect();
    if tags.iter().any(|t| t.is_some()) {
        return tags.iter().any(|t| vendor_matches(*t, pc));
    }
    let shared: Vec<&str> = ["nvidia", "amd", "arc", "intel"].into_iter().filter(|v| names.iter().all(|n| has_word(n, v))).collect();
    shared.is_empty() || shared.iter().any(|v| vendor_matches(Some(v), pc))
}

fn check(i: &install::Install, force: bool, pc: &str) -> BuildUpdate {
    let mut up = BuildUpdate { id: i.id.clone(), current: i.version.clone(), ..BuildUpdate::default() };
    if net::valid_repo(&i.repo) {
        if i.kind == "source" {
            if let Some(commit) = net::branch_commit_cached(&i.repo, &i.version, force) {
                up.available = !i.asset.is_empty() && commit != i.asset;
                up.current = i.asset.chars().take(7).collect();
                up.latest = commit.chars().take(7).collect();
            }
        } else {
            let releases = net::releases_in(&net::project(&i.repo, force));
            let installed = releases.iter().find(|r| r.tag == i.version);
            // Newest first, tests included, only a package for this PC's card.
            if let Some(newest) = releases.iter().find(|r| for_this_pc(r, pc)) {
                up.latest = newest.tag.clone();
                // Newer only if published after the installed one (or the installed one is gone).
                up.available = newest.tag != i.version
                    && match (installed.and_then(|r| r.published.clone()), newest.published.clone()) {
                        (Some(a), Some(b)) => b > a,
                        _ => true,
                    };
            }
        }
    }
    up.mods = mods::mod_updates(i);
    up
}

#[tauri::command]
pub async fn build_updates(force: Option<bool>) -> Vec<BuildUpdate> {
    let force = force.unwrap_or(false);
    tauri::async_runtime::spawn_blocking(move || {
        let pc = system::gpu_vendor();
        install::all().iter().map(|i| check(i, force, &pc)).collect()
    })
    .await
    .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(tag: &str, files: &[&str]) -> net::Release {
        net::Release {
            tag: tag.into(),
            name: None,
            published: None,
            prerelease: Some(true),
            url: None,
            body: None,
            assets: files.iter().map(|n| net::Asset { name: (*n).into(), size: 1, url: String::new(), digest: None }).collect(),
        }
    }

    #[test]
    fn arc_is_not_an_update_on_nvidia() {
        let arc = release("v1.3.1-arc-rc.3", &["larp-v1.3.1-arc-rc.3-windows-arc-FULL.zip"]);
        let nvidia = release("v1.3.1-rc.3", &["larp-v1.3.1-rc.3-windows-FULL.zip", "larp-v1.3.1-rc.3-windows-UPDATE.zip"]);
        let amd = release("v1.3.1-amd-rc.3", &["larp-v1.3.1-amd-rc.3-windows-amd-FULL.zip"]);
        let both = release("neo-t5", &["larpcity-neo-t5-windows-nvidia-FULL.zip", "larpcity-neo-t5-windows-amd-FULL.zip"]);
        assert!(!for_this_pc(&arc, "nvidia"));
        assert!(for_this_pc(&nvidia, "nvidia"));
        assert!(!for_this_pc(&amd, "nvidia"));
        assert!(for_this_pc(&both, "nvidia"));
        assert!(for_this_pc(&arc, "arc"));
        assert!(for_this_pc(&amd, "amd"));
        assert!(for_this_pc(&nvidia, "amd"));
    }
}
