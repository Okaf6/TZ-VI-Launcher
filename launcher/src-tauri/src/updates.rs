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

/// The line a release belongs to, from its tag. LarpCity's 1.3.1 pre-releases give each card
/// its own release (`v1.3.1-rc.3`, `v1.3.1-amd-rc.3`, `v1.3.1-arc-rc.3`, `v1.3.1-linux-rc.3`)
/// and test builds of their own (`v1.3.1-rc.3-test1`, NVIDIA files only), so "the newest
/// release" can be another card's. A tag without a card is the NVIDIA (or only) line.
fn line_of(tag: &str) -> (&'static str, bool) {
    let t = tag.to_ascii_lowercase();
    let parts: Vec<&str> = t.split(|c: char| !c.is_ascii_alphanumeric()).collect();
    let has = |w: &str| parts.contains(&w);
    let card = if has("amd") {
        "amd"
    } else if has("arc") || has("intel") {
        "arc"
    } else if has("linux") || has("proton") {
        "linux"
    } else {
        ""
    };
    (card, parts.iter().any(|p| p.starts_with("test")))
}

/// `newest` may replace `installed`: the same card, and a test build only over a test build.
fn same_line(installed: &str, newest: &str) -> bool {
    let (card_i, test_i) = line_of(installed);
    let (card_n, test_n) = line_of(newest);
    card_i == card_n && (test_i || !test_n)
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
            if let Some(newest) = releases.iter().filter(|r| windows_file(r) && same_line(&i.version, &r.tag)).find(|r| pre_ok || r.prerelease != Some(true)) {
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

#[cfg(test)]
mod tests {
    use super::same_line;

    #[test]
    fn larpcity_lines_stay_apart() {
        assert!(same_line("v1.3.1-rc.2", "v1.3.1-rc.3"));
        assert!(!same_line("v1.3.1-rc.2", "v1.3.1-rc.3-test1"));
        assert!(same_line("v1.3.1-rc.3-test1", "v1.3.1-rc.3-test2"));
        assert!(!same_line("v1.3.1-amd-rc.2", "v1.3.1-rc.3"));
        assert!(same_line("v1.3.1-amd-rc.2", "v1.3.1-amd-rc.3"));
        assert!(!same_line("v1.3.1-arc-rc.2", "v1.3.1-amd-rc.3"));
        assert!(!same_line("v1.3.1-rc.2", "v1.3.1-linux-rc.3"));
        assert!(same_line("v1.3.0", "v1.3.1-rc.2"));
    }
}
