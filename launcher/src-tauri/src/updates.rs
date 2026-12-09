//! Is there something newer than what is installed? For a release install: a newer release
//! of the same kind (a pre-release only counts if a pre-release is installed). For a source
//! build: a newer commit on its branch. Also each mod in the build. Answers come from the
//! hour-long caches, so this asks GitHub little.

use serde::Serialize;

use crate::{install, mods, net};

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

fn windows_file(r: &net::Release) -> bool {
    r.assets.iter().any(|a| {
        let n = a.name.to_ascii_lowercase();
        (n.ends_with(".zip") || n.ends_with(".7z") || n.ends_with(".exe")) && !n.contains("linux") && !n.contains("proton")
    })
}

fn check(i: &install::Install, force: bool) -> BuildUpdate {
    let mut up = BuildUpdate { id: i.id.clone(), current: i.version.clone(), ..BuildUpdate::default() };
    if net::valid_repo(&i.repo) {
        if i.kind == "source" {
            if let Some(commit) = net::branch_commit_cached(&i.repo, &i.version, force) {
                up.available = !i.asset.is_empty() && commit != i.asset;
                up.current = i.asset.chars().take(7).collect();
                up.latest = commit.chars().take(7).collect();
            }
        } else {
            let releases = net::releases_in(&net::github(&i.repo, force));
            let installed = releases.iter().find(|r| r.tag == i.version);
            let pre_ok = installed.and_then(|r| r.prerelease).unwrap_or(false);
            if let Some(newest) = releases.iter().filter(|r| windows_file(r)).find(|r| pre_ok || r.prerelease != Some(true)) {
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
    tauri::async_runtime::spawn_blocking(move || install::all().iter().map(|i| check(i, force)).collect()).await.unwrap_or_default()
}
